//! EVERY VERB, on a row that lives on another machine. One test per gate site, because the gate
//! is on the ACTION and every action is reachable by key, pointer and keybar chip — a site that
//! loses its gate would let `Enter` start a LOCAL session wearing another machine's id.
//!
//! The ssh is a stub script, so these run with no host and no network.

use crossterm::event::{KeyCode, KeyModifiers};

use agent_manager::registry::{Engine, Mode, ProjectEntry, Registry};
use agent_manager::remote::fleet::parse_listing;
use agent_manager::remote::view::remote_view;
use agent_manager::remote::{RemoteFleet, RemoteHost};
use agent_manager::view::SessionSummary;

use crate::mode::{PickTarget, UiMode};

/// The listing the stub host answers with — one agent-loop session, `alpha`, under `/w/alpha`.
const LISTING: &str = r#"{"registry":"/r/registry.json","sessions":[
  {"id":"alpha","name":"alpha","root":"/w/alpha","engine":"claude","job":false,
   "enabled":true,"mode":"agent_loop","state":"fresh","needs_you":false,
   "next_action":"","working_confirmed":false,"attached":false,"live":false,"self":false,
   "instance_id":"alpha-inst-1"}]}"#;

/// The token the fixture's far `alpha` publishes. A CURRENT far host publishes one for every row,
/// and a guarded verb must carry it: a removal whose confirmation captured nothing is refused,
/// because the snapshot cannot tell "this row has no token" from "this row's replacement has not
/// been polled yet". → `docs/decisions.md`, "a guarded verb compares a row instance, not a row
/// address".
const INSTANCE: &str = "alpha-inst-1";

pub(super) fn summary() -> SessionSummary {
    parse_listing(LISTING).unwrap().remove(0)
}

/// A stub `ssh` that answers a LISTING with the listing and anything else with one `done`
/// document.
///
/// Both arms still matter, but NO LONGER because of a poll: no caller of this spawns one any more
/// (`RemoteFleet::idle_for_test`). The `--list` arm is read by
/// `the_fleet_read_keeps_rows_when_the_answer_is_not_a_listing`, which calls `fleet::fetch`
/// directly. That a stub answering the session document to EVERYTHING fed the poll a garbage pane
/// set is the bug those fixtures had; see `docs/decisions.md`.
/// The `--audit` document the stub answers, with ONE decider run so the overlay has something to
/// draw and the count in the status is falsifiable.
///
/// BUILT FROM THE REAL TYPES, not hand-written JSON: the first cut of this was hand-written, the
/// enums did not match, and the whole document failed to parse — which the test then read as "the
/// far host has no audit verb". Serializing the published type is also what keeps this fixture
/// honest if a field is added to it.
fn audit_document() -> String {
    let audit = agent_manager::view::SessionAudit {
        id: "alpha".into(),
        decider_runs: vec![agent_manager::job::DeciderRun {
            seq: 1,
            started_at: 100,
            finished_at: Some(101),
            engine: agent_manager::registry::Engine::Claude,
            model: Some("sonnet-audit".into()),
            target: agent_manager::job::DeciderTarget::Marker,
            question: "Which formatter should run?".into(),
            options: vec!["prettier".into(), "dprint".into()],
            reported_kind: None,
            effect: None,
            policy: agent_manager::job::DeciderPolicy {
                kind: agent_manager::pmstate::StopKind::Ambiguity,
                labelled_risk: agent_manager::state::RiskClass::Low,
                effective_risk: agent_manager::state::RiskClass::Low,
            },
            outcome: agent_manager::job::DeciderOutcome::Consulting,
        }],
        // ONE DECISION EVENT BESIDE THE RUN, because the status counts runs PLUS decision-kind
        // events and a fixture with no events never exercised that half — the coverage gate caught
        // it as an uncovered function, and `reviewing 1 audit row` would have passed whether the
        // far events were counted or dropped.
        autopilot_events: vec![agent_manager::job::AutopilotEvent {
            at: 1_700_000_000,
            count: 1,
            kind: agent_manager::job::AutopilotEventKind::AutoAnswered(Some("yes".into())),
        }],
        advice_queue: Vec::new(),
        turn_trace: Vec::new(),
        totals: agent_manager::view::AuditTotals {
            decider_runs: 1,
            autopilot_events: 1,
            ..Default::default()
        },
        decider_engine: Some(agent_manager::registry::Engine::Claude),
        decider_model: Some("sonnet-audit".into()),
        digest: Default::default(),
    };
    serde_json::json!({
        "command": "session",
        "verb": "audit",
        "id": "alpha",
        "state": "done",
        "changed": false,
        "detail": "alpha: 1 decider run, 0 events, 0 queued",
        "audit": audit,
    })
    .to_string()
}

fn stub_ssh(dir: &std::path::Path) -> String {
    let path = dir.join("ssh-done");
    // The detail ECHOES THE ARGV, so a delegation test can assert WHICH verb crossed rather than
    // only that something did — the same stub answered every verb identically, so passing
    // `--pause` where `--restart` was meant would have passed.
    let done = r#"{"command":"session","verb":"v","id":"alpha","state":"done","changed":true,"detail":"alpha: done over there"#;
    // AND IT RECORDS EVERY ARGV to `sent.log` beside it, APPENDING, because the echo above only
    // reaches the status line — and a caller that composes its own status (`submit_remote_goal`
    // reports what BOTH its halves did) overwrites it, which is how a test that meant to assert
    // "no `--goal` crossed the wire" came to assert nothing at all. A file is the only record
    // that survives the status being replaced, and it is also the only way to see the SECOND of
    // two sends.
    let log = dir.join("sent.log");
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\ncase \"$*\" in\n*--list*)\ncat <<'LISTEOF'\n{LISTING}\nLISTEOF\n;;\n*--audit*)\ncat <<'AUDITEOF'\n{audit}\nAUDITEOF\n;;\n*--steering*)\nif [ -f '{steer}' ]; then cat '{steer}'; else printf '%s\\n' '{{\"command\":\"session\",\"verb\":\"steering\",\"id\":\"alpha\",\"state\":\"done\",\"changed\":false,\"detail\":\"read\",\"steering\":{{\"goal\":\"\",\"directive\":\"\"}}}}'; fi\n;;\n*)\nprintf '%s [%s]\"}}\\n' '{done}' \"$*\"\n;;\nesac\n",
            log.display(),
            audit = audit_document(),
            steer = dir.join("steering.json").display(),
        ),
    )
    .unwrap();
    crate::tests::make_executable(&path);
    path.display().to_string()
}

/// Every argv `stub_ssh` was invoked with, one per line, in order. The record a composed status
/// line cannot destroy.
fn sent_argv(dir: &std::path::Path) -> String {
    std::fs::read_to_string(dir.join("sent.log")).unwrap_or_default()
}

/// [`sent_argv`] without the `--steering` READS that open `g` and `i`: what "nothing may cross the
/// wire" means is that no WRITE did.
fn sent_writes(dir: &std::path::Path) -> String {
    sent_argv(dir)
        .lines()
        .filter(|line| !line.contains("--steering"))
        .map(|line| format!("{line}\n"))
        .collect()
}

/// Make `stub_ssh`'s far side hold this goal and directive.
fn far_steering(dir: &std::path::Path, goal: &str, directive: &str) {
    let doc = serde_json::json!({
        "command": "session", "verb": "steering", "id": "alpha", "state": "done",
        "changed": false, "detail": "read",
        "steering": { "goal": goal, "directive": directive },
    });
    std::fs::write(dir.join("steering.json"), doc.to_string()).unwrap();
}

/// A dashboard whose one selected row is `alpha` on `devbox`, and whose `devbox` answers.
pub(super) fn remote_app() -> (crate::app::App, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut v = remote_view("devbox", &summary());
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(dir.path()),
    };
    // NO POLL THREAD. It was `spawn`, and "seeded as well as polled" was not a belt-and-braces
    // measure but a RACE: the thread assigns `HostSnapshot::panes` with a stamp newer than the
    // seeded preview's, and `pane_gone` takes the newer answer, so
    // `a_remote_row_says_loading_until_its_capture_answers` held only while the thread had not
    // answered yet — and a loaded CI runner let it answer first.
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![summary()]);
    (app, dir)
}

/// A stub ssh that answers a WELL-FORMED `session` document and exits 3 — the far registry write
/// lease was contended, so nothing was removed over there. Exit 3's own contract is "ask again
/// under the SAME arguments; nothing was written".
pub(super) fn stub_ssh_refusing(dir: &std::path::Path) -> String {
    let path = dir.join("ssh-busy");
    let doc = r#"{"command":"session","verb":"remove","id":"alpha","state":"busy","changed":false,"detail":"alpha: the registry is busy \u2014 try again"}"#;
    std::fs::write(
        &path,
        format!("#!/bin/sh\nprintf '%s\\n' '{doc}'\nexit 3\n"),
    )
    .unwrap();
    crate::tests::make_executable(&path);
    path.display().to_string()
}

/// The status line the stub produces, so each delegation asserts it REACHED the host.
///
/// IT NAMES THE HOST AS WELL AS THE ROW, and there is no row-only twin any more: every far write
/// dispatches, and a dispatched answer is sometimes the only record it leaves — `record_status`
/// drops a repeat of the newest line, so two identical details collapse into one, and two hosts can
/// each hold an `alpha` labelled the same way.
///
/// The row-only `"alpha: done over there"` was deleted with the inline path. Asserting the ABSENCE
/// of a delegation against it had gone vacuous: a host-named status does not start with it, so
/// `!starts_with(DELEGATED)` passed for free. Use [`nothing_in_flight`] for that question instead.
/// → `docs/decisions.md`, "the last inline write leaves the render thread".
const DELEGATED_WITH_HOST: &str = "alpha on devbox: done over there";

/// The status a DISPATCHED verb leaves once the drain has read the far host's answer. The stub
/// echoes its own argv into the detail, so this asserts WHICH verb crossed the wire.
fn delegated_with_host(verb: &str) -> impl Fn(&str) -> bool + '_ {
    move |status: &str| status.starts_with(DELEGATED_WITH_HOST) && status.contains(verb)
}

/// WHETHER ANY FAR WRITE IS OUT. The durable form of "nothing was sent": a status assertion about
/// it goes vacuous the moment the wording changes, which is exactly what happened when every verb
/// started naming its host and `!starts_with(DELEGATED)` began passing for free.
fn nothing_in_flight(app: &crate::app::App) -> bool {
    app.sending_writes
        .lock()
        .map(|map| map.is_empty())
        .unwrap_or(false)
}

/// `s`, through the real key handler: a pointer and a keybar chip reach the same place.
fn press_s(app: &mut crate::app::App) {
    crate::keys::handle_key(
        app,
        crossterm::event::KeyCode::Char('s'),
        crossterm::event::KeyModifiers::NONE,
    );
}

// ---- the delegated verbs: the far host writes its own files -----------------------------

/// A DISPATCHED VERB IS NOT REPORTED AS APPLIED, and a second one on the same row is refused.
///
/// `Delegation::Dispatched` is a fourth state and not a reuse of `Sent` for one reason: a caller
/// that reads "sent" as "it happened" would decorate a status, drop a row or chain a second write on
/// a verb that has not run yet. None of the verbs converted so far BRANCH on the answer, so nothing
/// else in this suite can tell the two apart — which is exactly why the contract is pinned here,
/// before `remove`, `restart`, `fork` and the goal-then-tier pair move and start depending on it.
/// → `docs/decisions.md`, "a delegated write runs off the render thread, under a key".
#[test]
fn a_dispatched_verb_says_dispatched_and_refuses_a_second_one() {
    let (mut app, dir) = remote_app();
    let held = super::schedule::hold_writes(&mut app);
    let key = (Some("devbox".to_string()), "alpha".to_string());

    assert_eq!(
        app.dispatch_for_id(&key, &["--rename", "first"]),
        crate::app::Delegation::Dispatched,
        "nothing has run yet: {}",
        app.status
    );

    // REFUSED, NOT QUEUED. The far lease orders arrivals and not keypresses.
    assert_eq!(
        app.dispatch_for_id(&key, &["--rename", "second"]),
        crate::app::Delegation::Refused,
        "{}",
        app.status
    );
    assert!(
        app.status.contains("already sending") && app.status.contains("not sent"),
        "{}",
        app.status
    );
    assert_eq!(
        sent_writes(dir.path()).lines().count(),
        0,
        "the held job has not run, so nothing has crossed the wire"
    );

    // Once the first answers, the row is free again.
    super::schedule::let_writes_answer(&held);
    app.drain_sent_writes();
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "{}",
        app.status
    );
    app.spawn_write = Box::new(|job| job());
    assert_eq!(
        app.dispatch_for_id(&key, &["--rename", "third"]),
        crate::app::Delegation::Dispatched,
    );
}

/// EVERY WAY A DISPATCHED VERB CAN FAIL SAYS WHICH ONE IT WAS, and only one of them says the verb
/// did not happen.
///
/// Only a command that never STARTED wrote nothing. Everything past `spawn` — ssh's own 255, a lost
/// answer — leaves the far write's fate unknown, so those point at the row rather than inviting a
/// second press of a verb that may already have applied. An older far pmtui is told apart by the
/// CONTRACT, never the wording, because a new build's usage error also exits 2.
/// → `docs/decisions.md`, "one registry for every delegated write, and a fourth state for \"not yet\"".
#[test]
fn a_dispatched_verbs_failures_each_say_which_one_they_were() {
    let key = || (Some("devbox".to_string()), "alpha".to_string());

    // NEVER RAN: there is no such ssh, so nothing was written and this may say so.
    let (mut app, _d) = remote_app();
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: "/definitely/not/an/ssh".into(),
    }]);
    app.remote
        .seed_for_test("devbox.invalid", "/r/registry.json", vec![summary()]);
    app.dispatch_for_id(&key(), &["--rename", "x"]);
    app.drain_sent_writes();
    assert!(app.status.contains("could not reach"), "{}", app.status);

    // SSH ITSELF FAILED after it started: the change may or may not have been made.
    let dir = tempfile::tempdir().unwrap();
    let dropped = dir.path().join("ssh-dropped");
    std::fs::write(&dropped, "#!/bin/sh\nexit 255\n").unwrap();
    crate::tests::make_executable(&dropped);
    let (mut app, _d) = remote_app();
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: dropped.display().to_string(),
    }]);
    app.remote
        .seed_for_test("devbox.invalid", "/r/registry.json", vec![summary()]);
    app.dispatch_for_id(&key(), &["--rename", "x"]);
    app.drain_sent_writes();
    assert!(
        app.status.contains("may or may not have been made"),
        "{}",
        app.status
    );
    assert!(
        app.status.contains("read the row before pressing it again"),
        "{}",
        app.status
    );

    // AN OLDER FAR PMTUI: it answered, with no document this build can read.
    let old = dir.path().join("ssh-old");
    std::fs::write(
        &old,
        "#!/bin/sh\necho 'pmtui: unknown argument' >&2\nexit 2\n",
    )
    .unwrap();
    crate::tests::make_executable(&old);
    let (mut app, _d) = remote_app();
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: old.display().to_string(),
    }]);
    app.remote
        .seed_for_test("devbox.invalid", "/r/registry.json", vec![summary()]);
    app.dispatch_for_id(&key(), &["--rename", "x"]);
    app.drain_sent_writes();
    assert!(
        app.status.contains("needs a pmtui update"),
        "{}",
        app.status
    );
    assert!(
        !app.status.contains("may or may not"),
        "it ANSWERED, so the fate is known: {}",
        app.status
    );
}

/// AN INLINE VERB MUST NOT OVERTAKE A DISPATCHED ONE.
///
/// `pmtui-codex` held a dispatched `--directive`, pressed `f`, and recorded the wire order as
/// `--fork` then `--directive`: `fork_core` reads the CURRENT directive and gives it to the child,
/// which keeps it permanently — so the child inherited the instruction the human had just replaced.
/// Before any verb dispatched, the keypress order WAS the wire order and nothing could overtake
/// anything, so this is a hazard the dispatch created.
///
/// The gate is therefore per far SESSION, not per verb family, and the inline path asks it too.
/// → `docs/decisions.md`, "an inline verb must not overtake a dispatched one".
#[test]
fn an_inline_verb_is_refused_while_a_dispatched_one_is_still_out() {
    let (mut app, dir) = remote_app();
    let held = super::schedule::hold_writes(&mut app);
    let key = (Some("devbox".to_string()), "alpha".to_string());

    app.dispatch_for_id(&key, &["--directive", "never push to main"]);
    assert_eq!(
        sent_writes(dir.path()).lines().count(),
        0,
        "the dispatched write is held, not sent"
    );

    // `f` goes through the INLINE path. It must not reach the host first.
    app.request_fork(false);
    let sent = sent_writes(dir.path());
    assert!(
        !sent.contains("'--fork'"),
        "a fork must not overtake the directive: {sent}"
    );
    assert!(
        app.status.contains("already sending") && app.status.contains("not sent"),
        "{}",
        app.status
    );

    // Once the directive lands, the fork is allowed.
    super::schedule::let_writes_answer(&held);
    app.drain_sent_writes();
    app.spawn_write = Box::new(|job| job());
    app.request_fork(false);
    let sent = sent_writes(dir.path());
    let order: Vec<&str> = sent
        .lines()
        .filter_map(|l| {
            l.contains("'--directive'")
                .then_some("directive")
                .or_else(|| l.contains("'--fork'").then_some("fork"))
        })
        .collect();
    assert_eq!(
        order,
        ["directive", "fork"],
        "the wire order is the keypress order: {sent}"
    );
}

/// A REFUSAL KEEPS THE FIELD AND ITS TEXT. The refusal is IMMEDIATE — another write to this session
/// is still out — and closing the field on it threw away words the human had typed with nothing on
/// the wire to show for it. Both fields did it; `pmtui-codex` found the directive one.
#[test]
fn an_immediately_refused_edit_keeps_the_field_and_the_typed_text() {
    let (mut app, _d) = remote_app();
    let held = super::schedule::hold_writes(&mut app);
    let key = (Some("devbox".to_string()), "alpha".to_string());
    app.dispatch_for_id(&key, &["--rename", "first"]);

    // THE DIRECTIVE FIELD. `i` is offered only on an autopilot agent-loop row.
    far_steering(_d.path(), "ship it", "never push to main");
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    app.begin_directive_edit();
    if let UiMode::EditingDirective { input, .. } = &mut app.mode {
        input.insert_str(" or tag releases");
    } else {
        panic!("the directive field opened: {:?}", app.mode);
    }
    app.submit_directive_edit();
    assert!(
        matches!(&app.mode, UiMode::EditingDirective { input, .. }
            if input.text().contains("or tag releases")),
        "the refusal kept the field and the text: {:?}",
        app.mode
    );

    // THE RENAME FIELD.
    app.mode = UiMode::Normal;
    app.begin_rename();
    if let UiMode::Renaming { input, .. } = &mut app.mode {
        input.insert_str("a new name");
    } else {
        panic!("the rename field opened: {:?}", app.mode);
    }
    app.submit_rename();
    assert!(
        matches!(&app.mode, UiMode::Renaming { input, .. } if input.as_str().contains("a new name")),
        "the refusal kept the field and the text: {:?}",
        app.mode
    );

    super::schedule::let_writes_answer(&held);
}

/// QUITTING REPORTS A DISPATCHED VERB TOO. `report_sends_at_exit` read only the MESSAGE registry, so
/// a `--rename` or `--directive` in flight at `q` reported nothing at all, answered or pending —
/// the second registry was simply missed. Found by `pmtui-codex`.
#[test]
fn quitting_reports_a_dispatched_verb_as_well_as_a_message() {
    let (mut app, _d) = remote_app();
    let held = super::schedule::hold_writes(&mut app);
    let key = (Some("devbox".to_string()), "alpha".to_string());
    app.dispatch_for_id(&key, &["--rename", "first"]);

    let pending = app
        .report_sends_at_exit()
        .expect("a dispatched verb is outstanding");
    assert!(pending.contains("alpha"), "{pending}");
    assert!(pending.contains("may or may not have arrived"), "{pending}");

    // And once it answers but before any drain, the ANSWER is reported rather than dropped.
    super::schedule::let_writes_answer(&held);
    let answered = app
        .report_sends_at_exit()
        .expect("its answer is still here");
    assert!(
        answered.contains("done over there"),
        "the far host's own words: {answered}"
    );
}

/// A dashboard whose `devbox` answers through `script`, which is written executable in `dir` and
/// records every argv it was given to `dir/sent.log`.
fn app_whose_host_runs(dir: &std::path::Path, name: &str, body: &str) -> crate::app::App {
    let path = dir.join(name);
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\n{body}\n",
            dir.join("sent.log").display()
        ),
    )
    .unwrap();
    crate::tests::make_executable(&path);
    let mut v = remote_view("devbox", &summary());
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: path.display().to_string(),
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![summary()]);
    app
}

/// Every line `app_whose_host_runs` recorded.
fn host_saw(dir: &std::path::Path) -> String {
    std::fs::read_to_string(dir.join("sent.log")).unwrap_or_default()
}

/// A GOAL THAT NEVER REACHED THE HOST SAYS SO, and one whose ANSWER was lost says the opposite.
///
/// Only a command that never STARTED means the goal was not saved. Everything past `spawn` leaves it
/// possibly written — and either way the dial is not armed, because "possibly" is not confirmation.
#[test]
fn a_goal_that_never_ran_is_told_apart_from_one_whose_answer_was_lost() {
    let key = (Some("devbox".to_string()), "alpha".to_string());

    // NEVER STARTED: there is no such ssh binary.
    let mut v = remote_view("devbox", &summary());
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: "/definitely/not/an/ssh".into(),
    }]);
    app.remote
        .seed_for_test("devbox.invalid", "/r/registry.json", vec![summary()]);
    app.dispatch_goal_for_id(&key, "ship it", true);
    app.drain_sent_writes();
    assert!(app.status.contains("goal not saved"), "{}", app.status);
    assert!(
        !app.status.contains("may or may not"),
        "nothing ran, so this is known: {}",
        app.status
    );

    // THE DIAL LOSES ITS LINK after the goal landed: the goal is saved, the dial is a maybe.
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_whose_host_runs(
        dir.path(),
        "ssh-tier-dropped",
        "case \"$*\" in\n  *--tier*) exit 255 ;;\nesac\n         printf '%s\\n' '{\"command\":\"session\",\"verb\":\"goal\",\"id\":\"alpha\",         \"state\":\"done\",\"changed\":true,\"detail\":\"goal set\"}'\nexit 0",
    );
    app.dispatch_goal_for_id(&key, "ship it", true);
    app.drain_sent_writes();
    assert!(
        app.status.contains("goal saved") && app.status.contains("may or may not have landed"),
        "the goal landed; the dial did not answer: {}",
        app.status
    );
    assert!(
        host_saw(dir.path()).contains("'--tier'"),
        "it was attempted"
    );
}

