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
    read_lines(std::io::Cursor::new(input), tx);

    let got: Vec<String> = rx.iter().collect();
    assert_eq!(got.len(), 3, "every line arrives, mangled or not: {got:?}");
    assert!(got[2].contains("\"token\":\"b\""), "{got:?}");
}
