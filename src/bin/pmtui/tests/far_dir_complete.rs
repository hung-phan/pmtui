//! `n` on another host completes the Directory row from THAT host's disk, asked off the keystroke
//! path through `pmtui session --complete-dir`.

use super::remote_create::answering_host;
use super::remote_gates::remote_app;
use crate::app::remote_ops::parse_far_completion;
use crate::create_form::CreateForm;
use crate::mode::UiMode;
use crate::path_complete::DirCompletion;

const ANSWER: &str = r#"{"command":"session","verb":"complete_dir","id":"","state":"done","changed":false,"detail":"1 directory","completion":{"tail":"jects/","options":["projects"],"base":"/srv/far"}}"#;

fn far_form() -> CreateForm {
    let mut form = CreateForm::new();
    form.hosts = vec!["devbox".into()];
    form.host = Some("devbox".into());
    form.field = CreateForm::DIRECTORY;
    form.dir = crate::input::Field::from("/srv/far/pro");
    form.dir.end();
    form.refresh_dir_completion();
    form
}

fn completion(tail: &str) -> DirCompletion {
    DirCompletion {
        tail: Some(tail.into()),
        options: vec!["projects".into()],
        base: "/srv/far".into(),
    }
}

/// Run the tend loop until the in-flight ask has answered, as the frames would.
fn settle(app: &mut crate::app::App) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    app.tend_far_dir_completion();
    while app.far_dir_completion.is_some() {
        assert!(
            std::time::Instant::now() < deadline,
            "the far ask never answered"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
        app.tend_far_dir_completion();
    }
}

#[test]
fn a_far_answer_is_taken_only_for_the_host_and_text_it_was_asked_for() {
    let mut form = far_form();
    assert_eq!(
        form.far_completion_wanted(),
        Some(("devbox", "/srv/far/pro"))
    );
    assert!(!form.apply_far_completion("devbox", "/srv/far/p", completion("rojects/")));
    assert!(!form.apply_far_completion("other", "/srv/far/pro", completion("jects/")));
    assert_eq!(form.dir_ghost(), None);
    assert!(form.apply_far_completion("devbox", "/srv/far/pro", completion("jects/")));
    assert_eq!(form.dir_ghost(), Some("jects/"));
    assert_eq!(
        form.far_completion_wanted(),
        None,
        "answered, so not asked again"
    );
}

/// A TAIL FOR OLD TEXT IS DROPPED ON THE KEYSTROKE: appended to new text it builds a path nobody
/// typed (`/srv/far/proj` + `jects/`).
#[test]
fn typing_drops_the_far_answer_at_once_and_asks_again() {
    let mut form = far_form();
    form.apply_far_completion("devbox", "/srv/far/pro", completion("jects/"));
    form.type_char('j');
    form.refresh_dir_completion();
    assert_eq!(form.dir_ghost(), None);
    assert!(form.dir_option_paths().is_empty());
    assert_eq!(
        form.far_completion_wanted(),
        Some(("devbox", "/srv/far/proj"))
    );
    // Back to the answered text still asks: the answer went with the keystroke.
    form.backspace();
    form.refresh_dir_completion();
    assert_eq!(
        form.far_completion_wanted(),
        Some(("devbox", "/srv/far/pro"))
    );
}

#[test]
fn the_form_on_a_far_host_offers_that_hosts_directories() {
    let (mut app, dir) = remote_app();
    answering_host(&mut app, dir.path(), ANSWER, 0, &["devbox"]);
    app.mode = UiMode::Creating(far_form());
    settle(&mut app);
    let UiMode::Creating(form) = &app.mode else {
        panic!("the form closed")
    };
    assert_eq!(form.dir_ghost(), Some("jects/"));
    assert_eq!(
        form.dir_option_paths(),
        vec!["/srv/far/projects/".to_string()]
    );
    let sent = std::fs::read_to_string(dir.path().join("sent.log")).unwrap();
    assert!(sent.contains("'--complete-dir' '/srv/far/pro'"), "{sent}");
}

