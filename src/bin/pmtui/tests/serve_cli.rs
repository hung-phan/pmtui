//! `pmtui serve --stdio`: the argument grammar, and the loop.
//!
//! EVERY DEFECT THIS MODULE HAS HAD LIVED IN `pump`/`scan_once`, which an earlier draft left
//! untested because they reached for `std::io::stdin`/`stdout` directly. They take their streams
//! now, so the cases below are unit tests rather than live-process experiments.

use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc;

use agent_manager::message::{
    ClientLine, NONCE_HEX_LEN, OUTBOX_TEXT_MAX, OutboxReply, ReplyToken, SERVE_PROTOCOL, ServeLine,
};
use agent_manager::state::ProjectPaths;

use super::*;
use crate::tests::message_cli::{At, Fx, NOW};

fn token(id: &str, fill: char) -> String {
    ReplyToken::mint(id, std::iter::repeat_n(fill, NONCE_HEX_LEN).collect()).as_str()
}

fn argv(line: &[&str]) -> Vec<String> {
    line.iter().map(|s| (*s).to_string()).collect()
}

/// One session's outbox directory, created.
fn outbox_of(fx: &Fx, id: &str, root: &str) -> PathBuf {
    let dir = ProjectPaths::for_session(fx.dir.path().join(root), id)
        .state_dir()
        .join("outbox");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn plant(dir: &std::path::Path, name: &str, reply: &OutboxReply) {
    std::fs::write(
        dir.join(format!("{name}.json")),
        serde_json::to_string(reply).unwrap(),
    )
    .unwrap();
}

fn reply_of(token: &str, text: &str) -> OutboxReply {
    OutboxReply {
        token: token.to_string(),
        from: "helper".into(),
        text: text.into(),
        at: NOW,
    }
}

/// The `MessageCli` that `run` builds, so the tests drive the same thing production does.
fn outbox_cli(fx: &Fx) -> crate::message_cli::MessageCli {
    crate::message_cli::MessageCli {
        list: false,
        outbox: true,
        reply: None,
        ack: None,
        to: None,
        message: None,
        registry: Some(fx.registry.clone()),
        json: true,
    }
}

fn frames(out: &[u8]) -> Vec<ServeLine> {
    String::from_utf8_lossy(out)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("bad frame {l:?}: {e}")))
        .collect()
}

/// `--stdio` IS REQUIRED, not defaulted. A bare `pmtui serve` that began speaking a line protocol
/// on stdout would be unreadable to a human who typed it by mistake.
#[test]
fn stdio_is_required_and_unknown_arguments_are_refused() {
    assert_eq!(
        parse(&argv(&["--stdio"])).unwrap(),
        Some(ServeCli { registry: None })
    );
    assert_eq!(
        parse(&argv(&["--stdio", "--registry", "/r/reg.json"]))
            .unwrap()
            .unwrap()
            .registry,
        Some(PathBuf::from("/r/reg.json"))
    );
    assert!(parse(&argv(&["--help"])).unwrap().is_none());

    for bad in [
        vec![],
        vec!["--registry", "/r"],
        vec!["--stdio", "--socket", "x"],
        vec!["--stdio", "--registry"],
    ] {
        assert!(parse(&argv(&bad)).is_err(), "{bad:?} must be a usage error");
    }
}