/// AN OLDER FAR PMTUI THAT REFUSES `--start-pmd` STILL GETS ITS DIAL SET, and the status says the
/// far pmd was not started.
///
/// The retry is told by the CONTRACT — exit 2, a parseable `usage_error`, and the flag was sent —
/// never by the wording, because a new build's usage error also exits 2.
#[test]
fn an_older_host_that_refuses_start_pmd_still_gets_autopilot() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_whose_host_runs(
        dir.path(),
        "ssh-no-start-pmd",
        "case \"$*\" in\n  *--start-pmd*) printf '%s\\n'          '{\"command\":\"session\",\"verb\":\"tier\",\"id\":\"alpha\",\"state\":\"usage_error\",         \"changed\":false,\"detail\":\"unknown argument\"}'; exit 2 ;;\nesac\n         printf '%s\\n' '{\"command\":\"session\",\"verb\":\"tier\",\"id\":\"alpha\",         \"state\":\"done\",\"changed\":true,\"detail\":\"autopilot\"}'\nexit 0",
    );
    app.dispatch_goal_for_id(&(Some("devbox".to_string()), "alpha".to_string()), "", true);
    app.drain_sent_writes();
    assert!(app.status.contains("autopilot on"), "{}", app.status);
    assert!(
        app.status.contains("could not start its pmd"),
        "and says the far pmd is not running: {}",
        app.status
    );
    let saw = host_saw(dir.path());
    assert!(saw.contains("'--start-pmd'"), "the flag was tried: {saw}");
    assert_eq!(
        saw.lines().filter(|l| l.contains("'--tier'")).count(),
        2,
        "once with the flag, once without: {saw}"
    );
}

/// THE GOAL PAIR TAKES THE SAME SESSION GATE as every other verb: a second one while the first is
/// out is refused, not queued. Its own test, because the pair has its own dispatcher.
#[test]
fn a_second_goal_is_refused_while_the_first_pair_is_still_out() {
    let (mut app, _d) = remote_app();
    let held = super::schedule::hold_writes(&mut app);
    let key = (Some("devbox".to_string()), "alpha".to_string());

    assert_eq!(
        app.dispatch_goal_for_id(&key, "first", true),
        crate::app::Delegation::Dispatched,
    );
    assert_eq!(
        app.dispatch_goal_for_id(&key, "second", true),
        crate::app::Delegation::Refused,
        "{}",
        app.status
    );
    assert!(
        app.status.contains("already sending") && app.status.contains("not sent"),
        "{}",
        app.status
    );
    super::schedule::let_writes_answer(&held);
}

/// A DIAL THAT CANNOT BE STARTED AT ALL, after the goal was written, says the goal IS saved and that
/// the dial was not sent — not that it might have been.
///
/// The stub removes itself once the goal has landed, which is the only way to reach "the second
/// stage never spawned" from a worker whose first stage just ran successfully.
#[test]
fn a_dial_that_never_ran_still_reports_the_goal_as_saved() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_whose_host_runs(
        dir.path(),
        "ssh-vanishes",
        "printf '%s\\n' '{\"command\":\"session\",\"verb\":\"goal\",\"id\":\"alpha\",         \"state\":\"done\",\"changed\":true,\"detail\":\"goal set\"}'\nrm -f \"$0\"\nexit 0",
    );
    app.dispatch_goal_for_id(
        &(Some("devbox".to_string()), "alpha".to_string()),
        "ship it",
        true,
    );
    app.drain_sent_writes();
    assert!(
        app.status.contains("goal saved")
            && app.status.contains("autopilot change did not complete"),
        "the goal landed and the dial never went: {}",
        app.status
    );
    assert!(
        !app.status.contains("may or may not"),
        "it never ran, so this is known: {}",
        app.status
    );
}

/// A LOCAL ROW IS THE CALLER'S OWN WORK. Both dispatchers answer `Local` and send nothing, so the
/// local path that follows them still runs — the same contract `delegate_for_id` has always had.
#[test]
fn a_local_row_is_not_dispatched_anywhere() {
    let mut app = crate::tests::app_with(
        vec![super::agent_loop_view("alpha")],
        crate::mode::UiMode::Normal,
    );
    let key = (None, "alpha".to_string());
    assert_eq!(
        app.dispatch_for_id(&key, &["--rename", "x"]),
        crate::app::Delegation::Local,
    );
    assert_eq!(
        app.dispatch_goal_for_id(&key, "ship it", true),
        crate::app::Delegation::Local,
    );
}

/// A SESSION VERB WHOSE ANSWER WAS LOST AFTER IT RAN is unknown, not failed. An oversize answer is
/// read past the bound and the connection dropped — with the far verb ALREADY APPLIED, possibly.
#[test]
fn a_session_verb_whose_answer_was_too_large_is_unknown() {
    let dir = tempfile::tempdir().unwrap();
    // Bounded by `head`, so the script cannot run away if the read bound ever changes.
    let mut app = app_whose_host_runs(
        dir.path(),
        "ssh-oversize",
        "yes 0123456789abcdef | head -c 5000000",
    );
    app.dispatch_for_id(
        &(Some("devbox".to_string()), "alpha".to_string()),
        &["--rename", "x"],
    );
    app.drain_sent_writes();
    assert!(
        app.status.contains("may or may not have been made"),
        "{}",
        app.status
    );
    assert!(
        host_saw(dir.path()).contains("'--rename'"),
        "it ran: {}",
        host_saw(dir.path())
    );
}

/// THE GOAL FIELD KEEPS ITS TEXT ON AN IMMEDIATE REFUSAL, like the directive and rename fields.
///
/// `pmtui-codex` found this one still open after I had fixed the other two in the same change: hold a
/// rename, open the remote goal editor, type a goal, press Enter — no goal crossed the wire, the mode
/// went to Normal and the text was gone.
#[test]
fn an_immediately_refused_goal_keeps_the_field_and_the_typed_text() {
    let (mut app, dir) = remote_app();
    let held = super::schedule::hold_writes(&mut app);
    app.dispatch_for_id(
        &(Some("devbox".to_string()), "alpha".to_string()),
        &["--rename", "first"],
    );

    // `g` is offered only on a row pmd drives, matching the chip, and it opens on the goal READ from
    // that host — a read, which the in-flight gate does not block.
    far_steering(dir.path(), "ship it", "never push to main");
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    app.begin_goal_edit();
    let UiMode::EditingGoal { .. } = &app.mode else {
        panic!("the goal field opened: {:?}", app.mode)
    };
    if let UiMode::EditingGoal { input, .. } = &mut app.mode {
        input.insert_str("ship the thing");
    }
    app.submit_goal_edit();

    assert!(
        matches!(&app.mode, UiMode::EditingGoal { input, .. }
            if input.text().contains("ship the thing")),
        "the refusal kept the field and the text: {:?}",
        app.mode
    );
    assert!(
        !sent_writes(dir.path()).contains("'--goal'"),
        "and nothing crossed the wire: {}",
        sent_writes(dir.path())
    );
    super::schedule::let_writes_answer(&held);
}

/// A FAR PMD THAT DID NOT START IS STILL REPORTED, even though the tier write SUCCEEDED.
///
/// `session_cli` appends "— but pmd could not be started (…)" to the detail of a successful tier
/// write, so a receipt composed here that ignores the detail drops the one fact that matters: the
/// dial is set and nothing is driving the row. Found by `pmtui-codex` tracing the CLI.
#[test]
fn a_far_pmd_that_failed_to_start_is_reported_beside_the_saved_goal() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_whose_host_runs(
        dir.path(),
        "ssh-pmd-failed",
        concat!(
            r#"printf '%s\n' '{"command":"session","verb":"tier","id":"alpha","state":"done","#,
            r#""changed":true,"detail":"alpha autopilot — but pmd could not be started (no tmux)"}'"#,
            "\nexit 0"
        ),
    );
    app.dispatch_goal_for_id(&(Some("devbox".to_string()), "alpha".to_string()), "", true);
    app.drain_sent_writes();
    assert!(app.status.contains("autopilot on"), "{}", app.status);
    assert!(
        app.status.contains("pmd could not be started"),
        "the far warning survives the composed receipt: {}",
        app.status
    );
}

/// A FAILED GOAL NEVER ARMS THE DIAL, and a refused dial still says the goal was saved.
///
/// The two writes are ONE operation under one slot because the second is allowed only by the first's
/// CONFIRMED success. Two chained dispatches could not promise that: between them a poll can move the
/// row and the gate would refuse the second as a duplicate. Armed over an unwritten goal, a far
/// session nudges the OLD direction under a status that said otherwise — the defect `--goal` exists
/// to fix. Shape specified by `pmtui-codex`.
/// → `docs/decisions.md`, "a goal and the dial it arms are one operation".
#[test]
fn a_refused_goal_never_arms_the_dial_and_a_refused_dial_still_saves_the_goal() {
    let key = (Some("devbox".to_string()), "alpha".to_string());

    // THE GOAL IS REFUSED: the far lease was contended, so nothing was written and the dial must not
    // be SENT AT ALL. Asserted on the WIRE and not on the status: a stub that refuses everything
    // refuses a wrongly-sent dial too, so the status alone cannot see the mistake — a mutation that
    // armed the dial regardless survived a status-only assertion.
    let d1 = tempfile::tempdir().unwrap();
    let refusing = d1.path().join("ssh-refusing");
    std::fs::write(
        &refusing,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nprintf '%s\\n'              '{{\"command\":\"session\",\"verb\":\"goal\",\"id\":\"alpha\",             \"state\":\"busy\",\"changed\":false,\"detail\":\"the registry is busy\"}}'\nexit 3\n",
            d1.path().join("sent.log").display()
        ),
    )
    .unwrap();
    crate::tests::make_executable(&refusing);
    let (mut app, _d1) = remote_app();
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: refusing.display().to_string(),
    }]);
    app.remote
        .seed_for_test("devbox.invalid", "/r/registry.json", vec![summary()]);
    app.dispatch_goal_for_id(&key, "ship it", true);
    app.drain_sent_writes();
    let tried = std::fs::read_to_string(d1.path().join("sent.log")).unwrap_or_default();
    assert!(
        tried.contains("'--goal'"),
        "the goal was attempted: {tried}"
    );
    assert!(
        !tried.contains("'--tier'"),
        "THE DIAL MUST NOT BE SENT after a refused goal: {tried}"
    );
    assert!(
        !app.status.contains("autopilot on"),
        "a refused goal must not report the dial: {}",
        app.status
    );

    // AN UNKNOWN GOAL DOES NOT ARM IT EITHER. ssh died, so the goal MAY be written — and "may" is
    // not confirmation. Arming over a goal that was not written is the whole hazard, so this is the
    // same rule as a refusal and needs its own case: a mutation treating unknown as success survived
    // the refusal case alone.
    let d0 = tempfile::tempdir().unwrap();
    let dropped = d0.path().join("ssh-dropped");
    std::fs::write(
        &dropped,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nexit 255\n",
            d0.path().join("sent.log").display()
        ),
    )
    .unwrap();
    crate::tests::make_executable(&dropped);
    let (mut app, _d0) = remote_app();
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: dropped.display().to_string(),
    }]);
    app.remote
        .seed_for_test("devbox.invalid", "/r/registry.json", vec![summary()]);
    app.dispatch_goal_for_id(&key, "ship it", true);
    app.drain_sent_writes();
    let tried = std::fs::read_to_string(d0.path().join("sent.log")).unwrap_or_default();
    assert!(
        !tried.contains("'--tier'"),
        "THE DIAL MUST NOT BE SENT after an unknown goal: {tried}"
    );
    assert!(
        app.status.contains("may or may not be saved")
            && app.status.contains("autopilot was NOT turned on"),
        "and it says both halves: {}",
        app.status
    );

    // THE GOAL LANDS AND THE DIAL IS REFUSED: the goal is still saved, and the human is told BOTH.
    // The stub answers every verb with exit 3, so the goal must come back 0 for this half — use a
    // stub that succeeds for `--goal` and refuses the dial.
    let d2 = tempfile::tempdir().unwrap();
    let split = d2.path().join("ssh-split");
    std::fs::write(
        &split,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\ncase \"$*\" in\n  *--tier*) \
             printf '%s\\n' '{{\"command\":\"session\",\"verb\":\"tier\",\"id\":\"alpha\",\
             \"state\":\"busy\",\"changed\":false,\"detail\":\"the registry is busy\"}}'; exit 3 ;;\nesac\n\
             printf '%s\\n' '{{\"command\":\"session\",\"verb\":\"goal\",\"id\":\"alpha\",\
             \"state\":\"done\",\"changed\":true,\"detail\":\"goal set\"}}'\nexit 0\n",
            d2.path().join("sent.log").display()
        ),
    )
    .unwrap();
    crate::tests::make_executable(&split);
    let (mut app, _d) = remote_app();
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: split.display().to_string(),
    }]);
    app.remote
        .seed_for_test("devbox.invalid", "/r/registry.json", vec![summary()]);
    app.dispatch_goal_for_id(&key, "ship it", true);
    app.drain_sent_writes();
    assert!(
        app.status.contains("goal saved")
            && app.status.contains("autopilot change did not complete"),
        "both halves, because a refused dial does not erase a saved goal: {}",
        app.status
    );

    // AN EMPTY GOAL WRITES NOTHING AND IS REPORTED AS *KEPT*, not saved — the old goal stands, and
    // `--goal` must not be sent at all, because it refuses empty text on purpose. The dial still
    // needs sending, so this is the one case where stage two runs alone.
    let d3 = tempfile::tempdir().unwrap();
    let ok = d3.path().join("ssh-ok");
    std::fs::write(
        &ok,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nprintf '%s\\n'              '{{\"command\":\"session\",\"verb\":\"tier\",\"id\":\"alpha\",             \"state\":\"done\",\"changed\":true,\"detail\":\"autopilot\"}}'\nexit 0\n",
            d3.path().join("sent.log").display()
        ),
    )
    .unwrap();
    crate::tests::make_executable(&ok);
    let (mut app, _d3) = remote_app();
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: ok.display().to_string(),
    }]);
    app.remote
        .seed_for_test("devbox.invalid", "/r/registry.json", vec![summary()]);
    app.dispatch_goal_for_id(&key, "", true);
    app.drain_sent_writes();
    let tried = std::fs::read_to_string(d3.path().join("sent.log")).unwrap_or_default();
    assert!(
        !tried.contains("'--goal'"),
        "an empty goal writes nothing: {tried}"
    );
    assert!(tried.contains("'--tier'"), "the dial still goes: {tried}");
    assert!(
        app.status.contains("goal kept") && !app.status.contains("goal saved"),
        "KEPT, because nothing was written: {}",
        app.status
    );

    // BOTH WROTE, IN THAT ORDER.
    let sent = std::fs::read_to_string(d2.path().join("sent.log")).unwrap_or_default();
    let order: Vec<&str> = sent
        .lines()
        .filter_map(|l| {
            l.contains("'--goal'")
                .then_some("goal")
                .or_else(|| l.contains("'--tier'").then_some("tier"))
        })
        .collect();
    assert_eq!(order, ["goal", "tier"], "the goal is written first: {sent}");
}

/// A REFUSED REMOTE RESTART MUST NOT FALL THROUGH TO THE LOCAL PATH.
///
/// `Refused` means a remote row and nothing attempted. Treating it like `Local` sends `r` down the
/// local path carrying the REMOTE id, where it finds this registry's namesake — the class of bug
/// `delegate_for_id`'s own doc describes, which `d` once hit for real. Dispatching made this
/// reachable a new way: the per-session gate refuses immediately while another write is out.
#[test]
fn a_refused_remote_restart_does_not_restart_a_local_namesake() {
    let (mut app, _d) = remote_app();
    let held = super::schedule::hold_writes(&mut app);
    let key = (Some("devbox".to_string()), "alpha".to_string());
    app.dispatch_for_id(&key, &["--rename", "first"]);

    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    app.restart_agent(&key);

    assert!(
        app.status.contains("already sending") && app.status.contains("not sent"),
        "the refusal stands as the status: {}",
        app.status
    );
    // THE LOCAL PATH NEVER RAN. It would read THIS registry, find no `alpha`, and say so — or worse,
    // find a namesake and restart it.
    assert!(
        !app.status.contains("gone from the list"),
        "the local path must not have been entered: {}",
        app.status
    );
    assert!(app.pending_chat.is_none(), "nothing local was launched");
    super::schedule::let_writes_answer(&held);
}

/// `p` — the pause switch is in the far registry, so the far pmtui flips it, and the keypress does
/// not wait for the ssh. The answer arrives on a later frame through the drain.
#[test]
fn pausing_is_delegated() {
    let (mut app, _d) = remote_app();
    app.pause_session();
    app.drain_sent_writes();
    // THE HOST IS NAMED, as it is for every dispatched verb: the answer can land after the
    // selection moved, so "alpha" alone would not say which alpha.
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "{}",
        app.status
    );
}

/// `d` — removing a remote session is delegated WITH `--yes`: there is nobody to ask over ssh,
/// and the dashboard already confirmed it here.
#[test]
fn removing_is_delegated() {
    let (mut app, _d) = remote_app();
    // The REMOTE row — the pair is the address now, and `None` here would aim at a local
    // namesake instead of delegating.
    app.remove_project(
        &(Some("devbox".into()), "alpha".into()),
        "pm-alpha-1",
        Some(INSTANCE),
    );
    // DISPATCHED, so the answer arrives through the drain and the status names the host: the
    // selection can have moved before it lands.
    app.drain_sent_writes();
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "{:?}",
        app.status
    );
}

/// `m` — the dial lives in the far host's own `config.json`. BOTH directions are reachable: the
/// verb is derived from what the row says now, not from a default.
///
/// INTO AUTOPILOT ASKS FOR THE GOAL FIRST, remote exactly as local, and that arm does NOT delegate
/// yet: `submit_goal_edit` sends the goal and then the dial, so `Esc` leaves the row on Standard
/// with nothing written. This used to delegate the dial and return, which armed a far session with
/// no direction — reported by a human, and the reason `--goal` exists.
#[test]
fn the_autonomy_dial_is_delegated_in_both_directions() {
    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Standard);
    app.projects[0].mode = Mode::AgentLoop;
    app.cycle_tier();
    match &app.mode {
        UiMode::EditingGoal {
            host,
            then_autopilot,
            ..
        } => {
            assert_eq!(host.as_deref(), Some("devbox"));
            assert!(*then_autopilot, "this overlay is the way into autopilot");
        }
        other => panic!("into autopilot must ask for the goal first: {other:?}"),
    }
    assert!(
        nothing_in_flight(&app),
        "nothing is sent until the goal is typed: {}",
        app.status
    );

    // Out of autopilot needs no goal, so it delegates at once, as it always did.
    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.cycle_tier();
    app.drain_sent_writes();
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "{}",
        app.status
    );
}

/// `R` — the label lives in the far registry. The prompt is LOCAL, so the human renames a remote
/// row with the same keys and the same field.
#[test]
fn renaming_is_delegated_after_a_local_prompt() {
    let (mut app, _d) = remote_app();
    app.begin_rename();
    if let UiMode::Renaming { input, .. } = &mut app.mode {
        for c in "Build".chars() {
            input.insert(c);
        }
    } else {
        panic!("the field opened: {:?}", app.mode);
    }
    app.submit_rename();
    // DISPATCHED: the field closes at once, because a rename's answer only reports — nothing here
    // waits for it. The receipt arrives through the drain. These fixtures run the job inline.
    assert!(matches!(app.mode, UiMode::Normal), "the field closed");
    assert!(app.status.contains("sending to"), "{}", app.status);
    app.drain_sent_writes();
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "{}",
        app.status
    );
}

/// The cadence is PARSED HERE and WRITTEN THERE, so a mistyped unit behaves identically on both
/// kinds of row and the far side clamps it with the same code.
#[test]
fn the_cadence_is_parsed_locally_and_written_remotely() {
    let (mut app, _d) = remote_app();
    // `c` applies only where something drives the row, remote or not.
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.begin_cadence_edit();
    if let UiMode::EditingCadence { input, .. } = &mut app.mode {
        for _ in 0..8 {
            input.backspace();
        }
        for c in "20m".chars() {
            input.insert(c);
        }
    } else {
        panic!("the field opened: {:?}", app.mode);
    }
    app.submit_cadence_edit();
    assert!(matches!(app.mode, UiMode::Normal));
    assert!(app.status.contains("sending to"), "{}", app.status);
    app.drain_sent_writes();
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "{}",
        app.status
    );
}

// ---- the verbs that still refuse -------------------------------------------------------

/// `Enter` goes over ssh and NEVER touches local tmux — the local launch path would read "no
/// session by that name" as permission to start one.
#[test]
fn enter_attaches_over_ssh() {
    let (mut app, _d) = remote_app();
    app.request_attach();
    let queued = app.pending_remote_attach.expect("an ssh attach was queued");
    assert!(queued.argv.join(" ").contains("attach-session"));
    assert!(app.pending_chat.is_none(), "nothing local was launched");
    assert!(app.pending_create_chat.is_none());
}

