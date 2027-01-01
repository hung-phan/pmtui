//! `pmtui session` — one lifecycle action on one session, from the command line.
//!
//! Called over ssh by a dashboard on another machine: those actions write files on the host that
//! owns the session, and one pmtui owns a registry. Needs no dashboard running, and brokers
//! nothing — no verb here creates a row, which only a dashboard may do.
//!
//! THE VERSION-SKEW CONTRACT: every `--json` document carries `"command": "session"`, on EVERY
//! exit including a usage error. An older pmtui answers with its dashboard parser (exit 2,
//! `unknown argument "session"`) and cannot produce that field. A new build's own usage error is
//! also exit 2, so the code alone cannot tell them apart — and matching on error WORDING is the
//! mistake `install.sh --check` already paid for. See `docs/decisions.md`.

use std::path::{Path, PathBuf};

use agent_manager::registry::Registry;
use agent_manager::state::Tier;
use serde::Serialize;

use crate::session_ops::{self, Done, Refusal};

/// The one verb this invocation performs.
#[derive(Debug, PartialEq, Eq, Clone)]
pub(crate) enum Verb {
    Pause,
    Resume,
    Rename(String),
    /// Replace the session's GOAL -- the `brief.md` the nudge injects each wake. Here and not on
    /// `spawn`, for the same reason the dial is: one pmtui owns a registry, so the owning host
    /// writes its own session's files. `m` on a remote row delegates this and `--tier` together.
    SetGoal(String),
    SetTier(Tier),
    SetCadence(u64),
    /// Close the session for good. DESTRUCTIVE, so it needs `--yes`.
    Remove,
    /// DROP THE ROW AND CLAIM NOTHING ABOUT THE CHILD: no kill, no receipt, no worktree prune, no
    /// state purge. For the row whose recorded server has died, which `--remove` refuses for ever.
    /// Needs `--yes`, and names what it kept.
    Forget,
    /// Type one message into the session's pane, as the human's `s` does.
    Message(String),
    /// Restart the agent in place, keeping the tier, the conversation and the goal. On a driven
    /// row the pane is ended and pmd is woken to relaunch; otherwise the launch happens here.
    Restart,
    /// Branch this session's conversation into a NEW Standard session on this host. The only verb
    /// that creates a row, so its document carries the child's id.
    Fork,
    /// A READ VERB: this session's decision audit, so a dashboard on another machine can
    /// draw `v` for it. It writes nothing and takes no lease — the far host has the ledger, and a
    /// ledger is pmd's to write, never a reader's. Its document carries the audit itself.
    Audit,
    /// Settle one open decision: the stop's id and the answer text, already resolved by the
    /// caller between a typed answer and a listed option.
    Answer {
        stop: String,
        text: String,
    },
    /// Make a NEW session on this host from one JSON spec. The only verb with no `--id`: the row
    /// does not exist yet, and its new id is the document's `id`. How a dashboard's `n` creates a
    /// session on another machine.
    Create(Box<crate::create_core::CreateSpec>),
    /// Complete a directory path on THIS host: what the create form's Directory row offers when
    /// `n` aims at another machine. Names no session and writes nothing; it fails, like every verb,
    /// on a registry that cannot be read.
    CompleteDir(String),
    /// A READ VERB: the session's goal and directive, so a dashboard on another machine can open
    /// `g` and `i` on what is there rather than on an empty field.
    Steering,
    /// Replace the session's DIRECTIVE (`directive.md`), as `i` does locally.
    SetDirective(String),
    /// Remove the directive, as `^X^R` does locally.
    RescindDirective,
    /// A READ VERB that LISTS THE JOB ROWS this host holds, so a dashboard on another machine can
    /// draw a far session's children. THE OPPOSITE OF EVERY OTHER VERB HERE, which refuses a job
    /// row (`--audit` deliberately): listing jobs is this verb's whole point. Not a flag on
    /// `message --list`, whose job filter is load-bearing — `--to` a job must fail.
    /// → `docs/decisions.md`, "a far host's child jobs are read through `session --jobs`".
    Jobs,
    /// A READ VERB: the RENDERED transcript tail of a JOB child's own `job.log`, so a dashboard on
    /// another machine can show what a finished far job produced — its pane is gone by then, so a
    /// capture answers nothing. JOB ROWS ONLY, the inverse of every verb above: a session row is
    /// refused here the way a job row is refused there.
    JobLog,
}

impl Verb {
    /// The verb's name on the wire, for the result document.
    fn name(&self) -> &'static str {
        match self {
            Self::Pause => "pause",
            Self::Resume => "resume",
            Self::Rename(_) => "rename",
            Self::SetGoal(_) => "goal",
            Self::SetTier(_) => "tier",
            Self::SetCadence(_) => "cadence",
            Self::Remove => "remove",
            Self::Forget => "forget",
            Self::Restart => "restart",
            Self::Fork => "fork",
            Self::Audit => "audit",
            Self::Message(_) => "message",
            Self::Answer { .. } => "answer",
            Self::Create(_) => "create",
            Self::CompleteDir(_) => "complete_dir",
            Self::Steering => "steering",
            Self::SetDirective(_) => "directive",
            Self::RescindDirective => "rescind_directive",
            Self::Jobs => "jobs",
            Self::JobLog => "job_log",
        }
    }

    /// What the outcome line says happened, in `session_ops`' vocabulary.
    fn past_tense(&self) -> String {
        match self {
            Self::Pause => "paused".into(),
            Self::Resume => "resumed".into(),
            Self::Rename(n) if n.is_empty() => "unnamed".into(),
            Self::Rename(n) => format!("named {n:?}"),
            // The TEXT is not echoed: a goal is prose, often several lines, and a status line that
            // quoted it would be unreadable where every other verb's is one phrase.
            Self::SetGoal(_) => "given a goal".into(),
            Self::SetTier(t) => format!("on {}", tier_word(*t)),
            Self::SetCadence(s) => format!("on a {s}s cadence"),
            Self::Remove => "removed".into(),
            Self::Forget => "forgotten".into(),
            Self::Restart => "restarted".into(),
            Self::Fork => "forked".into(),
            Self::Audit => "read".into(),
            Self::Message(_) => "sent".into(),
            Self::Answer { stop, .. } => format!("answered on {stop}"),
            Self::Create(_) => "created".into(),
            Self::CompleteDir(_) => "completed".into(),
            Self::Steering => "read".into(),
            // Not echoed, for the reason the goal is not.
            Self::SetDirective(_) => "given a directive".into(),
            Self::RescindDirective => "without a directive".into(),
            Self::Jobs => "read".into(),
            Self::JobLog => "read".into(),
        }
    }
}