/// THE WHOLE LISTING, EVERY SCAN, with no far-side memory. A cache keyed on the token LOST a reply:
/// the outbox file is named for the token, so a second `--reply` under one token overwrites the
/// first, and a token-keyed cache then never announces the new contents. The dashboard holds the
/// delivered-set, because only it knows when the text reached a pane.
#[test]
fn a_scan_announces_every_queued_reply_and_repeats_until_it_is_acked() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let dir = outbox_of(&fx, "helper", "w/helper");
    let a = token("pmtui", 'a');
    plant(&dir, &a, &reply_of(&a, "first answer"));

    let env = |_: &str| None;
    let deps = crate::message_cli::MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
    };

    let mut out = Vec::new();
    scan_once(&outbox_cli(&fx), &deps, &mut out).unwrap();
    assert_eq!(frames(&out).len(), 1);

    // THE SAME TOKEN, NEW CONTENTS — the overwrite that the old cache swallowed.
    plant(&dir, &a, &reply_of(&a, "second answer"));
    let mut out = Vec::new();
    scan_once(&outbox_cli(&fx), &deps, &mut out).unwrap();
    match &frames(&out)[..] {
        [ServeLine::Reply { reply }] => assert_eq!(
            reply.text, "second answer",
            "the new contents must cross the wire"
        ),
        other => panic!("{other:?}"),
    }
}

/// A REPLY NOBODY COULD EVER ACK IS NOT ANNOUNCED. `refusal()` is enforced by the writing CLI,
/// which bounds nothing a planted file can do, and `drop_token` refuses a token whose id is not one
/// path component — so announcing one created an UNDELETABLE entry that every future channel
/// re-announced for ever.
#[test]
fn a_reply_that_could_never_be_acked_is_not_announced() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let dir = outbox_of(&fx, "helper", "w/helper");
    let hex = "a".repeat(NONCE_HEX_LEN);
    let good = token("pmtui", 'c');
    // An id that is not one path component, so `drop_token` would refuse the ack.
    plant(
        &dir,
        "escaping",
        &reply_of(&format!("../../evil.{hex}"), "payload"),
    );
    // Over the text bound, which only the writer enforces.
    plant(
        &dir,
        "oversized",
        &reply_of(&token("pmtui", 'd'), &"x".repeat(OUTBOX_TEXT_MAX + 1)),
    );
    plant(&dir, &good, &reply_of(&good, "a real answer"));

    let env = |_: &str| None;
    let deps = crate::message_cli::MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
    };
    let mut out = Vec::new();
    scan_once(&outbox_cli(&fx), &deps, &mut out).unwrap();
    match &frames(&out)[..] {
        [ServeLine::Reply { reply }] => assert_eq!(reply.text, "a real answer"),
        other => panic!("only the ackable reply crosses: {other:?}"),
    }
}

/// A WRITE FAILURE ENDS THE CHANNEL. Every write used to be discarded, so a channel whose reader
/// had died span at the scan interval for ever — writing into an error and saying nothing.
#[test]
fn a_dead_reader_ends_the_channel_rather_than_spinning() {
    struct Broken;
    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::from(std::io::ErrorKind::BrokenPipe))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::Error::from(std::io::ErrorKind::BrokenPipe))
        }
    }
    let fx = Fx::new(&[("helper", "w/helper")]);
    let env = |_: &str| None;
    let deps = crate::message_cli::MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
    };
    // `pump` must RETURN, not loop. The channel is still open, so only the write can tell it.
    let (_tx, rx) = mpsc::channel::<String>();
    assert_eq!(pump(&outbox_cli(&fx), &deps, &rx, &mut Broken), 0);
}

/// THE SENDER HANGING UP ENDS IT TOO, which is the ordinary shutdown: the dashboard's ssh goes and
/// there is nobody left to report to.
#[test]
fn a_closed_sender_ends_the_channel() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let env = |_: &str| None;
    let deps = crate::message_cli::MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
    };
    let (tx, rx) = mpsc::channel::<String>();
    drop(tx);
    let mut out = Vec::new();
    assert_eq!(pump(&outbox_cli(&fx), &deps, &rx, &mut out), 0);
    // It still said hello first, so a dashboard that connected and immediately left saw `ready`.
    assert_eq!(
        frames(&out).first(),
        Some(&ServeLine::Ready {
            protocol: SERVE_PROTOCOL
        })
    );
}