/// AN OLDER FAR BUILD ANSWERS exit 2 with no completion. That settles the text, so the host is
/// asked once per text and not once per frame.
#[test]
fn a_far_host_without_the_verb_is_asked_once_per_text() {
    let (mut app, dir) = remote_app();
    let old = r#"{"command":"session","verb":"session","id":"","state":"usage_error","changed":false,"detail":"unknown argument \"--complete-dir\""}"#;
    answering_host(&mut app, dir.path(), old, 2, &["devbox"]);
    app.mode = UiMode::Creating(far_form());
    settle(&mut app);
    app.tend_far_dir_completion();
    assert!(app.far_dir_completion.is_none(), "nothing more to ask");
    let UiMode::Creating(form) = &app.mode else {
        panic!("the form closed")
    };
    assert_eq!(form.dir_ghost(), None);
    let sent = std::fs::read_to_string(dir.path().join("sent.log")).unwrap();
    assert_eq!(sent.lines().count(), 1, "{sent}");
}

#[test]
fn the_reader_bounds_what_another_machine_answers() {
    assert_eq!(parse_far_completion(ANSWER), Some(completion("jects/")));
    assert_eq!(parse_far_completion("not json"), None);
    assert_eq!(
        parse_far_completion(
            r#"{"command":"message","completion":{"tail":null,"options":[],"base":"/"}}"#
        ),
        None,
        "not this surface's document"
    );
    let many: Vec<String> = (0..200).map(|i| format!("\"d{i}\"")).collect();
    let flood = format!(
        r#"{{"command":"session","completion":{{"tail":"a\u001b[2J","options":["ok","a/b","x\u0007",{}],"base":"/srv"}}}}"#,
        many.join(",")
    );
    let c = parse_far_completion(&flood).unwrap();
    assert_eq!(c.tail, None, "a control byte in the tail");
    assert_eq!(c.options[0], "ok");
    assert!(
        c.options
            .iter()
            .all(|o| !o.contains('/') && !o.contains('\u{7}'))
    );
    assert_eq!(c.options.len(), crate::path_complete::MAX_OPTIONS);
    assert_eq!(
        parse_far_completion(
            r#"{"command":"session","completion":{"tail":null,"options":[],"base":"/a\u001b"}}"#
        ),
        None,
        "a control byte in the base"
    );
}

fn waiting_ask(
    host: &str,
    text: &str,
    age: std::time::Duration,
) -> (
    crate::app::FarDirCompletion,
    std::sync::mpsc::Sender<Option<DirCompletion>>,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    let ask = crate::app::FarDirCompletion {
        host: host.into(),
        text: text.into(),
        asked: std::time::Instant::now().checked_sub(age).unwrap(),
        answer: rx,
    };
    (ask, tx)
}

/// A HUNG FAR `read_dir` MUST NOT HOLD THE ONLY SLOT FOR GOOD: past `FAR_ASK_MAX` the text is
/// settled as "no completion" and the next text can be asked.
#[test]
fn an_ask_that_never_answers_frees_the_slot_after_the_limit() {
    let (mut app, _dir) = remote_app();
    app.mode = UiMode::Creating(far_form());
    let (ask, _held) = waiting_ask("devbox", "/srv/far/pro", std::time::Duration::ZERO);
    app.far_dir_completion = Some(ask);
    app.tend_far_dir_completion();
    assert!(app.far_dir_completion.is_some(), "still inside the limit");

    let late = crate::app::remote_ops::FAR_ASK_MAX + std::time::Duration::from_secs(1);
    let (ask, _held) = waiting_ask("devbox", "/srv/far/pro", late);
    app.far_dir_completion = Some(ask);
    app.tend_far_dir_completion();
    assert!(app.far_dir_completion.is_none(), "the slot is free");
    let UiMode::Creating(form) = &app.mode else {
        panic!("the form closed")
    };
    assert_eq!(form.far_completion_wanted(), None, "that text is settled");
}

