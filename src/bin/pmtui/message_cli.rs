//! `pmtui message`: how an agent inside a managed session reaches another session's agent.
//!
//! One send, delivered synchronously, creating NO state that outlives it. That is the whole
//! difference from `pmtui spawn`, and it is why there is no request/receipt protocol here:
//! spawn needs the dashboard to broker because only the dashboard may turn a request into a
//! registry row, whereas a message writes no ledger, no `answers.json` and no registry row —
//! it becomes one ordinary user turn in the recipient's own transcript. So the command does the
//! delivery itself, through the same [`send`] gate and the same `input.lock` the dashboard's `s`
//! key uses, and the dashboard need not even be running.
//!
//! A REPLY IS JUST A SEND BACK, which is what makes this a conversation with no mailbox: nothing
//! polls, nothing blocks, and no agent can deadlock waiting on another's turn.
//!
//! Everything it needs is in a managed pane's environment: `PMTUI_SESSION` is the sender,
//! `PMTUI_STATE_DIR` yields the sender's root and houses the hop ledger, `$TMUX` names the socket,
//! and `PMTUI_REGISTRY` names the session list its own dashboard owns — the one thing a session
//! cannot infer, since a tmux session name merely hashes a root. `--registry` overrides both.

use std::path::{Path, PathBuf};

use serde::Serialize;

use agent_manager::clock::Clock;
use agent_manager::registry::{Mode, Registry};
use agent_manager::state::{Config, ProjectPaths};
use agent_manager::tmux::{self, ENV_SESSION, ENV_STATE_DIR};
use agent_manager::view::{Posture, ProjectView, SessionSummary};

use agent_manager::message::{Address, HOP_MAX, HOP_WINDOW_S, Hops, Reply, envelope, next_hop};

use crate::send::{self, SendPlan, SendTarget, send_decision, send_precheck};
use crate::spawn_cli::{UsageError, wants_json};

pub(crate) const HELP: &str = concat!(
    "pmtui message — send one message to another session's agent\n\n",
    "Usage: pmtui message --to <session-id> --message <text> [--json] [--registry <path>]\n",
    "       pmtui message --reply <token> --message <text> [--json]\n",
    "       pmtui message --list [--json] [--registry <path>]\n",
    "       pmtui message --outbox [--json] [--registry <path>]\n",
    "       pmtui message --ack <token> [--json] [--registry <path>]\n\n",
    "Run it inside a pmtui-managed session. The message arrives in the other agent's pane as\n",
    "one ordinary user turn, labelled with this session's id and how to reply.\n\n",
    "--to <session-id>   who to send to, as shown by --list. `id@host` names a peer in another\n",
    "                    fleet; a bare id means this one\n",
    "--message <text>    what to say (required with --to and --reply)\n",
    "--reply <token>     answer a message that gave you a token instead of an id. Use the token\n",
    "                    exactly as the envelope printed it, never --to\n",
    "--list              every session this one can reach, one line each: what it is doing, then\n",
    "                    whether its pane can take a message (no child jobs: a job reports a\n",
    "                    result and exits, so nothing reads a message to it)\n",
    "--outbox            every reply waiting on THIS host for a dashboard to collect\n",
    "--ack <token>       drop one collected reply. Asking twice is asking once\n",
    "--registry <path>   registry JSON (default: this session's own, from PMTUI_REGISTRY, else\n",
    "                    ~/.config/pmd/registry.json)\n",
    "--json              print one JSON document instead of one line\n\n",
    "WITHIN ONE FLEET A REPLY IS JUST A SEND BACK: the recipient runs\n",
    "`pmtui message --to <this session>`. Nothing blocks and nothing is queued — their answer\n",
    "arrives as a turn in this pane.\n\n",
    "ACROSS HOSTS IT CANNOT BE, because the side that can open the connection does all the work\n",
    "and the sender is often not reachable from there. So the envelope hands you a TOKEN: you\n",
    "run --reply, which writes the answer to an outbox on your OWN host, and the sender's\n",
    "dashboard collects it on the poll it already runs. That means a cross-host reply arrives\n",
    "only while their dashboard is running.\n\n",
    "Exit codes: 0 delivered (or listed) · 3 try again shortly (a human is attached there, a\n",
    "dialog is up, the pane has an unsent draft, or another input is mid-delivery) · 1 failed\n",
    "(no such session, a child job rather than a peer, its agent is not running, or the hop\n",
    "limit) · 2 usage error\n",
);

/// What one `pmtui message` command line asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MessageCli {
    pub(crate) list: bool,
    /// `--reply <token>`: answer a cross-host message by writing to THIS host's outbox, which the
    /// sender's dashboard collects. Never `--to`, which would resolve in this machine's registry.
    pub(crate) reply: Option<String>,
    /// `--outbox`: every reply waiting on THIS host, for the sender's dashboard to collect over
    /// ssh. It takes no session: a dashboard reaching in has no `PMTUI_STATE_DIR` for somebody
    /// else's session, so the far side is the only one that can enumerate them.
    pub(crate) outbox: bool,
    /// `--ack <token>`: drop one collected reply. Collection alone would redeliver it on every
    /// poll, so the pair is the protocol — the sender acks only after the text is in the pane.
    pub(crate) ack: Option<String>,
    pub(crate) to: Option<String>,
    pub(crate) message: Option<String>,
    pub(crate) registry: Option<PathBuf>,
    pub(crate) json: bool,
}

pub(crate) const VALUE_FLAGS: &[&str] = &["--to", "--message", "--registry", "--reply", "--ack"];

/// Every flag this surface knows, value-taking and boolean alike — the table the missing-value
/// guard tests against.
///
/// TESTED AGAINST THE LIST, NEVER A LEADING DASH. `--message` carries human prose, and a dash test
/// refuses anything a human began with one; `session_cli` learned that the hard way and this
/// surface must not relearn it. The guard itself is what was missing: without it
/// `pmtui message --message --json` stored the literal `"--json"` as the payload — typed into another agent's pane as its next turn.
///
/// ADD A NEW ARGUMENT HERE IN THE SAME COMMIT THAT PARSES IT, or the guard stops protecting it —
/// an argument missing from this table is accepted as the VALUE of the flag before it.
/// `every_value_flag_is_known` holds the `VALUE_FLAGS` half of that; the boolean half has only
/// this note.
pub(crate) const KNOWN_FLAGS: &[&str] = &[
    "-h",
    "--help",
    "--json",
    "--list",
    "--outbox",
    "--to",
    "--message",
    "--registry",
    "--reply",
    "--ack",
];