/// AN ACK OVER THE CHANNEL DELETES THE ENTRY, through the same `drop_token` the CLI uses — the
/// channel must not be a second way in with weaker path checks.
#[test]
fn an_ack_on_the_channel_deletes_the_entry_and_then_the_channel_ends() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let dir = outbox_of(&fx, "helper", "w/helper");
    let a = token("pmtui", 'a');
    plant(&dir, &a, &reply_of(&a, "answered"));

    let env = |_: &str| None;
    let deps = crate::message_cli::MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
    };
    let (tx, rx) = mpsc::channel::<String>();
    tx.send(ClientLine::Ack { token: a.clone() }.to_line())
        .unwrap();
    drop(tx);

    let mut out = Vec::new();
    assert_eq!(pump(&outbox_cli(&fx), &deps, &rx, &mut out), 0);
    assert!(
        !dir.join(format!("{a}.json")).exists(),
        "the ack must have dropped it"
    );
}

/// AN UNREADABLE OR HOSTILE ACK IS SKIPPED, NEVER FATAL, and never a weaker path check than
/// `--ack`. A newer dashboard may send a kind this build does not know; dying on it would cost the
/// channel for every session on this host.
#[test]
fn a_bad_client_frame_neither_kills_the_channel_nor_escapes_the_outbox() {
    let registry = agent_manager::registry::Registry::default();
    for line in ["", "not json", r#"{"kind":"something-new"}"#, "[]"] {
        assert_eq!(apply_client_line(&registry, line), Ok(0), "{line:?}");
    }
    let hex = "a".repeat(NONCE_HEX_LEN);
    for bad in [
        format!("/tmp/escaped.{hex}"),
        format!("../../../../etc/passwd.{hex}"),
    ] {
        let line = ClientLine::Ack { token: bad.clone() }.to_line();
        let why = apply_client_line(&registry, &line).expect_err(&format!("{bad:?} refused"));
        assert!(why.contains("not a reply token"), "{bad:?}: {why}");
    }
}

/// ONE NON-UTF-8 BYTE IS A SKIPPED FRAME, NOT THE END. `BufRead::lines` yields `Err(InvalidData)`
/// and `map_while(Result::ok)` ended the channel with exit 0 — indistinguishable from an orderly
/// shutdown, and a contradiction of the rule one layer up.
#[test]
fn a_non_utf8_byte_does_not_end_the_reader() {
    let (tx, rx) = mpsc::channel::<String>();
    // A bad byte in the middle line; the ack after it must still arrive.
    let mut input: Vec<u8> = b"{\"kind\":\"ack\",\"token\":\"a\"}\n".to_vec();
    input.extend_from_slice(&[0xff, 0xfe, b'\n']);
    input.extend_from_slice(b"{\"kind\":\"ack\",\"token\":\"b\"}\n");
    read_lines(&mut std::io::Cursor::new(input), tx);

    let got: Vec<String> = rx.iter().collect();
    assert_eq!(got.len(), 3, "every line arrives, mangled or not: {got:?}");
    assert!(got[2].contains("\"token\":\"b\""), "{got:?}");
}

/// `run` ITSELF, which had no test because it reached for `std::io::stdin`. Its streams are
/// parameters now, so this covers the reader THREAD, the channel teardown and the exit code —
/// the plumbing whose absence from the suite is how `pump`'s own defects stayed hidden.
///
/// An input that is immediately at EOF makes the reader finish at once, which drops the sender and
/// ends `pump` through the ordinary hang-up path — so this terminates without a timeout.
#[test]
fn run_wires_the_reader_thread_to_the_pump_and_returns_on_eof() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let dir = outbox_of(&fx, "helper", "w/helper");
    let a = token("pmtui", 'a');
    plant(&dir, &a, &reply_of(&a, "answered over the channel"));

    let env = |_: &str| None;
    let deps = crate::message_cli::MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
    };
    let cli = ServeCli {
        registry: Some(fx.registry.clone()),
    };
    // One ack, then EOF.
    let input = ClientLine::Ack { token: a.clone() }.to_line();
    let mut out = Vec::new();
    let code = run(
        &cli,
        &deps,
        Box::new(std::io::Cursor::new(input.into_bytes())),
        &mut out,
    );
    assert_eq!(code, 0);
    let got = frames(&out);
    assert_eq!(
        got.first(),
        Some(&ServeLine::Ready {
            protocol: SERVE_PROTOCOL
        }),
        "ready first: {got:?}"
    );
    assert!(
        got.iter()
            .any(|f| matches!(f, ServeLine::Reply { reply } if reply.token == a)),
        "the queued reply was announced: {got:?}"
    );
    assert!(
        !dir.join(format!("{a}.json")).exists(),
        "and the ack that arrived before EOF was still applied"
    );
}