/// `r` IS DELEGATED NOW. The confirmation is local — a restart throws away the turn in flight,
/// which is the human's call either way — and the far host runs the same `session_ops::restart`.
/// `begin_restart` must build that prompt WITHOUT the local registry: a remote row is not in it,
/// and the shared lookup answered "gone from the list".
#[test]
fn restarting_confirms_locally_and_is_performed_by_the_host() {
    let (mut app, _d) = remote_app();
    app.begin_restart();
    assert!(
        !app.status.contains("gone from the list"),
        "a remote row is not in this registry, and that is not an error: {}",
        app.status
    );
    match &app.mode {
        UiMode::Confirming { id, what, .. } => {
            assert_eq!(id, "alpha");
            assert!(matches!(what, crate::mode::Confirmable::Restart));
        }
        other => panic!("r did not reach its confirmation: {other:?}"),
    }

    // CONFIRMED: the host performs it, and nothing local is launched under the remote row's id.
    app.restart_agent(&(Some("devbox".into()), "alpha".into()));
    assert!(app.status.contains("sending to"), "{}", app.status);
    app.drain_sent_writes();
    assert!(
        delegated_with_host("--restart")(&app.status),
        "{}",
        app.status
    );
    assert!(app.pending_chat.is_none(), "nothing local was launched");
    assert!(app.pending_create_chat.is_none());
}

/// `f` IS DELEGATED NOW, and only its host can do it: a fork reads the SOURCE'S LIVE PANE under
/// that machine's input lock, so the far `pmtui session --fork` runs the same `fork_core` there.
#[test]
fn forking_an_idle_remote_row_is_performed_by_its_host() {
    let (mut app, _d) = remote_app();
    // The listing's own idle report, which is what the view-level refusal reads.
    app.projects[0].agent_working = Some(false);
    app.request_fork(false);
    // DISPATCHED: a fork's answer only reports, and the gate is what stops a second one — a fork is
    // not idempotent, since `fork_core` reserves a fresh id per call.
    assert!(app.status.contains("sending to"), "{}", app.status);
    app.drain_sent_writes();
    assert!(delegated_with_host("--fork")(&app.status), "{}", app.status);
    assert!(app.pending_fork.is_none(), "nothing local was queued");
    assert!(app.pending_chat.is_none());
}

/// AND THE VIEW-LEVEL REFUSAL STILL COMES FIRST, for either machine: it is computed from the
/// listing, so a source that is mid-turn or attached is refused HERE rather than after a round
/// trip that the far host would refuse anyway.
#[test]
fn forking_a_busy_remote_row_is_refused_without_a_round_trip() {
    let (mut app, _d) = remote_app();
    app.projects[0].agent_working = Some(true);
    app.request_fork(false);
    assert!(
        app.status.contains("still working"),
        "the local refusal must name the reason: {}",
        app.status
    );
    assert!(
        nothing_in_flight(&app),
        "no round trip was made: {}",
        app.status
    );
    assert!(app.pending_fork.is_none());
}

/// THE PROMPTS THAT READ THIS MACHINE'S REGISTRY refuse a remote row, and the refusal NAMES the
/// host. Each looked the session up by id ALONE, while `refresh` keys the selection on
/// `(host, id)` because two hosts can hold one id — so these are the sites where a collision
/// wrote to the WRONG MACHINE's session. `AGENTS.md` asked for this gate for `e`/`w` by name.
/// See `docs/decisions.md`.
///
/// `g` IS NO LONGER ONE OF THEM. It delegates `--goal` to the owning host now, because refusing it
/// left a far session that `m` had just armed with no way to be given a direction — see
/// `a_remote_goal_is_edited_here_and_written_there` below. `i` has followed it (`--directive`), so
/// the two still here are `e`/`w`, which write `config.json` and have no delegated verb.
#[test]
fn the_local_prompts_refuse_a_remote_row_and_name_the_host() {
    for (key, press) in [("e", 2usize), ("w", 3)] {
        let (mut app, _d) = remote_app();
        // AUTOPILOT, because `i` refuses an UNDRIVEN row first and would never reach the registry
        // lookup this gate protects — the refusal has to be the HOST's, not the dial's.
        app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
        app.projects[0].mode = agent_manager::registry::Mode::AgentLoop;
        match press {
            2 => app.begin_model_pick(PickTarget::Decider),
            _ => app.begin_model_pick(PickTarget::Worker),
        }
        // A NOUN PHRASE then "belongs to <host>". Asserting only that the host is named let
        // `g` and `i` ship "g edits a session's goal belongs to devbox" — `refusal` puts its
        // argument straight in front, and those two were handed the fragment the OTHER messages
        // use. Seen on the real fleet, not here. (`g` has since become delegated and left this
        // loop; `i` keeps the lesson.)
        let expect = match press {
            2 => "the decider engine + model belongs to devbox",
            _ => "the worker model belongs to devbox",
        };
        assert!(
            app.status.contains(expect),
            "{key} must read `{expect}`: {:?}",
            app.status
        );
        assert!(
            !app.status.contains("gone from the list"),
            "{key} must not blame a missing row: {:?}",
            app.status
        );
        assert!(
            matches!(app.mode, UiMode::Normal),
            "{key} opened an overlay on a remote row: {:?}",
            app.mode
        );
    }
}

/// AND THE REFUSAL CAN BE DISMISSED. It opens no overlay, so `Esc` used to quit pmtui outright on
/// the very next press — the laptop hit this on the real fleet and read the line as a question
/// ("press Enter to open it there"), which makes `Esc` the natural "no". Now `Esc` clears a status
/// first and quits only with nothing left to dismiss. The rule is on the STATUS, not on these two
/// keys, because every "belongs to <host>" line has this shape.
#[test]
fn esc_dismisses_a_host_refusal_before_it_quits_the_dashboard() {
    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = agent_manager::registry::Mode::AgentLoop;
    app.begin_model_pick(PickTarget::Decider);
    assert!(
        app.status.contains("belongs to devbox"),
        "the refusal is the precondition: {:?}",
        app.status
    );

    crate::keys::handle_key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert!(
        !app.should_quit,
        "the first Esc must dismiss the refusal, not quit"
    );
    assert_eq!(app.status, "", "the first Esc clears the refusal");

    crate::keys::handle_key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert!(
        app.should_quit,
        "with nothing to dismiss, Esc still quits in one press"
    );
}

/// `q` IS UNCONDITIONAL. The dismiss rule buys a second press for `Esc` only; a reader who wants
/// out while a refusal stands still gets out in one key, which is why a dismissable overlay was
/// the wrong shape here.
#[test]
fn q_quits_in_one_press_even_while_a_refusal_stands() {
    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = agent_manager::registry::Mode::AgentLoop;
    app.begin_model_pick(PickTarget::Decider);
    assert!(!app.status.is_empty(), "the refusal is the precondition");
    crate::keys::handle_key(&mut app, KeyCode::Char('q'), KeyModifiers::NONE);
    assert!(app.should_quit, "q quits with a status standing");
}

/// THE TWO SITES THAT ARE NOT A SELECTION. The create form prefills from the selected session, and
/// the preview caches by it — both by id alone, so a local namesake answered for the remote row.
/// The cache is the only member of this family that needs NO local registry entry: two rows sharing
/// an id is enough. See `docs/decisions.md`.
#[test]
fn a_remote_row_neither_prefills_the_create_form_nor_shares_a_preview_cache() {
    let (mut app, dir) = remote_app();
    seed_local_namesake(&mut app, &dir, "alpha");

    // `n` on the Task board: the local namesake's directory must not seed the form.
    app.begin_task_create();
    match &app.mode {
        // NOT "empty": `CreateForm::new` seeds the directory from the cwd. What must not happen is
        // the NAMESAKE's root arriving here.
        UiMode::Creating(form) => assert!(
            !form.dir.as_str().contains("local-alpha"),
            "the create form took the local namesake's directory: {:?}",
            form.dir.as_str()
        ),
        other => panic!("n did not open the create form: {other:?}"),
    }
    app.mode = UiMode::Normal;

    // The capture cache. ONE DRAW FIRST, to learn the depth: it is derived from the pane geometry
    // (`height - 2 + scroll + PREVIEW_SCROLLBACK`), so a hand-written `depth: 0` never matches the
    // validity predicate and the assertion below passed with the host key reverted — measured.
    // Re-stamping the real entry as the LOCAL row's is what makes this discriminate.
    let _ = draw(&app);
    {
        let mut slot = app.preview_capture.borrow_mut();
        let entry = slot.as_mut().expect("a draw populated the capture cache");
        entry.host = None;
        entry.id = "alpha".into();
        entry.log = crate::render::preview::PreviewLog::Pane("ZZ-LOCAL-PANE".into());
    }
    let screen = draw(&app);
    assert!(
        !screen.contains("ZZ-LOCAL-PANE"),
        "the local row's cached pane text was served as the remote row's preview: {screen}"
    );
}

/// THE DESTRUCTIVE ONE. The by-id delegation took an id and `row_order` sorts `None` before `Some(_)`,
/// so on a collision it found the LOCAL row, read `host: None`, answered "not remote" — silently —
/// and every delegated verb ran its LOCAL path. For `d` that purged the local namesake's state and
/// dropped it from this registry while the remote session went untouched. Live where one id exists
/// on two machines; `personal-wiki` did. See `docs/decisions.md`.
#[test]
fn a_delegated_verb_on_a_collision_reaches_the_host_and_not_the_namesake() {
    let mut local = crate::tests::view("alpha", agent_manager::view::Posture::Monitoring, vec![]);
    local.session_live = true;
    local.agent_working = Some(false);
    let (mut app, dir) = remote_app();
    // LOCAL FIRST, which is the order `row_order` produces and what made this deterministic.
    app.projects.insert(0, local);
    seed_local_namesake(&mut app, &dir, "alpha");

    // The remote row's own key. Before the fix this returned false and fell through to the local
    // path with no status at all.
    assert!(
        app.dispatch_for_id(&(Some("devbox".into()), "alpha".into()), &["--pause"])
            .is_remote(),
        "the verb was not delegated: {:?}",
        app.status
    );
    app.drain_sent_writes();
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "it reached the host: {:?}",
        app.status
    );
}

/// A PROMPT CAPTURES ITS MACHINE, NOT JUST ITS NAME. `R` and `c` decided local-vs-remote from the
/// LIVE selection at submit time, and `refresh` runs while the field is open and CLAMPS the
/// selection onto a neighbour when the kept row leaves the listing — the local namesake sorts
/// immediately before it. So the write landed on THIS machine: `R` renamed the namesake's registry
/// entry, and `c` set its `cadence_s` AND wrote `control.json` under an empty root, materialising a
/// stray `.project-state/` in pmtui's working directory. No test moved the selection between a
/// prompt opening and its submit, which is why this shipped twice. See `docs/decisions.md`.
#[test]
fn a_prompt_opened_on_a_remote_row_never_writes_this_machine_when_the_selection_drifts() {
    for verb in ["rename", "cadence"] {
        let (mut app, dir) = remote_app();
        seed_local_namesake(&mut app, &dir, "alpha");
        app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
        app.projects[0].mode = Mode::AgentLoop;

        match verb {
            "rename" => app.begin_rename(),
            _ => app.begin_cadence_edit(),
        }
        // THE DRIFT: the far row leaves the listing and the selection clamps onto the local
        // namesake while the field is still open.
        let mut local =
            crate::tests::view("alpha", agent_manager::view::Posture::Monitoring, vec![]);
        local.session_live = true;
        local.agent_working = Some(false);
        app.projects = vec![local];
        app.selected = 0;

        match verb {
            "rename" => {
                if let UiMode::Renaming { input, .. } = &mut app.mode {
                    *input = crate::input::Field::from("ZZDRIFTED".to_string());
                }
                app.submit_rename();
            }
            _ => {
                if let UiMode::EditingCadence { input, .. } = &mut app.mode {
                    *input = crate::input::Field::from("15m".to_string());
                }
                app.submit_cadence_edit();
            }
        }

        let reg = Registry::load(&app.registry_path).expect("the local registry is readable");
        let entry = reg
            .projects
            .iter()
            .find(|p| p.id == "alpha")
            .expect("the local namesake is still listed");
        assert_eq!(
            entry.display_name, None,
            "{verb} renamed the LOCAL namesake: {:?}",
            app.status
        );
        assert_eq!(
            entry.cadence_s, None,
            "{verb} set the LOCAL namesake's cadence: {:?}",
            app.status
        );
    }
}

/// TWO MAPS KEYED BY SESSION ID, which a collision makes one entry. The draft is visible before
/// Enter so it is not silent, but it is text written for one machine loaded into a send aimed at
/// another; the escalation dedupe is worse, because the swallowed notification is one a human
/// never sees. Both measured. See `docs/decisions.md`.
#[test]
fn a_draft_and_an_escalation_belong_to_one_machine_each() {
    let mut local = crate::tests::view("alpha", agent_manager::view::Posture::Monitoring, vec![]);
    local.session_live = true;
    local.agent_working = Some(false);
    let mut app = crate::tests::app_with(vec![local], UiMode::Normal);
    app.message_drafts.insert(
        (None, "alpha".into()),
        crate::tests::msg_buf("for the laptop"),
    );

    // `s` on the REMOTE row must open empty, not pop the laptop's text.
    let (mut remote_app_, _d) = remote_app();
    remote_app_.message_drafts = app.message_drafts.clone();
    press_s(&mut remote_app_);
    match &remote_app_.mode {
        UiMode::Sending { input, .. } => assert!(
            input.text().is_empty(),
            "the remote row's composer was seeded with the LOCAL row's draft: {:?}",
            input.text()
        ),
        other => panic!("s did not open the composer: {other:?}"),
    }

    // And one machine's needy row must not swallow the other's escalation.
    let mut seen = None;
    let mut l = crate::tests::view("alpha", agent_manager::view::Posture::NeedsYou, vec![]);
    l.host = None;
    let _ = crate::needy_notify::newly_needy(&[l.clone()], &mut seen);
    let mut r = l.clone();
    r.host = Some("devbox".into());
    assert_eq!(
        crate::needy_notify::newly_needy(&[l, r], &mut seen).len(),
        1,
        "the devbox row's escalation was swallowed by the local row of the same name"
    );
}

/// THE RACE THE FIRST FIX LEFT OPEN, and the one that actually destroys data: a confirmation
/// separates the moment the key is captured from the keypress that acts on it, so the far session
/// can leave the listing in between. `delegate_for_id` answered `false` for "no such row" exactly
/// as it does for "this row is local", and `remove_project` reads `false` as "do it here" — so `d`
/// ran the LOCAL path with the REMOTE id and `session_ops::remove` found the namesake in this
/// registry. Only a local registry ENTRY is needed, not a local row: that function reads the
/// registry, not `App::projects`. See `docs/decisions.md`.
#[test]
fn a_remote_row_that_left_the_listing_never_falls_back_to_the_namesake() {
    let (mut app, dir) = remote_app();
    seed_local_namesake(&mut app, &dir, "alpha");
    // The row is GONE — the far host closed it, or one poll omitted it — while the human still has
    // the confirmation open. The key it captured is still the remote one.
    app.projects.clear();

    app.remove_project(
        &(Some("devbox".into()), "alpha".into()),
        "pm-alpha-1",
        Some(INSTANCE),
    );

    let reg = Registry::load(&app.registry_path).expect("the local registry is readable");
    assert!(
        reg.projects.iter().any(|p| p.id == "alpha"),
        "the LOCAL namesake was dropped from this registry by a REMOTE `d`: {:?}",
        app.status
    );
    assert!(
        app.status.contains("gone from"),
        "and it must say the far row went, not report a removal: {:?}",
        app.status
    );
}

/// AN ID IS UNIQUE WITHIN ONE REGISTRY, so two machines can hold one — and every place that
/// resolved a row by id ALONE took the FIRST match, which on a collision is the local one. These
/// pin the three selection surfaces. See `docs/decisions.md`.
#[test]
fn a_click_and_a_switch_land_on_the_machine_they_name() {
    let mut local = crate::tests::view("alpha", agent_manager::view::Posture::Monitoring, vec![]);
    local.session_live = true;
    local.agent_working = Some(false);
    let mut remote = remote_view("devbox", &summary());
    remote.host = Some("devbox".into());
    // LOCAL FIRST, so an id-only `position` would always answer with it.
    let mut app = crate::tests::app_with(vec![local, remote], UiMode::Board);
    // A WRITABLE REGISTRY HOLDING THE LOCAL ROW. Without it `app_with` points at `/nonexistent`,
    // every `SwitchItem.root` comes back empty, and the "a remote row has no root" assertion below
    // passes with the fix fully reverted — measured.
    let dir = tempfile::tempdir().unwrap();
    seed_local_namesake(&mut app, &dir, "alpha");

    app.open_board_session(Some("devbox"), "alpha");
    assert_eq!(
        app.selected_view().and_then(|v| v.host.clone()),
        Some("devbox".into()),
        "a click on the remote card selected the local namesake"
    );
    app.open_board_session(None, "alpha");
    assert_eq!(
        app.selected_view().and_then(|v| v.host.clone()),
        None,
        "and a click on the local card still selects the local one"
    );

    // MOVING BETWEEN TWO MACHINES' ROWS OF ONE NAME IS A SELECTION CHANGE. `select_project_index`
    // compared ids alone and called it unchanged, so `reset_selection_context` never ran and this
    // row's scroll offset — and an auto-open armed on it — carried onto the other machine's row.
    // Only reachable since the click above started landing on the right row.
    app.detail_scroll = 42;
    app.open_board_session(Some("devbox"), "alpha");
    assert_eq!(
        app.detail_scroll, 0,
        "the local row's scroll offset carried onto the remote row's preview"
    );

    // The switcher commits by the same key, and must not label a remote row with a local path.
    app.mode = UiMode::Normal;
    app.begin_switcher();
    let items = match &app.mode {
        UiMode::Switching { items, .. } => items.clone(),
        other => panic!("the switcher did not open: {other:?}"),
    };
    let remote_item = items
        .iter()
        .position(|i| i.host.as_deref() == Some("devbox"))
        .expect("the remote row is offered");
    let local_item = items
        .iter()
        .position(|i| i.host.is_none())
        .expect("the local row is offered");
    assert!(
        !items[local_item].root.is_empty(),
        "the local row keeps its root, or the next assertion proves nothing: {:?}",
        items[local_item]
    );
    assert!(
        items[remote_item].root.is_empty(),
        "a remote row must not wear the local namesake's directory: {:?}",
        items[remote_item]
    );
    app.choose_switch_result(remote_item);
    assert_eq!(
        app.selected_view().and_then(|v| v.host.clone()),
        Some("devbox".into()),
        "the switcher committed to the local namesake"
    );
}

/// A LOCAL session with the same id as the remote row — the collision these gates exist for, and
/// one that is live on a real fleet (`personal-wiki` on both machines). `app_with` points
/// `registry_path` at `/nonexistent`, so this repoints it at a writable file first.
fn seed_local_namesake(
    app: &mut crate::app::App,
    dir: &tempfile::TempDir,
    id: &str,
) -> std::path::PathBuf {
    let root = dir.path().join(format!("local-{id}"));
    std::fs::create_dir_all(&root).unwrap();
    app.registry_path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    reg.projects.push(ProjectEntry {
        instance_id: None,
        id: id.into(),
        display_name: None,
        root: root.clone(),
        enabled: true,
        mode: Mode::AgentLoop,
        engine: Some(Engine::Claude),
        worker_model: None,
        initial_prompt: None,
        task_title: None,
        forked_from: None,
        spawned_by: None,
        launch: None,
        conversation_id: None,
        cadence_s: None,
    });
    reg.save(&app.registry_path).unwrap();
    root
}

/// A CHIP FOR A KEY THAT CAN ONLY REFUSE IS A LIE, and chips are clickable into the same handler.
/// `e` refuses a remote row, and `w` does too at EVERY tier — while `c` and `r` share
/// their old `Applies` variants and ARE delegated, which is why this needed two new local-only
/// variants rather than a conjunct on the shared ones. See `docs/decisions.md`.
///
/// `Goal` and `Directive` ARE OFFERED, and the same rule is why: both delegate now, so HIDING them
/// would be the lie.
#[test]
fn the_keybar_hides_the_local_only_chips_on_a_remote_row() {
    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;

    let bar = crate::tests::line_text(&crate::tests::keybar_line(&app, 200));
    for gone in ["Decider", "Worker"] {
        assert!(!bar.contains(gone), "{gone} is offered but refuses: {bar}");
    }
    assert!(
        bar.contains("Goal"),
        "`g` delegates, so hiding its chip would hide a working key: {bar}"
    );
    // The delegated neighbours on the SAME old variants stay — this must not be a blanket gate.
    // `Audit` is among them NOW: `v` fetches the far host's answer rather than refusing.
    for kept in ["Cadence", "Restart", "Audit", "Directive"] {
        assert!(
            bar.contains(kept),
            "{kept} is delegated and must stay: {bar}"
        );
    }

    // And a LOCAL row still gets all of them.
    let mut local = crate::tests::view("local", agent_manager::view::Posture::Monitoring, vec![]);
    local.tier = Some(agent_manager::state::Tier::Autopilot);
    local.mode = Mode::AgentLoop;
    local.session_live = true;
    local.agent_working = Some(false);
    let local_app = crate::tests::app_with(vec![local], UiMode::Normal);
    // WIDER, because `w` carries the highest shed rank (9) and does not fit a 200-column bar even
    // on a local row — absence there proves nothing, which is why this half needs the room.
    let bar = crate::tests::line_text(&crate::tests::keybar_line(&local_app, 400));
    for kept in ["Goal", "Directive", "Decider", "Worker", "Audit"] {
        assert!(bar.contains(kept), "{kept} missing on a LOCAL row: {bar}");
    }
}

/// THE PREVIEW RESOLVES A ROW AGAINST THIS MACHINE TOO, and it needs NO KEY PRESS — `j`/`k` or a
/// click is enough, so no gate in an action can catch it. With a local namesake the frame read that
/// session's marker, ledger and checkpoint, drew ITS pane under a head chipped `@devbox`, and
/// `fit_agent_pane` resized ITS tmux window. The remote arm must answer instead.
/// See `docs/decisions.md`.
#[test]
fn the_preview_of_a_remote_row_ignores_a_local_namesake() {
    let (mut app, dir) = remote_app();
    app.projects[0].mode = Mode::AgentLoop;
    let root = seed_local_namesake(&mut app, &dir, "alpha");

    // THE LOCAL SESSION'S OWN MARKER, with a status no remote row could produce. `render_preview`
    // reads `needs-you.json` out of `loop_entry`'s paths, so this text on screen IS the local
    // session answering for the remote row. Asserting the remote arm's wording instead proved
    // nothing: `preview_log_source` reaches the same "no agent running there" for a dead local
    // pane, so that version of this test passed with the gate reverted.
    let paths = agent_manager::state::ProjectPaths::for_session(&root, "alpha");
    std::fs::create_dir_all(paths.needs_you().parent().unwrap()).unwrap();
    std::fs::write(
        paths.needs_you(),
        r#"{"seq":1,"state":"working","status":"LOCAL-NAMESAKE-MARKER","next_step":"n"}"#,
    )
    .unwrap();

    let screen = draw(&app);
    assert!(
        !screen.contains("LOCAL-NAMESAKE-MARKER"),
        "the local namesake answered for the remote row: {screen}"
    );
}