/// Parse a whole `message` command line. `Ok(None)` asks for help.
pub(crate) fn parse(argv: &[String]) -> Result<Option<MessageCli>, UsageError> {
    let usage = |message: String| UsageError {
        message: format!("message: {message}"),
        json: wants_json(argv),
    };
    let mut values: Vec<(&str, String)> = Vec::new();
    let mut json = false;
    let mut list = false;
    let mut outbox = false;
    let mut i = 0;
    while i < argv.len() {
        let flag = argv[i].as_str();
        match flag {
            "-h" | "--help" => return Ok(None),
            "--json" => json = true,
            "--list" => list = true,
            "--outbox" => outbox = true,
            _ if VALUE_FLAGS.contains(&flag) => {
                let value = match argv.get(i + 1) {
                    None => return Err(usage(format!("{flag} needs a value"))),
                    // A VALUE THAT IS ONE OF THIS SURFACE'S OWN FLAGS IS A MISSING VALUE.
                    Some(v) if KNOWN_FLAGS.contains(&v.as_str()) => {
                        return Err(usage(format!(
                            "{flag} needs a value, but was followed by the flag {v:?}"
                        )));
                    }
                    Some(v) => v,
                };
                if values.iter().any(|(seen, _)| *seen == flag) {
                    return Err(usage(format!("{flag} was given twice")));
                }
                values.push((flag, value.clone()));
                i += 1;
            }
            other => return Err(usage(format!("unknown argument {other:?}"))),
        }
        i += 1;
    }
    let take = |name: &str| {
        values
            .iter()
            .find(|(flag, _)| *flag == name)
            .map(|(_, value)| value.clone())
    };
    let to = take("--to");
    let message = take("--message");
    let reply = take("--reply");
    let ack = take("--ack");
    // THE FORMS ARE EXCLUSIVE, and each says so IN ITS OWN WORDS: "--list takes no other
    // argument" tells the caller what to drop, where one message naming all five forms makes them
    // work out which of their arguments was the extra one.
    if list && (outbox || to.is_some() || message.is_some() || reply.is_some() || ack.is_some()) {
        return Err(usage("--list takes no other argument".into()));
    }
    if outbox && (to.is_some() || message.is_some() || reply.is_some() || ack.is_some()) {
        return Err(usage("--outbox takes no other argument".into()));
    }
    if ack.is_some() && (to.is_some() || message.is_some() || reply.is_some()) {
        return Err(usage(
            "--ack drops a collected reply; it takes no other argument".into(),
        ));
    }
    if list || outbox {
        return Ok(Some(MessageCli {
            list,
            outbox,
            reply: None,
            ack: None,
            to: None,
            message: None,
            registry: take("--registry").map(PathBuf::from),
            json,
        }));
    }
    if let Some(token) = ack {
        return Ok(Some(MessageCli {
            list: false,
            outbox: false,
            reply: None,
            ack: Some(token),
            to: None,
            message: None,
            registry: take("--registry").map(PathBuf::from),
            json,
        }));
    }
    // `--reply` ANSWERS; `--to` INITIATES. Both at once names two different recipients, so it is
    // a usage error rather than a precedence rule nobody would remember.
    if let Some(token) = reply {
        if to.is_some() {
            return Err(usage(
                "--reply answers a message; --to starts one. Give one".into(),
            ));
        }
        let message = message.ok_or_else(|| usage("--message is required with --reply".into()))?;
        return Ok(Some(MessageCli {
            list: false,
            outbox: false,
            reply: Some(token),
            ack: None,
            to: None,
            message: Some(message),
            registry: take("--registry").map(PathBuf::from),
            json,
        }));
    }
    let to =
        to.ok_or_else(|| usage("--to is required (or --reply, --ack, --list, --outbox)".into()))?;
    if to.trim().is_empty() {
        return Err(usage("--to needs a session id".into()));
    }
    let message = message.ok_or_else(|| usage("--message is required with --to".into()))?;
    Ok(Some(MessageCli {
        list: false,
        outbox: false,
        reply: None,
        ack: None,
        to: Some(to),
        message: Some(message),
        registry: take("--registry").map(PathBuf::from),
        json,
    }))
}

/// What became of one send.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
    /// The bytes reached the pane.
    Delivered,
    /// The pane could not take it right now; the same command will work shortly.
    Refused,
    /// It will not work by retrying.
    Failed,
}

/// One send's outcome, rendered as one line or one JSON document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct MessageOutput {
    pub(crate) status: Status,
    /// Who it was for, as given.
    pub(crate) to: String,
    /// The sender's own id, so a JSON consumer need not re-read the environment.
    pub(crate) from: String,
    /// Which send to this peer this was, inside the current window.
    pub(crate) hop: u32,
    /// What happened, in the words a human (or an agent) should act on. Never the message text.
    pub(crate) detail: String,
}

/// `0` delivered · `3` try again shortly · `1` failed.
pub(crate) fn exit_code(out: &MessageOutput) -> i32 {
    match out.status {
        Status::Delivered => 0,
        // The 3 family means "ask again under the same arguments", exactly as it does for a
        // spawn receipt that is still `in_progress`: the pane state that refused is transient.
        Status::Refused => 3,
        Status::Failed => 1,
    }
}

pub(crate) fn render_json(out: &MessageOutput) -> String {
    let mut value = serde_json::to_value(out).unwrap_or(serde_json::Value::Null);
    if let Some(map) = value.as_object_mut() {
        map.insert("exit_code".into(), exit_code(out).into());
        map.insert("ok".into(), (out.status == Status::Delivered).into());
    }
    // Every field is a string, a number or a bool, so this cannot fail.
    serde_json::to_string_pretty(&value).unwrap_or_default()
}

pub(crate) fn render_plain(out: &MessageOutput) -> String {
    match out.status {
        Status::Delivered => format!("delivered → {} ({})", out.to, out.detail),
        Status::Refused => format!("not delivered → {}: {} — try again", out.to, out.detail),
        Status::Failed => format!("failed → {}: {}", out.to, out.detail),
    }
}

/// One reachable session, as `--list` reports it: [`SessionSummary`] plus the one fact only this
/// command knows.
///
/// Fields are added to `SessionSummary`'s single constructor, NEVER here: the dashboard reads the
/// same projection, and a hand-built field is how this surface already printed `display_name` raw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Peer {
    #[serde(flatten)]
    pub(crate) summary: SessionSummary,
    /// This is the session running the command — sending to it is refused. The one fact the
    /// projection cannot hold, because it is about the CALLER rather than the row.
    #[serde(rename = "self")]
    pub(crate) is_self: bool,
}

pub(crate) fn render_list_json(path: &Path, peers: &[Peer]) -> String {
    // Strings and bools only, so this cannot fail.
    serde_json::to_string_pretty(
        &serde_json::json!({ "registry": path.to_string_lossy(), "sessions": peers }),
    )
    .unwrap_or_default()
}

/// The replies waiting here, as the collector reads them. `OutboxReply` serializes itself, so the
/// wire shape has ONE definition and the far side cannot drift from the near one.
pub(crate) fn render_outbox_json(
    path: &Path,
    replies: &[agent_manager::message::OutboxReply],
) -> String {
    serde_json::to_string_pretty(
        &serde_json::json!({ "registry": path.to_string_lossy(), "replies": replies }),
    )
    .unwrap_or_default()
}

/// For a human at a terminal. The TOKEN is what an ack needs, so it is on the line.
pub(crate) fn render_outbox_plain(
    path: &Path,
    replies: &[agent_manager::message::OutboxReply],
) -> String {
    if replies.is_empty() {
        return format!("no replies waiting ({})", path.display());
    }
    replies
        .iter()
        .map(|reply| {
            // One line each, so a long reply cannot push the next token off the screen.
            let short: String = one_line(&reply.text).chars().take(60).collect();
            // `from` IS SANITIZED TOO: the writer declares it, so it is agent-authored text on the
            // same line and no more trustworthy than the body.
            format!(
                "{} \u{b7} from {} \u{b7} {short}",
                one_line(&reply.token),
                one_line(&reply.from)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Agent-authored text, safe to put on a terminal line.
///
/// EVERY control byte goes, not just the newline. This text was written by another machine's agent
/// into a file this host does not own, and it is printed straight to a terminal — so ESC (and the
/// OSC and CSI sequences it opens), CR, and BEL would be executed by the terminal rather than
/// shown. DESIGN.md requires escaping agent-authored text that reaches a control sequence; this is
/// the broader case of the same rule, done locally rather than through `advise::sanitize_control_
/// bytes`, which is for harness-quoted worker text.
fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// The document a SUCCESSFUL `--ack` prints under `--json`.
///
/// HERE, not hand-rolled in `main`'s dispatch arm, which is where it was: every sibling document
/// comes from a `render_*` in this module, and a `serde_json::json!` inline in the dispatch could
/// drift from them without anything noticing. Same keys an agent already branches on for this
/// command.
pub(crate) fn render_ack_json(detail: &str) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "status": "delivered",
        "detail": detail,
        "exit_code": 0,
        "ok": true,
    }))
    .unwrap_or_default()
}