/// `pmtui serve` IS REACHED THROUGH `parse_action`, like every other subcommand — and its help
/// arm too. Nothing else exercises that branch, and a subcommand the parser does not route is a
/// subcommand nobody can run.
#[test]
fn the_serve_subcommand_is_routed_and_so_is_its_help() {
    let parsed = crate::parse_action(&argv(&["serve", "--stdio"]));
    assert!(
        matches!(parsed, Ok(crate::Action::Serve(ref c)) if c.registry.is_none()),
        "serve --stdio must route to the serve action"
    );
    assert!(matches!(
        crate::parse_action(&argv(&["serve", "--help"])),
        Ok(crate::Action::ServeHelp)
    ));
    assert!(
        crate::parse_action(&argv(&["serve"])).is_err(),
        "--stdio is required even through the router"
    );
    assert!(
        HELP.contains("--stdio"),
        "the help names the flag it requires"
    );
}

/// A writer that works for `n` writes and then fails, so the arms AFTER `ready` are reachable.
struct FailsAfter {
    left: std::cell::Cell<usize>,
    wrote: Vec<u8>,
}
impl FailsAfter {
    fn new(n: usize) -> Self {
        FailsAfter {
            left: std::cell::Cell::new(n),
            wrote: Vec::new(),
        }
    }
}
impl Write for FailsAfter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.left.get() == 0 {
            return Err(std::io::Error::from(std::io::ErrorKind::BrokenPipe));
        }
        self.left.set(self.left.get() - 1);
        self.wrote.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn deps_for<'a>(env: &'a dyn Fn(&str) -> Option<String>) -> crate::message_cli::MessageDeps<'a> {
    crate::message_cli::MessageDeps {
        env,
        clock: &At(NOW),
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
    }
}

/// A WRITE THAT FAILS WHILE ANNOUNCING A REPLY ends the channel, not just one that fails on
/// `ready`. The reply write is where the bytes actually are — a `Reply` frame can be 8 KiB — so it
/// is the write most likely to meet a full or broken pipe.
#[test]
fn a_write_that_fails_mid_announcement_ends_the_channel() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let dir = outbox_of(&fx, "helper", "w/helper");
    let a = token("pmtui", 'a');
    plant(&dir, &a, &reply_of(&a, "answered"));

    let env = |_: &str| None;
    let deps = deps_for(&env);
    // `ready` succeeds; the reply's write is the one that breaks.
    let mut out = FailsAfter::new(1);
    assert_eq!(
        pump(&outbox_cli(&fx), &deps, &mpsc::channel().1, &mut out),
        0
    );
    assert!(
        String::from_utf8_lossy(&out.wrote).contains("\"ready\""),
        "it got as far as ready: {:?}",
        String::from_utf8_lossy(&out.wrote)
    );
}

