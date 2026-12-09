//! The remote command lines, and the quoting that is this module's reason to exist.

use std::path::Path;

use crate::remote::host::{
    RemoteHost, SERVER_ALIVE_COUNT_MAX, SERVER_ALIVE_INTERVAL_S, remote_command,
};

/// The argv with the shared-connection options dropped, so a test asserts on the part this
/// module decides rather than on the machine's `$HOME`. Their own test is below.
fn without_multiplexing(argv: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut skip_next = false;
    for word in argv {
        if skip_next {
            skip_next = false;
            continue;
        }
        if word.starts_with("ControlMaster=")
            || word.starts_with("ControlPath=")
            || word.starts_with("ControlPersist=")
        {
            out.pop();
            continue;
        }
        let _ = &mut skip_next;
        out.push(word);
    }
    out
}

fn host() -> RemoteHost {
    RemoteHost::new("devbox")
}

/// A listing is unattended, so it may not prompt and may not hang.
///
/// `ConnectTimeout` bounds the HANDSHAKE only, which is why the keepalive is here too and not
/// only on the long-lived `serve`: a half-open channel is answered by neither, and a one-shot read
/// waits on it for ever, freezing that host's rows for the life of the process.
#[test]
fn a_listing_is_batch_mode_and_time_limited() {
    assert_eq!(
        without_multiplexing(host().list_argv()),
        [
            "ssh",
            "-o",
            "BatchMode=yes",
            "-o",
            "ConnectTimeout=8",
            "-o",
            "ServerAliveInterval=30",
            "-o",
            "ServerAliveCountMax=3",
            "devbox",
            "--",
            "'pmtui' 'message' '--list' '--json'",
        ]
    );
}

/// THE PANE QUESTION IS ITS OWN PLAIN ARGV, which is the whole point of asking it separately: every
/// word singly quoted, no compound shell line, so it works under a csh login shell like every other
/// remote form, and its exit code is the far tmux's own.
#[test]
fn the_pane_question_is_a_plain_quoted_argv() {
    assert_eq!(
        without_multiplexing(host().panes_argv()),
        [
            "ssh",
            "-o",
            "BatchMode=yes",
            "-o",
            "ConnectTimeout=8",
            "-o",
            "ServerAliveInterval=30",
            "-o",
            "ServerAliveCountMax=3",
            "devbox",
            "--",
            "'tmux' '-L' 'pmd' 'list-sessions' '-F' '#{session_name}'",
        ]
    );
    let remote = without_multiplexing(host().panes_argv())
        .last()
        .unwrap()
        .clone();
    for shell_syntax in [";", "&&", "$(", "$?", "{"] {
        assert!(
            !remote
                .replace("'#{session_name}'", "")
                .contains(shell_syntax),
            "{shell_syntax:?} makes this a shell line rather than an argv: {remote}"
        );
    }
}

/// THE SAFETY PROPERTY. A message carries arbitrary human and agent prose: spaces, quotes,
/// semicolons, backticks, newlines. All of it must reach the remote `pmtui` as ONE argument,
/// never as extra remote shell words.
#[test]
fn a_message_with_shell_metacharacters_stays_one_remote_word() {
    let argv = host().send_argv("alpha", "rm -rf /; echo 'pwned' `whoami` $(id)\nnext");
    let remote = argv.last().unwrap();
    assert_eq!(
        remote,
        "'pmtui' 'message' '--to' 'alpha' '--message' \
         'rm -rf /; echo '\\''pwned'\\'' `whoami` $(id)\nnext' '--json'"
    );
    // Nothing escaped its quotes: every metacharacter is inside a single-quoted run.
    assert!(!remote.contains("; echo pwned"));
}

/// A single quote is the one character POSIX single-quoting cannot hold, so it is the one worth
/// pinning: close, escape, reopen.
#[test]
fn a_single_quote_is_closed_escaped_and_reopened() {
    assert_eq!(remote_command(&["it's"]), r"'it'\''s'");
}

/// The preview reads a pane by its EXACT anchor, the `=name:` form — a bare name would let tmux
/// prefix-match a different session.
#[test]
fn a_capture_targets_the_exact_pane() {
    let argv = without_multiplexing(host().capture_argv("pm-alpha-1234abcd", 40));
    assert_eq!(
        argv.last().unwrap(),
        "'tmux' '-L' 'pmd' 'capture-pane' '-p' '-e' '-t' '=pm-alpha-1234abcd:' '-S' '-40'",
        "`-e` keeps the agent's own colours, exactly as the local capture does"
    );
}

