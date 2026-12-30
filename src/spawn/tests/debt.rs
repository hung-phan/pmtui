//! What a broker still owes a session list: the one question pmd and `--drain` both ask.

use std::path::{Path, PathBuf};

use super::super::debt;
use super::*;
use crate::registry::Registry;
use crate::state::ProjectPaths;

/// A registry holding `rows`, written as the JSON a broker reads rather than built from structs:
/// this module's subject is what is ON DISK.
fn registry(dir: &Path, rows: &[String]) -> PathBuf {
    let path = dir.join("registry.json");
    let body = format!(r#"{{"projects":[{}]}}"#, rows.join(","));
    std::fs::write(&path, body).unwrap();
    path
}

fn row(id: &str, root: &Path, launch: Option<String>) -> String {
    let launch = launch.unwrap_or_else(|| "null".to_string());
    format!(
        r#"{{"id":"{id}","root":"{}","enabled":true,"coordinator_cmd":[],"mode":"agent_loop",
           "engine":"claude","launch":{launch}}}"#,
        root.display()
    )
}

/// A started launch of `kind` whose outcome is `outcome` — the shape the harvest acts on.
fn started(kind: &str, outcome: &str) -> String {
    format!(
        r#"{{"request_id":"{ID}","args_hash":"h","state":"started","outcome":"{outcome}",
           "kind":"{kind}"}}"#
    )
}

#[test]
fn an_empty_session_list_owes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = registry(dir.path(), &[]);

    assert_eq!(debt::outstanding(&path), None);
}

/// A LIST THAT CANNOT BE READ IS NOT AN EMPTY ONE. `App::refresh` loads it with
/// `unwrap_or_default`, so read that way a broker with running jobs looks finished.
#[test]
fn an_unreadable_session_list_is_debt() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("registry.json");
    std::fs::write(&path, "{ not json").unwrap();

    let why = debt::outstanding(&path).expect("an unreadable list is debt");
    assert!(why.contains("could not be read"), "{why}");
}

/// Every row's requests directory, then the scheduler's, which no row owns.
#[test]
fn the_directories_are_one_per_row_and_then_the_schedulers() {
    let dir = tempfile::tempdir().unwrap();
    let path = registry(
        dir.path(),
        &[
            row("alpha", dir.path(), None),
            row("beta", dir.path(), None),
        ],
    );
    let reg = Registry::load(&path).unwrap();

    let dirs = debt::request_dirs(&path, &reg);

    assert_eq!(dirs.len(), 3, "{dirs:?}");
    assert_eq!(
        dirs[0],
        requests_dir(&ProjectPaths::for_session(dir.path(), "alpha").state_dir())
    );
    assert_eq!(dirs[2], debt::scheduler_request_dir(&path));
}

/// A row whose request file retention has already removed, which the request loop cannot see.
#[test]
fn a_started_job_is_debt_with_no_request_file_left() {
    let dir = tempfile::tempdir().unwrap();
    for (outcome, owed) in [
        ("ready", true),
        ("outcome_unknown", true),
        ("needs_attention", false),
    ] {
        let launch = started("job", outcome);
        let path = registry(dir.path(), &[row("child", dir.path(), Some(launch))]);
        assert_eq!(
            debt::outstanding(&path).is_some(),
            owed,
            "a started job at {outcome}"
        );
    }
}

/// A CHAT row is never the harvest's, whatever its launch says.
#[test]
fn a_started_chat_row_is_not_a_brokers_debt() {
    let dir = tempfile::tempdir().unwrap();
    let launch = started("chat", "ready");
    let path = registry(dir.path(), &[row("child", dir.path(), Some(launch))]);

    assert_eq!(debt::outstanding(&path), None);
}

/// A receipt that is present but unreadable is debt, not an answer: the same rule as the directory.
#[test]
fn a_receipt_that_cannot_be_read_is_debt() {
    let dir = tempfile::tempdir().unwrap();
    let path = registry(dir.path(), &[]);
    let requests = debt::scheduler_request_dir(&path);
    std::fs::create_dir_all(&requests).unwrap();
    std::fs::write(request_path(&requests, ID), "{}").unwrap();
    // A DIRECTORY where the receipt file belongs: the read fails rather than finding nothing.
    std::fs::create_dir_all(receipt_path(&requests, ID)).unwrap();

    let why = debt::outstanding(&path).expect("an unreadable receipt is debt");
    assert!(why.contains(ID), "{why}");
}

/// The states a request moves through before it is anyone's answer.
#[test]
fn a_request_is_debt_until_its_receipt_is_final() {
    let dir = tempfile::tempdir().unwrap();
    let path = registry(dir.path(), &[]);
    let requests = debt::scheduler_request_dir(&path);
    std::fs::create_dir_all(&requests).unwrap();
    std::fs::write(request_path(&requests, ID), "{}").unwrap();

    let why = debt::outstanding(&path).expect("no receipt yet is debt");
    assert!(why.contains("no receipt yet"), "{why}");

    for state in [
        ReceiptState::Claimed,
        ReceiptState::Staged,
        ReceiptState::Launching,
    ] {
        write_receipt(&requests, &receipt(ID, state)).unwrap();
        assert!(debt::outstanding(&path).is_some(), "{state:?}");
    }
    write_receipt(&requests, &receipt(ID, ReceiptState::Done)).unwrap();
    assert_eq!(debt::outstanding(&path), None, "Done is an ending");
}