fn tier_word(t: Tier) -> &'static str {
    match t {
        Tier::Autopilot => "autopilot",
        Tier::Standard => "standard",
    }
}

/// What the command was asked to do.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Args {
    pub(crate) id: String,
    pub(crate) verb: Verb,
    pub(crate) registry: Option<PathBuf>,
    /// Needed because an ssh invocation has no `$TMUX`, which is how `message` finds its socket.
    pub(crate) socket: String,
    pub(crate) json: bool,
    /// `--start-pmd`: start this host's pmd if none runs, for the three verbs whose outcome
    /// waits on one. A DASHBOARD passes it, on a human's keypress; without it this surface only
    /// probes. → `docs/decisions.md`, "a dashboard may ask a far host to start its pmd".
    pub(crate) start_pmd: bool,
    /// `--launched-on`: the tmux server a PERSON says a row ran on, for `--remove` alone. It
    /// answers the silence left by a row whose own records name no server — the row nothing could
    /// clear — and is never read for a row that records one.
    /// → `docs/decisions.md`, "a person may name the server a record never did".
    pub(crate) launched_on: Option<String>,
    /// `--expect-instance`: the row-instance token the asking confirmation was opened against, for
    /// `--remove` and `--message`. Giving it IS asking for the guard, so an invocation with no
    /// confirmation behind it keeps the behaviour this surface always had.
    /// → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
    pub(crate) expect_instance: Option<String>,
    /// `--lines`: how deep a `--job-log` tail to render, already defaulted and clamped by
    /// [`parse`], so the arm has one number and no policy.
    pub(crate) lines: usize,
}

/// `--job-log`'s default DEPTH in rendered lines: EXACTLY what the local preview asks for past its
/// visible window, so a far job's transcript scrolls back as far as a near one's rather than
/// stopping a page in.
///
/// THE CONSTANT ITSELF, not a copy of its value. The two must agree by construction — a duplicated
/// `600` here and there is two numbers that drift the first time one of them is tuned, and nothing
/// would fail when they did.
const JOB_LOG_LINES: usize = crate::render::preview::PREVIEW_SCROLLBACK;

/// Ceiling on `--lines`. The answer is built in memory whole and crosses ssh whole, and no preview
/// can scroll past this, so a caller asking for a million lines is given a deep tail, not a refusal.
const JOB_LOG_LINES_MAX: usize = 4_000;

/// The families the exit code is derived from.
#[derive(Debug)]
pub(crate) enum State {
    /// The files say what was asked. Includes the already-there case.
    Done(Done),
    /// Ask again under the SAME arguments.
    Busy,
    /// Retrying cannot help.
    Failed,
}

/// One result document.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub(crate) struct Output {
    /// ALWAYS `"session"` — the skew discriminator; see the module doc.
    pub(crate) command: &'static str,
    pub(crate) verb: &'static str,
    pub(crate) id: String,
    pub(crate) state: &'static str,
    pub(crate) changed: bool,
    pub(crate) detail: String,
    /// `--audit` only, and the whole point of that verb. Absent everywhere else, so every other
    /// verb's document is byte-identical to before.
    #[serde(skip_serializing_if = "Option::is_none")]
    /// BOXED, because `Output` is returned in a `Result` on every verb and a `SessionAudit`
    /// inline made that error variant large enough for clippy to refuse it.
    pub(crate) audit: Option<Box<agent_manager::view::SessionAudit>>,
    /// `--complete-dir` only; absent everywhere else, and boxed, for the reasons `audit` is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) completion: Option<Box<crate::path_complete::DirCompletion>>,
    /// `--steering` only; absent everywhere else.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) steering: Option<Box<session_ops::Steering>>,
    /// `--jobs` only; absent everywhere else.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) jobs: Option<Vec<agent_manager::view::SessionSummary>>,
    /// `--job-log` only; absent everywhere else. PRESENT AND EMPTY is the answer for a job that has
    /// reported nothing yet — absent means an older far build that does not know the verb.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) job_log: Option<String>,
}

/// A usage error keeps this surface's shape, so the discriminator survives it.
pub(crate) fn usage(verb: &'static str, message: String) -> Output {
    Output {
        command: "session",
        verb,
        id: String::new(),
        state: "usage_error",
        changed: false,
        detail: message,
        audit: None,
        completion: None,
        steering: None,
        jobs: None,
        job_log: None,
    }
}

/// The contract an agent and a dashboard both branch on.
pub(crate) fn exit_code(out: &Output) -> i32 {
    match out.state {
        "done" => 0,
        "busy" => 3,
        "usage_error" => 2,
        _ => 1,
    }
}

/// Printed on EVERY exit, so a caller that asked for JSON never parses an empty string.
pub(crate) fn render(out: &Output, json: bool) -> String {
    if !json {
        return out.detail.clone();
    }
    match serde_json::to_string_pretty(out) {
        Ok(text) => text,
        // Taken only for a `--complete-dir` base that is not UTF-8 (serde refuses such a path).
        // It still answers with the discriminator, because a caller that asked for JSON parses
        // stdout, and the far reader then offers nothing.
        Err(e) => format!("{{\"command\": \"session\", \"detail\": \"{e}\"}}"),
    }
}

/// EVERY ARGUMENT THIS SURFACE ACCEPTS. The value guard tests against this rather than against a
/// leading dash, so a flag cannot be swallowed as a missing value while human prose that happens
/// to start with `--` still travels. Add a new argument here in the same commit that parses it, or
/// the guard stops protecting it.
const KNOWN_FLAGS: &[&str] = &[
    "-h",
    "--help",
    "--json",
    "--id",
    "--registry",
    "--socket",
    "--yes",
    "--pause",
    "--resume",
    "--rename",
    "--goal",
    "--tier",
    "--cadence",
    "--message",
    "--answer",
    "--stop",
    "--remove",
    "--forget",
    "--restart",
    "--fork",
    "--audit",
    "--create",
    "--complete-dir",
    "--steering",
    "--directive",
    "--rescind-directive",
    "--start-pmd",
    "--jobs",
    "--job-log",
    "--lines",
    "--launched-on",
];

/// Is this session's `brief.md` missing or blank? The one question `--tier autopilot` has to ask
/// before it arms a drive, and only the owning host can answer it. [`crate::edit::goal_is_empty`]
/// is the one predicate, shared with the dashboard's own flip.
fn goal_is_empty(root: &Path, id: &str) -> bool {
    crate::edit::goal_is_empty(&agent_manager::state::ProjectPaths::for_session(root, id).brief())
}