/// THE COLLISION THAT MADE IT A WRITE AND NOT A MESSAGE: a LOCAL session sharing the remote row's
/// id. Before any gate, `g` found that local entry by id and opened ITS brief, so a save wrote the
/// wrong machine's `brief.md`.
///
/// THE GATE IS NO LONGER A REFUSAL — it is the HOST the overlay carries, which is what keeps the
/// local registry out of the path entirely. So this test no longer checks that nothing opens; it
/// drives a real save through the overlay and checks the local namesake's file is untouched, which
/// is the property the old refusal bought and the only one that matters.
#[test]
fn a_local_session_sharing_the_remote_rows_id_is_not_edited_instead() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = agent_manager::registry::Mode::AgentLoop;
    let local_root = seed_local_namesake(&mut app, &dir, "alpha");
    let local_brief = agent_manager::state::ProjectPaths::for_session(&local_root, "alpha").brief();
    std::fs::create_dir_all(local_brief.parent().unwrap()).unwrap();
    std::fs::write(&local_brief, "THE LOCAL NAMESAKE'S OWN GOAL\n").unwrap();

    app.begin_goal_edit();
    // THE OVERLAY OPENS NOW, and what makes that safe is the HOST it carries: the write is
    // delegated, so the lookup that found the local namesake never happens. Before, `g` refused
    // here — which was safe and left a far session unsteerable.
    let host = match &app.mode {
        UiMode::EditingGoal { host, .. } => host.clone(),
        other => panic!("the goal overlay must open for a remote row: {other:?}"),
    };
    assert_eq!(
        host.as_deref(),
        Some("devbox"),
        "the overlay must carry the REMOTE host, or the save writes this machine's file"
    );

    // AND A REAL SAVE LEAVES THE LOCAL FILE ALONE. `remote_app`'s stub ssh exits 0, so the send
    // SUCCEEDS here — the earlier comment claimed it fails, which was simply wrong — and the point
    // stands either way: whatever the far side does, this machine's namesake keeps its own goal.
    if let UiMode::EditingGoal { input, .. } = &mut app.mode {
        input.insert_str("a goal for the REMOTE alpha");
    }
    app.submit_goal_edit();
    assert_eq!(
        std::fs::read_to_string(&local_brief).unwrap(),
        "THE LOCAL NAMESAKE'S OWN GOAL\n",
        "the local namesake's brief.md was written from the remote row's overlay"
    );
}

/// A REMOTE GOAL IS EDITED HERE AND WRITTEN THERE — the prompt is local, the write is delegated,
/// like every other verb that touches a far session's files.
///
/// REPORTED BY A HUMAN: "when i try to turn on automode for remote devbox, it only turns on the
/// mode but doesn't allow me to enter and set the goal". Both halves were true and each was
/// defensible alone: `m` delegated `--tier autopilot` and returned, and `g` refused because
/// `brief.md` was resolved out of THIS machine's registry. Together they armed a far session with
/// no direction and no way to give it one — the directionless nudge the local path refuses
/// outright. → `docs/decisions.md`, "the goal is delegated like the dial".
#[test]
fn a_remote_goal_is_edited_here_and_written_there() {
    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;

    app.begin_goal_edit();
    match &app.mode {
        UiMode::EditingGoal {
            host,
            then_autopilot,
            ..
        } => {
            assert_eq!(
                host.as_deref(),
                Some("devbox"),
                "the overlay names the host"
            );
            assert!(
                !*then_autopilot,
                "`g` edits the goal; it does not arm the dial"
            );
        }
        other => panic!("`g` must open the composer on a remote row: {other:?}"),
    }
    // THE TITLE NAMES THE MACHINE, like every overlay that acts on a session.
    let screen = draw(&app);
    assert!(
        screen.contains("devbox"),
        "the overlay title must name the host: {screen}"
    );
    // AND THE BAND SAYS WHERE THE SAVE GOES.
    assert!(
        screen.contains("sends the goal to that host"),
        "the band must say the save goes to the far host: {screen}"
    );

    if let UiMode::EditingGoal { input, .. } = &mut app.mode {
        input.insert_str("ship the thing");
    }
    app.submit_goal_edit();
    app.drain_sent_writes();
    // THIS WORKER WRITES ITS OWN SENTENCE, not the shared receipt: it names the row and the host in
    // the order every goal save uses. Asserted by content rather than by a prefix constant, so it
    // cannot pass on a wording it does not mean.
    assert!(
        app.status.contains("alpha")
            && app.status.contains("devbox")
            && app.status.contains("goal saved"),
        "the save must go to the owning host, and say so: {:?}",
        app.status
    );
}

/// AN EMPTY SAVE SENDS NO `--goal`, remote as local: there is no `--goal ""` to send, because the
/// far side refuses empty text on purpose. The DIAL still goes, because that is what `m` was
/// pressed for — and the far side is what refuses to arm it over an empty brief, since only that
/// machine can read the file.
///
/// ASSERTED ON THE ARGV, not on the wording. The first version of this test only checked that the
/// status did not say "goal saved", which `submit_remote_goal` cannot produce on this path at all
/// — so it passed with the `typed.is_empty()` shortcut reverted and `--goal ""` crossing the wire.
/// `remote_app`'s stub echoes its argv into `detail`, which is what makes the real assertion
/// possible. Caught by review.
#[test]
fn an_empty_remote_goal_save_sends_the_dial_and_no_goal() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Standard);
    app.projects[0].mode = Mode::AgentLoop;
    app.cycle_tier();
    assert!(matches!(app.mode, UiMode::EditingGoal { .. }));
    app.submit_goal_edit();
    let sent = sent_argv(dir.path());
    assert!(
        sent.contains("'--tier' 'autopilot'"),
        "the dial is what `m` was pressed for; sent: {sent:?}"
    );
    assert!(
        !sent.contains("'--goal'"),
        "an empty buffer must not send `--goal`; sent: {sent:?}"
    );
}

/// AND A TYPED SAVE SENDS BOTH, GOAL FIRST. The order is the rule: a pmd sweep between the two
/// must never nudge with the mandate the human was replacing.
#[test]
fn a_typed_remote_goal_sends_the_goal_before_the_dial() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Standard);
    app.projects[0].mode = Mode::AgentLoop;
    app.cycle_tier();
    if let UiMode::EditingGoal { input, .. } = &mut app.mode {
        input.insert_str("ship the thing");
    }
    app.submit_goal_edit();
    let sent = sent_argv(dir.path());
    let goal_at = sent
        .find("'--goal'")
        .unwrap_or_else(|| panic!("no --goal sent: {sent:?}"));
    let tier_at = sent
        .find("'--tier' 'autopilot'")
        .unwrap_or_else(|| panic!("no dial sent: {sent:?}"));
    assert!(goal_at < tier_at, "the goal must go FIRST; sent: {sent:?}");
    assert!(
        sent.contains("'--tier' 'autopilot' '--start-pmd'"),
        "the far row is driven only once a pmd runs there, so the dial asks for one: {sent:?}"
    );
    assert!(
        sent.contains("ship the thing"),
        "the typed text is what crossed: {sent:?}"
    );
}

/// AND A FAILED GOAL MUST NOT FLIP THE DIAL. The one safety-critical branch in the delegating
/// submit, and it had no test: autopilot armed over an unwritten goal nudges the OLD direction
/// under a status that said the goal was saved. A contended far lease (exit 3) is the realistic
/// way to reach it, and `Delegation::Sent` requires exit 0.
#[test]
fn a_refused_goal_does_not_arm_far_autopilot() {
    let (mut app, dir) = remote_app();
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh_refusing(dir.path()),
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![summary()]);
    app.projects[0].tier = Some(agent_manager::state::Tier::Standard);
    app.projects[0].mode = Mode::AgentLoop;
    app.cycle_tier();
    if let UiMode::EditingGoal { input, .. } = &mut app.mode {
        input.insert_str("a direction the far side will not accept");
    }
    app.submit_goal_edit();
    assert!(
        !app.status.contains("autopilot on"),
        "the dial must not be reported on when the goal did not land: {:?}",
        app.status
    );
    assert!(
        !app.status.contains("--tier"),
        "and it must not have been SENT either: {:?}",
        app.status
    );
}

/// `^X^E` WORKS ON A FAR GOAL. The editor's text goes back INTO the goal field and the field's own
/// submit delegates `--goal`, so nothing lands in a `brief.md` on this machine. It used to refuse
/// ("$EDITOR cannot reach devbox"), which a human hit while steering a far session.
#[test]
fn the_editor_chord_is_offered_on_a_far_goal() {
    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    app.begin_goal_edit();
    assert!(matches!(
        app.mode,
        UiMode::EditingGoal { host: Some(_), .. }
    ));

    let bar = crate::tests::line_text(&crate::tests::keybar_line(&app, 200));
    assert!(bar.contains("Editor"), "the chip is offered: {bar}");
    let screen = draw(&app);
    assert!(
        screen.contains("^X^E $EDITOR"),
        "and so is the overlay's OWN key line, not only the keybar chip: {screen}"
    );

    app.escalate_goal_edit();
    let Some(req) = &app.pending_brief_edit else {
        panic!("the chord queued no editor: {:?}", app.status);
    };
    assert!(
        matches!(&req.target, crate::mode::BriefEditTarget::RemoteSession { host, id, .. }
            if host == "devbox" && id == "alpha"),
        "the edit is aimed at the FAR session, never a local file"
    );
}

/// THE EDITED TEXT CROSSES THE WIRE, and only through the field's submit. Asserted on the argv the
/// stub ssh recorded, because the composed status line can say "saved" without anything sent.
#[test]
fn a_far_goal_from_the_editor_is_delegated_and_writes_nothing_here() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    app.begin_goal_edit();
    if let UiMode::EditingGoal { input, .. } = &mut app.mode {
        input.insert_str("typed first");
    }
    app.escalate_goal_edit();
    let mut seeded = String::new();
    crate::tests::pending::drain_pending_brief_edit(&mut app, |seed| {
        seeded = seed.to_string();
        Ok(Some("composed in vim".into()))
    });
    assert_eq!(seeded, "typed first", "the editor opens on what was typed");
    let sent = sent_argv(dir.path());
    assert!(
        sent.contains("'--goal' 'composed in vim'"),
        "the edited goal must be delegated; sent: {sent:?}"
    );
    app.drain_sent_writes();
    assert!(
        app.status.contains("goal saved on devbox"),
        "and say where it went: {:?}",
        app.status
    );
    assert!(
        !matches!(app.mode, UiMode::EditingGoal { .. }),
        "the field closes after a save: {:?}",
        app.mode
    );
}

/// AN EMPTY EDITOR SAVE SENDS NOTHING, and from `m` it does NOT arm the dial: an unchanged far goal
/// is not the direction the human was asked for.
#[test]
fn an_empty_editor_save_on_a_far_goal_sends_nothing() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Standard);
    app.projects[0].mode = Mode::AgentLoop;
    app.cycle_tier();
    app.escalate_goal_edit();
    crate::tests::pending::drain_pending_brief_edit(&mut app, |_| Ok(None));
    let sent = sent_writes(dir.path());
    assert!(
        sent.is_empty(),
        "nothing may cross the wire; sent: {sent:?}"
    );
    assert!(
        app.status.contains("autopilot NOT turned on"),
        "{:?}",
        app.status
    );
}

/// AN EMPTY EDITOR SAVE FROM `g` says the far goal is unchanged and sends nothing — the plain arm,
/// with no dial involved.
#[test]
fn an_empty_editor_save_from_g_on_a_far_goal_keeps_it() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    app.begin_goal_edit();
    app.escalate_goal_edit();
    crate::tests::pending::drain_pending_brief_edit(&mut app, |_| Ok(None));
    assert!(
        sent_writes(dir.path()).is_empty(),
        "nothing may cross the wire"
    );
    assert!(
        app.status.contains("goal unchanged on devbox") && !app.status.contains("autopilot"),
        "{:?}",
        app.status
    );
}

/// A FAILED EDITOR SENDS NOTHING and says so, from `m` too: no goal was composed, so no dial arms.
#[test]
fn a_failed_editor_on_a_far_goal_sends_nothing() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Standard);
    app.projects[0].mode = Mode::AgentLoop;
    app.cycle_tier();
    app.escalate_goal_edit();
    crate::tests::pending::drain_pending_brief_edit(&mut app, |_| {
        Err(anyhow::anyhow!("editor exited 1"))
    });
    assert!(
        sent_writes(dir.path()).is_empty(),
        "nothing may cross the wire"
    );
    assert!(
        app.status.contains("goal editor failed: editor exited 1"),
        "{:?}",
        app.status
    );
}

/// AND FROM `m`, THE EDITOR'S GOAL GOES BEFORE THE DIAL — the same order `Enter` keeps, because
/// it is the same submit.
#[test]
fn an_editor_goal_from_m_is_sent_before_the_dial() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Standard);
    app.projects[0].mode = Mode::AgentLoop;
    app.cycle_tier();
    app.escalate_goal_edit();
    crate::tests::pending::drain_pending_brief_edit(&mut app, |_| Ok(Some("steer this".into())));
    let sent = sent_argv(dir.path());
    let goal_at = sent
        .find("'--goal' 'steer this'")
        .unwrap_or_else(|| panic!("no --goal sent: {sent:?}"));
    let tier_at = sent
        .find("'--tier' 'autopilot'")
        .unwrap_or_else(|| panic!("no dial sent: {sent:?}"));
    assert!(goal_at < tier_at, "the goal must go FIRST; sent: {sent:?}");
}

/// THE CHORD IS STILL THERE FOR A LOCAL GOAL — the gate reads the MODE's host, not the selection,
/// so it cannot hide a working key.
#[test]
fn the_editor_chord_is_still_offered_on_a_local_goal() {
    // THE MODE IS THE INPUT, so it is built directly: what is under test is the chip gate reading
    // `host`, not the registry lookup that decides whether the overlay opens at all.
    let (mut app, _d) = remote_app();
    app.mode = UiMode::EditingGoal {
        id: "alpha".into(),
        host: None,
        brief: std::path::PathBuf::from("/tmp/nonexistent-for-this-test/brief.md"),
        current: String::new(),
        input: crate::composer::Composer::seeded(String::new(), crate::composer::GOAL),
        then_autopilot: false,
    };
    let bar = crate::tests::line_text(&crate::tests::keybar_line(&app, 200));
    assert!(
        bar.contains("Editor"),
        "`^X^E` works on a LOCAL goal, so hiding it would hide a working key: {bar}"
    );
}

/// `v` NO LONGER REFUSES: the audit comes from the host that owns the ledger, fetched on this
/// keypress. The mode carries the host, and the stash is KEYED on `(host, id)` — an unkeyed one
/// would draw this machine's namesake's decisions under the far row's title.
#[test]
fn the_decision_log_comes_from_the_far_host() {
    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    app.open_decisions();
    let UiMode::Decisions { id, host, .. } = &app.mode else {
        panic!("the audit did not open: {:?} / {:?}", app.mode, app.status);
    };
    assert_eq!((id.as_str(), host.as_deref()), ("alpha", Some("devbox")));
    let ((h, i), audit) = app.remote_audit.as_ref().expect("the answer is stashed");
    assert_eq!((h.as_deref(), i.as_str()), (Some("devbox"), "alpha"));
    assert_eq!(audit.decider_runs.len(), 1, "the far run crossed the wire");
    assert!(
        app.status.contains("2 audit rows"),
        "the count is the far host's, and it counts the far DECISION EVENT beside the run: {:?}",
        app.status
    );
}

/// AND A HOST WITHOUT THE VERB SAYS SO, by the CONTRACT rather than by error wording: an older
/// pmtui answers `unknown argument "--audit"` with exit 2, and a new build's own usage error does
/// too — what tells them apart is a document with no `audit` field. The overlay stays shut,
/// because there is nothing to put in it.
#[test]
fn an_older_remote_without_the_audit_verb_says_so() {
    let (mut app, d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    // The refusing stub answers a well-formed `session` document that carries no audit.
    let ssh = stub_ssh_refusing(d.path());
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: ssh,
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![summary()]);

    app.open_decisions();
    assert!(matches!(app.mode, UiMode::Normal), "no overlay opened");
    assert!(app.remote_audit.is_none(), "and nothing was stashed");
    // THE CONTRACT, not "some non-empty status". The stub answers a well-formed `session`
    // document, so its own `detail` is what must reach the human — the first cut of this asserted
    // only `!is_empty()`, which passes for any leftover status from an unrelated path.
    assert_eq!(
        app.status, "alpha: the registry is busy — try again",
        "a `session` document with no audit reports ITS OWN detail"
    );
}

/// AND A HOST THAT CANNOT BE REACHED IS NOT AN OLD ONE. ssh exits 255 with nothing on stdout for a
/// host that is down, unresolvable or refusing a key, which lands in the same no-document arm —
/// reporting that as "needs a pmtui update" sends a human to Settings for a network fault.
#[test]
fn an_unreachable_host_is_not_reported_as_needing_an_update() {
    let (mut app, d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    let path = d.path().join("ssh-down");
    std::fs::write(&path, "#!/bin/sh\nexit 255\n").unwrap();
    crate::tests::make_executable(&path);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: path.display().to_string(),
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![summary()]);

    app.open_decisions();
    assert!(matches!(app.mode, UiMode::Normal), "no overlay opened");
    assert!(
        app.status.contains("could not be reached"),
        "an unreachable host must be named as such: {:?}",
        app.status
    );
}

/// `s` SPLITS BY WHAT IS WAITING, the same way it does locally: with nothing open it is the
/// message composer, and with a decision open it is Answer. Both halves are delegated, so neither
/// refuses any more — what refuses is a decision only the pane can take.
#[test]
fn s_opens_the_composer_or_the_answer_by_what_is_waiting() {
    let (mut app, _d) = remote_app();
    press_s(&mut app);
    assert!(
        matches!(app.mode, UiMode::Sending { .. }),
        "nothing open, so the composer: {:?}",
        app.mode
    );

    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].stops = vec![agent_manager::state::Stop {
        id: "s1".into(),
        kind: "question".into(),
        risk_class: agent_manager::state::RiskClass::Low,
        question: "which?".into(),
        options: vec![],
        context_ref: None,
        status: "awaiting_reply".into(),
        needs_attach: false,
    }];
    press_s(&mut app);
    assert!(
        matches!(app.mode, UiMode::Answering { .. }),
        "a decision open, so Answer: {:?}",
        app.mode
    );
}

// ---- the preview, which is the only thing a remote row reads from the far side ----------

/// THE AGENT'S OWN PANE, over ssh. The tmux name is COMPUTED from the id and the root the listing
/// carries, so nothing new is needed on the far host — and the first frame says "loading" because
/// the fetch is a thread that outlasts it.
#[test]
fn a_remote_rows_preview_shows_the_far_pane() {
    let (app, _d) = remote_app();
    let session = agent_manager::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
    terminal.draw(|f| crate::render::render(f, &app)).unwrap();
    let screen = crate::tests::screen_text(&terminal);
    assert!(screen.contains("loading from the host"), "{screen}");

    // LET THE FETCH LAND BEFORE SEEDING. The draw above STARTED a background capture against the
    // stub ssh, and whichever of it and the seed writes last wins — so seeding immediately passed
    // only while the fetch was still in flight. On a fast machine it is not, and the stub's own
    // JSON echo was drawn instead; measured failing on a Linux devbox and passing on macOS, which
    // is the same race `remote_app` already removed the poll thread for.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !app
        .remote
        .preview_answered_for_test("devbox.invalid", &session)
        && std::time::Instant::now() < deadline
    {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    app.remote
        .seed_preview_for_test("devbox.invalid", &session, "> the far agent is working");
    app.preview_capture.borrow_mut().take();
    terminal.draw(|f| crate::render::render(f, &app)).unwrap();
    let screen = crate::tests::screen_text(&terminal);
    assert!(screen.contains("the far agent is working"), "{screen}");
    assert!(
        screen.contains("· live"),
        "the title names the source: {screen}"
    );
}

/// A BLANK capture is not a transcript: it falls back to the loading message rather than drawing
/// an empty pane that reads as an agent with nothing to say.
#[test]
fn a_blank_remote_capture_is_not_shown_as_a_transcript() {
    let (app, _d) = remote_app();
    let session = agent_manager::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));
    app.remote
        .seed_preview_for_test("devbox.invalid", &session, "   \n \n");

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
    terminal.draw(|f| crate::render::render(f, &app)).unwrap();
    assert!(
        crate::tests::screen_text(&terminal).contains("loading from the host"),
        "a blank capture keeps the loading message"
    );
}

// ---- the list itself: remote rows join it, and the selection survives a tick -----------

/// EVERY HOST'S ROWS JOIN ONE LIST, so the grouping, `j`/`k`, the selection band and the hit
/// regions all work on them unchanged. A frame reads only the last poll answer — never ssh.
#[test]
fn a_refresh_merges_every_hosts_rows_into_the_one_list() {
    let (mut app, d) = remote_app();
    // A LOCAL row too, so the merge is proven rather than the replacement.
    let reg = d.path().join("registry.json");
    let root = d.path().join("local");
    std::fs::create_dir_all(&root).unwrap();
    let mut r = agent_manager::registry::Registry::default();
    r.projects.push(agent_manager::registry::ProjectEntry {
        instance_id: None,
        id: "here".into(),
        display_name: None,
        root,
        enabled: true,
        mode: agent_manager::registry::Mode::AgentLoop,
        engine: Some(agent_manager::registry::Engine::Claude),
        worker_model: None,
        initial_prompt: None,
        task_title: None,
        forked_from: None,
        spawned_by: None,
        launch: None,
        conversation_id: None,
        cadence_s: None,
    });
    r.save(&reg).unwrap();
    app.registry_path = reg;

    app.refresh();
    let ids: Vec<(Option<String>, String)> = app
        .projects
        .iter()
        .map(|v| (v.host.clone(), v.id.clone()))
        .collect();
    assert!(ids.contains(&(None, "here".to_string())), "{ids:?}");
    assert!(
        ids.contains(&(Some("devbox".to_string()), "alpha".to_string())),
        "{ids:?}"
    );
}