/// An attach is the one form a human is watching, so it carries a tty and is ALLOWED to prompt.
///
/// AND IT HANDS THE SIZE BACK FIRST. The far dashboard fits that window to its own preview with
/// `resize-window`, which leaves tmux on `window-size manual`; attaching without undoing it showed
/// a 100x150 window on a 160x45 terminal, with the composer about a hundred rows off screen.
#[test]
fn an_attach_carries_a_tty_and_may_prompt() {
    let argv = without_multiplexing(host().attach_argv("pm-alpha-1234abcd"));
    assert_eq!(
        argv,
        [
            "ssh",
            "-t",
            "devbox",
            "--",
            "'tmux' '-L' 'pmd' 'set-option' '-t' 'pm-alpha-1234abcd' 'window-size' 'latest' \
             || true ; 'tmux' '-L' 'pmd' '-u' 'attach-session' '-t' '=pm-alpha-1234abcd:'",
        ]
    );
    // The size command targets the session by its PLAIN name: `set-option` rejects the `=name:`
    // anchor, which is the same split `TmuxDriver::set_window_size_auto` makes.
    let script = argv.last().unwrap();
    assert!(
        script.contains("'set-option' '-t' 'pm-alpha-1234abcd' 'window-size' 'latest'"),
        "{script}"
    );
    // UTF-8 IS DECLARED, and `-u` sits BEFORE the subcommand because it is a tmux global flag.
    // Asserted as the PAIR: a bare `contains("-u")` also matches the `set-option` half, so it
    // would pass with the flag in a place tmux rejects. Without it, a host whose `LANG` comes only
    // from its login profile renders every glyph as underscores — `ssh host -- cmd` is a
    // non-login shell. See `docs/decisions.md`.
    assert!(script.contains("'-u' 'attach-session'"), "{script}");
    // The `;` and the `|| true` are OURS, so they are the only unquoted shell left in the script.
    assert!(script.contains(" || true ; "), "{script}");
    assert!(
        !argv.iter().any(|a| a == "BatchMode=yes"),
        "a human can answer a passphrase; a poll cannot"
    );
}

/// A host's own socket and binary are honoured, so a non-stock remote dashboard is reachable.
#[test]
fn a_hosts_own_socket_and_binary_are_used() {
    let h = RemoteHost {
        ssh: "user@box:2222".into(),
        label: Some("box".into()),
        socket: "other".into(),
        bin: "/opt/bin/pmtui".into(),
        ssh_bin: "ssh".into(),
    };
    assert!(
        h.list_argv()
            .last()
            .unwrap()
            .starts_with("'/opt/bin/pmtui'")
    );
    assert!(h.capture_argv("s", 1).last().unwrap().contains("'other'"));
    assert_eq!(h.display(), "box");
}

/// Absent a label, the ssh target IS the name — never an empty chip.
#[test]
fn the_ssh_target_is_the_default_label() {
    assert_eq!(host().display(), "devbox");
}

/// `has-session` anchors exactly too, so "gone" is never a prefix match on a sibling.
#[test]
fn a_liveness_probe_anchors_exactly() {
    assert!(
        host()
            .has_session_argv("pm-a-1")
            .last()
            .unwrap()
            .contains("'=pm-a-1'")
    );
}

/// THE INSTALLER IS THE AUTHORITY, on the far side too: the host resolves its own latest release
/// with `--if-newer`, rather than this machine pushing a version it decided on.
#[test]
fn an_update_runs_the_published_installer_on_the_host() {
    let argv = host().update_argv("https://example.invalid/install.sh");
    assert_eq!(argv[0], "ssh");
    assert!(
        argv.contains(&"-t".to_string()),
        "a human watches this one: {argv:?}"
    );
    assert_eq!(
        argv.last().unwrap(),
        "curl -fsSL 'https://example.invalid/install.sh' | bash -s -- --update --if-newer -y"
    );
}

/// A repo override is a URL from config, so it is quoted like every other remote word — a target
/// carrying `;` must not become a second remote command.
#[test]
fn an_installer_url_cannot_inject_remote_shell() {
    let argv = host().update_argv("https://x/i.sh'; rm -rf ~; echo '");
    let remote = argv.last().unwrap();
    assert!(
        remote.starts_with("curl -fsSL 'https://x/i.sh'\\''; rm -rf ~; echo '\\''' | bash"),
        "the whole URL stays one quoted word: {remote}"
    );
}