/// Hand-rolled like the other two surfaces. A repeated or conflicting verb is a usage error,
/// never last-one-wins.
// The usage error IS the result document, and this runs once per process, so its size is free.
#[allow(clippy::result_large_err)]
pub(crate) fn parse(argv: &[String]) -> Result<Option<Args>, Output> {
    let mut id: Option<String> = None;
    let mut registry: Option<PathBuf> = None;
    let mut socket = agent_manager::remote::DEFAULT_SOCKET.to_string();
    let mut yes = false;
    let mut start_pmd = false;
    let mut launched_on: Option<String> = None;
    let mut stop: Option<String> = None;
    let mut expect_instance: Option<String> = None;
    let mut lines: Option<usize> = None;
    let mut verb: Option<Verb> = None;
    let json = argv.iter().any(|a| a == "--json");
    let mut i = 0;

    let bad = |m: String| Err(usage("session", m));

    while i < argv.len() {
        let arg = argv[i].as_str();
        let value = |what: &str| -> Result<String, Output> {
            match argv.get(i + 1) {
                None => Err(usage("session", format!("{arg} needs {what}"))),
                // A value that is one of THIS SURFACE'S OWN FLAGS is a MISSING value:
                // `--rename --json` once stored the literal name `"--json"`.
                //
                // Tested against the flag LIST, not against a leading dash. FOUR of these
                // arguments carry human prose delegated from the dashboard (`--message`,
                // `--rename`, `--answer`, `--goal`), and a dash test rejected anything a human
                // began with one: typing `--force a rebuild` into the composer on a remote row answered
                // `usage_error` while the identical text on a local row was delivered.
                Some(v) if KNOWN_FLAGS.contains(&v.as_str()) => Err(usage(
                    "session",
                    format!("{arg} needs {what}, but was followed by the flag {v:?}"),
                )),
                Some(v) => Ok(v.clone()),
            }
        };
        let set = |v: Verb, verb: &mut Option<Verb>| -> Result<(), Output> {
            if verb.is_some() {
                return Err(usage(
                    "session",
                    "give exactly one of --pause/--resume/--restart/--fork/--rename/--tier/\
                     --cadence/--goal/--directive/--rescind-directive/--message/--answer/--remove/\
                     --forget/--audit/--steering/--create/--complete-dir/--jobs/--job-log"
                        .into(),
                ));
            }
            *verb = Some(v);
            Ok(())
        };
        match arg {
            "-h" | "--help" => return Ok(None),
            "--json" => i += 1,
            "--id" => {
                if id.is_some() {
                    return bad("--id given twice".into());
                }
                id = Some(value("a session id")?);
                i += 2;
            }
            "--registry" => {
                registry = Some(PathBuf::from(value("a path")?));
                i += 2;
            }
            "--socket" => {
                socket = value("a tmux socket name")?;
                i += 2;
            }
            // Over ssh there is nobody to ask, so a destructive verb is confirmed in the
            // arguments or it does not run.
            "--yes" => {
                yes = true;
                i += 1;
            }
            "--start-pmd" => {
                start_pmd = true;
                i += 1;
            }
            // EMPTY IS NOT AN ANSWER, for `--goal`'s reason: over ssh an empty argument is more
            // likely a shell that expanded to nothing, and `Endpoint::from_recorded` reads an
            // empty socket as "nothing answered" — so it would travel as a vouch and mean none.
            "--launched-on" => {
                let named = value("the tmux socket it ran on")?;
                if named.trim().is_empty() {
                    return bad("--launched-on needs the name of a tmux server".into());
                }
                launched_on = Some(named);
                i += 2;
            }
            "--pause" => {
                set(Verb::Pause, &mut verb)?;
                i += 1;
            }
            "--resume" => {
                set(Verb::Resume, &mut verb)?;
                i += 1;
            }
            "--rename" => {
                let n = value("a name")?;
                set(Verb::Rename(n), &mut verb)?;
                i += 2;
            }
            "--goal" => {
                let g = value("the goal text")?;
                // THE DASHBOARD'S EMPTY-SAVE RULE DOES NOT REACH HERE. There, an empty buffer
                // means "keep what is on disk", because a human can see the field they just
                // cleared; over ssh an empty `--goal` is far more likely a shell that expanded to
                // nothing, and silently reporting success for a write that did not happen is how a
                // far session keeps a stale mandate while its caller believes it was replaced.
                if g.trim().is_empty() {
                    return bad("--goal needs text; it cannot clear a goal".to_string());
                }
                set(Verb::SetGoal(g), &mut verb)?;
                i += 2;
            }
            "--tier" => {
                let raw = value("standard or autopilot")?;
                let t = match raw.as_str() {
                    "autopilot" => Tier::Autopilot,
                    "standard" => Tier::Standard,
                    other => {
                        return bad(format!("--tier takes standard or autopilot, not {other:?}"));
                    }
                };
                set(Verb::SetTier(t), &mut verb)?;
                i += 2;
            }
            "--message" => {
                let text = value("the message text")?;
                set(Verb::Message(text), &mut verb)?;
                i += 2;
            }
            // `--stop` is the decision's id, not a verb of its own: it only qualifies `--answer`,
            // and it may be given on either side of it.
            "--stop" => {
                stop = Some(value("a decision id")?);
                i += 2;
            }
            "--answer" => {
                let text = value("the answer text")?;
                set(
                    Verb::Answer {
                        stop: String::new(),
                        text,
                    },
                    &mut verb,
                )?;
                i += 2;
            }
            "--forget" => {
                set(Verb::Forget, &mut verb)?;
                i += 1;
            }
            "--remove" => {
                set(Verb::Remove, &mut verb)?;
                i += 1;
            }
            // A QUALIFIER, like `--stop`, and it may be given on either side of its verb.
            "--expect-instance" => {
                expect_instance = Some(value("a row instance id")?);
                i += 2;
            }
            "--restart" => {
                set(Verb::Restart, &mut verb)?;
                i += 1;
            }
            "--fork" => {
                set(Verb::Fork, &mut verb)?;
                i += 1;
            }
            "--audit" => {
                set(Verb::Audit, &mut verb)?;
                i += 1;
            }
            "--steering" => {
                set(Verb::Steering, &mut verb)?;
                i += 1;
            }
            "--jobs" => {
                set(Verb::Jobs, &mut verb)?;
                i += 1;
            }
            "--job-log" => {
                set(Verb::JobLog, &mut verb)?;
                i += 1;
            }
            // A QUALIFIER, like `--stop`: it may be given on either side of its verb. CLAMPED, not
            // refused — a caller asking for more tail than anyone can read wants the deepest there
            // is, and a ceiling it cannot learn about is not worth an exit 2.
            "--lines" => {
                let raw = value("how many transcript lines")?;
                let n: usize = raw.parse().map_err(|_| {
                    usage("session", format!("--lines takes a number, not {raw:?}"))
                })?;
                lines = Some(n.min(JOB_LOG_LINES_MAX));
                i += 2;
            }
            "--directive" => {
                let d = value("the directive text")?;
                // Refused empty for `--goal`'s reason; clearing is `--rescind-directive`.
                if d.trim().is_empty() {
                    return bad("--directive needs text; --rescind-directive removes one".into());
                }
                set(Verb::SetDirective(d), &mut verb)?;
                i += 2;
            }
            "--rescind-directive" => {
                set(Verb::RescindDirective, &mut verb)?;
                i += 1;
            }
            "--cadence" => {
                let raw = value("seconds, or a duration like 30m")?;
                let secs = crate::edit::parse_cadence(&raw).map_err(|e| usage("session", e))?;
                set(Verb::SetCadence(secs), &mut verb)?;
                i += 2;
            }
            "--create" => {
                let raw = value("a JSON session spec")?;
                let spec: crate::create_core::CreateSpec = serde_json::from_str(&raw)
                    .map_err(|e| usage("session", format!("--create: not a session spec ({e})")))?;
                set(Verb::Create(Box::new(spec)), &mut verb)?;
                i += 2;
            }
            "--complete-dir" => {
                let text = value("a directory path")?;
                set(Verb::CompleteDir(text), &mut verb)?;
                i += 2;
            }
            other => return bad(format!("unknown argument {other:?}")),
        }
    }

    let Some(verb) = verb else {
        return bad(
            "give one of --pause/--resume/--rename/--tier/--cadence/--remove/--message/--create"
                .into(),
        );
    };
    // CREATE NAMES NO SESSION: there is none yet, and the core assigns its id.
    let id = match (&verb, id) {
        (Verb::Create(_), Some(_)) => {
            return bad("--create makes a new session; it takes no --id".into());
        }
        (Verb::Create(_), None) => String::new(),
        (Verb::CompleteDir(_), Some(_)) => {
            return bad("--complete-dir names a path, not a session; it takes no --id".into());
        }
        (Verb::CompleteDir(_), None) => String::new(),
        (Verb::Jobs, Some(_)) => {
            return bad("--jobs lists every job on this host; it takes no --id".into());
        }
        (Verb::Jobs, None) => String::new(),
        (_, Some(id)) => id,
        (_, None) => return bad("--id names the session to act on".into()),
    };
    // The stop is filled in AFTER the loop so `--stop` and `--answer` may appear in either order.
    let verb = match verb {
        Verb::Answer { text, .. } => match stop {
            Some(stop) => Verb::Answer { stop, text },
            None => return bad("--answer needs --stop <decision-id> to say which question".into()),
        },
        other => {
            if stop.is_some() {
                return bad("--stop only qualifies --answer".into());
            }
            other
        }
    };
    if start_pmd
        && !matches!(
            verb,
            Verb::Create(_) | Verb::SetTier(Tier::Autopilot) | Verb::Restart
        )
    {
        return bad("--start-pmd only qualifies --create, --tier autopilot and --restart".into());
    }
    if verb == Verb::Forget && !yes {
        return bad(format!(
            "--forget drops {id} from the list for good and tells its parent nothing \u{2014} \
             pass --yes to confirm"
        ));
    }
    if verb == Verb::Remove && !yes {
        return bad(format!(
            "--remove closes {id} for good and deletes its state \u{2014} pass --yes to confirm"
        ));
    }
    if launched_on.is_some() && verb != Verb::Remove {
        return bad("--launched-on only qualifies --remove".into());
    }
    // THE TWO VERBS THAT ACT ON A ROW A HUMAN CONFIRMED. Accepting it elsewhere would read as a
    // guard that is not there: nothing else compares it, so a caller passing it to `--pause` would
    // be told its stale confirmation was honoured when it was ignored.
    if expect_instance.is_some() && !matches!(verb, Verb::Remove | Verb::Forget | Verb::Message(_))
    {
        return bad("--expect-instance only qualifies --remove, --forget and --message".into());
    }
    // Accepted nowhere else for `--expect-instance`'s reason: a depth that is silently ignored
    // reads as a depth that was honoured.
    if lines.is_some() && verb != Verb::JobLog {
        return bad("--lines only qualifies --job-log".into());
    }
    Ok(Some(Args {
        id,
        verb,
        registry,
        socket,
        json,
        start_pmd,
        launched_on,
        expect_instance,
        lines: lines.unwrap_or(JOB_LOG_LINES),
    }))
}

