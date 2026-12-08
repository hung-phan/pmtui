//! `pmtui serve --stdio`: the far end of the cross-host reply channel.
//!
//! WHAT IT IS FOR. A cross-host reply cannot be a send back, because the side that can open the
//! connection does all the work and the sender is usually not reachable from here — measured on the
//! author's own pair, the devbox cannot route to the laptop on ANY port. So a reply is written to
//! an outbox on THIS host and the sender's dashboard takes it. `message --outbox` lets it ask; this
//! lets it be TOLD, over a connection it already holds open.
//!
//! IT IS A PUSH OF THE `--outbox` LISTING, AND NOTHING MORE. It keeps NO record of what it has
//! announced, which is the design rather than an omission: the dashboard holds the delivered-set,
//! because an ack arrives only once the text is in a pane and so only the dashboard can know. A
//! far-side cache could not prevent duplicates — a restart re-announces everything still queued —
//! and it DID lose replies, because the outbox file is named for the token, so a second reply
//! under one token overwrote the first and a token-keyed cache never announced the new contents.
//! → `docs/decisions.md`, "the far side keeps no memory of what it announced".
//!
//! IT DELIVERS NOTHING ITSELF. Typing into a pane happens on the SENDER's machine, through the same
//! gate a human's `s` uses, because that is where the pane and its `input.lock` are. This side only
//! reports what is queued and deletes what the sender says it delivered.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use agent_manager::message::{ClientLine, SERVE_PROTOCOL, ServeLine};
use agent_manager::registry::Registry;

use crate::message_cli::{MessageCli, MessageDeps, drop_token, run_outbox};

/// How often the far side re-reads its own outboxes, and so the whole latency of a reply.
///
/// A SECOND, NOT 250ms, because there is no far-side memory: every scan re-announces whatever is
/// still queued, so this is also how often an UNDELIVERABLE reply is re-sent. The pane gate
/// legitimately refuses for a long time (a human attached, a dialog up, an unsent draft), which
/// makes that the common case rather than the rare one. Still inside the 2s remote `POLL_INTERVAL`
/// it replaces, which is the only figure it has to beat.
pub(crate) const SCAN_INTERVAL: Duration = Duration::from_secs(1);

/// What one `serve` command line asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ServeCli {
    pub(crate) registry: Option<PathBuf>,
}

pub(crate) const HELP: &str = concat!(
    "pmtui serve --stdio — hold a reply channel open for a dashboard on another host\n\n",
    "Usage: pmtui serve --stdio [--registry <path>]\n\n",
    "Writes one JSON line per reply waiting on this host, and reads one JSON line per\n",
    "acknowledgement. Not for people: a dashboard spawns this over ssh and supervises it.\n",
    "To read the same replies once and exit, use `pmtui message --outbox`.\n\n",
    "--stdio             speak the line protocol on stdin/stdout (required)\n",
    "--registry <path>   registry JSON (default: PMTUI_REGISTRY, else ~/.config/pmd/registry.json)\n",
);

/// Parse a whole `serve` command line. `Ok(None)` asks for help.
pub(crate) fn parse(argv: &[String]) -> Result<Option<ServeCli>, crate::spawn_cli::UsageError> {
    let usage = |message: String| crate::spawn_cli::UsageError {
        message: format!("serve: {message}"),
        json: false,
    };
    let mut stdio = false;
    let mut registry = None;
    let mut i = 0;
    while i < argv.len() {
        match argv[i].as_str() {
            "-h" | "--help" => return Ok(None),
            "--stdio" => stdio = true,
            "--registry" => {
                let value = argv
                    .get(i + 1)
                    .ok_or_else(|| usage("--registry needs a value".into()))?;
                registry = Some(PathBuf::from(value));
                i += 1;
            }
            other => return Err(usage(format!("unknown argument {other:?}"))),
        }
        i += 1;
    }
    // REQUIRED, not defaulted: a bare `pmtui serve` that silently began speaking a protocol on
    // stdout would be unreadable to a human who typed it by mistake. It is not kept on the struct
    // because there is nothing to keep — its absence is refused here, and there is no second
    // transport for it to select between.
    if !stdio {
        return Err(usage("--stdio is required".into()));
    }
    Ok(Some(ServeCli { registry }))
}

/// Announce every reply currently on disk.
///
/// `Err` MEANS THE DASHBOARD IS GONE — a closed or broken pipe — and the caller must stop. Every
/// write used to be discarded, so a channel whose reader had died span at the scan interval for
/// ever, writing into an error and reporting nothing.
///
/// A REPLY THAT COULD NEVER BE ACKED IS NOT ANNOUNCED. `OutboxReply::refusal` is enforced by the
/// writing CLI, which bounds nothing a planted file can do, while `drop_token` refuses a token
/// whose id is not one path component — so announcing such an entry created an UNDELETABLE reply
/// that every future channel re-announced for ever.
pub(crate) fn scan_once(
    cli: &MessageCli,
    deps: &MessageDeps<'_>,
    out: &mut dyn Write,
) -> std::io::Result<()> {
    // AN UNREADABLE REGISTRY IS NOT FATAL — and `Err` is not the only way to fail to read one.
    // `Registry::load` maps a MISSING file to an empty registry and `read_outbox_dir` answers an
    // unreadable directory with an empty vec, so both arrive as `Ok(no replies)`. That is one
    // reason there is no far-side memory left to corrupt: the old code cleared its cache on such a
    // scan and then re-announced everything that was still queued.
    let Ok((_, replies)) = run_outbox(cli, deps) else {
        return Ok(());
    };
    for reply in replies {
        if reply.refusal().is_some() {
            continue;
        }
        out.write_all(ServeLine::Reply { reply }.to_line().as_bytes())?;
    }
    out.flush()
}