/// THE SELECTION IS KEYED BY HOST AND ID TOGETHER. Two machines can hold the same session id, so
/// an id alone would move the band to the other machine's row on the next tick.
#[test]
fn the_selection_survives_a_tick_by_host_and_id() {
    let (mut app, d) = remote_app();
    let reg = d.path().join("registry.json");
    let root = d.path().join("local");
    std::fs::create_dir_all(&root).unwrap();
    let mut r = agent_manager::registry::Registry::default();
    // The SAME id as the remote row, which is the case an id-only key gets wrong.
    r.projects.push(agent_manager::registry::ProjectEntry {
        instance_id: None,
        id: "alpha".into(),
        display_name: None,
        root,
        enabled: true,
        mode: agent_manager::registry::Mode::AgentLoop,
        engine: Some(agent_manager::registry::Engine::Claude),
        worker_model: None,
        initial_prompt: None,
        task_title: None,
        forked_from: None,
        spawned_by: None,
        launch: None,
        conversation_id: None,
        cadence_s: None,
    });
    r.save(&reg).unwrap();
    app.registry_path = reg;
    app.refresh();

    let remote_at = app
        .projects
        .iter()
        .position(|v| v.host.is_some())
        .expect("the remote row is in the list");
    app.selected = remote_at;
    app.refresh();
    let still = app.selected_view().expect("something is selected");
    assert_eq!(
        (still.host.as_deref(), still.id.as_str()),
        (Some("devbox"), "alpha"),
        "the band stayed on the remote row, not the local one with the same id"
    );
}

/// THE POLL'S OWN READ, from this binary: a listing is parsed and anything else is an error that
/// LEAVES THE ROWS ALONE. The dashboard links its own copy of the fleet, so the parse that decides
/// whether a host's rows survive is exercised here as well as in the library's tests.
#[test]
fn the_fleet_read_keeps_rows_when_the_answer_is_not_a_listing() {
    let d = tempfile::tempdir().unwrap();
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(d.path()),
    };
    // The stub answers a LISTING for `--list`, which is what the poll asks for.
    let sessions = agent_manager::remote::fleet::fetch(&host).expect("answered");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, "alpha");

    // A session-op document is NOT a listing, so it is an error rather than an empty fleet.
    assert!(
        agent_manager::remote::fleet::parse_listing(
            r#"{"command":"session","id":"alpha","state":"done","detail":"x"}"#
        )
        .is_none()
    );
}

/// `s` BEFORE THE FIRST POLL has no far project root, so it cannot compute the pane name — and
/// says so rather than opening a composer whose delivery would have nowhere to go.
#[test]
fn a_composer_needs_the_host_to_have_answered() {
    let mut v = remote_view("devbox", &summary());
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost::new("devbox")]);
    app.begin_send();
    assert!(matches!(app.mode, UiMode::Normal), "{:?}", app.mode);
    assert!(
        app.status.contains("has not answered yet"),
        "{:?}",
        app.status
    );
}

/// THE WHOLE `s` ROUND TRIP on a remote row: the composer opens, the text is typed, and the submit
/// is delivered by the owning host — the dashboard itself never touches a pane.
#[test]
fn a_message_typed_here_is_delivered_over_there() {
    let (mut app, _d) = remote_app();
    press_s(&mut app);
    let UiMode::Sending { target, .. } = &app.mode else {
        panic!("the composer opened: {:?}", app.mode)
    };
    assert_eq!(target.id, "alpha");
    assert!(
        target.session.starts_with("pm-alpha-"),
        "the computed far pane: {}",
        target.session
    );

    for c in "ship it".chars() {
        crate::keys::handle_key(
            &mut app,
            crossterm::event::KeyCode::Char(c),
            crossterm::event::KeyModifiers::NONE,
        );
    }
    crate::keys::handle_key(
        &mut app,
        crossterm::event::KeyCode::Enter,
        crossterm::event::KeyModifiers::NONE,
    );
    // SUBMIT ONLY DISPATCHES. The composer stays open holding the prose, because nothing has said
    // the far host took it — the send is not spent until its own answer arrives.
    assert!(
        matches!(&app.mode, UiMode::Sending { input, .. } if input.text() == "ship it"),
        "the composer still holds the text: {:?}",
        app.mode
    );
    assert!(app.status.contains("sending to"), "{}", app.status);

    app.drain_sent_messages();
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "the host reported the delivery: {}",
        app.status
    );
    assert!(
        matches!(app.mode, UiMode::Normal),
        "and only then does the composer close: {:?}",
        app.mode
    );
}

/// THE DRAIN IS WIRED INTO THE FRAME THE DASHBOARD ACTUALLY RUNS, and above the `handled_key`
/// gate: a send answers on its own thread's schedule while the human keeps typing, so collecting it
/// only on idle frames would hold a finished answer behind the next keystroke.
///
/// Asserted through `after_input` and NOT through a direct `drain_sent_messages` call, because
/// every other test in this file calls the drain itself — and so none of them can tell whether the
/// product ever does.
#[test]
fn a_dispatched_sends_answer_is_collected_by_the_frame_itself() {
    let (mut app, _d) = remote_app();
    press_s(&mut app);
    let UiMode::Sending { target, .. } = &app.mode else {
        panic!("the composer opened: {:?}", app.mode)
    };
    let target = target.clone();

    let held = super::schedule::hold_writes(&mut app);
    app.deliver_remote(&target, "ship it").unwrap().unwrap();
    super::schedule::let_writes_answer(&held);

    // A FRAME THAT HANDLED A KEY. The refresh is skipped on one of those; the drain must not be.
    app.after_input(true);
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "{}",
        app.status
    );
}

/// TWO SENDS TO DIFFERENT SESSIONS CAN ANSWER IN ONE FRAME, and BOTH receipts are recorded.
///
/// Only one of them can be on the status line, which is a screen with one line. But the status log
/// is fed ONCE per frame from whatever `status` ends up holding, so the first answer's receipt used
/// to be overwritten before anything recorded it — and a person who sent two messages had no way to
/// learn that one of them was refused.
#[test]
fn two_sends_answering_in_one_frame_both_reach_the_log() {
    let (mut app, _d) = remote_app();
    let one = crate::send::SendTarget {
        instance: None,
        id: "alpha".into(),
        host: Some("devbox".into()),
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    let two = crate::send::SendTarget {
        id: "beta".into(),
        session: "pm-beta-1".into(),
        ..one.clone()
    };

    let held = super::schedule::hold_writes(&mut app);
    app.deliver_remote(&one, "to alpha").unwrap().unwrap();
    app.deliver_remote(&two, "to beta").unwrap().unwrap();
    super::schedule::let_writes_answer(&held);

    app.after_input(true);
    let logged = super::log_lines(&app);
    assert!(
        logged.iter().any(|line| line.contains("'alpha'")),
        "alpha's receipt: {logged:?}"
    );
    assert!(
        logged.iter().any(|line| line.contains("'beta'")),
        "beta's receipt: {logged:?}"
    );
}

/// Type `text` into the open composer and submit it, exactly as a person does.
fn compose_and_submit(app: &mut crate::app::App, text: &str) {
    for c in text.chars() {
        crate::keys::handle_key(app, KeyCode::Char(c), KeyModifiers::NONE);
    }
    crate::keys::handle_key(app, KeyCode::Enter, KeyModifiers::NONE);
}

/// TWO SENDS TO ONE SESSION DO NOT INTERLEAVE, and the first one's answer does not touch the second
/// one's composer — not even when the second holds BYTE-IDENTICAL text.
///
/// `session --message` TYPES A TURN into a live agent, so a dispatch still in flight must refuse the
/// next rather than queue it. And the answer may close only the composer that MADE that submission:
/// `pmtui-codex` broke a row-and-bytes comparison by dispatching "yes", pressing `Esc`, reopening
/// the same row and retyping an identical "yes" — the first answer then closed the second composer
/// and sent the person to the board, which was the first submission's return route and not theirs.
/// → `docs/decisions.md`, "a remote send is dispatched, and only its own answer spends it".
#[test]
fn a_second_send_is_refused_and_an_answer_closes_only_its_own_composer() {
    let (mut app, dir) = remote_app();
    let held = super::schedule::hold_writes(&mut app);

    // A — submitted through the real key path, so the submission is tagged as the product tags it.
    press_s(&mut app);
    compose_and_submit(&mut app, "yes");
    assert_eq!(held_sends(&held), 1, "{}", app.status);
    assert!(app.status.contains("sending to"), "{}", app.status);

    // `Esc` puts A's draft back; reopening takes it out again, and the person retypes the SAME text.
    crate::keys::handle_key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    press_s(&mut app);
    compose_and_submit(&mut app, "");
    let UiMode::Sending { input, .. } = &app.mode else {
        panic!("the second composer is open: {:?}", app.mode)
    };
    assert_eq!(input.text(), "yes", "reopened on the same bytes");

    // B IS REFUSED WHILE A IS IN FLIGHT, in words about THIS message and not about the far pane.
    crate::keys::handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(held_sends(&held), 1, "nothing was dispatched twice");
    assert!(
        app.status.contains("already sending to") && app.status.contains("draft is kept"),
        "{}",
        app.status
    );
    assert!(
        !app.status.contains("far pane"),
        "nothing over there has gone wrong: {}",
        app.status
    );

    // A answers. Its words report, and the composer the person is looking at is untouched.
    super::schedule::let_writes_answer(&held);
    assert_eq!(sent_argv(dir.path()).lines().count(), 1, "exactly one send");
    app.drain_sent_messages();
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "{}",
        app.status
    );
    assert!(
        matches!(&app.mode, UiMode::Sending { input, .. } if input.text() == "yes"),
        "the second composer still holds its text: {:?}",
        app.mode
    );

    // And with A spent, the same text can be sent again.
    app.spawn_write = Box::new(|job| job());
    crate::keys::handle_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    app.drain_sent_messages();
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "{}",
        app.status
    );
    assert!(
        matches!(app.mode, UiMode::Normal),
        "and NOW it closes: {:?}",
        app.mode
    );
}

/// HOW MANY SENDS ARE HELD, which `held_count` in the schedule tests answers for writes of any kind.
fn held_sends(held: &super::schedule::HeldWrites) -> usize {
    held.lock().map(|jobs| jobs.len()).unwrap_or(0)
}

/// TYPING MORE INTO THE COMPOSER A SEND CAME FROM DOES NOT LOSE THOSE WORDS.
///
/// The composer STAYS OPEN after a dispatch, which is the whole point — so a person keeps typing
/// into it. The submission tag alone then still matched, and the first answer closed the form and
/// took words that had NEVER been sent. Measured by `pmtui-codex` with no `Esc` and no reopen: cached
/// drafts went to zero. The text equality is the other half of the test, and neither half is enough.
/// → `docs/decisions.md`, "a remote send is dispatched, and only its own answer spends it".
#[test]
fn words_added_after_a_dispatch_are_not_discarded_by_its_answer() {
    let (mut app, _d) = remote_app();
    let held = super::schedule::hold_writes(&mut app);

    press_s(&mut app);
    compose_and_submit(&mut app, "yes");
    assert_eq!(held_sends(&held), 1, "{}", app.status);

    // THE SAME COMPOSER, still open, and the person keeps writing in it.
    compose_and_submit(&mut app, " and one more thing");
    assert!(
        app.status.contains("already sending to"),
        "the second submit is refused: {}",
        app.status
    );

    super::schedule::let_writes_answer(&held);
    app.drain_sent_messages();

    assert!(
        matches!(&app.mode, UiMode::Sending { input, .. }
            if input.text() == "yes and one more thing"),
        "the words that were never sent are still there: {:?}",
        app.mode
    );
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "{}",
        app.status
    );
}

/// AN ANSWER FROM A DIFFERENT REGISTRY CANNOT CLOSE THIS FORM. Two hosts may share a label while
/// answering different registries, which is two legitimate sends under one `RowKey` — so a
/// comparison by row could not tell them apart. Found by `pmtui-codex`.
#[test]
fn an_answer_from_another_registry_does_not_close_this_composer() {
    let (mut app, _d) = remote_app();
    let held = super::schedule::hold_writes(&mut app);
    press_s(&mut app);
    compose_and_submit(&mut app, "first");
    assert_eq!(held_sends(&held), 1, "{}", app.status);

    // The host now answers a DIFFERENT registry, so the next send is a different key entirely.
    let host = app.remote.hosts()[0].clone();
    app.remote
        .seed_for_test(&host.ssh, "/other/registry.json", vec![summary()]);
    crate::keys::handle_key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    press_s(&mut app);
    compose_and_submit(&mut app, " and more");
    assert_eq!(held_sends(&held), 2, "both are out: {}", app.status);

    // The FIRST registry's answer arrives while the second composer is open.
    super::schedule::let_writes_answer(&held);
    app.drain_sent_messages();
    assert!(
        matches!(app.mode, UiMode::Normal),
        "the last submission's own answer closed it: {:?}",
        app.mode
    );
}

// ---- answering a decision that is waiting on another machine ---------------------------

/// A listing carrying an open decision.
fn needy_listing() -> &'static str {
    r#"{"registry":"/r/registry.json","sessions":[
      {"id":"alpha","name":"alpha","root":"/w/alpha","engine":"claude","job":false,
       "enabled":true,"mode":"agent_loop","tier":"autopilot","state":"needs you","needs_you":true,
       "next_action":"answer it","working_confirmed":false,"attached":false,"live":false,
       "self":false,
       "stops":[{"id":"stop-1","kind":"publish","risk_class":"hard",
                 "question":"ship 0.3.1 now?","options":["yes, ship it","no, wait"],
                 "status":"awaiting_reply","needs_attach":false}]}]}"#
}

/// THE QUESTION AND ITS OPTIONS CROSS THE WIRE, so the preview can show what is being asked
/// rather than only that somebody is wanted. `needs_you` says a human is needed; `stops` says
/// what for — and without them a remote row read "NEEDS YOU" with nothing to act on.
#[test]
fn a_remote_rows_decision_is_shown_with_its_options() {
    let s = parse_listing(needy_listing()).unwrap().remove(0);
    assert_eq!(s.stops.len(), 1);
    let v = remote_view("devbox", &s);
    assert_eq!(v.stops[0].question, "ship 0.3.1 now?");
    assert_eq!(v.stops[0].options, ["yes, ship it", "no, wait"]);

    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost::new("devbox")]);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
    terminal.draw(|f| crate::render::render(f, &app)).unwrap();
    let screen = crate::tests::screen_text(&terminal);
    assert!(screen.contains("ship 0.3.1 now?"), "{screen}");
    assert!(screen.contains("yes, ship it"), "the options too: {screen}");
}

/// An App on a stub host whose selected row has one open decision.
fn needy_app() -> (crate::app::App, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let s = parse_listing(needy_listing()).unwrap().remove(0);
    let mut v = remote_view("devbox", &s);
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(dir.path()),
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![s]);
    (app, dir)
}

/// `s` ON A NEEDY REMOTE ROW OPENS ANSWER, and the chosen option is settled by the owning host.
/// The overlay's resolution runs HERE, over the options the listing carried, so only the chosen
/// text crosses — the far ledger is what decides whether the question is still open.
#[test]
fn a_remote_decision_is_answered_by_its_host() {
    let (mut app, _d) = needy_app();
    press_s(&mut app);
    assert!(
        matches!(app.mode, UiMode::Answering { .. }),
        "the answer overlay opened: {:?}",
        app.mode
    );
    app.submit_answer();
    // THE OVERLAY CLOSES ON THE KEYPRESS, not on the answer: `submit_answer` sets the mode before
    // the write goes out, and a dispatched write cannot hold it open.
    assert!(matches!(app.mode, UiMode::Normal));
    app.drain_sent_writes();
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "the host wrote the answer: {:?}",
        app.status
    );
}

/// TYPED TEXT BEATS THE HIGHLIGHTED OPTION, the same precedence the local path keeps: "none of
/// these — do X instead" has to stay expressible on a remote row too.
#[test]
fn a_typed_remote_answer_is_sent_instead_of_the_option() {
    let (mut app, _d) = needy_app();
    press_s(&mut app);
    if let UiMode::Answering { input, .. } = &mut app.mode {
        for c in "neither, ask me tomorrow".chars() {
            input.insert(c);
        }
    }
    app.submit_answer();
    app.drain_sent_writes();
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "{:?}",
        app.status
    );
}

/// A DECISION ONLY THE PANE CAN TAKE still refuses, and names the attach — the far dashboard
/// refuses the same ones, which is why `needs_attach` is on the wire at all.
#[test]
fn a_remote_pane_dialog_still_needs_an_attach() {
    let doc = needy_listing().replace("\"needs_attach\":false", "\"needs_attach\":true");
    let s = parse_listing(&doc).unwrap().remove(0);
    let mut v = remote_view("devbox", &s);
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost::new("devbox")]);

    press_s(&mut app);
    assert!(matches!(app.mode, UiMode::Normal), "{:?}", app.mode);
    assert!(app.status.contains("attach"), "{:?}", app.status);
}

/// A TYPED ANSWER THAT RESOLVES TO NOTHING reopens on the SAME decision rather than dropping to
/// the dashboard: the human meant to answer, and making them press `s` again to be told the same
/// thing is a dead end wearing a status line.
#[test]
fn an_unanswerable_remote_submit_reopens_the_same_decision() {
    let doc = needy_listing().replace(r#"["yes, ship it","no, wait"]"#, "[]");
    let s = parse_listing(&doc).unwrap().remove(0);
    let mut v = remote_view("devbox", &s);
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    app.remote = RemoteFleet::idle_for_test(vec![RemoteHost::new("devbox")]);

    press_s(&mut app);
    assert!(matches!(app.mode, UiMode::Answering { .. }));
    // No options to highlight and nothing typed: there is no answer to send.
    app.submit_answer();
    assert!(
        matches!(app.mode, UiMode::Answering { .. }),
        "still on the decision: {:?}",
        app.mode
    );
    assert!(app.status.contains("type an answer"), "{:?}", app.status);
}

/// A DECISION THAT WENT WHILE THE OVERLAY WAS UP wrote nothing, and says so.
#[test]
fn a_remote_decision_answered_elsewhere_is_reported() {
    let (mut app, _d) = needy_app();
    press_s(&mut app);
    // The far host settled it, so the next poll's row has no stops.
    app.projects[0].stops.clear();
    app.submit_answer();
    assert!(app.status.contains("no longer open"), "{:?}", app.status);
}

/// A PAUSED REMOTE ROW RESUMES, which is what `Enter` means on a paused row locally — and `p`
/// routes here for exactly that. Landing in an ssh attach instead left such a row with NOTHING
/// that could resume it: `p` pauses what is already paused, and no verb delegated `--resume`.
#[test]
fn a_paused_remote_row_is_resumed_rather_than_attached() {
    let doc = LISTING.replace("\"enabled\":true", "\"enabled\":false");
    let s = parse_listing(&doc).unwrap().remove(0);
    assert!(!s.enabled, "the listing says paused");

    let dir = tempfile::tempdir().unwrap();
    let mut v = remote_view("devbox", &s);
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(dir.path()),
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![s]);

    app.request_attach();
    app.drain_sent_writes();
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "the host resumed it: {}",
        app.status
    );
    assert!(
        app.pending_remote_attach.is_none(),
        "and no ssh attach was queued"
    );
}

/// `p` ON A PAUSED REMOTE ROW SENDS `--pause`, and its host answers. This test was once called
/// `p_on_a_paused_remote_row_resumes_it_too` and asserted only that SOMETHING reached the host; a
/// mutation of `--resume` passed under it, which is what put it on the backlog. What it asserts now
/// is WHICH VERB crossed, which is the part that was missing.
///
/// A local shortcut that answered "already paused" without the round trip was added on 2026-12-31
/// and REVERTED the same day: the view is a snapshot, so after a successful resume it still reads
/// `enabled: false` until the next poll, and `p` then refused a pause the human could not perform
/// at all. `session_ops::set_enabled` answers `Done::AlreadyThere`, a documented SUCCESS, so the
/// far host is authoritative and never stale.
/// → `docs/decisions.md`, "already paused is not a far write", and its reversal.
#[test]
fn p_on_a_paused_remote_row_sends_pause_and_lets_its_host_answer() {
    let doc = LISTING.replace("\"enabled\":true", "\"enabled\":false");
    let s = parse_listing(&doc).unwrap().remove(0);
    let dir = tempfile::tempdir().unwrap();
    let mut v = remote_view("devbox", &s);
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(dir.path()),
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![s]);

    // THE PREMISE, asserted rather than assumed: the listing's `enabled:false` has to reach the
    // view, or this exercises a running row and proves nothing about a paused one.
    assert!(
        !app.selected_view().expect("a row is selected").enabled,
        "the fixture's paused row must read as paused"
    );

    crate::keys::handle_key(
        &mut app,
        crossterm::event::KeyCode::Char('p'),
        crossterm::event::KeyModifiers::NONE,
    );
    app.drain_sent_writes();

    assert!(
        delegated_with_host("--pause")(&app.status),
        "the host decides, and it is told which verb: {}",
        app.status
    );
    assert!(app.pending_remote_attach.is_none());
}

/// A RUNNING remote row still attaches: the resume arm must not swallow the ordinary case.
#[test]
fn a_running_remote_row_still_attaches() {
    let (mut app, _d) = remote_app();
    assert!(app.projects[0].enabled, "the fixture is running");
    app.request_attach();
    assert!(app.pending_remote_attach.is_some(), "{:?}", app.status);
}