/// Injected so every arm is testable.
pub(crate) struct SessionDeps<'a> {
    /// Resolve an environment variable.
    pub(crate) env: &'a dyn Fn(&str) -> Option<String>,
    /// The registry used when neither `--registry` nor the environment names one.
    pub(crate) default_registry: &'a dyn Fn() -> PathBuf,
    /// The tmux the PANE-TOUCHING verbs talk to, built from `--socket`. Injected for the
    /// reason `TmuxDriver::tmux` is a field: `--remove` and `--message` are otherwise only
    /// reachable with a real tmux server.
    pub(crate) driver: &'a dyn Fn(&str) -> Box<dyn agent_manager::tmux::Driver>,
    /// Start this host's pmd for `(registry, socket)`, for `--start-pmd`. Injected so no test
    /// spawns a real daemon.
    pub(crate) start_pmd: &'a dyn Fn(&Path, &str) -> crate::daemonctl::DaemonEnsure,
}

/// The real tmux, for every caller that is not a test.
pub(crate) fn real_driver(socket: &str) -> Box<dyn agent_manager::tmux::Driver> {
    Box::new(agent_manager::tmux::TmuxDriver::with_socket(socket))
}

/// `--registry`, then an ABSOLUTE `PMTUI_REGISTRY`, then the default — `message`'s precedence,
/// so a session under another dashboard is not resolved in the wrong fleet.
fn registry_path(args: &Args, deps: &SessionDeps<'_>) -> PathBuf {
    if let Some(p) = &args.registry {
        return p.clone();
    }
    if let Some(p) = (deps.env)("PMTUI_REGISTRY").map(PathBuf::from)
        && p.is_absolute()
    {
        return p;
    }
    (deps.default_registry)()
}