#[test]
fn a_thread_that_died_settles_its_text() {
    let (mut app, _dir) = remote_app();
    app.mode = UiMode::Creating(far_form());
    let (ask, tx) = waiting_ask("devbox", "/srv/far/pro", std::time::Duration::ZERO);
    drop(tx);
    app.far_dir_completion = Some(ask);
    app.tend_far_dir_completion();
    assert!(app.far_dir_completion.is_none());
}

#[test]
fn an_answer_after_the_form_closed_is_dropped() {
    let (mut app, _dir) = remote_app();
    let (ask, tx) = waiting_ask("devbox", "/srv/far/pro", std::time::Duration::ZERO);
    tx.send(Some(completion("jects/"))).unwrap();
    app.far_dir_completion = Some(ask);
    app.tend_far_dir_completion();
    assert!(app.far_dir_completion.is_none());
    assert!(matches!(app.mode, UiMode::Normal));
}

/// A label nothing is configured under is refused on submit; while typing it just offers nothing.
#[test]
fn an_unconfigured_host_label_asks_nothing() {
    let (mut app, _dir) = remote_app();
    let mut form = far_form();
    form.host = Some("gone".into());
    app.mode = UiMode::Creating(form);
    app.tend_far_dir_completion();
    assert!(app.far_dir_completion.is_none());
}

/// A refresh with the text unchanged (a caret move) keeps the far answer.
#[test]
fn a_refresh_on_unchanged_text_keeps_the_far_answer() {
    let mut form = far_form();
    form.apply_far_completion("devbox", "/srv/far/pro", completion("jects/"));
    form.refresh_dir_completion();
    assert_eq!(form.dir_ghost(), Some("jects/"));
}

#[test]
fn the_reader_refuses_a_malformed_or_deceptive_answer() {
    let doc = |completion: &str| format!(r#"{{"command":"session","completion":{completion}}}"#);
    assert_eq!(parse_far_completion(r#"{"command":7}"#), None);
    assert_eq!(parse_far_completion(&doc(r#"{"options":"x"}"#)), None);
    assert_eq!(
        parse_far_completion(&doc(r#"{"tail":null,"options":[],"base":"srv"}"#)),
        None,
        "a relative base"
    );
    let long = "n".repeat(256);
    let c = parse_far_completion(&doc(&format!(
        r#"{{"tail":"ject","options":["a\u202eb","z\u200bz",".","..","{long}","fine"],"base":"/srv"}}"#
    )))
    .unwrap();
    assert_eq!(c.options, vec!["fine".to_string()]);
    assert_eq!(
        c.tail.as_deref(),
        Some("ject"),
        "a tail with no separator stays"
    );
}

/// THE SCHEDULER'S FOLDER ROW IS THE SAME FAR COMPLETER. It lives beside the mode rather than in
/// it, which is how it came to be missed: with a host named, `refresh_dir_completion` suppresses
/// local completion and waits for this ask, so the row offered NOTHING on a far folder.
#[test]
fn the_schedule_form_on_a_far_host_offers_that_hosts_directories() {
    let (mut app, dir) = remote_app();
    answering_host(&mut app, dir.path(), ANSWER, 0, &["devbox"]);
    app.mode = UiMode::Schedule;
    app.begin_schedule_create();
    let open = app.schedule.form.as_mut().expect("the form opened");
    open.form.hosts = vec!["devbox".into()];
    open.form.host = Some("devbox".into());
    open.form.field = CreateForm::DIRECTORY;
    open.form.dir = crate::input::Field::from("/srv/far/pro");
    open.form.dir.end();
    open.form.refresh_dir_completion();
    settle(&mut app);
    let open = app.schedule.form.as_ref().expect("the form closed");
    assert_eq!(open.form.dir_ghost(), Some("jects/"));
    assert_eq!(
        open.form.dir_option_paths(),
        vec!["/srv/far/projects/".to_string()]
    );
    let sent = std::fs::read_to_string(dir.path().join("sent.log")).unwrap();
    assert!(sent.contains("'--complete-dir' '/srv/far/pro'"), "{sent}");
}