/// TWO MACHINES CAN HOLD THE SAME SESSION ID — the same project checked out on a laptop and a
/// devbox — so a send must be routed by the TARGET'S OWN host, never by a lookup on the id.
///
/// With an id-only lookup, `plan_send` saw "this id is remote" and returned `Send` immediately
/// for the LOCAL row too: no pane probe, no attached-human gate, no unsent-draft gate, no chat
/// lock. Then the delivery picked whichever row the list held first. Either the text went to the
/// other machine, or it was typed into the local pane with no gate at all — the one thing
/// `send_decision` exists to prevent.
#[test]
fn a_local_row_sharing_an_id_with_a_remote_one_keeps_every_local_gate() {
    let s = summary();
    let mut remote = remote_view("devbox", &s);
    remote.host = Some("devbox".into());
    // The LOCAL row of the same name, listed FIRST so an id-only lookup would still find the
    // remote one and mis-route.
    let mut local = remote_view("devbox", &s);
    local.host = None;

    let dir = tempfile::tempdir().unwrap();
    let mut app = crate::tests::app_with(vec![local, remote], UiMode::Normal);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(dir.path()),
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![s]);

    // A LOCAL target of that id is NOT delegated, whatever the other row says.
    let local_target = crate::send::SendTarget {
        instance: None,
        id: "alpha".into(),
        host: None,
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    assert_eq!(
        app.deliver_remote(&local_target, "hi").unwrap(),
        None,
        "a local target is the caller's to type"
    );

    // And its plan still goes through the real gate, which refuses: no pane is alive here.
    match app.plan_send(&local_target, "hi") {
        crate::send::SendPlan::Refuse(why) => {
            assert!(
                !why.contains("sent to"),
                "a refusal, not a delegation: {why}"
            )
        }
        crate::send::SendPlan::Send(receipt) => {
            panic!("the local gate was skipped: {receipt}")
        }
    }

    // The REMOTE target of the same id still delegates.
    let remote_target = crate::send::SendTarget {
        host: Some("devbox".into()),
        ..local_target.clone()
    };
    assert!(
        app.deliver_remote(&remote_target, "hi").unwrap().is_some(),
        "the remote one is its host's to deliver"
    );
}

/// A DECISION OPEN ON THE OTHER MACHINE'S ROW must not refuse a send to this pane. The stop check
/// matched on the id alone, so two rows of one name shared each other's refusals.
#[test]
fn a_stop_on_another_machines_row_does_not_refuse_this_one() {
    let s = summary();
    let mut remote = remote_view("devbox", &s);
    remote.host = Some("devbox".into());
    remote.tier = Some(agent_manager::state::Tier::Autopilot);
    remote.stops = vec![agent_manager::state::Stop {
        id: "stop-1".into(),
        kind: "ambiguity".into(),
        risk_class: agent_manager::state::RiskClass::Low,
        question: "which?".into(),
        options: vec![],
        context_ref: None,
        status: "awaiting_reply".into(),
        needs_attach: false,
    }];
    let mut local = remote_view("devbox", &s);
    local.host = None;

    let mut app = crate::tests::app_with(vec![local, remote], UiMode::Normal);
    let local_target = crate::send::SendTarget {
        instance: None,
        id: "alpha".into(),
        host: None,
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    if let crate::send::SendPlan::Refuse(why) = app.plan_send(&local_target, "hi") {
        assert!(
            !why.contains("stop open"),
            "refused for the OTHER machine's decision: {why}"
        );
    }
}

/// A PANE THAT IS NOT THERE IS NOT LOADING. The background fetch keeps its last text on a failed
/// capture — a pane that could not be read has not gone blank — so a row whose terminal is GONE
/// had nothing to keep and sat on "loading from the host…" for as long as it stayed selected.
/// Nine of the ten rows on the author's own devbox are in exactly that state.
///
/// THE SIGNAL IS THE CAPTURE'S EXIT CODE, not the listing's `live` flag. An earlier version of
/// this fix read `live`, which is computed from `$TMUX` on the far side and so arrives `false`
/// for EVERY row — it told a running session it was not running, and passed its test only because
/// the fixture hand-wrote a value real ssh output cannot emit.
#[test]
fn a_remote_row_whose_far_tmux_refused_the_pane_says_so_rather_than_loading_forever() {
    let (mut app, _d) = remote_app();
    let host = app.remote.hosts()[0].clone();
    let session = agent_manager::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));
    app.projects[0].enabled = false;
    app.remote.seed_pane_gone_for_test(&host.ssh, &session);

    let screen = draw(&app);
    assert!(
        !screen.contains("loading from the host"),
        "a dead pane must not promise a load that never comes: {screen}"
    );
    assert!(
        screen.contains("no agent running there") && screen.contains("Enter to resume"),
        "a paused row's way back is Enter: {screen}"
    );
}

/// AN ENABLED ROW WHOSE PANE IS GONE HAS NO KEY HERE. `Enter` on an enabled remote row attaches,
/// and attaching to a session that is not there is not a way out — `r` is one of the three verbs
/// that still refuse on a remote row. So that row must not be told to press Enter.
#[test]
fn an_enabled_remote_row_with_no_pane_is_not_told_to_press_enter() {
    let (app, _d) = remote_app();
    let host = app.remote.hosts()[0].clone();
    let session = agent_manager::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));
    assert!(app.projects[0].enabled, "the fixture row is enabled");
    app.remote.seed_pane_gone_for_test(&host.ssh, &session);

    let screen = draw(&app);
    assert!(screen.contains("no agent running there"), "{screen}");
    assert!(
        !screen.contains("Enter to resume"),
        "Enter attaches on an enabled row, so it cannot be offered as the fix: {screen}"
    );
}

/// GONE BEATS KEPT TEXT. The background fetch keeps its last capture when a capture FAILS, which
/// is right — a pane that could not be READ has not gone blank. But the poll saying the pane is
/// ABSENT is an answer, not a failed read, and the kept text is then a dead agent's transcript
/// drawn under a `· live` title. Reported against a real paused remote row (`blackbolt`): its
/// pause killed the far pane and the preview went on showing the conversation.
///
/// The three tests above all pass with the bug present, because none of them seeds a capture
/// first — the `gone` arm was only ever reached by a row that had never captured at all.
#[test]
fn a_paused_remote_row_stops_showing_the_transcript_its_dead_pane_left_behind() {
    let (mut app, _d) = remote_app();
    let host = app.remote.hosts()[0].clone();
    let session = agent_manager::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));
    app.projects[0].enabled = false;
    // A capture that LANDED, and then a pause that killed the pane.
    app.remote.seed_preview_for_test(
        &host.ssh,
        &session,
        "● I finished the refactor and pushed it",
    );
    app.remote.seed_pane_gone_for_test(&host.ssh, &session);

    let screen = draw(&app);
    assert!(
        !screen.contains("finished the refactor"),
        "a dead pane's kept transcript must not be drawn: {screen}"
    );
    assert!(
        !screen.contains("· live"),
        "nothing is live about a pane the far tmux no longer lists: {screen}"
    );
    assert!(
        screen.contains("no agent running there") && screen.contains("Enter to resume"),
        "a paused row's way back is Enter: {screen}"
    );
}

/// THE SAME FRAME, REACHED THROUGH THE OTHER SOURCE. `gone` has two: this row's own capture exit
/// code (above) and the poll's pane set. Review found the test above argued from the LISTING while
/// seeding the CAPTURE, leaving the pane-set branch with no coverage at all — and that is the
/// branch carrying the hazard, because a set can be stale while a capture is current.
#[test]
fn a_remote_row_absent_from_the_latest_pane_set_also_stops_showing_its_transcript() {
    let (mut app, _d) = remote_app();
    let host = app.remote.hosts()[0].clone();
    let session = agent_manager::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));
    app.projects[0].enabled = false;
    app.remote.seed_preview_for_test(
        &host.ssh,
        &session,
        "● I finished the refactor and pushed it",
    );
    // A LATER poll listing this host's other panes, and not this one.
    app.remote
        .seed_panes_for_test(&host.ssh, &["pm-somethingelse-0000"]);

    let screen = draw(&app);
    assert!(
        !screen.contains("finished the refactor"),
        "the newest answer says the pane is absent: {screen}"
    );
    assert!(
        screen.contains("no agent running there") && screen.contains("Enter to resume"),
        "{screen}"
    );
}

/// AND THE CONVERSE, which is the regression the first cut of this fix introduced: a pane set that
/// does not know about the session yet must NOT blank a capture that came back after it. A fresh
/// set predates every pane started since it was taken, so this is the frame for the second after
/// any resume, restart or fork.
#[test]
fn a_capture_newer_than_the_pane_set_still_renders_the_running_agent() {
    let (app, _d) = remote_app();
    let host = app.remote.hosts()[0].clone();
    let session = agent_manager::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));
    // The poll ran BEFORE this session's pane existed...
    app.remote
        .seed_panes_for_test(&host.ssh, &["pm-somethingelse-0000"]);
    // ...and then its capture came back with the agent's own output.
    app.remote
        .seed_preview_for_test(&host.ssh, &session, "● I am still working on it");

    let screen = draw(&app);
    assert!(
        screen.contains("still working on it"),
        "a live agent's transcript must survive a pane set older than it: {screen}"
    );
    assert!(
        !screen.contains("no agent running there"),
        "and it must not be declared stopped: {screen}"
    );
}

/// UNTIL THE FAR TMUX HAS ANSWERED, it says loading — that one does resolve, a moment later. This
/// is the case the `live`-based version got wrong for every running session.
#[test]
fn a_remote_row_says_loading_until_its_capture_answers() {
    let (app, _d) = remote_app();
    let screen = draw(&app);
    assert!(
        screen.contains("loading from the host"),
        "nothing is known about this pane yet: {screen}"
    );
    assert!(!screen.contains("no agent running there"), "{screen}");
}

/// One frame of the dashboard, as text.
pub(super) fn draw(app: &crate::app::App) -> String {
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(110, 30)).unwrap();
    terminal.draw(|f| crate::render::render(f, app)).unwrap();
    crate::tests::screen_text(&terminal)
}

/// `d` ON A REMOTE ROW MUST REACH ITS CONFIRM. The prompt is local and the removal is delegated,
/// but `begin_delete` looks the row up in THIS machine's registry to name the pane — and a remote
/// row is not in it. That is the shape of bug the remote invariants call out by name: the shared
/// path answers "gone from the list" and the delegating action below never runs.
#[test]
fn d_on_a_remote_row_opens_the_confirm_rather_than_saying_it_is_gone() {
    let (mut app, _d) = remote_app();
    app.begin_delete();
    assert!(
        !app.status.contains("gone from the list"),
        "a remote row is not in the local registry, and that is not an error: {}",
        app.status
    );
    match &app.mode {
        UiMode::Confirming { id, what, .. } => {
            assert_eq!(id, "alpha");
            assert!(matches!(what, crate::mode::Confirmable::Remove));
        }
        other => panic!("d did not reach its confirmation: {other:?}"),
    }
}

/// THE GATE IS ON THE ACTION. `request_fork` queues the work for the NEXT frame, and a refresh
/// between those two frames can move the selection — so the action resolves the host from the
/// KEY IT WAS QUEUED WITH. Without that, a local row carrying the same id (the same project
/// checked out on a laptop and a devbox) would be forked under the remote row's gesture.
#[test]
fn the_fork_action_checks_the_host_itself_not_only_the_key() {
    let (mut app, _d) = remote_app();
    app.projects[0].agent_working = Some(false);
    app.fork_selected();
    // DISPATCHED, so the far answer arrives through the drain.
    app.drain_sent_writes();
    assert!(
        delegated_with_host("--fork")(&app.status),
        "the action delegated: {}",
        app.status
    );
}

/// A QUEUED FORK FORKS THE ROW IT QUEUED. `f` queues the work, the next frame draws the "forking"
/// status, and `run_pending_fork` runs it — so `refresh` gets a whole frame to clamp the selection
/// onto a neighbour, and a namesake on the OTHER machine is a plausible landing. Reading the
/// selection in the action then sent the fork to the WRONG MACHINE under a gesture aimed at this
/// one: a new session minted on the devbox from its own conversation.
///
/// NOTE the direction. The fifth review described the opposite path — a queued REMOTE row
/// drifting onto the local namesake — but `request_fork` delegates a remote row IMMEDIATELY and
/// never queues it, so `pending_fork` only ever holds a local row. Carrying the key closes both
/// directions; only this one is reachable. See `docs/decisions.md`.
#[test]
fn a_queued_fork_never_follows_the_selection_onto_another_machine() {
    let (mut app, dir) = remote_app();
    let mut local = crate::tests::agent_loop_view("alpha");
    local.agent_working = Some(false);
    // The LOCAL row is selected and `f` queues it.
    app.projects.insert(0, local);
    app.selected = 0;
    seed_local_namesake(&mut app, &dir, "alpha");
    app.request_fork(false);
    assert!(
        app.pending_fork.is_some(),
        "a local fork is queued, not delegated"
    );

    // Before the next frame runs it, the local row leaves and the selection clamps onto the
    // devbox row of the same name.
    app.projects.remove(0);
    app.selected = 0;
    app.projects[0].agent_working = Some(false);
    assert_eq!(
        app.selected_view().and_then(|v| v.host.clone()),
        Some("devbox".into()),
        "the selection drifted to the other machine"
    );

    app.run_pending_fork();
    // DRAIN FIRST, or this assertion passes on the wrong evidence: a dispatched fork leaves
    // "sending to…" in the status, which is not the far detail either.
    app.drain_sent_writes();

    assert!(
        !delegated_with_host("--fork")(&app.status),
        "the queued fork was sent to devbox under a gesture aimed at this machine: {}",
        app.status
    );
}

/// A WORKING REMOTE ROW IS NOT "TERMINAL OFFLINE". The listing's `live` is computed from `$TMUX` on
/// the far side, so it is false for every row that crossed ssh — and `row_offline` read it, which
/// put a session that was monitoring and mid-turn under PAUSED / OFFLINE with the offline cue on
/// it. The user found this on a real fleet: "prototypes reports wrong status while prototypes is
/// still running fine".
#[test]
fn a_remote_row_the_host_says_is_working_is_not_called_offline() {
    let (mut app, _d) = remote_app();
    // THE HOST LISTS ITS PANE, which is the only thing that can vouch for one. Everything else
    // here is what the devbox actually reports for a healthy autopilot session — including
    // `live: false`, which is what the wire sends for every remote row.
    app.remote.seed_panes_for_test(
        "devbox.invalid",
        &[&agent_manager::tmux::session_name(
            "alpha",
            std::path::Path::new("/w/alpha"),
        )],
    );
    app.refresh();
    assert!(
        !summary().live,
        "the wire's own flag is false for every remote row"
    );
    let v = &mut app.projects[0];
    v.enabled = true;
    v.tier = Some(agent_manager::state::Tier::Autopilot);
    v.posture = agent_manager::view::Posture::Monitoring;
    v.agent_working = Some(true);

    assert!(
        !crate::render::terminal_known_gone(&app.projects[0]),
        "the host listed this pane, so the listing's own false `live` must not override it"
    );
    assert!(
        !crate::render::row_offline(&app.projects[0]),
        "a working remote row must not read offline"
    );
    assert_eq!(
        crate::render::row_group(&app.projects[0]),
        Some("devbox"),
        "a row's section is its machine, and a false `live` must not move it"
    );

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(110, 30)).unwrap();
    terminal.draw(|f| crate::render::render(f, &app)).unwrap();
    let screen = crate::tests::screen_text(&terminal);
    assert!(
        !screen.contains("offline ["),
        "the row still calls it offline: {screen}"
    );

    // AND THE TASK CARD, which is the other place the cue is drawn — only in Board mode, so a
    // Normal-mode frame could never have shown it and asserting there proved nothing.
    app.mode = UiMode::Board;
    terminal.draw(|f| crate::render::render(f, &app)).unwrap();
    let board = crate::tests::screen_text(&terminal);
    assert!(
        !board.contains("terminal offline"),
        "the card still leads with OFFLINE: {board}"
    );
}

/// THE VALUE THE WIRE ACTUALLY SENDS IS `None`. A remote Standard row's turn-end signal is absent
/// (`read_agent_loop` forces `working: None` off a Monitoring run), so every gate must read that as
/// NOT KNOWN rather than as working:
///
/// - `f` must be DELEGATED, not refused. A gate that refused "still working" on a row nobody can
///   prove is working printed a message no human action clears — measured on a real fleet, where a
///   PAUSED remote row said exactly that.
/// - the glyph must not claim RUNNING, because it means working, not merely alive.
#[test]
fn a_remote_row_with_no_turn_signal_is_neither_busy_nor_running() {
    let (mut app, _d) = remote_app();
    // The real-fleet case: a PAUSED remote row, which is what said "still working" out loud.
    let v = &mut app.projects[0];
    v.enabled = false;
    v.tier = Some(agent_manager::state::Tier::Standard);
    v.agent_working = None;
    assert!(
        crate::app::fork_refusal(&app.projects[0]).is_none(),
        "an unknown source is the host's to judge: {:?}",
        crate::app::fork_refusal(&app.projects[0])
    );

    // And the GLYPH, on a row the registry calls running: unknown must not read the same as
    // working, or every remote Standard row wears the running glyph forever.
    let mut unknown = app.projects[0].clone();
    unknown.enabled = true;
    let mut working = unknown.clone();
    working.agent_working = Some(true);
    assert_ne!(
        crate::display::status_glyph(&unknown).0,
        crate::display::status_glyph(&working).0,
        "unknown must not look like working"
    );
}

/// AND A LOCAL ROW IS STILL JUDGED, because for one the flag is real: pmtui asked its own tmux.
#[test]
fn a_local_row_with_no_terminal_still_reads_offline() {
    let mut v = crate::tests::agent_loop_view("local");
    v.host = None;
    v.enabled = true;
    v.session_live = false;
    assert!(crate::render::terminal_known_gone(&v));
    assert!(crate::render::row_offline(&v));
}

/// EVERY OVERLAY THAT ACTS ON A SESSION NAMES THE MACHINE. `Delete alpha?` reads identically
/// whether `y` ends a session here or on a devbox, and these overlays write to the OWNING host's
/// `registry.json`, `config.json` or pane — so the id alone is not enough to decide by.
///
/// A REALISTIC ID AND A REAL TARGET, both deliberately. Every overlay truncates the id against its
/// own hand-counted budget, so the first version of this test — a five-column id and a six-column
/// label — passed while the chip was in fact mangled for an ordinary id and dropped entirely for a
/// long one. The fixtures here are the shapes that found that.
#[test]
fn an_overlay_acting_on_a_remote_row_names_its_host() {
    use crate::mode::Confirmable;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    // A session id is the project FOLDER NAME, sanitized and uncapped, so a long one is ordinary.
    for id in ["alpha", "my-long-session-name-here"] {
        let cases: Vec<(&str, UiMode)> = vec![
            (
                "remove",
                UiMode::Confirming {
                    instance: None,
                    // The host the CONFIRMATION captured, not one re-derived from the id — which
                    // found the local namesake on a collision and dropped the chip.
                    host: Some("devbox".into()),
                    id: id.into(),
                    session: "pm-alpha-0000".into(),
                    what: Confirmable::Remove,
                },
            ),
            (
                "restart",
                UiMode::Confirming {
                    instance: None,
                    // The host the CONFIRMATION captured, not one re-derived from the id — which
                    // found the local namesake on a collision and dropped the chip.
                    host: Some("devbox".into()),
                    id: id.into(),
                    session: "pm-alpha-0000".into(),
                    what: Confirmable::Restart,
                },
            ),
            (
                "rename",
                UiMode::Renaming {
                    // The host the PROMPT captured, for the same reason: re-reading the selection
                    // here let `refresh` clamp onto the local namesake while the field was open.
                    host: Some("devbox".into()),
                    id: id.into(),
                    current: None,
                    input: crate::input::Field::default(),
                },
            ),
            (
                "cadence",
                UiMode::EditingCadence {
                    host: Some("devbox".into()),
                    id: id.into(),
                    root: std::path::PathBuf::from("/w/alpha"),
                    current: 1800,
                    input: crate::input::Field::default(),
                    then_autopilot: false,
                },
            ),
        ];
        // The same frame with NO overlay, for the comparison below.
        let baseline = {
            let (mut app, _dir) = remote_app();
            app.projects[0].id = id.to_string();
            app.mode = UiMode::Normal;
            let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
            terminal.draw(|f| crate::render::render(f, &app)).unwrap();
            crate::tests::screen_text(&terminal)
                .matches("@devbox")
                .count()
        };
        for (what, mode) in cases {
            let (mut app, _dir) = remote_app();
            app.projects[0].id = id.to_string();
            app.mode = mode;
            let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
            terminal.draw(|f| crate::render::render(f, &app)).unwrap();
            let screen = crate::tests::screen_text(&terminal);
            // COUNTED AGAINST A BASELINE, not merely found: the frame behind the overlay already
            // carries `@devbox` twice — its section header and the preview head — so a bare
            // `contains` passes without the overlay naming anything. Measured: the first version
            // of this test did exactly that. Calibrating against the same frame with no overlay
            // keeps the claim true as the chrome changes. Counting rather than matching
            // `{id} @devbox` because a long id is TRUNCATED and the chip appended after it, which
            // is the fix: the host is never the part that gets cut.
            assert_eq!(
                screen.matches("@devbox").count(),
                baseline + 1,
                "the {what} overlay did not name the machine it acts on, for id {id:?}: {screen}"
            );
        }
    }
}

/// THE RENAME OVERLAY'S `current:` LINE IS THE NAME, NOT THE TITLE. It reports the display name,
/// and the note beside it says an empty save restores the id — so a decorated id made it misreport
/// both. Found by review: the host was being threaded in as the `id` argument itself.
#[test]
fn the_rename_overlay_does_not_put_the_host_in_the_current_name() {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    let (mut app, _dir) = remote_app();
    app.mode = UiMode::Renaming {
        host: None,
        id: "alpha".into(),
        current: None,
        input: crate::input::Field::default(),
    };
    let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
    terminal.draw(|f| crate::render::render(f, &app)).unwrap();
    let screen = crate::tests::screen_text(&terminal);
    assert!(
        screen.contains("current: alpha") && !screen.contains("current: alpha @"),
        "the current NAME carries the machine: {screen}"
    );
}