/// WHAT THE MANAGED PANE CALLS to reach this fleet again. `PMTUI_BIN` is what pmd and pmtui
/// already put in a managed terminal; `current_exe` is the honest fallback, since this process IS
/// a pmtui. ONE copy, shared by `--restart` and `--resume`: it was duplicated, and a duplicated
/// fallback is two functions the coverage gate counts for one behaviour.
fn managed_pmtui_bin(deps: &SessionDeps<'_>) -> PathBuf {
    (deps.env)("PMTUI_BIN")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        // `unwrap_or`, not `unwrap_or_else`: that closure is only reachable when `current_exe`
        // fails, which no test can arrange, so it was an untestable function the coverage gate
        // counted. A five-byte `PathBuf` is cheaper than a hole in the gate.
        .unwrap_or(PathBuf::from("pmtui"))
}

/// Whether a pmd holds this registry's daemon lease on `socket`. A PROBE only: a pmd on another
/// machine is that machine's to start.
fn pmd_holds_lease(reg_path: &Path, socket: &str) -> bool {
    matches!(
        agent_manager::lease::is_held(&agent_manager::lease::daemon_lock_path(reg_path, socket)),
        Ok(Some(true))
    )
}

/// Perform the verb.
pub(crate) fn run(args: &Args, deps: &SessionDeps<'_>) -> Output {
    let reg_path = registry_path(args, deps);
    let verb_name = args.verb.name();

    // The per-session files live under the row's root.
    let registry = match Registry::load(&reg_path) {
        Ok(reg) => reg,
        Err(e) => {
            return out(
                args,
                verb_name,
                State::Failed,
                format!("could not read {}: {e:#}", reg_path.display()),
            );
        }
    };
    let root = registry
        .projects
        .iter()
        .find(|p| p.id == args.id)
        .map(|p| p.root.clone());

    // Set by the pause arm, so its two best-effort halves can be reported beside the outcome.
    let mut paused_detail: Option<session_ops::Paused> = None;
    // The same, for restart: whether the pane went and who brought it back.
    let mut restarted_detail: Option<session_ops::Restarted> = None;
    // Set by the fork arm: the id of the session it created.
    let mut forked_child: Option<String> = None;
    // WHAT A REMOVAL LEFT BEHIND. `Removed.warnings` was dropped here, so a removal that kept a
    // dirty worktree reported a clean "removed" and the person had to find out some other way.
    let mut removal_warnings: Vec<String> = Vec::new();
    let mut forgotten_detail: Option<session_ops::Forgotten> = None;
    // Set by the audit arm: the document that verb exists to print.
    let mut read_audit: Option<Box<agent_manager::view::SessionAudit>> = None;
    // Set by the create arm: the new row, whose id the document carries instead of `--id`'s.
    let mut created: Option<session_ops::CreatedSession> = None;
    // Set by the complete-dir arm: the answer that verb exists to print.
    let mut completion: Option<crate::path_complete::DirCompletion> = None;
    // Set by the steering arm: the goal and directive that verb exists to print.
    let mut read_steering: Option<session_ops::Steering> = None;
    // Set by the jobs arm.
    let mut read_jobs: Option<Vec<agent_manager::view::SessionSummary>> = None;
    // Set by the job-log arm: the rendered tail that verb exists to print.
    let mut read_job_log: Option<String> = None;
    // Set when `--start-pmd` ran the start: what it did, for the outcome line.
    let mut started_pmd: Option<crate::daemonctl::DaemonEnsure> = None;
    // Whether a pmd holds this registry's lease, starting one first when `--start-pmd` asked.
    let pmd_ready = |reg: &Path, started: &mut Option<crate::daemonctl::DaemonEnsure>| {
        if !args.start_pmd {
            return pmd_holds_lease(reg, &args.socket);
        }
        let ensure = (deps.start_pmd)(reg, &args.socket);
        let up = ensure.is_up();
        *started = Some(ensure);
        up
    };
    let result = match (&args.verb, root.as_deref()) {
        // A READ OF THIS HOST'S DISK, so it needs no row. (A registry that cannot be read refused
        // above; that host cannot create a session either, so offering paths there would mislead.)
        (Verb::CompleteDir(text), _) => {
            completion = Some(crate::path_complete::complete_dir(text));
            Ok(Done::AlreadyThere)
        }
        // NAMES NO SESSION. The registry read above already refused an unreadable one.
        (Verb::Jobs, _) => {
            read_jobs = Some(job_summaries(&registry));
            Ok(Done::AlreadyThere)
        }
        // NO ROW YET, so this is the one arm that ignores the root lookup.
        (Verb::Create(spec), _) => {
            let driver = (deps.driver)(&args.socket);
            let pmtui_bin = managed_pmtui_bin(deps);
            // PROBED HERE; a `--start-pmd` start runs only AFTER the row exists, so a refused create
            // leaves no daemon behind.
            let probed = pmd_holds_lease(&reg_path, &args.socket);
            session_ops::create(session_ops::CreateRequest {
                reg_path: &reg_path,
                spec,
                driver: driver.as_ref(),
                pmtui_bin: &pmtui_bin,
                pmd_ready: probed,
            })
            .map(|mut made| {
                if spec_wants_pmd(spec) && args.start_pmd {
                    made.pmd_ready = pmd_ready(&reg_path, &mut started_pmd);
                }
                created = Some(made);
                Done::Changed
            })
        }
        // PAUSE NEEDS THE ROOT AND A PANE, so it sits with the root-bearing verbs rather than
        // with `--resume`: it writes both switches and ends the agent, which is what the word
        // means on the dashboard. Writing only the registry half reported "paused" over a far
        // agent that was still running.
        (Verb::Pause, Some(root)) => {
            let session = agent_manager::tmux::session_name(&args.id, std::path::Path::new(root));
            let driver = (deps.driver)(&args.socket);
            session_ops::pause(
                &reg_path,
                std::path::Path::new(root),
                &args.id,
                &session,
                driver.as_ref(),
            )
            .map(|p| {
                // The outcome is the REGISTRY half; the other two are reported beside it.
                let done = p.done;
                paused_detail = Some(p);
                done
            })
        }
        // NOT `set_enabled(true)` ALONE. `pause` kills the agent, so flipping the switch back
        // left the row enabled with a dead pane, and on Standard nothing would ever start it —
        // only a walk to the host fixed it. Shares `session_ops::resume` with the dashboard's
        // `Enter`, exactly as `--pause` shares `session_ops::pause` with `p`.
        (Verb::Resume, Some(root)) => {
            let driver = (deps.driver)(&args.socket);
            let pmtui_bin = managed_pmtui_bin(deps);
            // THE CLI ONLY PROBES: a pmd on another machine is that machine's to start.
            let pmd_ready = pmd_holds_lease(&reg_path, &args.socket);
            session_ops::resume(session_ops::ResumeRequest {
                reg_path: &reg_path,
                root: std::path::Path::new(root),
                id: &args.id,
                driver: driver.as_ref(),
                pmtui_bin: &pmtui_bin,
                claude_home: None,
                pmd_ready,
            })
            .and_then(|r| r.outcome())
        }
        (Verb::Rename(n), _) => session_ops::rename(&reg_path, &args.id, n),
        (_, None) => Err(Refusal::Terminal(format!(
            "{} is gone from the list",
            args.id
        ))),
        // AUTOPILOT NEEDS A DIRECTION, and THIS is the machine that can see whether there is one.
        // `set_tier`'s doc says the goal check belongs to its callers, and this caller had none —
        // so a dashboard on another machine could arm autopilot over an empty `brief.md`, which is
        // exactly the directionless nudge the dashboard's own `m` refuses outright. It is reachable
        // the ordinary way: a Standard session normally HAS an empty brief (its intent went into
        // the launch Message), the delegating composer cannot show the far goal, and an empty save
        // deliberately sends no `--goal`. Terminal, not retryable: another attempt changes nothing
        // until a goal is written. Found by review AFTER the first cut of the delegated goal
        // claimed to close this. → `docs/decisions.md`, "the goal is delegated like the dial".
        (Verb::SetTier(Tier::Autopilot), Some(root)) if goal_is_empty(root, &args.id) => {
            Err(session_ops::Refusal::Terminal(format!(
                "{}: autopilot needs a goal to steer by — send --goal first",
                args.id
            )))
        }
        (Verb::SetTier(t), Some(root)) => {
            session_ops::set_tier(root, &reg_path, &args.id, *t).inspect(|_| {
                // AFTER the write: the dial is what makes a started pmd drive this row.
                pmd_ready(&reg_path, &mut started_pmd);
            })
        }
        (Verb::SetGoal(g), Some(root)) => session_ops::set_goal(root, &args.id, g),
        (Verb::SetDirective(d), Some(root)) => session_ops::set_directive(root, &args.id, d),
        (Verb::RescindDirective, Some(root)) => session_ops::rescind_directive(root, &args.id),
        (Verb::Steering, Some(_)) => session_ops::steering(&reg_path, &args.id).map(|s| {
            read_steering = Some(s);
            Done::AlreadyThere
        }),
        (Verb::SetCadence(s), Some(root)) => {
            session_ops::set_cadence(root, &reg_path, &args.id, *s)
        }
        (Verb::Answer { stop, text }, Some(root)) => {
            session_ops::answer(std::path::Path::new(root), &args.id, stop, text)
        }
        (Verb::Message(text), Some(root)) => {
            let _ = root;
            let driver = (deps.driver)(&args.socket);
            session_ops::send_message(
                &reg_path,
                &args.id,
                text,
                args.expect_instance.as_deref(),
                driver.as_ref(),
            )
        }
        (Verb::Restart, Some(root)) => {
            let session = agent_manager::tmux::session_name(&args.id, std::path::Path::new(root));
            let driver = (deps.driver)(&args.socket);
            // WHAT THE MANAGED PANE CALLS to reach this fleet again. `PMTUI_BIN` is what pmd and
            // pmtui already put in a managed terminal; `current_exe` is the honest fallback, since
            // this process IS a pmtui.
            let pmtui_bin = managed_pmtui_bin(deps);
            // PROBE, unless the caller asked for a start AND pmd drives this row: an undriven
            // restart is launched here and needs no daemon.
            let pmd_ready = if session_ops::is_driven(&reg_path, &args.id) {
                pmd_ready(&reg_path, &mut started_pmd)
            } else {
                pmd_holds_lease(&reg_path, &args.socket)
            };
            session_ops::restart(session_ops::RestartRequest {
                reg_path: &reg_path,
                root: std::path::Path::new(root),
                id: &args.id,
                session: &session,
                driver: driver.as_ref(),
                pmtui_bin: &pmtui_bin,
                claude_home: None,
                pmd_ready,
            })
            .and_then(|r| {
                // THE FAMILY COMES FROM THE OUTCOME, not from "the call returned". A restart ends
                // the pane first, so a failed relaunch is a failure that arrives after the action
                // is half taken — and reporting it as `done` told a script the agent was back when
                // the pane was dead.
                let outcome = r.outcome();
                restarted_detail = Some(r);
                outcome.map_err(|e| match e {
                    Refusal::Retryable(why) => Refusal::Retryable(format!("{}: {why}", args.id)),
                    Refusal::Terminal(why) => Refusal::Terminal(format!("{}: {why}", args.id)),
                    // Unreachable for `--restart`, which takes no `--expect-instance`, and written
                    // out rather than folded in: if a restart ever becomes guarded, its refusal
                    // must keep saying that nothing happened.
                    Refusal::Stale(why) => Refusal::Stale(format!("{}: {why}", args.id)),
                })
            })
        }
        (Verb::Fork, Some(root)) => {
            let _ = root;
            let driver = (deps.driver)(&args.socket);
            let deps_fork = crate::fork_core::ForkDeps {
                driver: driver.as_ref(),
                registry: &reg_path,
                pmtui_bin: (deps.env)("PMTUI_BIN")
                    .map(PathBuf::from)
                    .or_else(|| std::env::current_exe().ok()),
                claude_home: None,
            };
            match crate::fork_core::fork(&deps_fork, &args.id) {
                Ok(forked) => {
                    // THE CHILD'S ID IS THE POINT of this verb, so it goes in the outcome line
                    // rather than only in the row the caller cannot see.
                    forked_child = Some(forked.child_id);
                    Ok(Done::Changed)
                }
                // By the VARIANT: a contended input lock, an attached human and a source still
                // mid-turn are all ask-again; everything else will not work by retrying.
                Err(r) if r.retryable => Err(Refusal::Retryable(r.message)),
                Err(r) => Err(Refusal::Terminal(r.message)),
            }
        }
        // READS ONLY, through `session_ops` like every other verb — which is also what refuses a
        // JOB row here rather than answering 0 with a document.
        (Verb::Audit, Some(_)) => session_ops::audit(&reg_path, &args.id).map(|audit| {
            read_audit = Some(Box::new(audit));
            Done::AlreadyThere
        }),
        // THE ONE VERB THAT WANTS A JOB ROW. `session_ops::job_log` holds that inversion, beside
        // the `require_session` every other verb goes through, so the two gates are read together.
        (Verb::JobLog, Some(_)) => {
            session_ops::job_log(&reg_path, &args.id, args.lines).map(|text| {
                read_job_log = Some(text);
                Done::AlreadyThere
            })
        }
        (Verb::Forget, Some(root)) => session_ops::forget(
            &reg_path,
            &args.id,
            // Derived the way the dashboard derives it, so the CLI cannot probe another terminal.
            &agent_manager::tmux::session_name(&args.id, std::path::Path::new(root)),
            (deps.driver)(&args.socket).as_ref(),
            args.expect_instance.as_deref(),
            // The CLI brokers nothing, so a job row's drop takes the lease here or refuses.
            session_ops::Broker::Take,
        )
        .map(|kept| {
            forgotten_detail = Some(kept);
            Done::Changed
        }),
        (Verb::Remove, Some(root)) => {
            // Derived the way the dashboard derives it, so the CLI cannot end another terminal.
            let session = agent_manager::tmux::session_name(&args.id, std::path::Path::new(root));
            let driver = (deps.driver)(&args.socket);
            session_ops::remove(
                &reg_path,
                &args.id,
                &session,
                driver.as_ref(),
                args.launched_on.as_deref(),
                args.expect_instance.as_deref(),
                // The CLI brokers nothing, so a job row's removal takes the lease here or refuses.
                session_ops::Broker::Take,
            )
            .map(|done| {
                removal_warnings = done.warnings.clone();
                if done.state_kept {
                    Done::AlreadyThere
                } else {
                    Done::Changed
                }
            })
        }
    };

    match result {
        Ok(done) => {
            let mut detail = session_ops::describe(&args.id, &args.verb.past_tense(), &done);
            // WHAT DID NOT HAPPEN, named. The row is paused either way, so this is appended to the
            // outcome rather than turned into a failure — and autopilot comes first, because it is
            // the half that would come back by itself on the next resume.
            if let Some(p) = &paused_detail {
                if let Err(e) = &p.dial {
                    detail.push_str(&format!(" — but autopilot could not be turned off ({e})"));
                } else if let Err(e) = &p.pane {
                    detail.push_str(&format!(" — but its pane may still be up ({e})"));
                }
            }
            if let Some(child) = &forked_child {
                detail.push_str(&format!(" into {child}"));
            }
            for warning in &removal_warnings {
                detail.push_str(&format!(" \u{2014} {warning}"));
            }
            // WHAT IS STILL THERE, NAMED. A forget claims nothing about the child, so the files it
            // would have deleted are now the person's to deal with — and a caller told only
            // "forgotten" would reasonably think they were gone.
            if let Some(kept) = &forgotten_detail {
                detail.push_str(&format!(
                    " \u{2014} nothing was killed and its parent was not told; {} is kept",
                    kept.state_dir.display()
                ));
                if let Some(branch) = &kept.branch {
                    detail.push_str(&format!(", and its worktree on {branch}"));
                }
                // WHICH SERVER WAS ASKED. A chat row records no socket, so a forget run with the
                // wrong `--socket` cannot see a live pane, and pmd on the right one then sweeps it.
                if let Some(socket) = &kept.checked {
                    detail.push_str(&format!(
                        " (no terminal of that name was running on {socket})"
                    ));
                }
            }
            if let Some(a) = &read_audit {
                detail = format!(
                    "{}: {} decider run{}, {} event{}, {} queued{}",
                    args.id,
                    a.decider_runs.len(),
                    if a.decider_runs.len() == 1 { "" } else { "s" },
                    a.autopilot_events.len(),
                    if a.autopilot_events.len() == 1 {
                        ""
                    } else {
                        "s"
                    },
                    a.advice_queue.len(),
                    if a.truncated() {
                        " (older entries not shown)"
                    } else {
                        ""
                    }
                );
            }
            // WHO BRINGS IT BACK is the half a caller cannot infer: a driven row's launch is
            // pmd's, and saying nothing would read as "restarted and running".
            //
            // ONLY THE SUCCESSES ARE HERE. A pane that could not be ended and a relaunch that
            // failed are `Err` from `Restarted::outcome`, so they never reach this formatting —
            // arms for them were dead code that read as if they could.
            if let Some(r) = &restarted_detail {
                detail.push_str(match &r.started {
                    None => " — pmd was woken to start it",
                    Some(_) => " and started again",
                });
                if let Some(crate::app::StandardStart::RunningWithWarning(why)) = &r.started {
                    detail.push_str(&format!(" — but {why}"));
                }
            }
            if let Some(c) = &created {
                detail = c.describe();
            }
            match &started_pmd {
                Some(crate::daemonctl::DaemonEnsure::Started) => detail.push_str(" — pmd started"),
                Some(crate::daemonctl::DaemonEnsure::Failed(why)) => {
                    detail.push_str(&format!(" — but pmd could not be started ({why})"))
                }
                _ => {}
            }
            if let Some(j) = &read_jobs {
                let n = j.len();
                detail = format!("{n} job{}", if n == 1 { "" } else { "s" });
            }
            if let Some(c) = &completion {
                let n = c.options.len();
                detail = format!("{n} director{}", if n == 1 { "y" } else { "ies" });
            }
            // THE TAIL IS NOT ECHOED into the line a human reads, for `--goal`'s reason: it is
            // hundreds of lines. An empty one is named, because that is the answer a caller has to
            // tell from a failure.
            if let Some(t) = &read_job_log {
                detail = match t.is_empty() {
                    true => format!("{}: nothing reported yet", args.id),
                    false => {
                        let n = t.lines().count();
                        format!(
                            "{}: {n} transcript line{}",
                            args.id,
                            if n == 1 { "" } else { "s" }
                        )
                    }
                };
            }
            let mut document = out(args, verb_name, State::Done(done), detail);
            document.audit = read_audit;
            document.completion = completion.map(Box::new);
            document.steering = read_steering.map(Box::new);
            document.jobs = read_jobs;
            document.job_log = read_job_log;
            if let Some(c) = created {
                document.id = c.created.id;
            }
            document
        }
        Err(r) => {
            // A START THAT RAN BEFORE THE REFUSAL is named too: the refusal alone would hide a pmd
            // now running, or the reason none could start.
            let mut detail = r.message().to_string();
            match &started_pmd {
                Some(crate::daemonctl::DaemonEnsure::Started) => detail.push_str(" (pmd started)"),
                Some(crate::daemonctl::DaemonEnsure::Failed(why)) => {
                    detail.push_str(&format!(" (pmd could not be started: {why})"))
                }
                _ => {}
            }
            let state = if r.is_retryable() {
                State::Busy
            } else {
                State::Failed
            };
            out(args, verb_name, state, detail)
        }
    }
}