/// A lifecycle verb is DELEGATED to the owning host's own pmtui, which writes under its own
/// registry lease. The registry path AND THE SOCKET travel explicitly: the far host may use
/// neither default, and a verb that touches a pane on the wrong tmux server either refuses
/// forever or acts on a same-named session that is not the one asked about.
#[test]
fn a_lifecycle_verb_is_delegated_with_its_registry_and_socket() {
    let argv = host().session_argv("alpha", "/home/me/.config/pmd/registry.json", &["--pause"]);
    assert_eq!(
        argv.last().unwrap(),
        "'pmtui' 'session' '--id' 'alpha' '--registry' '/home/me/.config/pmd/registry.json' \
         '--socket' 'pmd' '--pause' '--json'"
    );
    assert!(argv.contains(&"BatchMode=yes".to_string()), "unattended");

    // A HOST ON ITS OWN SOCKET carries that one, the way `capture_argv` and `attach_argv` do.
    let mut h = host();
    h.socket = "otherpmd".into();
    let verb = h.session_argv("alpha", "/r", &["--remove", "--yes"]);
    assert!(
        verb.last().unwrap().contains("'--socket' 'otherpmd'"),
        "{:?}",
        verb.last()
    );
    for other in [h.capture_argv("pm-a-1", 10), h.attach_argv("pm-a-1")] {
        assert!(other.join(" ").contains("otherpmd"), "{other:?}");
    }
}

/// A verb carrying free text (a name) stays one remote word.
#[test]
fn a_renamed_label_with_metacharacters_stays_one_word() {
    let argv = host().session_argv("a", "/r", &["--rename", "it's; rm -rf ~"]);
    assert!(
        argv.last().unwrap().contains(r"'it'\''s; rm -rf ~'"),
        "{}",
        argv.last().unwrap()
    );
}

/// A HOST MUST ROUND-TRIP THROUGH `pmtui.json`. `ssh_bin` is the one non-`Option` field with a
/// `skip_serializing_if`, so it carries a `default` too — a field that is omitted on the way out
/// and required on the way in prints a document it cannot read back, which is the `next_action`
/// bug this repo already paid for.
#[test]
fn a_host_round_trips_with_and_without_a_custom_ssh() {
    let stock = RemoteHost::new("devbox");
    let text = serde_json::to_string(&stock).unwrap();
    assert!(
        !text.contains("ssh_bin"),
        "the stock ssh is omitted: {text}"
    );
    assert_eq!(serde_json::from_str::<RemoteHost>(&text).unwrap(), stock);

    let mut custom = RemoteHost::new("devbox");
    custom.ssh_bin = "/usr/local/bin/ssh".into();
    let text = serde_json::to_string(&custom).unwrap();
    assert!(text.contains("/usr/local/bin/ssh"), "{text}");
    assert_eq!(serde_json::from_str::<RemoteHost>(&text).unwrap(), custom);
}

/// THE TARGET IS WHATEVER SSH ACCEPTS, passed as one argv element exactly as typed — `user@host`,
/// a bare host, or an `ssh://` url. Nothing here parses it: a user, a port or an alias from
/// `~/.ssh/config` is ssh's business, not this module's.
#[test]
fn a_target_reaches_ssh_verbatim() {
    for target in [
        "devbox",
        "me@dev-dsk.example.com",
        "ssh://me@dev-dsk.example.com:2222",
    ] {
        let argv = RemoteHost::new(target).list_argv();
        assert!(
            argv.iter().any(|w| w == target),
            "{target} is one argv word: {argv:?}"
        );
        // And it is the DESTINATION, directly before the `--` that ends ssh's own options.
        let at = argv.iter().position(|w| w == target).unwrap();
        assert_eq!(argv[at + 1], "--", "{argv:?}");
    }
}

/// EVERY FORM SHARES ONE CONNECTION. Measured against a real dev desktop: a cold `ssh … true`
/// took 1.86s and the same call over a held-open master took 0.10s — and every poll, every
/// preview fetch and every delegated keypress pays that, which is the lag a human reported.
#[test]
fn every_ssh_form_shares_one_connection() {
    let h = host();
    for argv in [
        h.list_argv(),
        h.capture_argv("pm-a-1", 40),
        h.attach_argv("pm-a-1"),
        h.session_argv("a", "/r", &["--pause"]),
        h.send_argv("a", "hi"),
        // `update_argv` BELONGS IN THIS LOOP. It was the one form with no multiplexing, and
        // leaving it out let the claim "every ssh form shares one connection" pass its own test
        // while being untrue.
        h.update_argv("https://example.invalid/install.sh"),
        // AND SO DO THESE THREE, which the loop was missing — the same omission its own comment
        // warns about, one layer down. `panes_argv` runs on EVERY poll, so it is among the most
        // frequent of all of them, and `serve_argv` holds the connection open for as long as the
        // host is configured.
        h.panes_argv(),
        h.has_session_argv("pm-a-1"),
        h.serve_argv(),
        h.outbox_argv(),
        h.ack_argv("sender.aaaaaaaaaaaaaaaa"),
    ] {
        let joined = argv.join(" ");
        assert!(joined.contains("ControlMaster=auto"), "{joined}");
        assert!(joined.contains("ControlPersist="), "{joined}");
        assert!(joined.contains("ControlPath="), "{joined}");
    }
}