/// A REMOTE ROW READS OFFLINE ONLY WHEN ITS HOST SAID THE PANE IS GONE — and says nothing when its
/// host could not be asked, or when the answer names none of its sessions.
///
/// This replaces the old absolute "`terminal_known_gone` is never true for a remote row". That rule
/// existed because the only signal was the listing's `live`, computed from `$TMUX` on the far side
/// and so `false` for every row over ssh; the poll now asks that host's own tmux and `App::refresh`
/// puts the answer on the view.
///
/// TWO SESSIONS, because the interesting case needs the set to match ONE row and miss the other: a
/// set that matches nothing at all is discarded (a mistyped `socket` with a live server of its own
/// would otherwise call a whole fleet offline), so a one-row fixture can never reach "gone".
#[test]
fn a_remote_rows_terminal_is_gone_only_when_its_host_says_so() {
    let (mut app, _dir) = remote_app();
    let mut other = summary();
    other.id = "beta".into();
    other.name = Some("beta".into());
    app.remote
        .seed_for_test("devbox.invalid", "/r/registry.json", vec![summary(), other]);
    let name = |id: &str| agent_manager::tmux::session_name(id, std::path::Path::new("/w/alpha"));
    let gone = |app: &crate::app::App, id: &str| {
        let v = app
            .projects
            .iter()
            .find(|v| v.id == id)
            .unwrap_or_else(|| panic!("{id} is not in the list"));
        (
            crate::render::terminal_known_gone(v),
            crate::render::row_offline(v),
        )
    };

    // NOT ASKED: neither row may claim anything. `refresh` resolves that with `unwrap_or(true)`.
    app.refresh();
    assert_eq!(gone(&app, "alpha"), (false, false), "not asked is not gone");
    assert_eq!(gone(&app, "beta"), (false, false), "not asked is not gone");

    // THE HOST LISTED BOTH: both present.
    app.remote
        .seed_panes_for_test("devbox.invalid", &[&name("alpha"), &name("beta")]);
    app.refresh();
    assert_eq!(gone(&app, "alpha"), (false, false), "it is there");

    // THE HOST LISTED ONE AND NOT THE OTHER: the missing one is gone, and reads offline.
    app.remote
        .seed_panes_for_test("devbox.invalid", &[&name("beta")]);
    app.refresh();
    assert_eq!(
        gone(&app, "alpha"),
        (true, true),
        "the host listed its sessions and this one was not among them"
    );
    assert_eq!(gone(&app, "beta"), (false, false), "its sibling is fine");

    // A SET THAT MATCHES NOTHING IS NOT AN ANSWER — the mistyped-socket case. Ten sessions do not
    // die at once, so the set is discarded rather than used to call the fleet offline.
    app.remote
        .seed_panes_for_test("devbox.invalid", &["pm-another-fleet-0000"]);
    app.refresh();
    assert_eq!(
        gone(&app, "alpha"),
        (false, false),
        "a set naming none of this host's sessions must be discarded"
    );
}

/// THE TASK BOARD HAS ITS OWN KEYBAR, and its `v` kept `Applies::Autopilot` when the Normal-scope
/// one moved to `Applies::LocalAutopilot`. `v` reads THIS machine's ledger, so on a remote row the
/// Board chip could only refuse — and a chip is clickable into the same handler.
/// `the_keybar_hides_the_local_only_chips_on_a_remote_row` reads only the NORMAL bar, so it cannot
/// see this. Found by review. See `docs/decisions.md`.
#[test]
fn the_board_keybar_hides_the_local_only_chips_on_a_remote_row() {
    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    app.mode = UiMode::Board;

    let bar = crate::tests::line_text(&crate::tests::keybar_line(&app, 200));
    assert!(
        bar.contains("Audit"),
        "the Board bar must offer v Audit on a remote row now that it is delegated: {bar}"
    );
}

/// AN ATTACH LOCKS THE SESSION IT QUEUED, not the one selected a frame later. The queue and the
/// drain are a frame apart (`drain_armed_first_chat` queues from inside `refresh`, and
/// `drain_events` runs before `drain_terminal_requests`), so `j` or a `refresh` clamp in between
/// used to re-resolve the state directory from the LIVE SELECTION by id alone: the attach took
/// the local namesake's `input.lock` and wrote its attach-intent marker while handing the
/// terminal to the queued pane — leaving the pane the human was actually typing in UNLOCKED for
/// pmd, which is the one invariant `AGENTS.md` calls absolute. See `docs/decisions.md`.
#[test]
fn a_queued_attach_locks_the_session_it_queued_not_the_one_now_selected() {
    let (mut app, dir) = remote_app();
    // Two LOCAL rows: the devbox row's namesake, and the one the attach was really queued for.
    let namesake = seed_local_namesake(&mut app, &dir, "alpha");
    let other_root = dir.path().join("local-other");
    std::fs::create_dir_all(&other_root).unwrap();
    let mut reg = Registry::load(&app.registry_path).unwrap();
    let mut entry = reg.projects[0].clone();
    entry.id = "other".into();
    entry.root = other_root.clone();
    reg.projects.push(entry);
    reg.save(&app.registry_path).unwrap();

    app.pending_attach_loop = Some(("other".into(), "pm-other-0000".into()));
    // The selection is the devbox row, as a refresh between the two frames may have left it.
    assert_eq!(
        app.selected_view().and_then(|v| v.host.clone()),
        Some("devbox".into())
    );

    let seen = std::cell::RefCell::new(None);
    crate::tests::drain_pending_attach(&mut app, |paths, _socket, session| {
        *seen.borrow_mut() = Some((paths.clone(), session.to_string()));
        Ok(())
    });

    let (paths, session) = seen.borrow().clone().expect("the attach ran");
    assert_eq!(session, "pm-other-0000");
    let lock = paths.input_lock().display().to_string();
    assert!(
        lock.contains(&other_root.display().to_string()),
        "the attach must lock the session it queued: {lock}"
    );
    assert!(
        !lock.contains(&namesake.display().to_string()),
        "the attach took the LOCAL NAMESAKE's input lock while attaching to {session}: {lock}"
    );
    // And the report names that row, not the tmux pane.
    assert!(
        app.status.contains("other"),
        "the status must name the queued session: {:?}",
        app.status
    );
}

/// A REFUSED REMOTE REMOVE KEEPS THE DRAFT IT DID NOT DELIVER. Making `delegate_for_id` answer
/// "not ours" for a remote key with no row fixed `d` purging the namesake, but `remove_project`
/// read that one `true` as "it was removed" and ran the whole delegated branch — which DISCARDS
/// the row's unsent composer draft. `AGENTS.md`: "Drafts never enter project state and clear only
/// after successful delivery or removal." Hence [`Delegation`]'s third arm: collapsing `Sent` and
/// `Refused` is the same overloading that caused the first bug. See `docs/decisions.md`.
#[test]
fn a_refused_remote_remove_keeps_the_draft_it_did_not_deliver() {
    let (mut app, dir) = remote_app();
    seed_local_namesake(&mut app, &dir, "alpha");
    let key = (Some("devbox".to_string()), "alpha".to_string());
    app.message_drafts
        .insert(key.clone(), crate::tests::msg_buf("do not lose me"));
    // The far row left ONE poll; the human's `d` confirmation is still open.
    app.projects.clear();

    app.remove_project(&key, "pm-alpha-1", Some(INSTANCE));

    assert!(
        app.status.contains("gone from"),
        "nothing was removed: {:?}",
        app.status
    );
    assert!(
        app.message_drafts.contains_key(&key),
        "the draft was discarded although nothing was removed or delivered: {:?}",
        app.status
    );
}

/// A FAR-SIDE FAILURE IS NOT A DELIVERY. `delegate_for_id` built its status from the far `detail`
/// and then returned `Sent` without ever reading the exit code, so exit 3 (the far lease was
/// contended — NOTHING was written), exit 1, an older pmtui's exit 2 and ssh's own 255 all read as
/// "removed" and `remove_project` discarded the row's unsent draft. `deliver_remote` had always
/// checked the code first; this was the one remote caller that did not. Found by the fifth review.
///
/// NOW THROUGH THE DRAIN, since removal was dispatched off the render thread: the draft decision
/// moved to `WriteSlot::clear_draft_on_success`, so this asserts the same guarantee one layer over.
#[test]
fn a_far_side_failure_keeps_the_draft_it_did_not_deliver() {
    let (mut app, dir) = remote_app();
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh_refusing(dir.path()),
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![summary()]);
    let key = (Some("devbox".to_string()), "alpha".to_string());
    app.message_drafts
        .insert(key.clone(), crate::tests::msg_buf("do not lose me"));

    app.remove_project(&key, "pm-alpha-1", Some(INSTANCE));
    app.drain_sent_writes();

    assert!(
        app.status.contains("busy"),
        "the far side refused: {:?}",
        app.status
    );
    assert!(
        app.message_drafts.contains_key(&key),
        "the draft was discarded although the far host removed nothing: {:?}",
        app.status
    );
}

/// A STALE SNAPSHOT CANNOT CLAIM WORK. A failed poll KEEPS the previous sessions by design, and
/// `refresh` rebuilds a remote view from them every tick — so a host that fell unreachable while a
/// session was mid-turn kept its loud glyph for the WHOLE outage, qualified only by the `stale`
/// chip, which is the first thing a narrow terminal truncates. `None` is the honest answer: not
/// known, which is neither idle nor dead.
#[test]
fn a_stale_host_stops_claiming_its_rows_are_working() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = summary();
    s.working = Some(true);
    let mut v = remote_view("devbox", &s);
    v.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![v], UiMode::Normal);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(dir.path()),
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![s]);

    // FRESH FIRST, so the test proves the staleness is what changes the answer and not the seed.
    app.refresh();
    assert_eq!(
        app.projects.first().and_then(|v| v.agent_working),
        Some(true),
        "a fresh snapshot carries the host's own answer"
    );

    app.remote.mark_stale_for_test(&host.ssh);
    app.refresh();
    assert_eq!(
        app.projects.first().and_then(|v| v.agent_working),
        None,
        "and a stale one claims nothing"
    );
    assert!(
        app.projects.first().is_some_and(|v| v.session_live),
        "but it is still not called dead: silence is not death"
    );
}

/// THE READER'S BOUND KEEPS THE NEWEST END. These lists are oldest-first and the overlay
/// tail-follows, so a `truncate` — which keeps the HEAD — left the OLDEST rows on screen under a
/// title saying "older not shown", hiding the very decisions `v` was pressed for. That was the
/// first cut of this guard and a second review caught it; this test is what proves the end.
///
/// IT ALSO PROVES THE GUARD EXISTS: `AUDIT_MAX` is the writer's rule and the writer here is
/// another machine's `pmtui`, so a document over the bound must be cut on arrival.
#[test]
fn a_far_audit_over_the_bound_keeps_its_newest_entries() {
    let max = agent_manager::view::AUDIT_MAX;
    let runs: Vec<String> = (0..max + 50)
        .map(|seq| {
            format!(
                r#"{{"seq":{seq},"started_at":{},"engine":"claude","target":"marker","question":"q{seq}","policy":{{"kind":"ambiguity","labelled_risk":"low","effective_risk":"low"}},"outcome":"consulting"}}"#,
                100 + seq
            )
        })
        .collect();
    let doc = format!(
        r#"{{"command":"session","verb":"audit","id":"alpha","state":"done","changed":false,"detail":"x","audit":{{"id":"alpha","decider_runs":[{}],"totals":{{"decider_runs":{}}}}}}}"#,
        runs.join(","),
        max + 50
    );

    let audit =
        crate::app::remote_ops::parse_remote_audit(&doc).expect("a conforming document parses");
    assert_eq!(
        audit.decider_runs.len(),
        max,
        "the reader applies the bound"
    );
    assert_eq!(
        audit.decider_runs.first().map(|r| r.seq),
        Some(50),
        "the OLDEST 50 went"
    );
    assert_eq!(
        audit.decider_runs.last().map(|r| r.seq),
        Some(max as u64 + 49),
        "and the newest is still last — `truncate` kept exactly the wrong end"
    );
    assert_eq!(
        audit.totals.decider_runs,
        max + 50,
        "the far side's own total is left alone, so the overlay still reports the cut"
    );
}

/// AND AN ANSWER TOO BIG TO WEIGH IS REFUSED BEFORE IT IS PARSED. `Command::output` reads to EOF
/// and serde walks all of it on the UI thread, so the byte bound is the only one that runs before
/// the cost is paid.
#[test]
fn a_far_audit_over_the_byte_bound_is_refused() {
    let padding = "x".repeat(600 * 1024);
    let doc = format!(
        r#"{{"command":"session","verb":"audit","id":"alpha","state":"done","changed":false,"detail":"{padding}","audit":{{"id":"alpha"}}}}"#
    );
    assert!(
        crate::app::remote_ops::parse_remote_audit(&doc).is_none(),
        "a flood is refused rather than parsed"
    );
}

/// THE STASH GOES WITH THE OVERLAY. It holds up to a hundred of each list, and the field's own doc
/// promises it lives only while the overlay is open.
#[test]
fn closing_the_audit_drops_the_far_hosts_answer() {
    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    app.open_decisions();
    assert!(app.remote_audit.is_some(), "it was fetched");

    crate::keys::handle_key(
        &mut app,
        crossterm::event::KeyCode::Esc,
        crossterm::event::KeyModifiers::NONE,
    );
    assert!(matches!(app.mode, UiMode::Normal), "the overlay closed");
    assert!(
        app.remote_audit.is_none(),
        "and the far host's answer went with it"
    );
}

/// THE REVIEW WATERMARK IS PER ROW, NOT PER ID. `v` reaches a remote row now, and two machines can
/// hold one id: an id-only key let a look at the LOCAL `alpha` stamp the watermark the far `alpha`
/// reads, so each row's "new since you last looked" divider came from the other's last look.
#[test]
fn looking_at_a_local_row_does_not_stamp_the_far_rows_watermark() {
    let (mut app, _d) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    // A LOCAL namesake, which `row_order` sorts first.
    let mut local = crate::tests::autopilot_loop_view("alpha");
    local.host = None;
    app.projects.insert(0, local);

    app.selected = 0;
    app.open_decisions();
    assert!(
        app.decisions_seen
            .contains_key(&(None, "alpha".to_string())),
        "the local row's look is recorded"
    );
    assert!(
        !app.decisions_seen
            .contains_key(&(Some("devbox".to_string()), "alpha".to_string())),
        "and the far row of the same name is untouched"
    );
}

/// TWO HOSTS WITH ONE LABEL SEND NOTHING — INCLUDING `s`, which carries prose a human typed.
///
/// `plan_send` routes a remote target straight to `deliver_remote`, BEFORE every local gate, so
/// that verb never passes through `remote_target`: the first cut of this guard fixed one of five
/// label consumers while its decision entry claimed the verb was safe. `host_by_label` is now the
/// ONE resolver, and this test drives the pause path AND the send path. `RemoteHost::display` is the match key and nothing stops
/// two configured hosts sharing a label, so resolving with `find` sent every verb aimed at the
/// SECOND host's rows to the FIRST — and `d` on a remote row is `session --remove --yes` over
/// there, so the collision closed a session on a machine the human never pointed at. `DESIGN.md`
/// states the hazard and nothing enforced it. Found by a repo-wide review.
#[test]
fn a_duplicate_host_label_refuses_the_verb_instead_of_guessing() {
    let (mut app, d) = remote_app();
    let twin = RemoteHost {
        // A DIFFERENT MACHINE, the SAME label.
        ssh: "other.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(d.path()),
    };
    let first = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(d.path()),
    };
    app.remote = RemoteFleet::idle_for_test(vec![first.clone(), twin]);
    app.remote
        .seed_for_test(&first.ssh, "/r/registry.json", vec![summary()]);
    let log = d.path().join("sent.log");
    let before = std::fs::read_to_string(&log).unwrap_or_default();

    app.pause_session();
    assert!(
        app.status.contains("labelled") && app.status.contains("devbox"),
        "the refusal names the collision and what to do: {:?}",
        app.status
    );

    assert_eq!(
        std::fs::read_to_string(&log).unwrap_or_default(),
        before,
        "and NOTHING crossed the wire — no machine is guessed"
    );
}

/// AND `s` REFUSES IT TOO, which is the consumer that matters most: it carries prose a human
/// typed, and `plan_send` routes a remote target to `deliver_remote` BEFORE every local gate, so
/// it never passes through `remote_target`. The first cut of this guard fixed one of five label
/// consumers while its decision entry claimed the verb was safe — worse than the bug, because the
/// next reader trusts the entry. Found by review.
#[test]
fn a_duplicate_host_label_refuses_the_composer_too() {
    let (mut app, d) = remote_app();
    press_s(&mut app);
    assert!(
        matches!(app.mode, UiMode::Sending { .. }),
        "the composer opens on a single-labelled host: {:?}",
        app.mode
    );
    // THE COLLISION APPEARS WHILE THE DRAFT IS BEING TYPED — `hosts` is hand-edited and the poll
    // re-reads it, so this is the ordinary way a human meets it.
    let twin = RemoteHost {
        ssh: "other.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(d.path()),
    };
    let first = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: stub_ssh(d.path()),
    };
    app.remote = RemoteFleet::idle_for_test(vec![first.clone(), twin]);
    app.remote
        .seed_for_test(&first.ssh, "/r/registry.json", vec![summary()]);
    let log = d.path().join("sent.log");
    let before = std::fs::read_to_string(&log).unwrap_or_default();

    crate::keys::handle_key(
        &mut app,
        crossterm::event::KeyCode::Char('h'),
        crossterm::event::KeyModifiers::NONE,
    );
    crate::keys::handle_key(
        &mut app,
        crossterm::event::KeyCode::Enter,
        crossterm::event::KeyModifiers::NONE,
    );
    assert!(
        app.status.contains("labelled"),
        "`s` must refuse the collision rather than type into the first host: {:?}",
        app.status
    );
    assert_eq!(
        std::fs::read_to_string(&log).unwrap_or_default(),
        before,
        "and the prose never crossed the wire"
    );
}

/// A WHEEL TICK BETWEEN TWO SAME-ID ROWS IN ONE LANE CHANGED THE SELECTION. `board_wheel_column`
/// answers `event_dispatch`'s "stop coalescing?" question, and keying that answer on the id alone
/// said `false` while the card-specific chips had in fact changed.
#[test]
fn a_board_wheel_between_two_same_id_rows_reports_the_selection_changed() {
    let local = crate::tests::agent_loop_view("alpha");
    let mut remote = crate::tests::agent_loop_view("alpha");
    remote.host = Some("devbox".into());
    let mut app = crate::tests::app_with(vec![local, remote], UiMode::Board);

    assert_eq!(
        app.selected_view().and_then(|v| v.host.clone()),
        None,
        "the local namesake must be selected first"
    );
    let changed = app.board_wheel_column(crate::mode::BoardColumn::Pending, true);
    assert_eq!(
        app.selected_view().and_then(|v| v.host.clone()),
        Some("devbox".into()),
        "the tick must land on the remote namesake"
    );
    assert!(
        changed,
        "a tick onto another machine's row of the same id must report a changed selection"
    );
}

/// GATE: `submit_create` with a far Host returns before every LOCAL path — no `canonicalize`, no
/// "create this directory?" offer — because this machine's disk says nothing about that path.
#[test]
fn a_create_aimed_at_a_far_host_never_resolves_its_path_here() {
    let (mut app, _d) = remote_app();
    app.begin_create();
    if let UiMode::Creating(form) = &mut app.mode {
        form.dir = crate::input::Field::from("/no/such/path/on/this/laptop".to_string());
    }
    app.submit_create();
    assert!(
        !matches!(app.mode, UiMode::ConfirmCreateDir { .. }),
        "a far path must never be offered for a LOCAL mkdir: {:?}",
        app.mode
    );
}

/// A PANE TOO LARGE TO READ SAYS SO. It used to read as a host that never answered ("loading"), or
/// to keep drawing the text from before it outgrew the bound as if it were live.
#[test]
fn a_remote_pane_too_large_to_read_says_so_over_its_older_text() {
    let (app, _d) = remote_app();
    let host = app.remote.hosts()[0].clone();
    let session = agent_manager::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));
    app.remote
        .seed_preview_for_test(&host.ssh, &session, "● an older screen");
    app.remote
        .seed_preview_too_large_for_test(&host.ssh, &session);

    let screen = draw(&app);
    assert!(
        screen.contains("too large to read"),
        "the reason is on screen: {screen}"
    );
    assert!(
        !screen.contains("an older screen") && !screen.contains("loading from the host"),
        "neither the stale text nor a load that never comes: {screen}"
    );
}

/// `g` ON A REMOTE ROW OPENS ON THE FAR GOAL. It used to open empty, so editing a far session's
/// direction meant retyping it blind.
#[test]
fn g_on_a_remote_row_opens_on_the_goal_that_host_holds() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    far_steering(
        dir.path(),
        "ship the importer\nkeep CI green",
        "never push to main",
    );
    app.begin_goal_edit();
    let UiMode::EditingGoal { input, host, .. } = &app.mode else {
        panic!("g must open the goal field: {:?}", app.mode);
    };
    assert_eq!(host.as_deref(), Some("devbox"));
    assert_eq!(input.text(), "ship the importer\nkeep CI green");
    assert!(
        sent_argv(dir.path()).contains("'--steering'"),
        "the goal is READ from the host: {}",
        sent_argv(dir.path())
    );
    let screen = draw(&app);
    assert!(
        screen.contains("ship the importer"),
        "drawn in the field: {screen}"
    );
}

/// `i` ON A REMOTE ROW opens on the far directive, saves through `--directive` and rescinds
/// through `--rescind-directive`, naming the host on the overlay and in the status.
#[test]
fn i_on_a_remote_row_edits_the_directive_that_host_holds() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    far_steering(dir.path(), "ship it", "never push to main");
    app.begin_directive_edit();
    let UiMode::EditingDirective { input, host, .. } = &app.mode else {
        panic!("i must open the directive field: {:?}", app.mode);
    };
    assert_eq!(host.as_deref(), Some("devbox"));
    assert_eq!(input.text(), "never push to main");
    let screen = draw(&app);
    assert!(
        screen.contains("Directive") && screen.contains("devbox"),
        "the overlay names the host: {screen}"
    );
    assert!(
        screen.contains("sends the directive to that host"),
        "{screen}"
    );

    if let UiMode::EditingDirective { input, .. } = &mut app.mode {
        input.insert_str(" or tag releases");
    }
    app.submit_directive_edit();
    let sent = sent_writes(dir.path());
    assert!(
        sent.contains("'--directive' 'never push to main or tag releases'"),
        "the edited directive is delegated: {sent:?}"
    );
    // DISPATCHED, so the receipt is the FAR HOST'S own words arriving through the drain — not a
    // sentence composed here, which would have reported a write that had not run yet and said the
    // same thing the far host says anyway.
    assert!(app.status.contains("sending to"), "{:?}", app.status);
    app.drain_sent_writes();
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "{:?}",
        app.status
    );

    app.begin_directive_edit();
    app.rescind_directive_from_field();
    assert!(
        sent_writes(dir.path()).contains("'--rescind-directive'"),
        "{}",
        sent_writes(dir.path())
    );
    app.drain_sent_writes();
    assert!(
        app.status.starts_with(DELEGATED_WITH_HOST),
        "{:?}",
        app.status
    );
}