fn out(args: &Args, verb: &'static str, state: State, detail: String) -> Output {
    let (state, changed) = match state {
        State::Done(Done::Changed) => ("done", true),
        State::Done(Done::AlreadyThere) => ("done", false),
        State::Busy => ("busy", false),
        State::Failed => ("failed", false),
    };
    Output {
        command: "session",
        verb,
        id: args.id.clone(),
        state,
        changed,
        detail,
        audit: None,
        completion: None,
        steering: None,
        jobs: None,
        job_log: None,
    }
}

/// `pmtui session --help`.
pub(crate) fn help() -> String {
    "\
pmtui session — one lifecycle action on one session, performed by the host that owns it

Usage: pmtui session --id <session-id> <one verb> [--json] [--registry <path>]
       pmtui session --create <spec JSON> [--json] [--registry <path>]
       pmtui session --complete-dir <path> [--json]
       pmtui session --jobs [--json] [--registry <path>]
       pmtui session --job-log --id <job-id> [--lines N] [--json] [--registry <path>]

Verbs (exactly one):
  --pause                 stop driving it (the registry switch pmd reads)
  --resume                start driving it again
  --rename <name>         set the row's label; an empty name clears it
  --goal <text>           replace the goal autopilot steers by (brief.md)
  --directive <text>      replace the directive that limits autopilot's decider (directive.md)
  --rescind-directive     remove the directive
  --steering              print the goal and the directive and change nothing — a READ verb, and
                          what a dashboard on another machine opens `g` and `i` on
  --tier standard|autopilot   the autonomy dial, in the session's own config.json
  --cadence <secs|30m>    the human heartbeat, in the session's own control.json
  --restart               restart its agent in place, keeping the tier, the conversation and the
                          goal. A row pmd drives has its pane ended and pmd woken to start it
                          again; any other row is started here. On codex this REFUSES rather than
                          restart a conversation it cannot identify.
  --fork                  branch its conversation into a NEW Standard session on this host, and
                          name the child in the outcome. The source is read under its input lock
                          and never changed; it must be idle and unattached.
  --create <spec JSON>    make a NEW session on this host, in a directory that already exists
                          here. Takes no --id; the new id is the document's `id`. A Standard
                          session is started here; an Autopilot one waits for this host's pmd.
  --complete-dir <path>   list the directories on this host that <path> could become, and the
                          text that completes it. Takes no --id and changes nothing; it is what
                          the create form offers when `n` makes a session on another machine.
  --audit                 print its decision audit and change nothing — a READ verb, and
                          what a dashboard on another machine draws `v` from. Each list carries at
                          most its newest entries, and `totals` says how many there really were.
  --jobs                  list every child JOB row on this host and change nothing. Takes no
                          --id. A READ verb, and the one verb here that lists job rows rather
                          than refusing them: it is what a dashboard on another machine draws a
                          far session's children from. A finished job retires when it reports,
                          so this shows mostly running ones.
  --job-log               print the RENDERED transcript tail of that JOB's own job.log and change
                          nothing. A READ verb, and JOB ROWS ONLY: every verb above refuses a job
                          row, and this one refuses a session row. A job with no log yet answers 0
                          with an empty transcript. --lines sets the depth (default 600, at most
                          4000).
  --message <text>        type it into the session's pane, through the same gate as `s`
  --answer <text> --stop <id>
                          settle one open decision. The id is the one `--list` reports under
                          `stops`; the text is the answer, already chosen between what a human
                          typed and one of that decision's own options.
  --remove --yes          close it for good: end its terminal, answer its parent, delete its
                          own state and drop its row. --yes is required.

  --forget --yes          drop its row and CLAIM NOTHING about the child: no terminal is ended,
                          no receipt is written, no worktree is pruned and no state is deleted.
                          For the row whose recorded tmux server has died, which --remove refuses
                          for ever. REFUSED while its terminal is running and reachable, because
                          a terminal with no row is ended by the next pmd start. Names what it
                          kept. --yes is required.

  --launched-on <socket>  with --remove only: the tmux server you say this row ran on. It is
                          read ONLY for a launched row whose own records name none, which is
                          otherwise refused and clearable by nothing. Give it with a --socket
                          that matches, because the removal then runs on that server.
  --lines <n>             with --job-log only: how many rendered transcript lines to answer with
  --start-pmd             with --create (Autopilot), --tier autopilot or --restart: start this
                          host's pmd if none runs, rather than only report that none does
  --id <session-id>       who to act on, as shown by `pmtui message --list`
  --registry <path>       registry JSON (default: PMTUI_REGISTRY, else ~/.config/pmd/registry.json)
  --socket <name>         tmux socket the terminal lives on (default: pmd)
  --json                  print one JSON document instead of one line

Exit codes: 0 done (including already-in-that-state) · 3 ask again under the same arguments
            1 will not work by retrying · 2 usage error

The JSON document always carries \"command\": \"session\". A pmtui too old for this surface
cannot print that field, so a caller can tell \"this host needs an update\" from \"bad
arguments\" even though both exit 2.
"
    .to_string()
}