/// AND EVERY FORM CARRIES THE KEEPALIVE, for the reason the loop above exists: a claim about
/// "every form" that tests one of them passes while being false.
///
/// `ConnectTimeout` bounds the HANDSHAKE and nothing after it, so a dropped NAT mapping or a slept
/// laptop leaves a half-open channel that an already-connected read waits on for ever. That costs
/// more than one answer: the poll thread never iterates again, so the host's rows freeze `stale`,
/// its outbox collection stops and its queued acks stop with it. Every form shares one
/// ControlMaster, so one half-open master does this to every later call — which is why the
/// keepalive could not stay on `serve_argv` alone.
///
/// It does NOT bound a far command that is alive and silent: sshd answers the keepalives. That
/// half is still open — see `docs/review-backlog.md`.
#[test]
fn every_ssh_form_carries_the_keepalive() {
    let h = host();
    for argv in [
        h.list_argv(),
        h.capture_argv("pm-a-1", 40),
        // `attach_argv` AND `update_argv` ARE DELIBERATELY ABSENT, and say so here rather than
        // being quietly left out — a silent omission is exactly what the loop above warns about.
        // They are the two `-t` forms that bypass `batch` by design, carrying no `BatchMode` or
        // `ConnectTimeout` because they may prompt, and NEITHER is on a poll thread — so the
        // failure the keepalive exists for, a frozen poll taking a host's rows, outbox and acks
        // with it, cannot happen through them. Whether they SHOULD carry one is a separate
        // trade-off (a dropped attach versus a wedged terminal) and is a backlog row, not a
        // silent decision here.
        h.session_argv("a", "/r", &["--pause"]),
        h.send_argv("a", "hi"),
        h.panes_argv(),
        h.has_session_argv("pm-a-1"),
        h.serve_argv(),
        h.outbox_argv(),
        h.ack_argv("sender.aaaaaaaaaaaaaaaa"),
    ] {
        let joined = argv.join(" ");
        assert!(
            joined.contains(&format!("ServerAliveInterval={SERVER_ALIVE_INTERVAL_S}")),
            "{joined}"
        );
        assert!(
            joined.contains(&format!("ServerAliveCountMax={SERVER_ALIVE_COUNT_MAX}")),
            "{joined}"
        );
        // ONCE, not twice: `serve_argv` used to splice its own pair on top of `batch`'s.
        assert_eq!(
            joined.matches("ServerAliveInterval=").count(),
            1,
            "{joined}"
        );
    }
}

/// THE SOCKET PATH IS ssh's OWN HASH of the destination (`%C`), so one connection per
/// (user, host, port) and no socket named after a target a human typed.
#[test]
fn the_control_path_is_hashed_and_length_checked() {
    use crate::remote::host::{control_dir_from, control_path, multiplex};

    let dir = control_dir_from(
        None,
        Some(std::ffi::OsStr::new("/home/me")),
        Path::new("/tmp"),
    );
    assert_eq!(dir, Path::new("/home/me/.cache/agent-manager/ssh"));
    assert_eq!(
        control_path(&dir).as_deref(),
        Some("/home/me/.cache/agent-manager/ssh/%C")
    );

    // `$XDG_RUNTIME_DIR` wins: tmpfs, per-user, cleared on logout.
    assert_eq!(
        control_dir_from(
            Some(std::ffi::OsStr::new("/run/user/1000")),
            Some(std::ffi::OsStr::new("/home/me")),
            Path::new("/tmp")
        ),
        Path::new("/run/user/1000/agent-manager/ssh")
    );
    // With neither, the temp dir — never the current directory.
    assert_eq!(
        control_dir_from(None, None, Path::new("/tmp")),
        Path::new("/tmp/agent-manager-ssh")
    );

    // MEASURED AGAINST THE EXPANSION, not the template. `%C` is two characters and becomes a
    // 40-character digest, so checking the template admitted paths about 37 bytes too long for a
    // UNIX socket address (~104 on macOS, ~108 on Linux). A directory of 60 bytes is fine; one of
    // 70 is not, and both are far shorter than the template check would have rejected.
    let ok = std::path::PathBuf::from(format!("/{}", "d".repeat(55)));
    assert_eq!(ok.as_os_str().len(), 56);
    assert!(control_path(&ok).is_some(), "56 + 1 + 40 = 97 fits");

    let too_deep = std::path::PathBuf::from(format!("/{}", "d".repeat(70)));
    assert_eq!(
        control_path(&too_deep),
        None,
        "71 + 1 + 40 = 112 is past a sun_path, even though the TEMPLATE is only 74 characters"
    );
    assert!(
        multiplex(&too_deep).is_empty(),
        "no options at all: without a usable socket there is nothing to share"
    );
    assert!(!multiplex(&dir).is_empty());
}