/// AN EMPTY SAVE OF A FAR DIRECTIVE SENDS NOTHING, as locally: clearing is `^X^R`, never a blank
/// write, and `--directive` refuses empty text anyway.
#[test]
fn an_empty_far_directive_save_sends_nothing() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    app.begin_directive_edit();
    app.submit_directive_edit();
    assert!(
        sent_writes(dir.path()).is_empty(),
        "{}",
        sent_writes(dir.path())
    );
    assert!(
        app.status.contains("directive kept on devbox"),
        "{:?}",
        app.status
    );
}

/// `^X^E` ON A FAR DIRECTIVE returns the edit to the field, whose submit delegates it; nothing is
/// written to a path on this machine.
#[test]
fn an_editor_save_of_a_far_directive_is_delegated() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    app.begin_directive_edit();
    app.escalate_directive_edit();
    let req = app
        .pending_directive_edit
        .take()
        .expect("an editor request");
    assert_eq!(req.host.as_deref(), Some("devbox"));
    crate::finish_pending_directive_edit(&mut app, req, Ok(Some("composed in vim".into())));
    assert!(
        sent_writes(dir.path()).contains("'--directive' 'composed in vim'"),
        "{}",
        sent_writes(dir.path())
    );
}

/// A FAR ANSWER IS ANOTHER MACHINE'S TEXT drawn on this terminal: control bytes other than a
/// newline are removed, and an answer that is not a steering document reads as nothing.
#[test]
fn a_far_steering_answer_is_cleaned_and_checked() {
    let doc = serde_json::json!({
        "command": "session", "verb": "steering", "id": "alpha", "state": "done",
        "changed": false, "detail": "read",
        "steering": { "goal": "line one\n\u{1b}[31mred\u{7}", "directive": "o\u{202e}k" },
    })
    .to_string();
    let s = crate::app::remote_ops::parse_remote_steering(&doc).expect("a steering document");
    assert_eq!(s.goal, "line one\n[31mred");
    assert_eq!(s.directive, "ok");
    assert!(crate::app::remote_ops::parse_remote_steering(r#"{"command":"session"}"#).is_none());
    assert!(crate::app::remote_ops::parse_remote_steering("not json").is_none());
}

/// AN UNEDITED ENTER ON A FAR GOAL SENDS NO `--goal`, and a TAB in that goal survives the read:
/// dropping it made the seeded text differ from the file, so the unedited save rewrote the far
/// goal without its tabs. Found by review.
#[test]
fn an_unedited_far_goal_with_tabs_is_not_rewritten() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    far_steering(dir.path(), "steps:\n\t1. import\n\t2. verify", "");
    app.begin_goal_edit();
    let UiMode::EditingGoal { input, .. } = &app.mode else {
        panic!("{:?}", app.mode);
    };
    assert_eq!(input.text(), "steps:\n\t1. import\n\t2. verify");
    app.submit_goal_edit();
    assert!(
        sent_writes(dir.path()).is_empty(),
        "{}",
        sent_writes(dir.path())
    );
    app.drain_sent_writes();
    assert!(
        app.status.contains("goal unchanged on devbox"),
        "{:?}",
        app.status
    );
}

/// A FAILED READ STILL OPENS THE FIELD, EMPTY, and says why: an older far pmtui has no
/// `--steering`, and refusing would take away the goal edit it already supported.
#[test]
fn a_far_goal_that_cannot_be_read_opens_empty_and_says_so() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    std::fs::write(dir.path().join("steering.json"), "unknown argument").unwrap();
    app.begin_goal_edit();
    let UiMode::EditingGoal { input, host, .. } = &app.mode else {
        panic!("{:?}", app.mode);
    };
    assert_eq!(host.as_deref(), Some("devbox"));
    assert!(input.text().is_empty());
    assert!(app.status.contains("could not show it"), "{:?}", app.status);
}

/// `r` ON A REMOTE ROW ASKS THAT HOST TO START ITS PMD: a driven row's relaunch is pmd's, and the
/// far side refuses before ending the pane when none runs.
#[test]
fn a_remote_restart_asks_that_host_to_start_its_pmd() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    app.restart_agent(&(Some("devbox".into()), "alpha".into()));
    let sent = sent_writes(dir.path());
    assert!(sent.contains("'--restart' '--start-pmd'"), "{sent:?}");

    // A STANDARD row's restart needs no pmd, so it sends no flag an older host would refuse.
    let (mut std_app, std_dir) = remote_app();
    std_app.projects[0].tier = Some(agent_manager::state::Tier::Standard);
    std_app.restart_agent(&(Some("devbox".into()), "alpha".into()));
    let plain = sent_writes(std_dir.path());
    assert!(
        plain.contains("'--restart'") && !plain.contains("--start-pmd"),
        "{plain:?}"
    );
}

/// AN OLDER FAR PMTUI REFUSES `--start-pmd` as a usage error. The verb is sent once more without
/// it, so `m` and `r` still work there, and the status says the host could not start its pmd.
#[test]
fn an_older_far_host_gets_the_verb_again_without_start_pmd() {
    let (mut app, dir) = remote_app();
    let path = dir.path().join("ssh-old");
    let log = dir.path().join("old.log");
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{log}'\ncase \"$*\" in\n*--start-pmd*)\nprintf '%s\\n' '{{\"command\":\"session\",\"verb\":\"session\",\"id\":\"\",\"state\":\"usage_error\",\"changed\":false,\"detail\":\"unknown argument --start-pmd\"}}'\nexit 2\n;;\n*)\nprintf '%s\\n' '{{\"command\":\"session\",\"verb\":\"restart\",\"id\":\"alpha\",\"state\":\"done\",\"changed\":true,\"detail\":\"alpha: restarted\"}}'\n;;\nesac\n",
            log = log.display()
        ),
    )
    .unwrap();
    crate::tests::make_executable(&path);
    let host = RemoteHost {
        ssh: "devbox.invalid".into(),
        label: Some("devbox".into()),
        socket: "pmd".into(),
        bin: "pmtui".into(),
        ssh_bin: path.display().to_string(),
    };
    app.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    app.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![summary()]);
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    app.restart_agent(&(Some("devbox".into()), "alpha".into()));
    app.drain_sent_writes();
    let sent = std::fs::read_to_string(&log).unwrap();
    assert_eq!(sent.lines().count(), 2, "{sent}");
    assert!(
        !sent.lines().nth(1).unwrap().contains("--start-pmd"),
        "{sent}"
    );
    assert!(
        app.status.contains("restarted") && app.status.contains("could not start its pmd"),
        "{:?}",
        app.status
    );
}

/// A FAR STEERING READ THAT CANNOT RUN, or that answers more than the bound, opens the field
/// empty with the reason on the status line.
#[test]
fn a_far_steering_read_that_fails_or_floods_opens_the_field_empty() {
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    app.projects[0].mode = Mode::AgentLoop;
    std::fs::write(dir.path().join("steering.json"), "x".repeat(300 * 1024)).unwrap();
    app.begin_goal_edit();
    assert!(app.status.contains("could not show it"), "{:?}", app.status);

    let (mut gone, _d) = remote_app();
    gone.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    gone.projects[0].mode = Mode::AgentLoop;
    let mut host = gone.remote.hosts()[0].clone();
    host.ssh_bin = "/nonexistent/ssh".into();
    gone.remote = RemoteFleet::idle_for_test(vec![host.clone()]);
    gone.remote
        .seed_for_test(&host.ssh, "/r/registry.json", vec![summary()]);
    gone.begin_directive_edit();
    assert!(
        gone.status.contains("could not read it on devbox"),
        "{:?}",
        gone.status
    );
    let UiMode::EditingDirective { input, .. } = &gone.mode else {
        panic!("{:?}", gone.mode);
    };
    assert!(input.text().is_empty());
    assert!(
        gone.fetch_remote_steering(&(None, "alpha".into()))
            .is_none()
    );
}

/// THE THREE KEYS A PERSON FEELS NO LONGER WAIT FOR SSH. `p`, `Enter` on a paused row and `m` out
/// of autopilot each ran inline, so a keypress aimed at a slow host stalled the whole dashboard for
/// up to `ConnectTimeout` — measured at 40 s on a real far host, with `Esc` taking effect 40.2 s
/// after `Enter`.
///
/// IT DRIVES THE REAL ENTRY POINTS, not `dispatch_for_id`. Calling the dispatcher directly tests the
/// dispatcher, which was already converted — a first version of this test passed with `--pause` put
/// back on the inline path. With the writes HELD, an inline verb runs its ssh inside the keypress
/// and reaches the wire; a dispatched one cannot, and that is the difference a person feels.
#[test]
fn pause_resume_and_the_dial_dispatch_rather_than_blocking() {
    // `p` on a running far row.
    let (mut app, dir) = remote_app();
    let held = super::schedule::hold_writes(&mut app);
    app.pause_session();
    assert_eq!(
        sent_writes(dir.path()).lines().count(),
        0,
        "p returned before the ssh ran: {}",
        app.status
    );
    super::schedule::let_writes_answer(&held);
    app.drain_sent_writes();
    assert_eq!(
        sent_writes(dir.path()).lines().count(),
        1,
        "and then it ran"
    );

    // `m` out of autopilot, which needs no goal and so acts at once.
    let (mut app, dir) = remote_app();
    app.projects[0].tier = Some(agent_manager::state::Tier::Autopilot);
    let held = super::schedule::hold_writes(&mut app);
    app.cycle_tier();
    assert_eq!(
        sent_writes(dir.path()).lines().count(),
        0,
        "m returned before the ssh ran: {}",
        app.status
    );
    super::schedule::let_writes_answer(&held);
    app.drain_sent_writes();
    assert_eq!(sent_writes(dir.path()).lines().count(), 1);
}

/// A CONFIRMATION THAT CAPTURED NO TOKEN MUST REFUSE, whatever the cached listing says.
///
/// `remote_instance_id`'s own doc states the rule — "`None` IS A REAL ANSWER and never a reason to
/// proceed unguarded ... The guarded verb refuses in both cases rather than acting on a row it
/// cannot identify" — and the code did not keep it: `lifecycle.rs` refused only when
/// `row_carries_an_instance` said the row has one NOW, read from the board's snapshot. A far host
/// that publishes no `instance_id` therefore removed UNGUARDED, and `pmtui-codex` drove the
/// consequence on 2026-12-31 against a real target registry: with a fresh tokenized `alpha` owning
/// the address and the captured token absent, the REPLACEMENT was removed and `remaining=0`.
///
/// The snapshot cannot answer this question. It is a cache, so "the row carries no token" is also
/// what it says about a row whose replacement it has not polled yet.
/// → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
#[test]
fn a_removal_that_captured_no_instance_sends_nothing() {
    let (mut app, _d) = remote_app();
    // A SNAPSHOT THAT SAYS "no token", which is what an older far host publishes AND what a current
    // one looks like until the replacement is polled. The guard may not tell those apart.
    let mut tokenless = summary();
    tokenless.instance_id = None;
    app.remote
        .seed_for_test("devbox.invalid", "/r/registry.json", vec![tokenless]);
    assert!(
        !app.row_carries_an_instance(&(Some("devbox".into()), "alpha".into())),
        "the snapshot must say tokenless, or this tests the guarded path instead"
    );

    // The confirmation captured NOTHING.
    app.remove_project(&(Some("devbox".into()), "alpha".into()), "pm-alpha-1", None);

    // BEFORE THE DRAIN. `drain_sent_writes` REMOVES each finished slot, so asking this after one
    // is vacuous — the map is empty either way. That is the same shape of mistake as asserting the
    // absence of a delegation against a status prefix.
    assert!(
        nothing_in_flight(&app),
        "an unidentifiable row must not be removed over ssh: {}",
        app.status
    );
    assert!(
        app.status.contains("without an instance id"),
        "and the refusal says why: {}",
        app.status
    );
}

/// A REMOVAL RETIRES THE DRAFT IT WAS DISPATCHED WITH, not whatever sits at that address when the
/// answer lands. `RowKey` is an ADDRESS, and a replacement session takes the same one: `pmtui-codex`
/// installed a new `alpha` at the same address while a removal was out, typed prose into ITS
/// composer, and the drain deleted that prose on A's success.
///
/// The text is what tells them apart, exactly as it does for the message composer and the Scheduler
/// form — a tag alone cannot, because the slot's tag belongs to A either way.
/// → `docs/decisions.md`, "a removal retires the draft it was sent with".
#[test]
fn a_removal_does_not_retire_a_draft_typed_after_it_was_sent() {
    let (mut app, dir) = remote_app();
    seed_local_namesake(&mut app, &dir, "alpha");
    let key = (Some("devbox".to_string()), "alpha".to_string());
    app.message_drafts
        .insert(key.clone(), crate::tests::msg_buf("A's prose"));

    app.remove_project(&key, "pm-alpha-1", Some(INSTANCE));

    // The replacement arrives and the human types for IT, at the same address.
    app.message_drafts
        .insert(key.clone(), crate::tests::msg_buf("B's prose, typed after"));

    app.drain_sent_writes();

    let kept = app.message_drafts.get(&key).map(|buf| buf.text());
    assert_eq!(
        kept.as_deref(),
        Some("B's prose, typed after"),
        "the replacement's prose was deleted by A's removal: {:?}",
        app.status
    );
}

/// AN IMMEDIATELY REFUSED ANSWER KEEPS THE PROSE A HUMAN TYPED. `submit_answer` closes the overlay
/// before the write goes out, and the remote arm ignores the `Delegation` — so when the per-session
/// gate refuses (another write for that far session is already out), the typed answer went nowhere
/// and the overlay was gone with it. `pmtui-codex` drove it on 2026-12-31: held a rename, typed an
/// answer, pressed Enter, and got `UiMode::Normal` with no `--answer` across the wire.
///
/// A refusal wrote nothing, so the human must be able to press Enter again on the same stop.
#[test]
fn an_answer_refused_by_the_gate_keeps_its_overlay_and_text() {
    let (mut app, _d) = needy_app();
    let held = super::schedule::hold_writes(&mut app);
    // Occupy the far session's single write slot, exactly as any other verb would.
    app.dispatch_for_id(
        &(Some("devbox".into()), "alpha".into()),
        &["--rename", "held"],
    );

    press_s(&mut app);
    if let UiMode::Answering { input, .. } = &mut app.mode {
        for c in "do the second thing".chars() {
            input.insert(c);
        }
    }
    app.submit_answer();

    match &app.mode {
        UiMode::Answering { input, .. } => assert_eq!(
            input.as_str(),
            "do the second thing",
            "the overlay kept the wrong text"
        ),
        other => panic!(
            "a refused answer threw away what was typed: {other:?} — {}",
            app.status
        ),
    }
    super::schedule::let_writes_answer(&held);
}

/// ONE FAR SESSION SERIALIZES ACROSS BOTH REGISTRIES. `sending_messages` and `sending_writes` are
/// separate maps, so each gate saw only half the traffic: `pmtui-codex` accepted a message AND a
/// fork on one session on 2026-12-31, and recorded the fork reaching the host FIRST. That is the
/// hazard "an inline verb must not overtake a dispatched one" was written about, which outlived the
/// deletion of the inline path — a map boundary is not a resource boundary.
/// → `docs/decisions.md`, "one far session serializes across both registries".
#[test]
fn a_verb_is_refused_while_a_message_to_the_same_far_session_is_out() {
    let (mut app, _d) = remote_app();
    let held = super::schedule::hold_writes(&mut app);
    let key = (Some("devbox".to_string()), "alpha".to_string());
    let target = crate::send::SendTarget {
        instance: Some(INSTANCE.to_string()),
        id: "alpha".into(),
        host: Some("devbox".into()),
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    app.deliver_remote(&target, "a turn for the agent")
        .expect("the message dispatches")
        .expect("a remote target");

    let verdict = app.dispatch_for_id(&key, &["--fork"]);

    assert_eq!(
        verdict,
        crate::app::Delegation::Refused,
        "a fork overtook a message to the same session: {}",
        app.status
    );
    assert!(
        app.status.contains("was not sent"),
        "and it says so: {}",
        app.status
    );
    super::schedule::let_writes_answer(&held);
}

/// AND THE OTHER DIRECTION: a message is refused while a VERB is out for the same far session. Both
/// halves are needed, because either gate alone leaves the ordering hazard open in one direction.
/// → `docs/decisions.md`, "one far session serializes across both registries".
#[test]
fn a_message_is_refused_while_a_verb_on_the_same_far_session_is_out() {
    let (mut app, _d) = remote_app();
    let held = super::schedule::hold_writes(&mut app);
    let key = (Some("devbox".to_string()), "alpha".to_string());
    assert_eq!(
        app.dispatch_for_id(&key, &["--rename", "held"]),
        crate::app::Delegation::Dispatched,
        "{}",
        app.status
    );

    let target = crate::send::SendTarget {
        instance: Some(INSTANCE.to_string()),
        id: "alpha".into(),
        host: Some("devbox".into()),
        root: std::path::PathBuf::from("/w/alpha"),
        session: "pm-alpha-1".into(),
        agent_loop: true,
        driven: false,
        in_chat: false,
        engine: None,
    };
    let refused = app.deliver_remote(&target, "a turn for the agent");

    assert!(
        refused.is_err(),
        "a message overtook a verb on the same session: {:?}",
        refused.map(|d| format!("{d:?}"))
    );
    let why = format!("{:#}", refused.unwrap_err());
    assert!(
        why.contains("was not sent") && why.contains("draft is kept"),
        "and it says the draft survives: {why}"
    );
    super::schedule::let_writes_answer(&held);
}

/// A FINISHED FAR JOB'S TRANSCRIPT IS ON ITS OWN HOST, AND THE PANEL NOW FETCHES IT.
///
/// This said "the job is over — its result is on its parent's receipt" and drew nothing, which is
/// two failures at once: it sends a human to a file on another machine, and a SCHEDULED job has no
/// parent to have a receipt. Reported as "when i view the schedule output, i cannot see anything if
/// i am not in the host".
/// → `docs/decisions.md`, "a far job's transcript is fetched when a human looks at it".
#[test]
fn a_finished_far_jobs_transcript_is_drawn_from_its_own_host() {
    let (mut app, _d) = remote_app();
    let host = app.remote.hosts()[0].clone();
    let session = agent_manager::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));
    app.projects[0].job = true;
    // The job ended, so its far pane is gone — which is the ONLY state that asks for a transcript.
    app.remote.seed_pane_gone_for_test(&host.ssh, &session);
    app.remote.seed_job_log_for_test(
        &host.ssh,
        "alpha",
        "\u{25cf} swept the overnight failures\n\u{25cf} 3 were the same flake",
    );

    let screen = draw(&app);
    assert!(
        screen.contains("swept the overnight failures"),
        "the far host's own transcript is what the panel draws: {screen}"
    );
    assert!(
        !screen.contains("parent's receipt"),
        "and it no longer points at a file on another machine: {screen}"
    );
    // THE SAME WORD AS A LOCAL JOB, because it is the same transcript.
    assert!(
        screen.contains("\u{b7} job "),
        "titled as the job it is: {screen}"
    );
}

/// ANSWERED-WITH-NOTHING IS NOT STILL-LOADING. A job that really did report nothing would
/// otherwise sit on "loading" for as long as the row stayed selected — the same defect
/// `a_remote_row_whose_far_tmux_refused_the_pane_says_so_rather_than_loading_forever` fixed one
/// surface over.
#[test]
fn a_far_job_that_reported_nothing_says_so_rather_than_loading_forever() {
    let (mut app, _d) = remote_app();
    let host = app.remote.hosts()[0].clone();
    let session = agent_manager::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));
    app.projects[0].job = true;
    app.remote.seed_pane_gone_for_test(&host.ssh, &session);
    // The host answered, and there is no transcript.
    app.remote.seed_job_log_for_test(&host.ssh, "alpha", "");

    let screen = draw(&app);
    assert!(
        screen.contains("reported nothing"),
        "the host answered, and the panel says what it answered: {screen}"
    );
    assert!(
        !screen.contains("loading the job's transcript"),
        "nothing is loading once the answer is in: {screen}"
    );
}

/// THE FETCH COSTS ONE ssh ROUND TRIP PER FINISHED JOB SOMEBODY LOOKS AT, and that is the whole
/// reason it is affordable. A far job whose pane is STILL THERE is already showing the same bytes
/// through its capture, so asking its host for a transcript would buy nothing and spend a process
/// on that machine every time the row was drawn.
///
/// THIS ONE PASSES WITH THE FIX REVERTED, and says so rather than implying otherwise: it asserts a
/// negative about a path the old code did not have. It is here to pin the cost guarantee FORWARD —
/// a later change that fetches eagerly, or on a row whose pane is alive, breaks it — not to pin the
/// fix. The two tests above are the ones that fail without it.
#[test]
fn a_far_job_with_a_live_pane_is_never_asked_for_its_transcript() {
    let (mut app, _d) = remote_app();
    let host = app.remote.hosts()[0].clone();
    let session = agent_manager::tmux::session_name("alpha", std::path::Path::new("/w/alpha"));
    app.projects[0].job = true;
    // A capture that landed, and NO `seed_pane_gone_for_test`: the job is still running.
    app.remote
        .seed_preview_for_test(&host.ssh, &session, "\u{25cf} still working on it");

    let screen = draw(&app);
    assert!(
        screen.contains("still working on it"),
        "a live far job draws its capture, as it always did: {screen}"
    );
    assert!(
        !app.remote.job_log_asked_for_test(&host.ssh, "alpha"),
        "and its host was never asked for a transcript it does not need: {screen}"
    );
}
