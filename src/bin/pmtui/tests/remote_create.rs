//! `n` on another host: the form picks the machine, and that machine's pmtui makes the row.

use super::remote_gates::remote_app;
use crate::mode::UiMode;

/// A far host that records each argv and answers a well-formed `--create` document. Its own stub,
/// because `remote_gates`' echoes the argv into `detail`, and a JSON spec's quotes break that.
fn creating_host(app: &mut crate::app::App, dir: &std::path::Path) {
    let path = dir.join("ssh-create");
    let log = dir.join("sent.log");
    let doc = r#"{"command":"session","verb":"create","id":"proj","state":"done","changed":true,"detail":"created proj in /srv/far/proj; no pmd is running on this host, so nothing drives it yet"}"#;
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nprintf '%s\\n' '{doc}'\n",
            log.display()
        ),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    app.remote = agent_manager::remote::fleet::RemoteFleet::idle_for_test(vec![
        agent_manager::remote::RemoteHost {
            ssh: "devbox.invalid".into(),
            label: Some("devbox".into()),
            socket: "pmd".into(),
            bin: "pmtui".into(),
            ssh_bin: path.display().to_string(),
        },
    ]);
    app.remote.seed_for_test(
        "devbox.invalid",
        "/r/registry.json",
        vec![super::remote_gates::summary()],
    );
}

fn sent(dir: &std::path::Path) -> String {
    std::fs::read_to_string(dir.join("sent.log")).unwrap_or_default()
}

/// A FAR ROW SELECTED MEANS A FAR CREATE, in that row's folder over there. This machine's working
/// directory names nothing on the other host.
#[test]
fn n_on_a_far_row_opens_the_form_on_that_host_in_its_folder() {
    let (mut app, _d) = remote_app();
    app.begin_create();
    let UiMode::Creating(form) = &app.mode else {
        panic!("the form did not open: {:?}", app.status)
    };
    assert_eq!(form.hosts, vec!["devbox".to_string()]);
    assert_eq!(form.host.as_deref(), Some("devbox"));
    let far_root = app.remote.snapshot("devbox.invalid").sessions[0]
        .root
        .clone();
    assert_eq!(form.dir.as_str(), far_root, "the far row's own folder");
    let screen = super::remote_gates::draw(&app);
    assert!(
        screen.contains("< devbox >"),
        "the Host row says where: {screen}"
    );
}

/// A dashboard with NO hosts draws the form it always did: no Host row, and a local create.
#[test]
fn with_no_hosts_the_form_has_no_host_row() {
    let mut app = super::app_with(vec![], UiMode::Normal);
    app.begin_create();
    let UiMode::Creating(form) = &app.mode else {
        panic!("the form did not open")
    };
    assert!(form.hosts.is_empty() && form.host.is_none());
    assert!(!form.shows_field(crate::create_form::CreateForm::HOST));
}

/// The Host steps over this machine and every configured host, wrapping both ways.
#[test]
fn the_host_row_cycles_through_this_machine_and_each_host() {
    let mut form = crate::create_form::CreateForm::new();
    form.hosts = vec!["a".into(), "b".into()];
    form.cycle_host(true);
    assert_eq!(form.host.as_deref(), Some("a"));
    form.cycle_host(true);
    assert_eq!(form.host.as_deref(), Some("b"));
    form.cycle_host(true);
    assert_eq!(form.host, None, "wraps back to this machine");
    form.cycle_host(false);
    assert_eq!(form.host.as_deref(), Some("b"), "and backwards");
}

/// THE FAR HOST MAKES THE ROW. One `--create` crosses with the form as its spec and NO `--id`,
/// and nothing is written to this machine's registry.
#[test]
fn a_far_create_is_delegated_and_writes_nothing_here() {
    let (mut app, dir) = remote_app();
    creating_host(&mut app, dir.path());
    app.begin_create();
    if let UiMode::Creating(form) = &mut app.mode {
        form.dir = crate::input::Field::from("/srv/far/proj".to_string());
        form.name = crate::input::Field::from("Far Work".to_string());
    }
    let before = std::fs::read_to_string(&app.registry_path).unwrap_or_default();
    app.submit_create();
    let log = sent(dir.path());
    let line = log
        .lines()
        .find(|l| l.contains("'--create'"))
        .unwrap_or_else(|| panic!("no --create crossed: {log:?}"));
    assert!(
        !line.contains("'--id'"),
        "a create names no session: {line}"
    );
    assert!(
        line.contains("/srv/far/proj") && line.contains("Far Work"),
        "{line}"
    );
    assert_eq!(
        std::fs::read_to_string(&app.registry_path).unwrap_or_default(),
        before,
        "this machine's registry must not change"
    );
    assert!(app.status.starts_with("devbox:"), "{:?}", app.status);
    assert!(
        !matches!(app.mode, UiMode::Creating(_)),
        "a success closes the form"
    );
}

/// A FAR REFUSAL KEEPS THE FORM, as a local one does, so a wrong far path is one edit from fixed.
#[test]
fn a_far_refusal_keeps_the_form_open() {
    let (mut app, _dir) = remote_app();
    let busy = super::remote_gates::stub_ssh_refusing(_dir.path());
    app.remote = agent_manager::remote::fleet::RemoteFleet::idle_for_test(vec![
        agent_manager::remote::RemoteHost {
            ssh: "devbox.invalid".into(),
            label: Some("devbox".into()),
            socket: "pmd".into(),
            bin: "pmtui".into(),
            ssh_bin: busy,
        },
    ]);
    app.remote.seed_for_test(
        "devbox.invalid",
        "/r/registry.json",
        vec![super::remote_gates::summary()],
    );
    app.begin_create();
    if let UiMode::Creating(form) = &mut app.mode {
        form.dir = crate::input::Field::from("/srv/far/proj".to_string());
    }
    app.submit_create();
    let UiMode::Creating(form) = &app.mode else {
        panic!("a refusal must keep the form: {:?}", app.status)
    };
    assert_eq!(
        form.dir.as_str(),
        "/srv/far/proj",
        "with every field intact"
    );
    assert!(app.status.starts_with("devbox:"), "{:?}", app.status);
}
