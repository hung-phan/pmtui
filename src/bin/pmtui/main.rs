//! `pmtui` — a supervisory dashboard over the projects `pmd` drives. It is **file-based**: it
//! reads each project's `.project-state/` and records actions by writing files, so it needs no
//! socket and works whether or not the daemon is running. pmtui NEVER writes a ledger.
//!
//! Daemon lifecycle is the one exception: because `Tier::Autopilot` *is* the "let pmd drive this"
//! switch, pmtui spawns a detached `pmd` when one is missing — at startup
//! (`ensure_daemon_for_enabled_autopilot`), on `m` (`cycle_tier` -> `ensure_daemon`), and on a
//! create landing on Autopilot. Project terminals survive a pmd recycle.
//!
//! ONE MODULE PER CONCERN, so `ls src/bin/pmtui` reads as an index: `app` holds every fact kept
//! between frames plus the actions that change them; `keys` is the only place a keypress or paste
//! is dispatched; `mode` is the [`UiMode`] both switch on; `render` draws; `bindings` is the ONE
//! key table the keybar and `?` read; `session` owns every action that suspends the TUI to hand
//! the real terminal to a child, because a divergence from that sequence corrupts the terminal.
//!
//! The command line is parsed into an [`Action`] first, so the subcommands run without terminal
//! setup, the dashboard singleton, the registry, or tmux.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use ratatui::Frame;
use ratatui::crossterm::ExecutableCommand;
#[cfg(not(test))]
use ratatui::crossterm::event;
use ratatui::crossterm::event::{
    DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, Event,
    KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
#[cfg(not(test))]
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{
    Block, BorderType, Clear, List, ListItem, ListState, Padding, Paragraph, Wrap,
};

use agent_manager::advise;
use agent_manager::attention;
use agent_manager::chat_lock;
use agent_manager::clock::{Clock, Epoch, SystemClock};
use agent_manager::daemon;
use agent_manager::job::{self, AgentLoopState};
use agent_manager::job_engine;
use agent_manager::lease::{self, ProjectLease};
use agent_manager::models::{ModelInfo, available_models};
use agent_manager::policy;
use agent_manager::registry::{Engine, Mode, ProjectEntry, Registry};
use agent_manager::scheduler;
// `stop_product_text` comes from the library, shared with
// `escalation::Escalation::for_stops` (the desktop notification), so the three surfaces
// that show a stop to a human cannot drift apart. It lived in THIS file until a second
// binary needed it.
use agent_manager::state::{
    self, Answer, Config, DriverState, ExitReason, ProjectPaths, RiskClass, Stop, Tier,
    stop_product_text,
};
use agent_manager::tmux::{self, Driver, TmuxDriver, session_name};
use agent_manager::view::{Posture, ProjectView, next_tier, prev_tier};
// The dashboard is one binary split by concern. `crate::` IS this file, so each module
// reaches its siblings through the re-exports below rather than through a path — which is
// also what keeps every unqualified name (and the test module's `use crate::*`) resolving
// exactly where it did when all of this lived in one file.
mod app;
mod bindings;
mod broker_loop;
mod collect;
mod composer;
mod create_core;
mod create_form;
mod daemonctl;
mod decide;
mod display;
mod edit;
mod event_dispatch;
mod fork_core;
mod input;
mod keys;
mod launch;
mod message_cli;
mod mode;
mod path_complete;
mod render;
mod schedule_cli;
mod seed;
mod send;
mod serve_cli;
mod session;
mod session_cli;
mod session_ops;
mod settings;
mod spawn_cli;
mod spawn_status;
mod status_log;
mod takeover;
mod update;

pub(crate) use crate::app::*;
pub(crate) use crate::bindings::*;
pub(crate) use crate::composer::*;
pub(crate) use crate::create_form::*;
pub(crate) use crate::daemonctl::*;
pub(crate) use crate::decide::*;
pub(crate) use crate::display::*;
pub(crate) use crate::edit::*;
pub(crate) use crate::event_dispatch::*;
pub(crate) use crate::input::*;
pub(crate) use crate::keys::*;
pub(crate) use crate::mode::*;
pub(crate) use crate::render::*;
pub(crate) use crate::seed::*;
pub(crate) use crate::send::*;
pub(crate) use crate::session::*;
pub(crate) use crate::takeover::*;

fn default_registry_path() -> PathBuf {
    registry_path_for_home(std::env::var_os("HOME").map(PathBuf::from))
}

fn registry_path_for_home(home: Option<PathBuf>) -> PathBuf {
    home.unwrap_or_else(|| PathBuf::from("."))
        .join(".config/pmd/registry.json")
}

#[derive(Debug, PartialEq, Eq)]
struct Args {
    registry: PathBuf,
    socket: String,
    help: bool,
    /// `pmtui broker --drain` only: stop once this broker owes the registry nothing.
    drain: bool,
}

fn parse_args_from(argv: &[String]) -> Result<Args> {
    let mut out = Args {
        registry: default_registry_path(),
        socket: "pmd".to_string(),
        help: false,
        drain: false,
    };
    let mut i = 0;
    while i < argv.len() {
        match argv[i].as_str() {
            "--registry" => {
                let value = argv
                    .get(i + 1)
                    .with_context(|| "--registry needs a value")?;
                out.registry = PathBuf::from(value);
                i += 2;
            }
            "--socket" => {
                out.socket = argv
                    .get(i + 1)
                    .cloned()
                    .with_context(|| "--socket needs a value")?;
                i += 2;
            }
            "--drain" => {
                out.drain = true;
                i += 1;
            }
            "-h" | "--help" => {
                out.help = true;
                i += 1;
            }
            other => anyhow::bail!("unknown argument {other:?}"),
        }
    }
    Ok(out)
}

/// What one `pmtui` command line asks for.
#[derive(Debug, PartialEq, Eq)]
enum Action {
    Dashboard(Args),
    Broker(Args),
    BrokerHelp,
    Spawn(spawn_cli::SpawnCli),
    Message(message_cli::MessageCli),
    Serve(serve_cli::ServeCli),
    ServeHelp,
    Session(session_cli::Args),
    SessionUsage(session_cli::Output, bool),
    Schedule(schedule_cli::Args),
    ScheduleUsage(schedule_cli::Output, bool),
    Help,
    SpawnHelp,
    MessageHelp,
    SessionHelp,
    ScheduleHelp,
    Version,
}

/// A LISTING'S TWO ARMS, which `--list` and `--outbox` share exactly.
///
/// Both are listings rather than outcomes, so both exit 0 whenever the registry could be read, and
/// both must print their JSON document on a NONZERO exit as well — `docs/SPEC.md` requires it, so
/// an agent reads the document rather than trusting the code alone. Written out twice, the second
/// copy had already drifted into reusing `--list`'s own error renderer.
fn emit_listing<T>(
    listed: std::result::Result<T, String>,
    json: bool,
    render: impl FnOnce(&T) -> String,
    form: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<i32> {
    match listed {
        Ok(ref value) => {
            emit(out, &format!("{}\n", render(value)));
            Ok(0)
        }
        Err(why) => {
            if json {
                emit(
                    out,
                    &format!("{}\n", message_cli::render_list_error_json(&why)),
                );
            } else {
                emit(err, &format!("message {form}: {why}\n"));
            }
            Ok(1)
        }
    }
}

/// Parse a whole command line. `spawn` is recognized first and parsed on its own, so a spawn
/// never resolves the dashboard's defaults (the registry path under `$HOME`).
fn parse_action(argv: &[String]) -> std::result::Result<Action, spawn_cli::UsageError> {
    // FOR A PERSON, not a skew probe: a host that predates this flag cannot answer it, which is why
    // remote callers read `session`'s `command` field instead (docs/decisions.md, 2026-12-04).
    if argv
        .first()
        .is_some_and(|arg| arg == "--version" || arg == "-V")
    {
        return Ok(Action::Version);
    }
    if argv.first().is_some_and(|arg| arg == "spawn") {
        return spawn_cli::parse(&argv[1..])
            .map(|parsed| parsed.map_or(Action::SpawnHelp, Action::Spawn));
    }
    if argv.first().is_some_and(|arg| arg == "message") {
        return message_cli::parse(&argv[1..])
            .map(|parsed| parsed.map_or(Action::MessageHelp, Action::Message));
    }
    if argv.first().is_some_and(|arg| arg == "serve") {
        return serve_cli::parse(&argv[1..])
            .map(|parsed| parsed.map_or(Action::ServeHelp, Action::Serve));
    }
    if argv.first().is_some_and(|arg| arg == "session") {
        // Its OWN usage document, not the spawn-shaped one: the `command: "session"` field is the
        // version-skew discriminator, and it has to survive a usage error to be any use.
        return match session_cli::parse(&argv[1..]) {
            Ok(Some(parsed)) => Ok(Action::Session(parsed)),
            Ok(None) => Ok(Action::SessionHelp),
            // NOT a `spawn_cli::UsageError`: that wrapper prefixes `pmtui: ` and appends a
            // `see --help` line, which turns a `--json` document into unparseable prose. The
            // whole point of this surface's usage document is that a caller can READ it to tell
            // an old host from a bad argument, so it travels as an Action and prints verbatim.
            Err(doc) => Ok(Action::SessionUsage(doc, spawn_cli::wants_json(argv))),
        };
    }
    // Its own usage document too, and for `session`'s reason: `command: "schedule"` is the
    // version-skew discriminator and has to survive a usage error to be any use.
    if argv.first().is_some_and(|arg| arg == "schedule") {
        return match schedule_cli::parse(&argv[1..]) {
            Ok(Some(parsed)) => Ok(Action::Schedule(parsed)),
            Ok(None) => Ok(Action::ScheduleHelp),
            Err(doc) => Ok(Action::ScheduleUsage(doc, spawn_cli::wants_json(argv))),
        };
    }
    let broker = argv.first().is_some_and(|arg| arg == "broker");
    match parse_args_from(&argv[usize::from(broker)..]) {
        Ok(args) if args.help && broker => Ok(Action::BrokerHelp),
        Ok(args) if args.help => Ok(Action::Help),
        Ok(args) if broker => Ok(Action::Broker(args)),
        // NOT A DASHBOARD FLAG. Parsing is shared, so without this a dashboard would accept
        // `--drain` and quietly ignore it.
        Ok(args) if args.drain => Err(spawn_cli::UsageError {
            message: "--drain is only for `pmtui broker`".to_string(),
            json: spawn_cli::wants_json(argv),
        }),
        Ok(args) => Ok(Action::Dashboard(args)),
        Err(error) => Err(spawn_cli::UsageError {
            message: error.to_string(),
            json: spawn_cli::wants_json(argv),
        }),
    }
}

const HELP: &str = concat!(
    "pmtui — the dashboard\n\n",
    "Usage: pmtui [--registry <path>] [--socket <name>]\n",
    "       pmtui spawn --message <text> [options]\n",
    "       pmtui message --to <session-id> --message <text>\n",
    "       pmtui session --id <session-id> <verb>\n",
    "       pmtui schedule --list\n",
    "       pmtui broker [--drain] [--registry <path>] [--socket <name>]\n",
    "       pmtui --version\n\n",
    "--registry <path>  registry JSON (default: ~/.config/pmd/registry.json)\n",
    "--socket <name>    private tmux server socket (default: pmd)\n",
    "--version, -V      print this pmtui's version\n",
    "spawn              from inside a managed session, ask the dashboard for a child job, or a\n",
    "                   child session with --session (see `pmtui spawn --help`)\n",
    "message            from inside a managed session, send one message to another session's\n",
    "                   agent (see `pmtui message --help`)\n",
    "session            act on one session, or list or create sessions (see `pmtui session --help`)\n",
    "schedule           act on this host's daily tasks (see `pmtui schedule --help`)\n",
    "broker             start and harvest child jobs with no dashboard (see `pmtui broker --help`)\n",
);

const BROKER_HELP: &str = concat!(
    "pmtui broker \u{2014} run the spawn broker with no dashboard and no terminal\n\n",
    "Usage: pmtui broker [--drain] [--registry <path>] [--socket <name>]\n\n",
    "Starts each requested child and records its result until it is stopped. One process at a\n",
    "time brokers a registry: it waits while a dashboard or another broker does it.\n\n",
    "--drain            stop once nothing is outstanding, instead of running until stopped. It\n",
    "                   also stops at once when another process holds the broker lease. This is\n",
    "                   the form pmd starts, so a scheduled task runs with no dashboard open and\n",
    "                   the lease is free again for a dashboard's `d`.\n",
    "--registry <path>  registry JSON (default: ~/.config/pmd/registry.json)\n",
    "--socket <name>    private tmux server socket (default: pmd)\n",
);

fn print_help(out: &mut dyn Write) {
    emit(out, HELP);
}

/// Write one piece of output and flush it. A closed stream is ignored: the exit code still
/// carries the outcome, and a spawn's request and receipt are already on disk.
fn emit(out: &mut dyn Write, text: &str) {
    let _ = out.write_all(text.as_bytes());
    let _ = out.flush();
}

/// Run a parsed command line and return its exit code. The dashboard is `dashboard`; every
/// other action finishes here, before any terminal setup.
fn dispatch(
    parsed: std::result::Result<Action, spawn_cli::UsageError>,
    dashboard: &mut dyn FnMut(Args) -> Result<()>,
    pause: &mut dyn FnMut(Duration) -> bool,
    spawn: &mut spawn_cli::SpawnDeps<'_>,
    message: &message_cli::MessageDeps<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<i32> {
    match parsed {
        Ok(Action::Dashboard(args)) => {
            dashboard(args)?;
            Ok(0)
        }
        Ok(Action::Broker(args)) => {
            // EXIT 0 FOR EVERY STOP, including contention: a drain that found the lease held did
            // nothing wrong, and pmd must not read it as a failure to back off from.
            let stopped = start_broker(args, pause);
            emit(err, &format!("broker stopped: {stopped:?}\n"));
            Ok(0)
        }
        Ok(Action::BrokerHelp) => {
            emit(err, BROKER_HELP);
            Ok(0)
        }
        // A LISTING, not an outcome: it exits 0 whenever it could read the session's own directory, and
        // what to do next is in the lines themselves.
        Ok(Action::Spawn(cli)) if cli.status => match spawn_status::run_status(spawn.env) {
            Ok(children) => {
                let text = if cli.json {
                    spawn_status::render_status_json(&children)
                } else {
                    spawn_status::render_status_plain(&children)
                };
                emit(out, &format!("{text}\n"));
                Ok(0)
            }
            // A nonzero exit still PRINTS ITS DOCUMENT. An agent that asked for JSON parses stdout;
            // a bare stderr line leaves it with an empty string and no reason.
            Err(message) => {
                if cli.json {
                    emit(
                        out,
                        &format!("{}\n", spawn_status::render_status_error_json(&message)),
                    );
                } else {
                    emit(err, &format!("spawn --status: {message}\n"));
                }
                Ok(1)
            }
        },
        Ok(Action::Spawn(cli)) => {
            let output = spawn_cli::run_spawn(&cli, spawn.env, spawn.clock, &mut *spawn.waiter);
            let text = if cli.json {
                spawn_cli::render_json(&output)
            } else {
                spawn_cli::render_plain(&output)
            };
            emit(out, &format!("{text}\n"));
            Ok(spawn_cli::exit_code(&output))
        }
        Ok(Action::Help) => {
            print_help(err);
            Ok(0)
        }
        Ok(Action::Version) => {
            emit(out, concat!("pmtui ", env!("CARGO_PKG_VERSION"), "\n"));
            Ok(0)
        }
        // A LISTING, not an outcome — exit 0 whenever the registry could be read, like
        // `spawn --status`.
        Ok(Action::Message(cli)) if cli.list => emit_listing(
            message_cli::run_list(&cli, message),
            cli.json,
            |(path, peers)| {
                if cli.json {
                    message_cli::render_list_json(path, peers)
                } else {
                    message_cli::render_list_plain(path, peers)
                }
            },
            "--list",
            out,
            err,
        ),
        // A LISTING TOO, so it exits 0 whenever the registry could be read.
        // A LISTING TOO, so it exits 0 whenever the registry could be read.
        Ok(Action::Message(cli)) if cli.outbox => emit_listing(
            message_cli::run_outbox(&cli, message),
            cli.json,
            |(path, replies)| {
                if cli.json {
                    message_cli::render_outbox_json(path, replies)
                } else {
                    message_cli::render_outbox_plain(path, replies)
                }
            },
            "--outbox",
            out,
            err,
        ),
        // AN OUTCOME, not a listing — but an idempotent one, so a token nobody is holding is 0.
        Ok(Action::Message(cli)) if cli.ack.is_some() => {
            match message_cli::run_ack(&cli, message) {
                Ok(detail) => {
                    if cli.json {
                        emit(out, &format!("{}\n", message_cli::render_ack_json(&detail)));
                    } else {
                        emit(out, &format!("{detail}\n"));
                    }
                    Ok(0)
                }
                Err(why) => {
                    if cli.json {
                        emit(
                            out,
                            &format!("{}\n", message_cli::render_list_error_json(&why)),
                        );
                    } else {
                        emit(err, &format!("message --ack: {why}\n"));
                    }
                    Ok(1)
                }
            }
        }
        // THE LONG-LIVED FORM: it returns only when the dashboard's ssh closes stdin, so it has
        // no document and no exit family of its own.
        // THE PROCESS'S OWN STREAMS, named here rather than inside `serve_cli`, and that
        // placement is deliberate. A test cannot hand this real stdin without blocking for ever,
        // so these lines are uncoverable wherever they live — and in an eleven-function module
        // one uncovered FUNCTION is 9% of its function coverage, while here it is a handful of
        // lines in a file of forty-odd. Every decision is in `serve_cli::run`/`pump`, which are
        // tested; this only says which streams.
        Ok(Action::Serve(cli)) => Ok(serve_cli::run(
            &cli,
            message,
            Box::new(std::io::BufReader::new(std::io::stdin())),
            &mut std::io::stdout().lock(),
        )),
        Ok(Action::ServeHelp) => {
            emit(err, serve_cli::HELP);
            Ok(0)
        }
        Ok(Action::SessionUsage(doc, json)) => {
            let code = session_cli::exit_code(&doc);
            emit(out, &format!("{}\n", session_cli::render(&doc, json)));
            Ok(code)
        }
        Ok(Action::SessionHelp) => {
            emit(out, &session_cli::help());
            Ok(0)
        }
        Ok(Action::Session(args)) => {
            let deps = session_cli::SessionDeps {
                env: &|k| std::env::var(k).ok(),
                default_registry: &session_cli::default_registry,
                driver: &session_cli::real_driver,
                start_pmd: &daemonctl::start_pmd_here,
            };
            let output = session_cli::run(&args, &deps);
            emit(
                out,
                &format!("{}\n", session_cli::render(&output, args.json)),
            );
            Ok(session_cli::exit_code(&output))
        }
        Ok(Action::ScheduleUsage(doc, json)) => {
            let code = schedule_cli::exit_code(&doc);
            emit(out, &format!("{}\n", schedule_cli::render(&doc, json)));
            Ok(code)
        }
        Ok(Action::ScheduleHelp) => {
            emit(out, &schedule_cli::help());
            Ok(0)
        }
        Ok(Action::Schedule(args)) => {
            let deps = schedule_cli::ScheduleDeps {
                env: &|k| std::env::var(k).ok(),
                default_registry: &session_cli::default_registry,
                start_pmd: &daemonctl::start_pmd_here,
            };
            let output = schedule_cli::run(&args, &deps);
            emit(
                out,
                &format!("{}\n", schedule_cli::render(&output, args.json)),
            );
            Ok(schedule_cli::exit_code(&output))
        }
        Ok(Action::Message(cli)) => {
            let output = message_cli::run_message(&cli, message);
            let text = if cli.json {
                message_cli::render_json(&output)
            } else {
                message_cli::render_plain(&output)
            };
            emit(out, &format!("{text}\n"));
            Ok(message_cli::exit_code(&output))
        }
        Ok(Action::MessageHelp) => {
            emit(err, message_cli::HELP);
            Ok(0)
        }
        Ok(Action::SpawnHelp) => {
            emit(err, spawn_cli::HELP);
            Ok(0)
        }
        Err(usage) if usage.json => {
            let output = spawn_cli::CliOutput::usage(&usage);
            emit(out, &format!("{}\n", spawn_cli::render_json(&output)));
            Ok(spawn_cli::exit_code(&output))
        }
        Err(usage) => {
            emit(
                err,
                &format!(
                    "pmtui: {}\nsee `pmtui --help` or `pmtui spawn --help`\n",
                    usage.message
                ),
            );
            Ok(2)
        }
    }
}

fn finish_pending_chat(app: &mut App, label: &str, result: Result<bool>) {
    if result.is_ok() {
        app.initial_message_retries.remove(label);
    }
    app.status = match result {
        Ok(live) => chat_return_status(&app.shown_name(None, label), live),
        Err(e) => format!("chat ended: {e}"),
    };
    app.forget_agent_pane_fit();
}

fn finish_pending_create_chat(app: &mut App, label: &str, result: Result<bool>) {
    if result.is_ok() {
        app.initial_message_retries.remove(label);
    }
    app.status = match result {
        Ok(live) => format!(
            "created {}; {}",
            app.shown_name(None, label),
            chat_park_note(live)
        ),
        Err(e) => format!("create chat ended: {e}"),
    };
    app.forget_agent_pane_fit();
}

/// The state directory an attach locks and marks, resolved from the id the attach was QUEUED
/// FOR. Reading the live selection here was an id-only resolution one frame wide: see the field's
/// own comment on [`App::pending_attach_loop`].
fn pending_attach_context(app: &App, id: &str) -> (String, Option<ProjectPaths>) {
    let label = id.to_string();
    let attach_paths = match Registry::load(&app.registry_path) {
        Ok(registry) => registry
            .projects
            .iter()
            .find(|entry| entry.id == label)
            .map(entry_state_paths),
        Err(_) => None,
    };
    (label, attach_paths)
}

fn finish_pending_attach(app: &mut App, label: &str, result: Option<Result<()>>) {
    app.status = match result {
        Some(result) => match result {
            Ok(()) => format!(
                "detached from {} (still running)",
                app.shown_name(None, label)
            ),
            Err(e) => format!("attach failed: {e}"),
        },
        None => format!("attach failed: {label} is gone from the registry"),
    };
    app.forget_agent_pane_fit();
}

fn finish_pending_brief_edit(app: &mut App, req: BriefEdit, edited: Result<Option<String>>) {
    match req.target {
        BriefEditTarget::CreateForm => match edited {
            Ok(Some(goal)) => {
                let n = goal.lines().count();
                if let UiMode::Creating(form) = &mut app.mode
                    && !form.locked()
                {
                    // Caret at the end of the composed goal, ready to extend inline.
                    // NOT ONTO A SUBMITTED FORM: the goal it would replace has already been sent.
                    form.goal = Field::from(goal);
                }
                app.status = if n > 1 {
                    format!("brief updated ({n} lines)")
                } else {
                    "brief updated".into()
                };
            }
            Ok(None) => app.status = "brief unchanged (empty save keeps it)".into(),
            Err(e) => app.status = format!("brief editor failed: {e}"),
        },
        BriefEditTarget::ScheduleForm => match edited {
            Ok(Some(task)) => {
                // FLATTENED, and said out loud. The Task row is a one-line `Field` the list draws
                // on one row and the CLI takes as one `--task` word, so the buffer joins onto one
                // line here. Silently losing a human's paragraph breaks is how an editor hand-off
                // earns distrust. It does NOT collapse spaces inside a line: this used to run
                // `sanitize_control_bytes`, which made a no-op save rewrite the task.
                let cleaned = advise::flatten_to_one_line(&task);
                let lines = task.lines().filter(|l| !l.trim().is_empty()).count();
                if cleaned.is_empty() {
                    // A BUFFER THAT CLEANS TO NOTHING IS AN EMPTY SAVE. Assigning it reported
                    // "task updated" and then left Enter refusing with "describe the task",
                    // having already dropped what the human had typed.
                    app.status = "task unchanged (empty save keeps it)".into();
                } else if let Some(why) = scheduler::task_refusal(&cleaned) {
                    // REFUSED AT THE SAVE, not at the launch. An over-long task saved fine and
                    // then spent the day: pmd latched the occurrence and the broker answered
                    // `invalid_request` because the request file was over its cap.
                    app.status = format!("task not updated: {why}");
                } else {
                    let took = match &mut app.schedule.form {
                        Some(open) => {
                            open.form.goal = Field::from(cleaned);
                            true
                        }
                        None => false,
                    };
                    app.status = if !took {
                        // THE FORM CLOSED WHILE THE EDITOR WAS UP. Nothing took the text, so
                        // saying "task updated" was a lie a test had written down.
                        "task not updated: the form closed".into()
                    } else if lines > 1 {
                        format!("task updated ({lines} lines joined into one)")
                    } else {
                        "task updated".into()
                    };
                }
            }
            Ok(None) => app.status = "task unchanged (empty save keeps it)".into(),
            Err(e) => app.status = format!("task editor failed: {e}"),
        },
        BriefEditTarget::Session {
            id,
            brief,
            then_autopilot,
        } => {
            // `ok` tracks whether a goal is actually ON DISK now, which is the only condition under
            // which the pending autopilot flip may proceed.
            let ok;
            let name = app.shown_name(None, &id);
            app.status = match edited {
                Ok(Some(goal)) => {
                    let outcome = apply_goal_edit(&brief, &goal);
                    ok = outcome.is_ok();
                    app.goal_edit_status(&id, outcome)
                }
                Ok(None) => {
                    ok = !req.goal.trim().is_empty();
                    format!("{name} goal unchanged (empty/all-comments)")
                }
                Err(e) => {
                    ok = false;
                    format!("{name} goal editor failed: {e}")
                }
            };
            if then_autopilot {
                app.status = if ok {
                    format!("{}; goal via $EDITOR", app.turn_autopilot_on(&id))
                } else {
                    format!("{} — autopilot NOT turned on", app.status)
                };
                app.refresh();
            }
            app.finish_board_action();
        }
        BriefEditTarget::RemoteSession {
            id,
            host,
            current,
            then_autopilot,
        } => match edited {
            Ok(Some(goal)) => {
                app.mode = UiMode::EditingGoal {
                    id,
                    host: Some(host),
                    brief: std::path::PathBuf::new(),
                    current,
                    input: Composer::seeded(goal, crate::composer::GOAL),
                    then_autopilot,
                };
                app.submit_goal_edit();
            }
            Ok(None) => {
                let name = app.shown_name(Some(&host), &id);
                app.status = if then_autopilot {
                    format!("{name} goal unchanged on {host} — autopilot NOT turned on")
                } else {
                    format!("{name} goal unchanged on {host} (empty/all-comments)")
                };
                app.finish_board_action();
            }
            Err(e) => {
                app.status = format!(
                    "{} goal editor failed: {e}",
                    app.shown_name(Some(&host), &id)
                );
                app.finish_board_action();
            }
        },
    }
}

pub(crate) fn finish_pending_directive_edit(
    app: &mut App,
    req: DirectiveEditReq,
    edited: Result<Option<String>>,
) {
    // A FAR ROW'S EDIT RETURNS TO THE FIELD, as a far goal's does: its submit is what delegates.
    if let (Some(host), Ok(Some(text))) = (&req.host, &edited) {
        app.mode = UiMode::EditingDirective {
            id: req.id.clone(),
            host: Some(host.clone()),
            directive: std::path::PathBuf::new(),
            input: Composer::seeded(text.clone(), crate::composer::DIRECTIVE),
        };
        app.submit_directive_edit();
        return;
    }
    let host = req.host.as_deref();
    app.status = match edited {
        Ok(Some(text)) => {
            app.directive_edit_status(&req.id, apply_directive_edit(&req.directive, &text))
        }
        Ok(None) => format!(
            "{} directive unchanged (empty save keeps it — press ^X to rescind)",
            app.shown_name(host, &req.id)
        ),
        Err(e) => format!(
            "{} directive editor failed: {e}",
            app.shown_name(host, &req.id)
        ),
    };
}

/// The inline draft as it was when `^X^E` was pressed, caret and all.
///
/// The caret is restored because the human did not lose their place by opening an editor — and it is
/// `(row, column)` rather than one offset because the composer is multi-line now.
fn parked_draft(req: &SendReq) -> Composer {
    let mut draft = Composer::from_text(req.seed.clone());
    draft.set_cursor(req.cursor.0, req.cursor.1);
    draft
}

fn finish_pending_send(app: &mut App, req: SendReq, edited: Result<Option<String>>) {
    match edited {
        Ok(Some(text)) => {
            // Into the FIELD, not straight down the wire: the same `submit_send` gate then runs.
            app.mode = UiMode::Sending {
                target: req.target,
                input: Composer::from_text(text),
            };
            app.submit_send();
        }
        Ok(None) => {
            let kept = !req.seed.is_empty();
            let draft = parked_draft(&req);
            app.restore_send_draft((req.target.host, req.target.id), draft);
            app.status = if kept {
                "nothing sent; draft kept".into()
            } else {
                "nothing to send (empty buffer)".into()
            };
            app.return_to_board_after_send = false;
        }
        Err(e) => {
            let kept = !req.seed.is_empty();
            let draft = parked_draft(&req);
            app.restore_send_draft((req.target.host, req.target.id), draft);
            app.status = if kept {
                format!("send editor failed: {e}; draft kept")
            } else {
                format!("send editor failed: {e}")
            };
            app.return_to_board_after_send = false;
        }
    }
}

fn finish_frame(app: &mut App, handled_key: bool, last_refresh: &mut std::time::Instant) {
    // Before the status is logged below, so a spawn this frame finished is recorded with it.
    app.step_spawns();
    app.tend_far_dir_completion();
    if handled_key {
        app.after_input(true);
    } else if last_refresh.elapsed().as_millis() >= REFRESH_MS {
        app.after_input(false);
        *last_refresh = std::time::Instant::now();
    }
}

fn set_terminal_input_modes(output: &mut impl Write, enabled: bool) {
    if enabled {
        let _ = output.execute(EnableBracketedPaste);
        let _ = output.execute(EnableMouseCapture);
    } else {
        let _ = output.execute(DisableMouseCapture);
        let _ = output.execute(DisableBracketedPaste);
    }
}

fn finish_terminal(
    output: &mut impl Write,
    restore: impl FnOnce(),
    result: Result<()>,
) -> Result<()> {
    set_terminal_input_modes(output, false);
    restore();
    result
}

#[cfg(test)]
fn run_loop(app: &mut App, mut frame: impl FnMut(&mut App) -> Result<bool>) -> Result<()> {
    // Last time the EXPENSIVE refresh ran, so it can be throttled independently of the redraw: the
    // rainbow animates by redrawing fast, but `refresh()` (tmux has-session per project + disk) must
    // NOT run every animation frame. `Instant::now()` is a monotonic clock read (not the wall clock).
    let mut last_refresh = std::time::Instant::now();
    loop {
        let handled_key = frame(app)?;
        if app.should_quit {
            break;
        }
        finish_frame(app, handled_key, &mut last_refresh);
        if app.should_quit {
            break;
        }
    }
    // A DASHBOARD THAT NEVER GOT THE LEASE STOPS ASKING FOR IT. The request expires on its own,
    // so this is tidiness rather than correctness — but a stale file would make the next drain
    // hand over to nobody for up to a minute.
    app.stop_asking_for_the_broker_lease();
    Ok(())
}

#[cfg(not(test))]
fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> Result<()> {
    let mut last_refresh = std::time::Instant::now();
    loop {
        // A CHILD'S LAST BYTES CAN LAND AFTER ITS RESTORE. `restore_tui` clears, but output still
        // in the tty's queue is written over the fresh frame, and ratatui then only rewrites the
        // cells it believes changed — so the scribble stays. One more clear on the frame AFTER a
        // handoff repairs it. See `docs/decisions.md`.
        if crate::session::took_the_terminal() {
            terminal.clear()?;
        }
        terminal.draw(|f| render(f, app))?;
        // AFTER the draw, because the frame above is the one that says "checking…": a check blocks
        // this loop for as long as `install.sh` takes, and a dashboard that stops repainting with no
        // explanation is indistinguishable from one that has died.
        crate::app::updates::drain_pending_check(app);
        // Handle at most one key per iteration. Crucially, do NOT refresh() on every
        // iteration: event::poll returns immediately while input is queued, so a
        // per-iteration refresh would shell `tmux has-session` per interactive
        // project on every keystroke (a subprocess storm while typing/pasting).
        //
        // Poll on a SHORT frame interval while a row is on autopilot, so the rainbow id flows; the
        // calm half-second otherwise. Only the cheap redraw at the top of the loop speeds up — the
        // preview capture is cached and the refresh is throttled below, so a fast frame forks nothing.
        let handled_key = drain_events(app, event::poll, event::read)?;
        // Terminal handoffs are drained as ONE operation so every child follows the same
        // suspend/restore protocol and the event loop owns no per-action terminal logic.
        let editor = editor_command();
        let mut handoff = RealTerminalHandoff { terminal };
        drain_terminal_requests(app, &mut handoff, &editor);
        if app.should_quit {
            break;
        }
        finish_frame(app, handled_key, &mut last_refresh);
        if app.should_quit {
            break;
        }
    }
    Ok(())
}

fn start_app(args: Args, dashboard: &mut dyn FnMut(&mut App) -> Result<()>) -> Result<()> {
    start_app_with_takeover(
        args,
        dashboard,
        &mut takeover::confirm_terminal,
        &mut takeover::force_owner_and_wait,
    )
}

/// No singleton claim and no `pmd`: a broker drives no dashboard, and the spawn-broker lease is
/// what keeps two of them off one registry.
fn start_broker(args: Args, pause: &mut dyn FnMut(Duration) -> bool) -> broker_loop::Stopped {
    let drain = args.drain;
    let mut app = App::headless(args.registry, args.socket);
    let origin = std::time::Instant::now();
    broker_loop::run(&mut app, &|| origin.elapsed().as_millis(), drain, pause)
}

fn start_app_with_takeover(
    args: Args,
    dashboard: &mut dyn FnMut(&mut App) -> Result<()>,
    confirm: &mut dyn FnMut(&str) -> Result<bool>,
    force: &mut ForceTakeover<'_>,
) -> Result<()> {
    if args.help {
        print_help(&mut std::io::stderr());
        return Ok(());
    }
    let registry = args.registry;
    let socket = args.socket;
    // SINGLE INSTANCE per (registry, socket). Two dashboards on one registry race its
    // read-modify-write edits (a lost create/pause is silent) and both drive the same tmux
    // sessions — so a second launch either refuses or completes a confirmed lock handoff rather
    // than starting "a random one". Held for life; the OS drops the flock on exit/crash, so a
    // stale lock never blocks the next run.
    // Taken BEFORE `ratatui::init()` so the refusal prints to a normal terminal, not a
    // half-initialised alt-screen. A different `--socket`/`--registry` is a different lock,
    // which is the supported way to run more than one (see `pmtui_lock_path`).
    let claim = takeover::acquire_dashboard(&registry, &socket, confirm, force)?;
    if !claim.proceed {
        return Ok(());
    }
    let singleton = claim.ownership;
    let mut app = App::new(registry, socket);
    app.dashboard_owner_nonce = singleton
        .as_ref()
        .map(|ownership| ownership.owner.nonce.clone());
    // The saved theme BEFORE the first frame, so the dashboard never flashes the default. A theme
    // that will not load is reported, not swallowed: the default is already in force.
    if let Err(e) = agent_manager::theme::apply(&app.settings.theme) {
        app.status = format!("{e:#}");
    }
    // "Autopilot on" has to mean "it runs", including across a pmd crash or a reboot.
    // Do this BEFORE taking over the screen: it is a lock probe plus at most one
    // detached spawn (both fast, both non-fatal), and running it pre-`init` keeps any
    // stray child output away from the live dashboard.
    // IDENTITY BEFORE THE FIRST ACTIONABLE FRAME. A guarded `d` refuses a row that carries no
    // instance token, and every row written before the field existed carries none — so without
    // this the first thing a person meets after an update is their own sessions refusing to close.
    // The owner chose this over a migration command they run by hand.
    //
    // Here rather than in `App::build`, because `build` runs in every unit test against a scratch
    // registry: a migration there would write to every fixture at construction. The SINGLE-INSTANCE
    // CLAIM IS ALREADY HELD at this line, so no second dashboard is racing this one, and
    // `migrate_instance_ids` still refuses an unheld write lease on its own account.
    //
    // Non-fatal and silent on success, as the owner asked: a dashboard that cannot stamp its rows
    // is still a dashboard, and the guarded verbs say what is missing when one is reached.
    app.stamp_row_identities();
    app.ensure_daemon_for_enabled_autopilot();
    dashboard(&mut app)
}

#[cfg(not(test))]
fn main() -> Result<()> {
    let argv = std::env::args().skip(1).collect::<Vec<_>>();
    let mut waiter = spawn_cli::ThreadWaiter::new();
    let mut spawn = spawn_cli::SpawnDeps {
        env: &spawn_cli::process_env,
        clock: &SystemClock,
        waiter: &mut waiter,
    };
    let message = message_cli::MessageDeps {
        env: &spawn_cli::process_env,
        clock: &SystemClock,
        driver: &|socket| {
            Some(Box::new(tmux::TmuxDriver::with_socket(socket)) as Box<dyn tmux::Driver>)
        },
        default_registry: &default_registry_path,
    };
    let code = dispatch(
        parse_action(&argv),
        &mut |args| start_app(args, &mut run_dashboard),
        &mut broker_loop::sleep,
        &mut spawn,
        &message,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )?;
    std::process::exit(code)
}

#[cfg(not(test))]
fn run_dashboard(app: &mut App) -> Result<()> {
    let mut terminal = ratatui::init();
    // PANIC-PATH PARITY. `ratatui::init()`'s hook disables raw mode and leaves the alternate screen,
    // but knows nothing about the mouse-capture and bracketed-paste modes enabled below — they live
    // outside ratatui's managed state, so a panic used to drop the human to a shell still emitting
    // mouse-tracking bytes and wrapping pastes. A hook, not a `Drop` guard, because it also fires
    // under `panic=abort`.
    let _ = PREVIOUS_PANIC_HOOK.set(std::panic::take_hook());
    std::panic::set_hook(Box::new(terminal_panic_hook));
    // BRACKETED PASTE is a bug fix: without it a pasted block arrives as key events, the first
    // newline becomes `KeyCode::Enter` (submitting the field), and every remaining character is read
    // as a Normal-mode BINDING — `d`, `q`, `m` are all live there.
    //
    // MOUSE CAPTURE, for wheel-to-scroll. Both best-effort: a terminal that refuses one still starts.
    // The cost: the terminal's own click-drag selection is taken over (most terminals keep it under
    // Shift). `session.rs` re-asserts both on return from a handoff.
    set_terminal_input_modes(&mut std::io::stdout(), true);
    let res = run(&mut terminal, app);
    let outstanding = app.report_sends_at_exit();
    let done = finish_terminal(&mut std::io::stdout(), ratatui::restore, res);
    // AFTER the restore, or the alternate screen takes it with it.
    if let Some(warning) = outstanding {
        eprintln!("{warning}");
    }
    done
}

#[cfg(not(test))]
type PanicHook = Box<dyn for<'a> Fn(&std::panic::PanicHookInfo<'a>) + Send + Sync + 'static>;

#[cfg(not(test))]
static PREVIOUS_PANIC_HOOK: std::sync::OnceLock<PanicHook> = std::sync::OnceLock::new();

#[cfg(not(test))]
fn terminal_panic_hook(info: &std::panic::PanicHookInfo<'_>) {
    set_terminal_input_modes(&mut std::io::stdout(), false);
    PREVIOUS_PANIC_HOOK
        .get()
        .expect("panic hook installed before dashboard run")(info);
}

#[cfg(test)]
mod tests;