/// Every job row in `registry`, projected as `message --list` projects a session: the read that
/// verb deliberately does not make.
fn job_summaries(registry: &Registry) -> Vec<agent_manager::view::SessionSummary> {
    let now = agent_manager::clock::Clock::now(&agent_manager::clock::SystemClock);
    registry
        .projects
        .iter()
        .filter(|entry| entry.is_job())
        .map(|entry| {
            let paths = agent_manager::state::ProjectPaths::for_session(&entry.root, &entry.id);
            let view = agent_manager::view::ProjectView::read_agent_loop(
                &entry.id,
                &paths,
                entry.enabled,
                now,
            );
            agent_manager::view::SessionSummary::of(entry, &view, now, false)
        })
        .collect()
}

/// Matching every other surface.
pub(crate) fn default_registry() -> PathBuf {
    registry_under(std::env::var_os("HOME").as_deref())
}

/// Split from [`default_registry`] so the no-`HOME` answer is testable: `$HOME` is process-global,
/// so a test cannot unset it without racing every other test in the binary.
fn registry_under(home: Option<&std::ffi::OsStr>) -> PathBuf {
    match home {
        Some(h) => Path::new(h).join(".config/pmd/registry.json"),
        None => PathBuf::from("registry.json"),
    }
}

#[cfg(test)]
#[path = "tests/session_cli.rs"]
mod tests;

/// Whether a create spec makes a row pmd will drive — the only create `--start-pmd` acts on.
fn spec_wants_pmd(spec: &crate::create_core::CreateSpec) -> bool {
    spec.tier == Tier::Autopilot
}