/// The document a FAILED `--list` prints under `--json`, on stdout, alongside its exit 1. Same keys
/// a send's envelope carries (`status`, `detail`, `exit_code`, `ok`), because that is what an agent
/// already branches on for this command — and `docs/SPEC.md` requires a JSON command to print JSON
/// on a nonzero exit, so that an agent reads the document rather than the code alone.
pub(crate) fn render_list_error_json(why: &str) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "status": "failed",
        "detail": why,
        "exit_code": 1,
        "ok": false,
    }))
    .unwrap_or_default()
}

pub(crate) fn render_list_plain(path: &Path, peers: &[Peer]) -> String {
    if peers.is_empty() {
        return format!(
            "no sessions in {} — is --registry right?",
            path.to_string_lossy()
        );
    }
    peers
        .iter()
        .map(|p| {
            let s = &p.summary;
            let mut tags = Vec::new();
            if p.is_self {
                tags.push("this session".to_string());
            }
            if !s.live {
                tags.push("no agent running".to_string());
            }
            if s.attached {
                tags.push("a human is attached".to_string());
            }
            // THE STATE LEADS, because "can I reach it" is the second question and "what is it
            // doing" is the first. A waiting decision is named with how long it has waited, by
            // the same `age_label` ladder the rows use — a second duration format is a second
            // answer to the same question.
            let state = if s.needs_you {
                match s.waiting_s {
                    Some(waited) => {
                        format!("needs you {}", crate::display::age_label(Some(0), waited))
                    }
                    None => "needs you".to_string(),
                }
            } else if s.working == Some(true) {
                "working".to_string()
            } else {
                // THROUGH THE SAME MAPPER THE DASHBOARD DRAWS, so one surface cannot call a row
                // `idle` while the other calls it `fresh`. The `state` FIELD beside this line is
                // untouched: `--json` is read by other builds, this line is read by a person.
                match agent_manager::view::Posture::from_label(&s.state) {
                    Some(posture) => crate::display::posture_word(posture).to_string(),
                    // A word this build does not know is a NEWER host's. Print what it said rather
                    // than inventing a posture for it.
                    None => s.state.clone(),
                }
            };
            // "reachable" STAYS, and is not replaced by the state: the message skill tells an
            // agent that only a session reading `reachable` can accept a message now, so the word
            // is load-bearing rather than decoration. The state answers a DIFFERENT question — a
            // reachable peer can still be mid-turn, and a blocked one is still reachable.
            if tags.is_empty() {
                tags.push("reachable".to_string());
            }
            tags.insert(0, state);
            // The id comes FIRST and alone, because it is the only field `--to` accepts.
            let named = match &s.name {
                Some(name) => format!("{} ({name})", s.id),
                None => s.id.clone(),
            };
            format!("{named}  {}  {}  — {}", s.engine, s.root, tags.join(", "))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The tmux socket NAME this pane's server is on, from `$TMUX`
/// (`<socket-path>,<pid>,<window>`), or `None` outside tmux.
pub(crate) fn socket_from_tmux_env(tmux_var: &str) -> Option<String> {
    let path = tmux_var.split(',').next()?;
    if path.is_empty() {
        return None;
    }
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
}

/// Where this session records its sends to `peer`.
///
/// The id comes from the registry, but it still becomes a FILENAME here, so anything that is
/// not plainly a name is replaced rather than trusted — a `..` segment would otherwise escape
/// the session's own directory.
/// The id to use, when an address turned out to be a NAME.
///
/// Shared by the local arm and `send_across_hosts` so the two surfaces cannot drift — they already
/// had: locally a name was refused WITH the id, and across hosts it answered "is gone from the
/// list", so the sender believed a live peer was dead. Measured from a second machine on
/// 2026-12-19 and again on `36b7112`. Ids are pre-qualified by the caller, so the cross-host arm
/// can pass `agent-manager@laptop` and this never has to know about hosts.
/// → `docs/decisions.md`, "a name across hosts is refused with the id, like a name at home".
fn name_hint(by_name: &[String], to: &str) -> String {
    match by_name {
        [] => "no session with that id — see --list".to_string(),
        [only] => format!("no session with that id; {only} is the one named {to} — use that"),
        several => format!(
            "no session with that id, and {} sessions are named {to} ({}) — a name is not an \
             address, so pick one id",
            several.len(),
            several.join(", ")
        ),
    }
}

fn hop_path(state_dir: &Path, peer: &str) -> PathBuf {
    let stem: String = peer
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    state_dir.join("message-hops").join(format!("{stem}.json"))
}

/// Everything the command reads from outside itself, injected so every arm is testable.
pub(crate) struct MessageDeps<'a> {
    /// `PMTUI_SESSION`, `PMTUI_STATE_DIR`, `TMUX`.
    pub(crate) env: &'a dyn Fn(&str) -> Option<String>,
    pub(crate) clock: &'a dyn Clock,
    /// Built from the resolved socket; `None` when a driver could not be made.
    pub(crate) driver: &'a dyn Fn(&str) -> Option<Box<dyn tmux::Driver>>,
    /// `~/.config/pmd/registry.json`.
    pub(crate) default_registry: &'a dyn Fn() -> PathBuf,
}

fn failed(to: &str, from: &str, hop: u32, detail: impl Into<String>) -> MessageOutput {
    MessageOutput {
        status: Status::Failed,
        to: to.into(),
        from: from.into(),
        hop,
        detail: detail.into(),
    }
}

/// Every reply waiting on THIS host, oldest first.
///
/// IT SCANS EVERY SESSION, because the token names the SENDER's session while the file sits under
/// whichever LOCAL session answered — and the dashboard reaching in over ssh knows neither. That
/// is also why the form takes no session argument: a remote caller has no `PMTUI_STATE_DIR` for
/// somebody else's session, so only this side can enumerate them.
///
/// A LISTING IS NOT AN OUTCOME: exit 0 whenever the registry could be read, like `--list` and
/// `spawn --status`. An unreadable or malformed entry is SKIPPED rather than failing the listing —
/// one bad file must not hide every other reply.
///
/// WHAT THIS DOES NOT DO: it does not check that anyone invited the reply. An outbox directory is
/// ordinary agent-writable state, so a local agent on this host can drop a file in without the CLI,
/// naming a token it was never given. The nonce check that makes a forgery useless belongs to the
/// COLLECTOR on the sender's machine ([`crate::collect::plan`]), which drops a reply no invitation
/// names, one from the wrong host, and one whose invitation has expired. So every line here is
/// unauthenticated BY DESIGN. → `docs/decisions.md`, "an outbox is attacker-writable".
pub(crate) fn run_outbox(
    cli: &MessageCli,
    deps: &MessageDeps<'_>,
) -> Result<(PathBuf, Vec<agent_manager::message::OutboxReply>), String> {
    let (path, registry) = load_registry(cli, deps)?;
    let mut replies: Vec<(PathBuf, agent_manager::message::OutboxReply)> = Vec::new();
    for dir in outbox_dirs(&registry) {
        replies.extend(read_outbox_dir(&dir));
    }
    // OLDEST FIRST, so a peer that answered twice is delivered in the order it spoke; then by
    // token, because `at` has one-second resolution and `read_dir` order is not defined — without
    // the tiebreak two replies in one tick come back in a different order each call.
    replies.sort_by(|a, b| (a.1.at, &a.1.token).cmp(&(b.1.at, &b.1.token)));
    Ok((path, replies.into_iter().map(|(_, reply)| reply).collect()))
}

/// Every outbox directory on this host. ONE definition, shared with [`run_ack`]: the job filter and
/// the path construction had a copy each, so a fix had to land twice.
fn outbox_dirs(registry: &Registry) -> impl Iterator<Item = PathBuf> + '_ {
    registry
        .projects
        .iter()
        // A JOB IS NOT A PEER, so nothing ever hands one a reply token.
        .filter(|entry| !entry.is_job())
        .map(|entry| outbox_dir(&ProjectPaths::for_session(&entry.root, &entry.id).state_dir()))
}

/// The readable replies in one outbox, with the file each came from.
///
/// BOUNDED AND REGULAR-FILES-ONLY, because this directory is attacker-writable and these bytes
/// cross an ssh connection: `read_json` is `read_to_string`, so a planted 500 MB file would be held
/// in memory and shipped, and a FIFO (or a symlink to one) would BLOCK THE CALLER FOREVER — hanging
/// the poll. `metadata` follows links deliberately, so the check describes what will be read.
fn read_outbox_dir(dir: &Path) -> Vec<(PathBuf, agent_manager::message::OutboxReply)> {
    let Ok(items) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for item in items.flatten() {
        let file = item.path();
        if file.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let readable = std::fs::metadata(&file).is_ok_and(|m| {
            m.is_file() && m.len() <= agent_manager::message::OUTBOX_FILE_MAX as u64
        });
        if !readable {
            continue;
        }
        if let Ok(reply) =
            agent_manager::state::read_json::<agent_manager::message::OutboxReply>(&file)
        {
            found.push((file, reply));
        }
    }
    found
}

/// Drop one collected reply. IDEMPOTENT: acking a token that is not there is done, not an error,
/// because the sender acks after delivery and a retried ack must not fail.
///
/// IT COMPARES, IT DOES NOT JOIN, and that is the whole security of this function. Building a path
/// out of the argument was an arbitrary-file-delete: `ReplyToken::parse` constrained only the
/// NONCE, so `/tmp/x.<16 hex>` passed and `Path::join` with an ABSOLUTE path discards the directory
/// it was joined to. The id is now one path component (see `ReplyToken::parse`) AND the argument
/// never becomes a path — it is matched against the token INSIDE each file, which also means a
/// file whose name disagrees with its body can still be dropped. Reading the name instead left
/// such a file undeletable, so the sender acked, believed it done, and had the reply typed into a
/// human's pane again on every poll forever.
/// → `docs/decisions.md`, "a reply token's id is one path component".
///
/// EVERY COPY GOES, and one failure does not end the scan: two sessions can hold the same token,
/// and dropping only the first left the other to be redelivered for ever.
pub(crate) fn run_ack(cli: &MessageCli, deps: &MessageDeps<'_>) -> Result<String, String> {
    let token = cli.ack.as_deref().unwrap_or_default();
    // THE TOKEN IS CHECKED BEFORE THE REGISTRY IS READ, deliberately: `--ack <garbage>` against an
    // unreadable registry must say the token is wrong, which the caller can fix, rather than name a
    // registry problem that is beside the point. Extracting `drop_token` reordered these two and
    // review caught it.
    if agent_manager::message::ReplyToken::parse(token).is_none() {
        return Err(format!(
            "{token:?} is not a reply token — use the one the reply carried"
        ));
    }
    let (_, registry) = load_registry(cli, deps)?;
    let dropped = drop_token(&registry, token)?;
    Ok(match dropped {
        0 => format!("{token}: nothing waiting"),
        1 => format!("{token}: dropped"),
        n => format!("{token}: dropped {n} copies"),
    })
}

/// Delete every outbox entry carrying `token`, returning how many went.
///
/// SHARED with `pmtui serve --stdio`, which acks over the duplex channel instead of a command line
/// — two copies of this would mean two places to get the path handling right, and the path
/// handling here is the security of the whole surface (see [`run_ack`]).
pub(crate) fn drop_token(registry: &Registry, token: &str) -> std::result::Result<usize, String> {
    if agent_manager::message::ReplyToken::parse(token).is_none() {
        return Err(format!(
            "{token:?} is not a reply token — use the one the reply carried"
        ));
    }
    let mut dropped = 0usize;
    let mut failed: Vec<String> = Vec::new();
    for dir in outbox_dirs(registry) {
        for (file, reply) in read_outbox_dir(&dir) {
            if reply.token != token {
                continue;
            }
            match std::fs::remove_file(&file) {
                Ok(()) => dropped += 1,
                // Already gone is done. Anything else would have the reply redelivered, so it is
                // collected and reported AFTER the scan rather than ending it.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => failed.push(format!("{}: {e}", file.display())),
            }
        }
    }
    if !failed.is_empty() {
        return Err(format!(
            "cannot drop {token} ({dropped} dropped, {} refused): {}",
            failed.len(),
            failed.join("; ")
        ));
    }
    Ok(dropped)
}

/// Resolve the registry path, then load it.
///
/// THREE ANSWERS, IN THIS ORDER: `--registry`, then `PMTUI_REGISTRY` (which pmtui and pmd put in
/// every managed terminal), then the default path — reached only outside a managed session.
pub(crate) fn load_registry(
    cli: &MessageCli,
    deps: &MessageDeps<'_>,
) -> Result<(PathBuf, Registry), String> {
    let path = cli
        .registry
        .clone()
        .or_else(|| {
            (deps.env)(tmux::ENV_REGISTRY)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        })
        .unwrap_or_else(|| (deps.default_registry)());
    let registry = Registry::load(&path).map_err(|error| {
        format!(
            "cannot read the registry at {}: {error}",
            path.to_string_lossy()
        )
    })?;
    Ok((path, registry))
}

/// The tmux session that carries a row's agent — the same name pmd and pmtui use, never
/// re-derived, so all three can never disagree about which pane belongs to a session.
fn target_of(entry: &agent_manager::registry::ProjectEntry) -> SendTarget {
    // The TIER IS READ, never assumed. It is the difference between "pmd will start it"
    // (retryable) and "nothing will" (a dead end), and it is the dial pmtui's `m` writes — so it
    // comes from the same per-session `config.json` the daemon reads, on every invocation.
    let paths = ProjectPaths::for_session(&entry.root, &entry.id);
    let tier = agent_manager::state::read_json::<Config>(&paths.config())
        .ok()
        .map(|config| config.autonomy);
    SendTarget {
        instance: None,
        // `message --to` resolves a peer in ONE registry, which is one machine's.
        host: None,
        id: entry.id.clone(),
        root: entry.root.clone(),
        session: tmux::session_name(&entry.id, &entry.root),
        agent_loop: entry.mode == Mode::AgentLoop,
        driven: entry.enabled && agent_manager::daemon::pmd_drives_row(entry.mode, tier),
        // shortcut: always the loop pane, so a session whose agent is in a detached `pmchat-`
        // REPL instead reads as "no agent running" rather than being reached there; upgrade by
        // mirroring `App::resolve_send_pane` if messaging a paused-with-open-chat session matters.
        in_chat: false,
        // The row's own engine. The gate's codex question is meaningless on any other pane and
        // refused every send there while it was asked blind.
        engine: entry.engine,
    }
}

/// How long the listing waits between a pane's two captures.
///
/// ONE HOST'S LISTING PAYS IT ONCE, not once per row — and each host's poll thread runs its own
/// listing in parallel, so the fleet's wall-clock cost is one interval rather than one per host.
/// Long enough that a streaming agent writes
/// something in the window, short enough that an agent calling `--list` to find a peer does not
/// notice: measured against a real claude pane, a turn in flight moves the transcript well inside
/// this. A pane that does not move is reported NOT KNOWN rather than idle, so erring short costs
/// information and never correctness.
const ACTIVITY_RECHECK: std::time::Duration = std::time::Duration::from_millis(400);

/// `--list`: every session in the registry, with whether a message could land there.
pub(crate) fn run_list(
    cli: &MessageCli,
    deps: &MessageDeps<'_>,
) -> Result<(PathBuf, Vec<Peer>), String> {
    let (path, registry) = load_registry(cli, deps)?;
    let me = (deps.env)(ENV_SESSION).unwrap_or_default();
    let now = deps.clock.now();
    // THE SOCKET, FROM `$TMUX` OR THE DEFAULT. Inside a managed pane `$TMUX` names the server this
    // fleet runs on. Over ssh it is UNSET — and that left the listing with no driver at all, so
    // every row crossed the wire as `live: false` and, worse, `working: null`: nothing could say a
    // far session was busy, and a remote row could never go green while its agent executed. The
    // default is what `pmd` uses, so falling back to it answers the common fleet; a host whose pmd
    // owns another socket is no worse off than before, because `--list` carries no `--socket` and
    // ADDING one would make every un-upgraded host fail the poll outright with exit 2.
    let driver = (deps.env)("TMUX")
        .as_deref()
        .and_then(socket_from_tmux_env)
        .or_else(|| Some(agent_manager::remote::host::DEFAULT_SOCKET.to_string()))
        .and_then(|socket| (deps.driver)(&socket));
    // TWO PASSES, because ONE CAPTURE CANNOT TELL A WORKING CLAUDE FROM AN IDLE ONE. Claude keeps
    // its composer box on screen for the whole turn, so `classify_pane_styled` reads a pane that is
    // streaming as Idle — which is why "only Busy counts" left the reported bug unfixed for the
    // engine it was reported against. What separates them is MOVEMENT above the prompt row, and
    // that needs two captures: the dashboard gets them from successive frames, and this gets them
    // from one sleep. `idle_fingerprint` hashes only what is above the last prompt row, so the
    // composer and the footer's own clock and context counter are excluded and cannot fake work.
    //
    // Views first and summaries after, so `SessionSummary` keeps its ONE constructor rather than
    // being patched up afterwards.
    struct Row {
        entry: agent_manager::registry::ProjectEntry,
        view: ProjectView,
        /// The live pane to re-read, and what its transcript hashed to the first time. `None` when
        /// there is nothing to settle: no pane, or already positively Busy.
        recheck: Option<(String, u64)>,
    }
    let mut rows: Vec<Row> = registry
        .projects
        .iter()
        // A JOB IS NOT A PEER, so it is not in the address book. A job is a headless `claude -p` /
        // `codex exec` run that reports a result and exits: it has no agent waiting for a turn and
        // nothing reads a message to it (`docs/SPEC.md`: the dashboard MUST refuse message on a
        // job row). Listing one would be advice that cannot work, because the dead-end hint for an
        // unknown id says "see --list". A child's progress is `spawn --status`, not this.
        // HIDDEN rather than marked, unlike `self`: you need to know which row is you, whereas a
        // job has no use in a list of who you can talk to.
        .filter(|entry| !entry.is_job())
        .map(|entry| {
            let session = tmux::session_name(&entry.id, &entry.root);
            // A CORPSE IS NOT LIVE, and `has-session` cannot tell: under `remain-on-exit` a pane
            // whose process has exited still LISTS and still shows its last frame, so a capture
            // of it reads as Busy and would report a dead agent as working — for ever, since
            // nothing ages it out. `Driver::pane_dead` says this in its own doc: consult it BEFORE
            // trusting a capture. Mirrors `App::refresh`, which has always taken both.
            let live = driver.as_ref().is_some_and(|d| {
                d.is_alive(&session).unwrap_or(false) && !d.pane_dead(&session).unwrap_or(false)
            });
            // The ledger, config and marker — a pure file read, the same one the dashboard does.
            // A missing or half-written session renders as `fresh` with no stops rather than
            // failing the listing, because `read_agent_loop` already tolerates that.
            let paths = ProjectPaths::for_session(&entry.root, &entry.id);
            let mut view = ProjectView::read_agent_loop(&entry.id, &paths, entry.enabled, now);
            view.session_live = live;
            view.human_attached = live
                && driver
                    .as_ref()
                    .and_then(|d| d.has_clients(&session).ok())
                    .unwrap_or(false);
            let mut recheck = None;
            if let Some(d) = driver.as_ref() {
                if live {
                    if let Ok(styled) =
                        d.capture_tail_styled(&session, crate::app::refresh::ACTIVITY_CAPTURE_LINES)
                        // AN EMPTY CAPTURE ARMS NOTHING. `capture_tail_styled` maps a nonzero tmux
                        // exit to `Ok("")`, so a pane that went away between `has-session` and the
                        // capture must leave this row's `working` exactly as the turn-signal file
                        // left it — and a fingerprint of nothing would call the pane's return
                        // MOVEMENT.
                        && !styled.trim().is_empty()
                    {
                        let plain = tmux::unstyled(&styled);
                        // `pane_is_executing` AND NOT the send gate's `classify_pane_styled`: the
                        // gate answers "may I type here?", where a dialog and a human's unsent
                        // draft are both Busy. Neither is WORK.
                        if tmux::pane_is_executing(&styled) {
                            // An explicit busy banner needs no second look.
                            view.agent_working = Some(true);
                        } else {
                            recheck = Some((session.clone(), tmux::idle_fingerprint(&plain)));
                        }
                    }
                } else {
                    // NOT LIVE IS KNOWABLE FROM ONE READ, unlike idle: a terminal that is gone —
                    // or a corpse under `remain-on-exit` — cannot be working. There is no second
                    // `pane_dead` probe here: `live` above already took it, and asking again of a
                    // session `has-session` refused answers `Ok(false)` whatever is true.
                    view.agent_working = Some(false);
                }
            }
            Row {
                entry: entry.clone(),
                view,
                recheck,
            }
        })
        .collect();

    // ONE SLEEP FOR THE WHOLE FLEET, not one per row: every pane is re-read after the same pause,
    // so a ten-session host pays `ACTIVITY_RECHECK` once rather than ten times.
    if let Some(d) = driver.as_ref()
        && rows.iter().any(|r| r.recheck.is_some())
    {
        std::thread::sleep(ACTIVITY_RECHECK);
        for row in rows.iter_mut() {
            let Some((session, before)) = row.recheck.as_ref() else {
                continue;
            };
            if let Ok(styled) =
                d.capture_tail_styled(session, crate::app::refresh::ACTIVITY_CAPTURE_LINES)
                // AN EMPTY SECOND CAPTURE IS NO ANSWER, not movement. A nonzero tmux exit reads as
                // `Ok("")`, so a pane killed, removed or restarted inside the window would hash to
                // the empty constant, differ from any real transcript, and report a DEAD agent as
                // working — the false green this path exists to avoid, with the race widened from
                // microseconds to the whole recheck. Changing no answer is what
                // `Capture::Unreachable` does for the preview, for the same reason.
                && !styled.trim().is_empty()
            {
                // MOVED means working. STILL means NOT KNOWN, never `false`: one short window is
                // weaker evidence than the dashboard's cross-tick gate, and claude can sit silent
                // through a tool call — so claiming idle here would be the mirror of the false
                // green this whole path exists to avoid.
                if tmux::idle_fingerprint(&tmux::unstyled(&styled)) != *before {
                    row.view.agent_working = Some(true);
                }
            }
        }
    }

    let peers = rows
        .into_iter()
        .map(|mut row| {
            // A FROZEN LEDGER DOES NOT OUTRANK A WORKING AGENT, the same correction `App::refresh`
            // applies. Without it a far Standard row that is genuinely mid-turn but still holds a
            // stale `needs-you.json` crosses as `needs you` — `status_category` tests
            // `needs_attention()` BEFORE the Standard arm — so it never goes green and is counted
            // on its header as needing a human it does not need.
            //
            // AND `Fresh` IS AS FROZEN AS `needs you`, which this gate missed: a session that is
            // plainly working exported `state: "fresh"` beside `working: true`, so the receiving
            // dashboard drew a filled glyph next to the word `idle`. Measured on this repo's own
            // session and reported by the human from the far dashboard. The dashboard's own
            // `refresh` was widened first and this surface was not, because a wholesale revert
            // here cleared a different regression and took the widening with it.
            //
            // `Some(true)` AND NOT `!= Some(false)`, which is the difference from `refresh`. This
            // command has no cross-tick state: `None` here means one short recheck found NO
            // movement, the opposite of the dashboard's "not yet confirmed idle". `pmtui-codex`
            // measured what sharing that reading costs — a quiet pane with an open Publish stop
            // crossed as `working, needs_you: false`.
            if !agent_manager::daemon::pmd_drives_row(row.entry.mode, row.view.tier)
                && (row.view.posture.needs_attention() || row.view.posture == Posture::Fresh)
                && row.view.agent_working == Some(true)
            {
                row.view.posture = Posture::Working;
                row.view.next_action = "working".to_string();
            }
            Peer {
                // NOT CONFIRMED: this command has no cross-tick state, so `working` carries one
                // short recheck rather than the dashboard's pane confirmation.
                summary: SessionSummary::of(&row.entry, &row.view, now, false),
                is_self: row.entry.id == me,
            }
        })
        .collect();
    Ok((path, peers))
}

/// Deliver one message. Every refusal names what to do about it.
pub(crate) fn run_message(cli: &MessageCli, deps: &MessageDeps<'_>) -> MessageOutput {
    let to = cli.to.clone().unwrap_or_default();
    let text = cli.message.clone().unwrap_or_default();
    let from = (deps.env)(ENV_SESSION).unwrap_or_default();
    if from.is_empty() {
        return failed(
            &to,
            &from,
            0,
            "PMTUI_SESSION is not set — run this inside a pmtui-managed session",
        );
    }
    // SELF-SEND IS A LOOP, not a no-op: the message lands as this agent's own next turn, which
    // nudges it to act, which can send again.
    if to == from {
        return failed(
            &to,
            &from,
            0,
            "that is this session — pick another from --list",
        );
    }
    // ANSWERING TOUCHES NO SESSION LIST, NO PANE AND NOT `send_precheck`. That gate's refusals
    // are pane-shaped ("press Enter and paste it there"), which is nonsense for a file write, and
    // `OutboxReply::refusal` covers the same two cases — empty and too long — with a reply's own
    // bound and wording. It checks nothing else, so nothing is lost by dispatching above it.
    if let Some(token) = cli.reply.clone() {
        let Some(state_dir) = (deps.env)(ENV_STATE_DIR).map(PathBuf::from) else {
            return failed(
                &token,
                &from,
                0,
                "PMTUI_STATE_DIR is not set — run this inside a pmtui-managed session",
            );
        };
        return write_outbox_reply(deps, &token, &from, &text, &state_dir);
    }
    if let Some(SendPlan::Refuse(why)) = send_precheck(&text) {
        return failed(&to, &from, 0, why);
    }
    let Some(state_dir) = (deps.env)(ENV_STATE_DIR).map(PathBuf::from) else {
        return failed(
            &to,
            &from,
            0,
            "PMTUI_STATE_DIR is not set — run this inside a pmtui-managed session",
        );
    };
    // ANOTHER MACHINE'S FLEET, resolved before the local registry is even read: an id is unique
    // within ONE registry, so `bot@devbox` is not a row this machine has and the lookup below
    // would answer "no session with that id" for a peer that exists. The remote arm sits ABOVE
    // every local gate for the same reason it does in the dashboard — see `docs/decisions.md`.
    let addr = Address::parse(&to);
    if addr.host.is_some() {
        return send_across_hosts(cli, deps, &addr, &from, &text, &state_dir);
    }
    let (registry_path, registry) = match load_registry(cli, deps) {
        Ok(loaded) => loaded,
        Err(message) => return failed(&to, &from, 0, message),
    };
    if registry.projects.is_empty() {
        return failed(
            &to,
            &from,
            0,
            format!(
                "no sessions in {} — is --registry right?",
                registry_path.to_string_lossy()
            ),
        );
    }
    let Some(entry) = registry.projects.iter().find(|entry| entry.id == to) else {
        // A NAME IS NOT AN ADDRESS, and a human's own word for a session usually is its name:
        // `start-up` is called `gpubox`. Names are not unique (`normalize_display_name` enforces
        // nothing), so this NEVER delivers on one — it only turns a dead end into the id to use.
        let by_name: Vec<String> = registry
            .projects
            .iter()
            .filter(|entry| entry.display_name.as_deref() == Some(to.as_str()))
            .map(|entry| entry.id.clone())
            .collect();
        return failed(&to, &from, 0, name_hint(&by_name, &to));
    };
    // A JOB IS NOT A PEER. Refused HERE — before the hop ledger, so it costs no budget — and in the
    // 1 family, not 3: a job reports and exits, so it never becomes messageable and "ask again" is a
    // loop with no exit. Without this the pane would decide, and it decides by a glyph.
    if entry.is_job() {
        return failed(
            &to,
            &from,
            0,
            "that is a child job, not a peer — a job reports a result and exits, so nothing reads \
             a message to it; ask about it with `pmtui spawn --status`",
        );
    }
    let target = target_of(entry);
    // The hop ledger is consulted BEFORE the pane is touched, so a refused send costs nothing,
    // and advanced only once the limit allows it — a send the pane then refuses still counts,
    // because a retry loop against a busy peer is the same runaway this bounds.
    let now = deps.clock.now();
    let path = hop_path(&state_dir, &to);
    let previous = agent_manager::state::read_json::<Hops>(&path).ok();
    let Some(hops) = next_hop(previous, now) else {
        return failed(
            &to,
            &from,
            HOP_MAX,
            format!(
                "{HOP_MAX} messages to {to} already in the last {} minutes — \
                 a reply loop is bounded here; wait it out or tell a human",
                HOP_WINDOW_S / 60
            ),
        );
    };
    if let Err(error) = agent_manager::state::write_json_atomic(&path, &hops) {
        return failed(
            &to,
            &from,
            hops.count,
            format!("cannot record the hop: {error}"),
        );
    }

    let Some(socket) = (deps.env)("TMUX").as_deref().and_then(socket_from_tmux_env) else {
        return failed(
            &to,
            &from,
            0,
            "not inside tmux ($TMUX is unset), so there is no pane to write to",
        );
    };
    let Some(driver) = (deps.driver)(&socket) else {
        return failed(
            &to,
            &from,
            0,
            format!("cannot reach the tmux server {socket}"),
        );
    };

    let probe = send::probe(&*driver, &target);
    let plan = send_decision(&target, &probe);
    if let SendPlan::Refuse(why) = plan {
        return MessageOutput {
            // ONE PREDICATE, shared with `pmtui session --message`: this used to match refusal
            // STRINGS and ignore `driven`, so the two surfaces reported different families for
            // the same pane and a reworded refusal would have moved one of them silently.
            status: if send::refusal_is_terminal(&target, &probe) {
                Status::Failed
            } else {
                Status::Refused
            },
            to,
            from,
            hop: hops.count,
            detail: why,
        };
    }
    match send::write_to_pane(
        &*driver,
        &target,
        &envelope(&from, Reply::ToPeer(&from), hops.count, &text),
    ) {
        Ok(()) => MessageOutput {
            status: Status::Delivered,
            detail: "it arrives as their next turn".into(),
            to,
            from,
            hop: hops.count,
        },
        // The write path's refusals are transient by construction — the lock was busy, a client
        // attached, the pane changed while we waited — with ONE exception, and it is the one that
        // matters most. A failed SUBMIT PROOF means the bytes were pasted and every Enter left them
        // in the composer: another attempt cannot clear them, only a person can. Answering 3 there
        // would be telling the sender to "ask again under the SAME arguments" forever, so it is 1,
        // and the detail names what a human has to do.
        Err(error) => {
            let detail = format!("{error:#}");
            MessageOutput {
                status: if detail.contains(tmux::SUBMIT_UNPROVEN) {
                    Status::Failed
                } else {
                    Status::Refused
                },
                detail,
                to,
                from,
                hop: hops.count,
            }
        }
    }
}

/// Where this session's open reply invitations live. One file per token, under the sender's own
/// state directory, so a reply is matched without any shared store between machines.
fn invite_dir(state_dir: &Path) -> PathBuf {
    state_dir.join("reply-invites")
}

/// A 64-bit nonce as `NONCE_HEX_LEN` hex characters. Derived from a v4 uuid rather than a second
/// random source, so there is ONE place in this repo that mints randomness.
fn mint_reply_nonce() -> String {
    agent_manager::job_engine::mint_uuid_v4()
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .take(agent_manager::message::NONCE_HEX_LEN)
        .collect()
}

/// Where replies wait on THIS host for the sender's dashboard to collect.
fn outbox_dir(state_dir: &Path) -> PathBuf {
    state_dir.join("outbox")
}

/// Answer a cross-host message: write the reply to this host's outbox under the token the envelope
/// gave. The sender matches that token against its own invitations, so an entry nobody invited is
/// dropped rather than typed into a pane.
///
/// NO PANE AND NO REGISTRY. The recipient of this reply is on another machine; nothing local is
/// being typed into, which is why this arm sits above every registry read.
fn write_outbox_reply(
    deps: &MessageDeps<'_>,
    token: &str,
    from: &str,
    text: &str,
    state_dir: &Path,
) -> MessageOutput {
    let reply = agent_manager::message::OutboxReply {
        token: token.to_string(),
        from: from.to_string(),
        text: text.to_string(),
        at: deps.clock.now(),
    };
    // REFUSED HERE SO THE AGENT IS TOLD NOW, rather than discovering later that nothing arrived.
    // All three refusals are terminal — none becomes valid by retrying. The COLLECTOR re-checks
    // only the token arm (`fleet::fetch_outbox`), because a file this writer never wrote can still
    // appear in the directory; the other two it leaves to `collect::plan`, which drops an empty
    // reply silently and reports an over-long one as `DROP_TOO_LONG`.
    if let Some(why) = reply.refusal() {
        return failed(token, from, 0, why);
    }
    let dir = outbox_dir(state_dir);
    // OLDEST FIRST OUT, so a peer that keeps answering cannot fill somebody else's disk. Counted
    // before the write, so the cap is the number that can WAIT rather than the number plus one.
    prune_outbox(
        &dir,
        agent_manager::message::OUTBOX_MAX_ENTRIES.saturating_sub(1),
    );
    let path = dir.join(format!("{token}.json"));
    match agent_manager::state::write_json_atomic(&path, &reply) {
        Err(error) => failed(token, from, 0, format!("cannot write the reply: {error}")),
        Ok(()) => MessageOutput {
            status: Status::Delivered,
            detail: "the reply waits for their dashboard to collect it".into(),
            to: token.to_string(),
            from: from.to_string(),
            hop: 0,
        },
    }
}

/// Keep at most `keep` entries, dropping the OLDEST by modification time. A failure to read the
/// directory leaves it alone: refusing to write a reply because the prune could not run would
/// trade a bounded disk cost for a lost message.
fn prune_outbox(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| {
            let at = e.metadata().and_then(|m| m.modified()).ok()?;
            Some((at, e.path()))
        })
        .collect();
    if files.len() <= keep {
        return;
    }
    files.sort_by_key(|(at, _)| *at);
    for (_, path) in files.iter().take(files.len() - keep) {
        let _ = std::fs::remove_file(path);
    }
}