/// Apply one line from the dashboard. `Err` is reported and does NOT end the channel.
pub(crate) fn apply_client_line(
    registry: &Registry,
    line: &str,
) -> std::result::Result<usize, String> {
    match ClientLine::parse(line) {
        // A frame we cannot read is skipped, not fatal: a newer dashboard may send a kind this
        // build does not know, and dying would cost the channel for every session here.
        None => Ok(0),
        Some(ClientLine::Ack { token }) => drop_token(registry, &token),
    }
}

/// The loop, with its streams handed in so every arm below is reachable from a test.
///
/// INJECTED ON PURPOSE. The defects this function has already had — a starved scan, a discarded
/// write error, a channel ended by one bad byte — all live here, and reaching for
/// `std::io::stdin`/`stdout` put them where only a live process could find them. `rx` carries whole
/// lines from the dashboard; `out` is the protocol. The return value is the process exit code.
pub(crate) fn pump(
    cli: &MessageCli,
    deps: &MessageDeps<'_>,
    rx: &Receiver<String>,
    out: &mut dyn Write,
) -> i32 {
    // READY FIRST, so the dashboard can tell "connected" from "still connecting" without a timeout
    // and can refuse a protocol it does not know rather than misreading the frames after it.
    let ready = ServeLine::Ready {
        protocol: SERVE_PROTOCOL,
    };
    if out
        .write_all(ready.to_line().as_bytes())
        .and_then(|()| out.flush())
        .is_err()
    {
        return 0;
    }

    loop {
        if scan_once(cli, deps, out).is_err() {
            // The dashboard stopped reading: nothing to report to, and nothing to wait for.
            return 0;
        }
        // ONE DEADLINE FOR THE WHOLE BATCH. A `recv_timeout(SCAN_INTERVAL)` per message reset the
        // clock on every ack, so a steady ack stream postponed the scan indefinitely and
        // `SCAN_INTERVAL` was not the cadence it is documented to be. Measured by review at 20
        // acks a second: a reply created during the stream was never announced at all.
        let due = Instant::now() + SCAN_INTERVAL;
        let mut acked = Vec::new();
        // The sender hung up: its ssh is gone. Noted rather than returned, because the acks
        // ALREADY IN HAND still have to be applied — returning here dropped the last batch, so a
        // dashboard that acked and then closed (an ordinary shutdown) left the entry on disk to be
        // delivered a second time. Caught by this module's own test.
        let mut hung_up = false;
        loop {
            let left = due.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            match rx.recv_timeout(left) {
                Ok(line) => acked.push(line),
                Err(RecvTimeoutError::Disconnected) => {
                    hung_up = true;
                    break;
                }
                Err(RecvTimeoutError::Timeout) => break,
            }
        }
        if acked.is_empty() {
            if hung_up {
                return 0;
            }
            continue;
        }
        // ONE REGISTRY READ FOR THE BATCH, not one per ack — and its failure is REPORTED. Dropping
        // it silently left the sender believing the reply delivered while the entry survived, so
        // the polling fallback typed the same prose into the human's pane a second time.
        match crate::message_cli::load_registry(cli, deps) {
            Err(why) => eprintln!("serve: cannot read the registry to ack: {why}"),
            Ok((_, registry)) => {
                for line in &acked {
                    if let Err(why) = apply_client_line(&registry, line) {
                        // STDERR, never stdout: stdout is the protocol, and a diagnostic written
                        // there would be read as a frame.
                        eprintln!("serve: {why}");
                    }
                }
            }
        }
        if hung_up {
            return 0;
        }
    }
}

/// Read whole lines from `input` onto a channel, LOSSILY.
///
/// `dyn` RATHER THAN A GENERIC, because a coverage gate counts each monomorphization as its own
/// function: `read_lines::<StdinLock>` was zero-hit however many times a test called
/// `read_lines::<Cursor>`. One instantiation, one thing to cover.
///
/// `BufRead::lines` yields `Err(InvalidData)` on one non-UTF-8 byte and `map_while(Result::ok)`
/// then ended the channel with exit 0 — indistinguishable from an orderly shutdown, and a
/// contradiction of the rule one layer up that an unreadable frame is skipped rather than fatal.
/// Reading to the delimiter and converting lossily keeps a mangled line a SKIPPED FRAME.
pub(crate) fn read_lines(input: &mut dyn BufRead, tx: Sender<String>) {
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match input.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                if tx.send(String::from_utf8_lossy(&buf).into_owned()).is_err() {
                    return;
                }
            }
        }
    }
}

/// Hold the channel open.
///
/// THE STREAMS ARE PARAMETERS so this is reachable from a test. It is thin, but "thin" is not
/// "trivial": it owns the reader THREAD, and a version that reached for `std::io::stdin` itself
/// left the thread, the channel teardown and the exit code measurable only by running a process —
/// which is how `pump`'s own defects stayed hidden. `main` passes the real streams.
pub(crate) fn run(
    cli: &ServeCli,
    deps: &MessageDeps<'_>,
    mut input: Box<dyn BufRead + Send>,
    out: &mut dyn Write,
) -> i32 {
    let message_cli = MessageCli {
        list: false,
        outbox: true,
        reply: None,
        ack: None,
        to: None,
        message: None,
        registry: cli.registry.clone(),
        json: true,
    };
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    // The reader runs on its own thread so the scan keeps its cadence while nothing is being
    // acked. Its handle is dropped deliberately: when `pump` returns, `rx` goes with it and the
    // next `send` fails, so the thread ends on its own rather than being joined on a blocking read.
    std::thread::spawn(move || read_lines(input.as_mut(), tx));
    pump(&message_cli, deps, &rx, out)
}

#[cfg(test)]
#[path = "tests/serve_cli.rs"]
mod tests;