/// AN UNREADABLE REGISTRY IS NOT FATAL TO THE CHANNEL, on either side of the loop: the scan says
/// nothing and the ack reports why. `Registry::load` maps a MISSING file to an empty registry, so
/// this uses a DIRECTORY, which is the shape it actually reports.
#[test]
fn an_unreadable_registry_neither_announces_nor_silently_drops_an_ack() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let bad = fx.dir.path().join("registry-is-a-directory");
    std::fs::create_dir_all(&bad).unwrap();
    let cli = crate::message_cli::MessageCli {
        registry: Some(bad),
        ..outbox_cli(&fx)
    };
    let env = |_: &str| None;
    let deps = deps_for(&env);

    let (tx, rx) = mpsc::channel::<String>();
    tx.send(
        ClientLine::Ack {
            token: token("pmtui", 'a'),
        }
        .to_line(),
    )
    .unwrap();
    drop(tx);

    let mut out = Vec::new();
    assert_eq!(pump(&cli, &deps, &rx, &mut out), 0);
    // Only `ready`: an unreadable registry announces nothing rather than claiming no replies.
    assert_eq!(frames(&out).len(), 1, "{:?}", frames(&out));
}

/// A REFUSED ACK IS REPORTED AND THE CHANNEL CONTINUES. The report goes to stderr, never stdout,
/// because stdout is the protocol and a diagnostic there would be read as a frame.
#[test]
fn a_refused_ack_is_reported_without_ending_the_channel() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let env = |_: &str| None;
    let deps = deps_for(&env);
    let (tx, rx) = mpsc::channel::<String>();
    // Not a token, so `drop_token` refuses it — the arm that writes to stderr.
    tx.send(
        ClientLine::Ack {
            token: "not-a-token".into(),
        }
        .to_line(),
    )
    .unwrap();
    drop(tx);

    let mut out = Vec::new();
    assert_eq!(pump(&outbox_cli(&fx), &deps, &rx, &mut out), 0);
    // The protocol stream carries ONLY frames; the refusal went to stderr.
    for line in String::from_utf8_lossy(&out)
        .lines()
        .filter(|l| !l.is_empty())
    {
        serde_json::from_str::<ServeLine>(line)
            .unwrap_or_else(|e| panic!("stdout must be frames only: {line:?} ({e})"));
    }
}

/// THE SCAN KEEPS ITS CADENCE WITH NOBODY ACKING, which is the ordinary idle case and the arm that
/// proves `SCAN_INTERVAL` is the cadence rather than an ack timeout. The channel is ended by the
/// SECOND scan's write failing, so this waits one interval and no longer.
#[test]
fn an_idle_channel_scans_again_after_one_interval() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let dir = outbox_of(&fx, "helper", "w/helper");
    let a = token("pmtui", 'a');
    // A QUEUED REPLY IS WHAT MAKES EACH SCAN WRITE. An empty outbox writes nothing, so a failing
    // writer is never reached and this test HUNG — the loop had no way to end.
    plant(&dir, &a, &reply_of(&a, "still waiting to be acked"));
    let env = |_: &str| None;
    let deps = deps_for(&env);
    // A sender kept ALIVE, so the drain can only end by timing out.
    let (_tx, rx) = mpsc::channel::<String>();
    // `ready` is write 1 and the first scan's reply is write 2; the SECOND scan's reply breaks,
    // so the loop ends after exactly one drain timeout.
    let mut out = FailsAfter::new(2);
    let started = std::time::Instant::now();
    assert_eq!(pump(&outbox_cli(&fx), &deps, &rx, &mut out), 0);
    assert!(
        started.elapsed() >= SCAN_INTERVAL,
        "it waited the interval rather than spinning: {:?}",
        started.elapsed()
    );
}

/// THE READER STOPS WHEN NOBODY IS LISTENING. `pump` returning drops the receiver, so the reader's
/// next `send` fails — and it must end there rather than block on a read for ever, or a long-lived
/// `serve` would leak a thread per restart.
#[test]
fn the_reader_stops_once_the_receiver_is_gone() {
    let (tx, rx) = mpsc::channel::<String>();
    drop(rx);
    // Two lines: the first `send` fails, so the second must never be read.
    let mut input = std::io::Cursor::new(b"{\"kind\":\"ack\",\"token\":\"a\"}\nsecond\n".to_vec());
    read_lines(&mut input, tx);
    assert!(
        input.position() < input.get_ref().len() as u64,
        "it stopped at the failed send rather than draining the input"
    );
}