/// Deliver to a peer in ANOTHER host's fleet, through that host's own `pmtui session --message`.
///
/// The same delegation and the same `shq` quoting the dashboard's `s` uses on a remote row
/// (`App::deliver_remote`), so there is exactly one piece of code that knows how to put text on a
/// far pane. The hop ledger is keyed by the WHOLE address, so six sends to `bot@devbox` do not
/// spend a local `bot`'s budget.
fn send_across_hosts(
    cli: &MessageCli,
    deps: &MessageDeps<'_>,
    addr: &Address,
    from: &str,
    text: &str,
    state_dir: &Path,
) -> MessageOutput {
    let to = addr.as_key();
    let label = addr.host.clone().unwrap_or_default();
    // `pmtui.json` sits beside the registry, so the host list is readable with NO dashboard —
    // which is the whole point of this surface.
    let registry_path = cli
        .registry
        .clone()
        .or_else(|| {
            (deps.env)(tmux::ENV_REGISTRY)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        })
        .unwrap_or_else(|| (deps.default_registry)());
    let settings =
        crate::settings::load(&crate::settings::settings_path(&registry_path)).unwrap_or_default();
    // BY LABEL OR BY SSH TARGET. An envelope carries the ssh target, because the sender cannot
    // know what the recipient's own config calls a machine, so a reply must be able to use it.
    // AND ONE MATCH, OR NONE. Two hosts can carry one label (`display()` is not unique), and a
    // `find` delivered an agent's message to whichever was configured first. The ssh target IS
    // unique, so a reply using it is unaffected — only a label collision refuses. The dashboard's
    // `RemoteFleet::host_by_label` states the rule; this surface has no fleet, so it repeats the
    // predicate and not the reasoning.
    let matching: Vec<_> = settings
        .hosts
        .iter()
        .filter(|h| h.display() == label || h.ssh == label)
        .collect();
    // TWO DIFFERENT PROBLEMS, two messages: one asks the human to add a host, the other to stop
    // two hosts sharing a name. A single wording for both sent them to the wrong edit.
    if matching.len() > 1 {
        return failed(
            &to,
            from,
            0,
            format!(
                "{} hosts in {} answer to {label} — give each a distinct `label`; a message \
                 cannot be delivered to a name that means two machines",
                matching.len(),
                crate::settings::settings_path(&registry_path).to_string_lossy()
            ),
        );
    }
    let Some(host) = matching.into_iter().next().cloned() else {
        return failed(
            &to,
            from,
            0,
            format!(
                "no host {label} in {} — `hosts` is hand-edited; add it there",
                crate::settings::settings_path(&registry_path).to_string_lossy()
            ),
        );
    };
    // THE FAR REGISTRY, asked for rather than assumed: a host on a non-default registry would
    // otherwise have the message applied to the wrong fleet. `fetch_document` is the poll's own
    // reader, so the listing is parsed in exactly one place. One round trip over the ssh master.
    let far_answer = match agent_manager::remote::fleet::fetch_document(&host) {
        Err(why) => return failed(&to, from, 0, format!("{label}: {why}")),
        // ALWAYS `Some` HERE, so there is no arm for the absence. `parse_document` takes
        // `registry` as a REQUIRED String precisely because the two keys together identify a
        // listing, and it wraps it in `Some` on the way out — the `Option` belongs to
        // `HostSnapshot`, which has not been polled yet. An arm for `None` was unreachable, and
        // an unreachable arm is a region no test can ever cover.
        // `unwrap_or_default` rather than a `None` arm: an arm nothing can reach is a region no
        // test can cover, which is how this one got noticed.
        Ok(answer) => answer,
    };
    // A NAME ACROSS HOSTS IS REFUSED WITH THE ID, EXACTLY AS A NAME AT HOME IS.
    //
    // The far listing is already in hand — `fetch_document` returned it one line above — and
    // `SessionSummary` carries the normalized `name` beside the `id`, so this costs no second ssh
    // round trip. Without it the far `session` arm looked the name up as an id, missed, and answered
    // "<name> is gone from the list": the sender was told a LIVE peer was dead. Measured from a
    // second machine, by name and by id back to back, on `36b7112`.
    //
    // ABOVE THE HOP LEDGER, which is the other half of the same measurement: the refusal below
    // advanced the sender's hop count, so a mistyped address spent one of six per ten minutes. The
    // local arm states the rule — a job is "refused HERE — before the hop ledger, so it costs no
    // budget" — and this arm had drifted from it.
    //
    // GATED ON A NAME MATCHING, not on the id being absent. Refusing every absent id would also
    // change the answer for a genuinely missing session and for a far CHILD JOB, which the listing
    // omits by design, and nobody measured either of those.
    // → `docs/decisions.md`, "a name across hosts is refused with the id, like a name at home".
    if !far_answer.sessions.iter().any(|s| s.id == addr.id) {
        let by_name: Vec<String> = far_answer
            .sessions
            .iter()
            .filter(|s| s.name.as_deref() == Some(addr.id.as_str()))
            .map(|s| format!("{}@{label}", s.id))
            .collect();
        if !by_name.is_empty() {
            return failed(&to, from, 0, name_hint(&by_name, &addr.id));
        }
    }
    let far_registry = far_answer.registry.unwrap_or_default();
    // The ledger is consulted and advanced BEFORE the far host is touched, exactly as the local
    // path does, so a refused send still counts against a runaway loop.
    let now = deps.clock.now();
    let hop_file = hop_path(state_dir, &to);
    let previous = agent_manager::state::read_json::<Hops>(&hop_file).ok();
    let Some(hops) = next_hop(previous, now) else {
        return failed(
            &to,
            from,
            HOP_MAX,
            format!(
                "{HOP_MAX} messages to {to} already in the last {} minutes — \
                 a reply loop is bounded here; wait it out or tell a human",
                HOP_WINDOW_S / 60
            ),
        );
    };
    if let Err(error) = agent_manager::state::write_json_atomic(&hop_file, &hops) {
        return failed(
            &to,
            from,
            hops.count,
            format!("cannot record the hop: {error}"),
        );
    }
    // THE INVITATION, written BEFORE the send: a reply that arrives before the record exists would
    // be dropped as uninvited, and a record with no message sent is harmless (it expires). The
    // token is what the far agent replies with — never `--to`, which would resolve in ITS registry.
    let token = agent_manager::message::ReplyToken::mint(from, mint_reply_nonce());
    // THE MINTED TOKEN IS CHECKED BEFORE IT NAMES A FILE, because its id half is `PMTUI_SESSION`
    // and `mint` does not validate. An agent that sets `PMTUI_SESSION=../../x` in its own pane
    // would otherwise have this write escape `reply-invites/`. Not a privilege boundary — that
    // agent can already write where it likes — but it is the same shape as the `--ack` traversal
    // and would also mint a token no collector could match.
    if agent_manager::message::ReplyToken::parse(&token.as_str()).is_none() {
        return failed(
            &to,
            from,
            hops.count,
            format!("this session's own id ({from:?}) cannot be part of a reply token"),
        );
    }
    let invite = agent_manager::message::ReplyInvite {
        // THE ssh TARGET, never what the agent typed after `@`. The host resolves on EITHER
        // spelling above, so recording the typed one left the collector — which only knows this
        // machine's config — comparing a label against an ssh target, dropping and ACKING AWAY a
        // genuine reply. The ssh target is also the unique one: two entries may share a label.
        host: host.ssh.clone(),
        peer: addr.id.clone(),
        from: from.to_string(),
        at: now,
    };
    let invite_path = invite_dir(state_dir).join(format!("{}.json", token.as_str()));
    if let Err(error) = agent_manager::state::write_json_atomic(&invite_path, &invite) {
        return failed(
            &to,
            from,
            hops.count,
            format!("cannot record the reply invitation: {error}"),
        );
    }
    let framed = envelope(from, Reply::WithToken(&token.as_str()), hops.count, text);
    let argv = host.session_argv(&addr.id, &far_registry, &["--message", &framed]);
    let out = match std::process::Command::new(&argv[0])
        .args(&argv[1..])
        .output()
    {
        Ok(out) => out,
        Err(e) => {
            return failed(
                &to,
                from,
                hops.count,
                format!("could not reach {label}: {e}"),
            );
        }
    };
    let detail = crate::app::remote_ops::parse_remote_result(&String::from_utf8_lossy(&out.stdout));
    // THE EXIT CODE DECIDES, never the fact that ssh returned: the far `pmtui session` uses the
    // same families this surface does, so 3 there is 3 here.
    match (out.status.code(), detail) {
        (Some(0), detail) => MessageOutput {
            status: Status::Delivered,
            detail: detail.unwrap_or_else(|| format!("it arrives as their next turn on {label}")),
            to,
            from: from.to_string(),
            hop: hops.count,
        },
        (Some(3), detail) => MessageOutput {
            status: Status::Refused,
            detail: detail.unwrap_or_else(|| format!("{label} cannot take it right now")),
            to,
            from: from.to_string(),
            hop: hops.count,
        },
        (_, Some(detail)) => failed(&to, from, hops.count, detail),
        (_, None) => failed(
            &to,
            from,
            hops.count,
            format!(
                "{label} {}",
                agent_manager::remote::fleet::no_document_reason(out.status.code())
            ),
        ),
    }
}
