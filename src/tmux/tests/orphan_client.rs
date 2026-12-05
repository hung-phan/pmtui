//! A tmux client counts as a human only while the process that attached it is alive.
//!
//! The ppid probe is injected, so every awkward case is tested without forking anything. The
//! real-process half — pdeathsig on Linux, nothing on darwin — is acceptance, not unit.

use crate::tmux::orphan_client::{any_live, client_pids, is_orphan, parse_ppid, ppid_via_ps};

/// pmtui's own live attach: parent is pmtui, so the human is present.
#[test]
fn a_client_whose_parent_lives_is_a_human() {
    assert!(any_live("4242\n", |_| Some(777)));
}

/// THE BUG. pmtui was `kill -9`ed with its terminal still open, so the attach reparented to
/// init and holds the client for nobody. Counting it is what parks a row for 47h.
#[test]
fn a_client_reparented_to_init_is_not_a_human() {
    assert!(!any_live("4242\n", |_| Some(1)));
}

/// A pid that `ps` cannot find died between `list-clients` and the probe. It holds nothing.
#[test]
fn a_client_whose_process_is_gone_is_not_a_human() {
    assert!(!any_live("4242\n", |_| Some(1)));
}

/// FAIL-SAFE DIRECTION. An unreadable ppid must read as a human: refusing to nudge a session
/// nobody watches is recoverable, typing over somebody is not.
#[test]
fn an_unreadable_parent_counts_as_a_human() {
    assert!(any_live("4242\n", |_| None));
    assert!(!is_orphan(4242, |_| None));
}

/// A human attached beside an orphan still blocks the nudge — ANY live client is enough.
#[test]
fn one_live_client_outvotes_an_orphan() {
    assert!(any_live("1001\n2002\n", |pid| Some(if pid == 1001 {
        1
    } else {
        999
    })));
}

/// Every client orphaned ⇒ nobody is there.
#[test]
fn all_orphans_means_nobody_is_attached() {
    assert!(!any_live("1001\n2002\n", |_| Some(1)));
}

/// A live-but-detached session prints nothing, and that is not an attach.
#[test]
fn an_empty_listing_is_not_an_attach() {
    assert!(!any_live("", |_| Some(999)));
    assert!(!any_live("\n\n", |_| Some(999)));
}

/// tmux pads nothing here, but a format can still emit blank or junk rows; a non-pid is not a
/// client rather than a parse error that hides every real one.
#[test]
fn only_parsable_pids_are_clients() {
    assert_eq!(
        client_pids("1001\n\nnot-a-pid\n2002\n").collect::<Vec<_>>(),
        vec![1001, 2002]
    );
}

/// The REAL probe against this very process, which is the arm `has_clients` actually calls.
/// A test runner is started by cargo, so its parent is neither missing nor init.
#[test]
fn the_real_probe_reads_a_live_parent() {
    let me = i32::try_from(std::process::id()).unwrap();
    let ppid = ppid_via_ps(me).expect("ps can read this process's own parent");
    assert!(
        ppid > 1,
        "a cargo-spawned test is not an orphan: ppid={ppid}"
    );
    assert!(!is_orphan(me, ppid_via_ps));
}

/// A pid `ps` cannot find is holding nothing, so it answers like an orphan rather than like an
/// unreadable parent — otherwise a client that died mid-probe would count as a human forever.
#[test]
fn the_real_probe_treats_a_vanished_pid_as_an_orphan() {
    // Above any pid_max/PID_MAX a live process could hold.
    let gone = 4_194_303;
    assert_eq!(ppid_via_ps(gone), Some(1));
    assert!(is_orphan(gone, ppid_via_ps));
}

/// `ps -o ppid=` pads its one column and ends with a newline.
#[test]
fn ps_output_is_space_padded() {
    assert_eq!(parse_ppid("  777\n"), Some(777));
    assert_eq!(parse_ppid("1\n"), Some(1));
    assert_eq!(parse_ppid(""), None);
    assert_eq!(parse_ppid("\n"), None);
    assert_eq!(parse_ppid("garbage\n"), None);
}
