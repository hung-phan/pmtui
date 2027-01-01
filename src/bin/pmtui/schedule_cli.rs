//! `pmtui schedule` — one explicit action on this host's scheduled tasks.
//!
//! A scheduled task belongs to a FOLDER and lives in `<registry>.schedules.json`, which one pmtui
//! writes. The `3` tab is the only other way to manage one, so this is how a dashboard on another
//! machine changes a schedule there: the owning host performs the write, under its own lease.
//! → `docs/decisions.md`, "a scheduled task's host is its registry, not a field on the task".
//!
//! THE VERSION-SKEW CONTRACT is `session`'s: every `--json` document carries
//! `"command": "schedule"`, on EVERY exit including a usage error. An older pmtui answers
//! `unknown argument "schedule"` with exit 2 and cannot print that field, and a new build's own
//! usage error is exit 2 too, so the code alone cannot tell them apart.

use std::path::{Path, PathBuf};

use agent_manager::registry::Engine;
use agent_manager::scheduler::{self, ScheduleEntry, Schedules, schedules_path};
use serde::Serialize;

use crate::app::schedule::{load_schedules, update_schedules};
use crate::session_ops::{self, Done};

/// The one verb this invocation performs.
#[derive(Debug, PartialEq, Eq, Clone)]
pub(crate) enum Verb {
    /// A READ VERB: every task this host holds, beside the registry they were read from. It
    /// writes nothing and takes no lease.
    List,
    /// A new task. IDEMPOTENT ON `--op-id`, because an ssh reply can be lost and the retry must
    /// not mint a second schedule.
    Create {
        folder: String,
        cron: String,
        /// Seconds east of UTC that `cron` is a wall-clock rule in. `None` means THIS machine's
        /// current offset, which is what a person typing into a terminal here means.
        tz_offset_secs: Option<i64>,
        task: String,
        /// The child's engine and model. `None` for either means the default the spawn layer
        /// resolves, which is what every task had before these flags existed.
        agent: Option<Engine>,
        model: Option<String>,
        op_id: String,
    },
    /// Change the named fields of one task, if it still holds the values the caller saw.
    Edit {
        id: String,
        expect: Box<ScheduleEntry>,
        folder: Option<String>,
        cron: Option<String>,
        tz_offset_secs: Option<i64>,
        task: Option<String>,
        agent: Option<Engine>,
        model: Option<String>,
    },
    /// Remove one task, if it still holds the values the caller saw.
    Delete {
        id: String,
        expect: Box<ScheduleEntry>,
    },
    /// ABSOLUTE, never a toggle. A toggle is not safe to retry: a lost reply followed by a second
    /// toggle puts the task back where it started.
    SetEnabled { id: String, on: bool },
}

impl Verb {
    /// The verb's name on the wire, for the result document.
    fn name(&self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Create { .. } => "create",
            Self::Edit { .. } => "edit",
            Self::Delete { .. } => "delete",
            Self::SetEnabled { on: true, .. } => "enable",
            Self::SetEnabled { on: false, .. } => "disable",
        }
    }

    /// The entry this invocation names. A create names the entry it DERIVES from the operation id,
    /// which is how a caller learns the id its retry will find.
    fn entry_id(&self) -> String {
        match self {
            Self::List => String::new(),
            Self::Create { op_id, .. } => created_id(op_id),
            Self::Edit { id, .. } | Self::Delete { id, .. } | Self::SetEnabled { id, .. } => {
                id.clone()
            }
        }
    }

    /// The folder text to validate on this host, for the two verbs that carry one.
    fn raw_folder(&self) -> Option<&str> {
        match self {
            Self::Create { folder, .. } => Some(folder),
            Self::Edit { folder, .. } => folder.as_deref(),
            _ => None,
        }
    }

    /// What the outcome line says happened.
    fn past_tense(&self) -> String {
        match self {
            // The RESULTING rule, for both, so a no-op edit reads as the state it is already in.
            Self::Create { cron, .. } => format!("scheduled {cron}"),
            Self::Edit { cron, expect, .. } => {
                format!("scheduled {}", cron.as_deref().unwrap_or(&expect.cron))
            }
            Self::Delete { .. } => "deleted".into(),
            Self::SetEnabled { on: true, .. } => "on".into(),
            Self::SetEnabled { on: false, .. } => "off".into(),
            Self::List => "read".into(),
        }
    }
}

/// HOW `--op-id` IS RECORDED: the entry id IS `sched-` plus the operation id, so the schedules
/// file is itself the record and needs no second one. A retry after a lost reply therefore finds
/// the entry its own first attempt wrote. The dashboard's own form mints `sched-<nanos>` for the
/// same shape. → `docs/decisions.md`, "a scheduled task's host is its registry, not a field on the
/// task".
fn created_id(op_id: &str) -> String {
    format!("sched-{op_id}")
}

/// What the command was asked to do.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Args {
    pub(crate) verb: Verb,
    pub(crate) registry: Option<PathBuf>,
    /// Names the daemon lock this host's pmd holds, so an ssh invocation with no `$TMUX` still
    /// reports the right supervisor.
    pub(crate) socket: String,
    pub(crate) json: bool,
    /// `--start-pmd`: start this host's pmd after a committed write that leaves a task ON. A
    /// DASHBOARD passes it, on a human's keypress; without it this surface only probes, exactly as
    /// `pmtui session --start-pmd` does.
    pub(crate) start_pmd: bool,
}

/// One result document.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub(crate) struct Output {
    /// ALWAYS `"schedule"` — the skew discriminator; see the module doc.
    pub(crate) command: &'static str,
    pub(crate) verb: &'static str,
    pub(crate) id: String,
    pub(crate) state: &'static str,
    pub(crate) changed: bool,
    /// WHETHER A SUPERVISOR WILL FIRE IT, which is a different fact from `changed`: pmd is the
    /// only thing that fires a task, and a saved task on a host with no pmd never runs.
    pub(crate) pmd_ready: bool,
    pub(crate) detail: String,
    /// The registry this host RESOLVED, present on every document a run produced, including a
    /// `--list` that found nothing. A caller offering a host that has no task yet needs it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) registry: Option<String>,
    /// `--list` only. ABSENT rather than empty when the list could not be read, because a reader
    /// must tell "no tasks" from "I could not ask".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) entries: Option<Vec<ScheduleEntry>>,
    /// `--list` only: what each task's LAST run came to, keyed by entry id.
    ///
    /// BESIDE THE LIST, NEVER A FIELD ON [`ScheduleEntry`]. That struct is the ON-DISK shape, and
    /// `--edit --expect <entry JSON>` compares it VERBATIM against what the far host holds — so a
    /// field added to it would make every optimistic edit against an older host refuse, and would
    /// be written into the schedules file besides. A parallel map costs one join by id and breaks
    /// nothing.
    ///
    /// A task with no run has NO KEY here rather than a null, and an older host sends no map at
    /// all; both read as "nothing to report", which is what a reader draws for them anyway.
    /// → `docs/decisions.md`, "a scheduled task's last run is read from the receipt it left".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) last_runs: Option<std::collections::BTreeMap<String, scheduler::LastRun>>,
    /// THIS HOST'S CURRENT UTC OFFSET, seconds east, on every document.
    ///
    /// Read for ONE case: an entry whose own `tz_offset_secs` is absent means "the owning
    /// machine's zone", and a dashboard looking at a far list has no other way to learn what that
    /// machine means by a bare `09:00`. An entry that carries its own offset needs nothing from
    /// here, which is most of them after one save.
    ///
    /// Absent from an older host, where a bare time stays unconvertible and the tab says so rather
    /// than guessing that this machine's zone is that one's.
    /// → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tz_offset_secs: Option<i64>,
}

/// A usage error keeps this surface's shape, so the discriminator survives it.
pub(crate) fn usage(message: String) -> Output {
    Output {
        tz_offset_secs: Some(agent_manager::clock::local_utc_offset_secs()),
        command: "schedule",
        verb: "usage",
        id: String::new(),
        state: "usage_error",
        changed: false,
        pmd_ready: false,
        detail: message,
        registry: None,
        entries: None,
        last_runs: None,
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
        // Taken only for a folder that is not UTF-8, which serde refuses to serialize. It still
        // answers with the discriminator, because a caller that asked for JSON parses stdout.
        Err(e) => format!("{{\"command\": \"schedule\", \"detail\": \"{e}\"}}"),
    }
}

/// EVERY ARGUMENT THIS SURFACE ACCEPTS. The value guard tests against this rather than against a
/// leading dash, because `--task` carries human prose that may begin with one.
const KNOWN_FLAGS: &[&str] = &[
    "-h",
    "--help",
    "--json",
    "--registry",
    "--socket",
    "--start-pmd",
    "--list",
    "--create",
    "--edit",
    "--delete",
    "--enable",
    "--disable",
    "--folder",
    "--at",
    "--cron",
    "--tz-offset",
    "--task",
    "--agent",
    "--model",
    "--op-id",
    "--expect",
];

/// An operation id becomes an entry id, so it is bounded and plain: a key in pmd's own state file
/// and a label this and other machines read.
fn plain_token(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The first modifier that is given and that `allowed` does not name.
fn stray<'a>(given: &[(&'a str, bool)], allowed: &[&str]) -> Option<&'a str> {
    given
        .iter()
        .find(|(name, given)| *given && !allowed.contains(name))
        .map(|(name, _)| *name)
}

/// Hand-rolled like the other surfaces. A repeated or conflicting verb is a usage error, never
/// last-one-wins.
// The usage error IS the result document, and this runs once per process, so its size is free.
#[allow(clippy::result_large_err)]
pub(crate) fn parse(argv: &[String]) -> Result<Option<Args>, Output> {
    let mut registry: Option<PathBuf> = None;
    let mut socket = agent_manager::remote::DEFAULT_SOCKET.to_string();
    let mut start_pmd = false;
    let mut folder: Option<String> = None;
    let mut cron: Option<String> = None;
    let mut when_flag = "--at";
    let mut tz_offset_secs: Option<i64> = None;
    let mut task: Option<String> = None;
    let mut agent: Option<Engine> = None;
    let mut model: Option<String> = None;
    let mut op_id: Option<String> = None;
    let mut expect: Option<Box<ScheduleEntry>> = None;
    // The verb word and the entry it names, so the modifiers are checked against it after the loop.
    let mut chosen: Option<(&'static str, String)> = None;
    let json = argv.iter().any(|a| a == "--json");
    let mut i = 0;

    let bad = |m: String| Err(usage(m));

    while i < argv.len() {
        let arg = argv[i].as_str();
        let value = |what: &str| -> Result<String, Output> {
            match argv.get(i + 1) {
                None => Err(usage(format!("{arg} needs {what}"))),
                // A value that is one of THIS SURFACE'S OWN FLAGS is a MISSING value.
                Some(v) if KNOWN_FLAGS.contains(&v.as_str()) => Err(usage(format!(
                    "{arg} needs {what}, but was followed by the flag {v:?}"
                ))),
                Some(v) => Ok(v.clone()),
            }
        };
        let set = |word: &'static str,
                   id: String,
                   chosen: &mut Option<(&'static str, String)>|
         -> Result<(), Output> {
            if chosen.is_some() {
                return Err(usage(
                    "give exactly one of --list/--create/--edit/--delete/--enable/--disable".into(),
                ));
            }
            *chosen = Some((word, id));
            Ok(())
        };
        match arg {
            "-h" | "--help" => return Ok(None),
            "--json" => i += 1,
            "--registry" => {
                registry = Some(PathBuf::from(value("a path")?));
                i += 2;
            }
            "--socket" => {
                socket = value("a tmux socket name")?;
                i += 2;
            }
            "--start-pmd" => {
                start_pmd = true;
                i += 1;
            }
            "--list" => {
                set("list", String::new(), &mut chosen)?;
                i += 1;
            }
            "--create" => {
                set("create", String::new(), &mut chosen)?;
                i += 1;
            }
            "--edit" => {
                let id = value("an entry id")?;
                set("edit", id, &mut chosen)?;
                i += 2;
            }
            "--delete" => {
                let id = value("an entry id")?;
                set("delete", id, &mut chosen)?;
                i += 2;
            }
            "--enable" => {
                let id = value("an entry id")?;
                set("enable", id, &mut chosen)?;
                i += 2;
            }
            "--disable" => {
                let id = value("an entry id")?;
                set("disable", id, &mut chosen)?;
                i += 2;
            }
            // The RAW text, interpreted below and on this host alone: a path completed by the
            // caller may name a folder that exists only there.
            "--folder" => {
                folder = Some(value("a folder on this host")?);
                i += 2;
            }
            // PARSED HERE, with the dashboard's own parser, because the time is this machine's
            // local time and a far caller sends the raw string for exactly that reason.
            // THE ZONE `--at` IS A TIME IN, in seconds east of UTC. A DASHBOARD passes it, because
            // the person typed the time in THEIR zone and this host may keep another; a person
            // using this command here passes nothing and means here.
            // → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
            "--tz-offset" => {
                let raw = value("seconds east of UTC")?;
                let secs: i64 = raw
                    .parse()
                    .map_err(|_| usage(format!("--tz-offset wants whole seconds, not {raw}")))?;
                if secs.abs() > 86_400 {
                    return bad(format!("--tz-offset {secs} is not a UTC offset"));
                }
                tz_offset_secs = Some(secs);
                i += 2;
            }
            // `--at HH:MM` IS SUGAR FOR `--cron "M H * * *"`, kept because a daily time is what
            // most tasks want and because every caller written before `--cron` sends it. One field
            // reaches disk either way, so the two can never disagree about what was asked for.
            "--at" | "--cron" => {
                let daily = argv[i] == "--at";
                let raw = value(match daily {
                    true => "a time of day as HH:MM",
                    false => "a 5-field cron expression",
                })?;
                if cron.is_some() {
                    return bad("give --at or --cron, not both".into());
                }
                // REPORTED BY THE NAME THAT WAS GIVEN, so "--cron belongs to --create" never comes
                // back as a complaint about `--at`, a flag this caller never typed.
                when_flag = if daily { "--at" } else { "--cron" };
                cron = Some(scheduler::when_to_cron(&raw).map_err(usage)?);
                i += 2;
            }
            "--task" => {
                let text = value("the task text")?;
                // EMPTY IS NOT A TASK, for `session --goal`'s reason: over ssh an empty argument
                // is more likely a shell that expanded to nothing.
                if text.trim().is_empty() {
                    return bad("--task needs text".into());
                }
                if let Some(why) = scheduler::task_refusal(text.trim()) {
                    return bad(why);
                }
                task = Some(text.trim().to_string());
                i += 2;
            }
            // THE SPAWN SURFACE'S OWN PARSER, so `pmtui spawn --agent` and a scheduled task cannot
            // accept two different sets of engine names. `--model` is taken raw there too: the
            // engine is the authority on which models it has.
            "--agent" => {
                agent =
                    Some(crate::spawn_cli::parse_agent(&value("claude or codex")?).map_err(usage)?);
                i += 2;
            }
            "--model" => {
                model = Some(value("a model id")?);
                i += 2;
            }
            "--op-id" => {
                let id = value("a stable operation id")?;
                if !plain_token(&id) {
                    return bad(
                        "--op-id takes up to 64 letters, digits, '-' and '_'; it becomes the entry id"
                            .into(),
                    );
                }
                op_id = Some(id);
                i += 2;
            }
            // WHAT THE PERSON SAW, as `--list` printed it. The write lands only if the entry on
            // disk is still that one, in every field.
            "--expect" => {
                let raw = value("the entry JSON --list printed")?;
                let entry: ScheduleEntry = serde_json::from_str(&raw)
                    .map_err(|e| usage(format!("--expect: not a scheduled task ({e})")))?;
                expect = Some(Box::new(entry));
                i += 2;
            }
            other => return bad(format!("unknown argument {other:?}")),
        }
    }

    let Some((word, id)) = chosen else {
        return bad("give one of --list/--create/--edit/--delete/--enable/--disable".into());
    };
    let given = [
        ("--folder", folder.is_some()),
        (when_flag, cron.is_some()),
        ("--task", task.is_some()),
        ("--agent", agent.is_some()),
        ("--model", model.is_some()),
        ("--op-id", op_id.is_some()),
        ("--expect", expect.is_some()),
    ];
    // A MODIFIER BELONGS TO ITS VERB. Accepting one the verb never reads would let a caller
    // believe it asked for something this invocation did not do.
    let allowed: &[&str] = match word {
        "create" => &[
            "--folder", "--at", "--cron", "--task", "--agent", "--model", "--op-id",
        ],
        "edit" => &[
            "--folder", "--at", "--cron", "--task", "--agent", "--model", "--expect",
        ],
        "delete" => &["--expect"],
        _ => &[],
    };
    if let Some(flag) = stray(&given, allowed) {
        return bad(format!("{flag} does not belong with --{word}"));
    }
    // `--expect` is what binds a write to what the person saw, so neither verb that overwrites or
    // removes somebody's task may run without it.
    let expected = |expect: Option<Box<ScheduleEntry>>,
                    id: &str|
     -> Result<Box<ScheduleEntry>, Output> {
        match expect {
            None => Err(usage(format!(
                "--{word} needs --expect with the entry as you read it, so a stale write is refused"
            ))),
            Some(e) if e.id != id => Err(usage(format!(
                "--expect names {:?}, not the entry {id:?} being changed",
                e.id
            ))),
            Some(e) => Ok(e),
        }
    };
    let verb = match word {
        "list" => Verb::List,
        "create" => Verb::Create {
            folder: folder.ok_or_else(|| usage("--create needs --folder".into()))?,
            cron: cron
                .ok_or_else(|| usage("--create needs --at HH:MM or --cron \"M H * * *\"".into()))?,
            tz_offset_secs,
            task: task.ok_or_else(|| usage("--create needs --task".into()))?,
            agent,
            model,
            op_id: op_id.ok_or_else(|| {
                usage("--create needs --op-id, so a retry cannot mint a second task".into())
            })?,
        },
        "edit" => {
            if folder.is_none()
                && cron.is_none()
                && task.is_none()
                && agent.is_none()
                && model.is_none()
            {
                return bad(
                    "--edit needs at least one of --folder/--at/--cron/--task/--agent/--model"
                        .into(),
                );
            }
            // A ZONE WITH NO TIME TO BE A ZONE OF IS A USAGE ERROR, not a silent no-op. It would
            // otherwise restamp a time the caller never touched, or — read the other way — let a
            // caller believe they set a zone when nothing applied it. The same rule `--stop`,
            // `--launched-on` and `--expect-instance` follow on the `session` surface.
            // → `docs/INTERFACES.md`, the schedule surface.
            if tz_offset_secs.is_some() && cron.is_none() {
                return bad(
                    "--tz-offset says whose clock the rule is on, so it needs --at or --cron"
                        .into(),
                );
            }
            Verb::Edit {
                expect: expected(expect, &id)?,
                id,
                folder,
                cron,
                tz_offset_secs,
                task,
                agent,
                model,
            }
        }
        "delete" => Verb::Delete {
            expect: expected(expect, &id)?,
            id,
        },
        other => Verb::SetEnabled {
            id,
            on: other == "enable",
        },
    };
    if start_pmd && verb == Verb::List {
        return bad("--start-pmd does not belong with --list, which writes nothing".into());
    }
    Ok(Some(Args {
        verb,
        registry,
        socket,
        json,
        start_pmd,
    }))
}

/// Injected so every arm is testable.
pub(crate) struct ScheduleDeps<'a> {
    pub(crate) env: &'a dyn Fn(&str) -> Option<String>,
    pub(crate) default_registry: &'a dyn Fn() -> PathBuf,
    /// Start this host's pmd for `(registry, socket)`. Injected so no test spawns a real daemon.
    pub(crate) start_pmd: &'a dyn Fn(&Path, &str) -> crate::daemonctl::DaemonEnsure,
}

/// `--registry`, then an ABSOLUTE `PMTUI_REGISTRY`, then the default — `session`'s precedence, so
/// a schedule is not written beside the wrong fleet's registry.
fn registry_path(args: &Args, deps: &ScheduleDeps<'_>) -> PathBuf {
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

/// Whether a pmd holds this registry's daemon lease on `socket`. A PROBE only: a pmd on another
/// machine is that machine's to start.
fn pmd_holds_lease(reg: &Path, socket: &str) -> bool {
    matches!(
        agent_manager::lease::is_held(&agent_manager::lease::daemon_lock_path(reg, socket)),
        Ok(Some(true))
    )
}

/// VALIDATED AND COMPLETED HERE, on the machine that will run the task. A caller cannot confirm
/// that a path exists on this host, and `~` is this host's own.
fn resolve_folder(raw: &str) -> Result<PathBuf, String> {
    match std::fs::canonicalize(crate::app::schedule::expand_home(raw)) {
        Ok(folder) if folder.is_dir() => Ok(folder),
        _ => Err(format!("{raw} is not a folder on this host")),
    }
}

/// What the mutation did, under the lease.
#[derive(Debug, PartialEq, Eq)]
enum Applied {
    Changed,
    /// Already in the desired state, which is exit 0: a retry is not an error.
    Already,
    /// Retrying cannot help, and the message says why.
    Refused(String),
}

/// THE MUTATION, performed by [`update_schedules`] under the schedules-file write lease. The
/// expected-value comparison lives here and nowhere else, because a caller over ssh cannot share
/// this lock and only a check INSIDE it can refuse a lost update.
fn apply(verb: &Verb, schedules: &mut Schedules, folder: Option<&Path>) -> Applied {
    let missing = |id: &str| Applied::Refused(format!("no scheduled task {id}"));
    match verb {
        // Routed before any lease, so this arm answers only a caller that got that wrong.
        Verb::List => Applied::Refused("--list writes nothing and takes no lease".into()),
        Verb::Create {
            op_id,
            task,
            cron,
            tz_offset_secs,
            agent,
            model,
            ..
        } => {
            let id = created_id(op_id);
            // Always `Some` for a create: `parse` requires `--folder` and `run` resolves it.
            let folder = folder.unwrap_or(Path::new("")).to_path_buf();
            // THE OPERATION ID IS THE RECORD. A retry after a lost reply finds its own first
            // attempt and creates nothing; an id already spoken for by a DIFFERENT task is
            // refused, because answering "already" for it would be a lie. `enabled` is not
            // compared: a create makes a task ON, and turning one off afterwards is another
            // verb's business.
            // A DELETED ID IS SPENT. The replay record below is the ENTRY, so once a delete has
            // removed it a delayed duplicate create takes the `None` arm and resurrects a task the
            // human removed — which then FIRES. Checked before that match, because an id in the
            // tombstone is refused whether or not something has since put an entry back.
            //
            // The friction is deliberate and lands on a CLI caller recycling an `--op-id` as a
            // NAME: the dashboard mints a fresh one when the form opens, so a human recreating a
            // deleted task is never refused. A loud refusal beats a task returning silently.
            // → `docs/decisions.md`, "a deleted task stays deleted, because an entry cannot be its
            // own replay record".
            if schedules.deleted.contains(&id) {
                return Applied::Refused(format!(
                    "{id} was created and then deleted; use a new --op-id to schedule it again"
                ));
            }
            match schedules.entries.iter().find(|e| e.id == id) {
                // The engine and the model are part of WHAT THE TASK IS, so a retry that names a
                // different one is a different task rather than the same one twice.
                Some(e)
                    if e.folder == folder
                        && e.cron == *cron
                        && e.task == *task
                        && e.agent == *agent
                        && e.model == *model =>
                {
                    Applied::Already
                }
                Some(_) => Applied::Refused(format!(
                    "{id} already names a different task; use a new --op-id"
                )),
                None => {
                    schedules.entries.push(ScheduleEntry {
                        id,
                        folder,
                        cron: cron.clone(),
                        // STAMPED AT WRITE, never left to the reader: an entry with no offset
                        // means "whatever this machine means", which is precisely the ambiguity
                        // this records away. The caller's zone when one was given, else this
                        // machine's.
                        tz_offset_secs: Some(
                            tz_offset_secs
                                .unwrap_or_else(agent_manager::clock::local_utc_offset_secs),
                        ),
                        task: task.clone(),
                        agent: *agent,
                        model: model.clone(),
                        enabled: true,
                    });
                    Applied::Changed
                }
            }
        }
        Verb::Edit {
            id,
            expect,
            cron,
            tz_offset_secs,
            task,
            agent,
            model,
            ..
        } => {
            let Some(entry) = schedules.entries.iter_mut().find(|e| e.id == *id) else {
                return missing(id);
            };
            // WHAT THIS CALLER MEANT TO WRITE: its own `--expect` with its own overrides on top.
            // Built from the EXPECTATION, never from what is on disk, because on disk may already be
            // somebody else's entry and applying these overrides to that would write a row this
            // caller never asked for.
            let mut next = (**expect).clone();
            if let Some(folder) = folder {
                next.folder = folder.to_path_buf();
            }
            if let Some(cron) = cron {
                next.cron.clone_from(cron);
                // A NEW RULE CARRIES A NEW ZONE, and the fallback is THIS machine's rather than the
                // expectation's: a caller that sends a rule without saying whose clock it is on
                // means the clock of the machine it is talking to, which is this one. Applied
                // alongside `cron` so the pair can never disagree.
                next.tz_offset_secs = Some(
                    tz_offset_secs.unwrap_or_else(agent_manager::clock::local_utc_offset_secs),
                );
            }
            if let Some(task) = task {
                next.task = task.clone();
            }
            // A FLAG THAT WAS NOT GIVEN CHANGES NOTHING, so an edit of the time leaves the engine
            // the task already had. There is no spelling here for "go back to the default"; that is
            // the absent value, and this surface cannot tell it from "leave it alone".
            if agent.is_some() {
                next.agent = *agent;
            }
            if model.is_some() {
                next.model.clone_from(model);
            }
            // ALREADY THERE BEATS A STALE REFUSAL, AND IS CHECKED FIRST. `--expect` exists to catch a
            // LOST UPDATE — somebody else's change landing between this caller's read and its write.
            // "What I asked for is already what is there" is not one: it is usually this caller's own
            // earlier attempt whose REPLY was lost. A far host cut ssh on a landed edit and the retry
            // answered "has changed since you read it", blaming another writer for its own write.
            //
            // A coincidence — somebody else making exactly this change — reports the same, and that
            // is right: nothing is clobbered, because nothing is written.
            // → `docs/decisions.md`, "a write whose reply was lost is answered by its own outcome".
            if *entry == next {
                return Applied::Already;
            }
            if *entry != **expect {
                return Applied::Refused(stale(id));
            }
            *entry = next;
            Applied::Changed
        }
        Verb::Delete { id, expect } => {
            let Some(at) = schedules.entries.iter().position(|e| e.id == *id) else {
                return missing(id);
            };
            if schedules.entries[at] != **expect {
                return Applied::Refused(stale(id));
            }
            schedules.entries.remove(at);
            // THE RECORD OUTLIVES THE ENTRY, or a delayed duplicate create brings it back.
            schedules.remember_deletion(id.clone());
            Applied::Changed
        }
        Verb::SetEnabled { id, on } => {
            let Some(entry) = schedules.entries.iter_mut().find(|e| e.id == *id) else {
                return missing(id);
            };
            if entry.enabled == *on {
                return Applied::Already;
            }
            entry.enabled = *on;
            Applied::Changed
        }
    }
}

/// ONE wording for the lost-update refusal, which both write verbs give.
fn stale(id: &str) -> String {
    format!("{id} has changed since you read it; read it again and repeat the change")
}

/// Perform the verb.
pub(crate) fn run(args: &Args, deps: &ScheduleDeps<'_>) -> Output {
    let reg = registry_path(args, deps);
    let mut out = Output {
        tz_offset_secs: Some(agent_manager::clock::local_utc_offset_secs()),
        command: "schedule",
        verb: args.verb.name(),
        id: args.verb.entry_id(),
        state: "done",
        changed: false,
        pmd_ready: false,
        detail: String::new(),
        registry: Some(reg.display().to_string()),
        entries: None,
        last_runs: None,
    };
    // A FILE THIS BUILD CANNOT READ IS TERMINAL, and refused before any lease: retrying cannot
    // repair JSON. It is also what tells such a file from the lease failure below, which is the
    // one answer that means "ask again".
    let current = match load_schedules(&reg) {
        Ok(schedules) => schedules,
        Err(e) => {
            out.state = "failed";
            out.detail = format!("could not read {}: {e:#}", schedules_path(&reg).display());
            return out;
        }
    };

    if args.verb == Verb::List {
        let mut entries = current.entries;
        // The tab's own order, so one reader sees one list.
        entries
            .sort_by(|a, b| (scheduler::sort_key(a), &a.id).cmp(&(scheduler::sort_key(b), &b.id)));
        out.detail = format!(
            "{} scheduled task{}",
            entries.len(),
            if entries.len() == 1 { "" } else { "s" }
        );
        // WHAT EACH TASK'S LAST RUN CAME TO, beside the list rather than inside it. A reader on
        // another machine has no other way to learn whether a task has ever worked: a job that
        // SUCCEEDS is retired, which deletes its row and its transcript, so the receipt this reads
        // is all that outlives it.
        out.last_runs = Some(
            entries
                .iter()
                .filter_map(|entry| {
                    scheduler::last_run(&reg, &entry.id).map(|run| (entry.id.clone(), run))
                })
                .collect(),
        );
        out.entries = Some(entries);
        out.pmd_ready = pmd_holds_lease(&reg, &args.socket);
        return out;
    }

    let folder = match args.verb.raw_folder().map(resolve_folder) {
        Some(Err(why)) => {
            out.state = "failed";
            out.detail = why;
            out.pmd_ready = pmd_holds_lease(&reg, &args.socket);
            return out;
        }
        Some(Ok(folder)) => Some(folder),
        None => None,
    };

    let mut applied = None;
    let written = update_schedules(&reg, |schedules| {
        let outcome = apply(&args.verb, schedules, folder.as_deref());
        // ONLY A REAL CHANGE EARNS A WRITE. `Already` and `Refused` both leave the file's bytes
        // alone, which is what stops a refused edit migrating an `at_sod` file to `cron` behind a
        // caller that was just told nothing happened.
        let changed = matches!(outcome, Applied::Changed);
        applied = Some(outcome);
        changed
    });
    match written {
        // CONTENDED OR UNOPENABLE, and nothing was committed either way, so this is the family
        // that says to ask again under the same arguments. `update_schedules` fails CLOSED on a
        // lock it cannot open, which is why this is not a write that quietly happened.
        Err(e) => {
            out.state = "busy";
            out.detail = format!("nothing was written: {e:#}");
        }
        Ok(()) => match applied.expect("the closure runs whenever the lease was held") {
            Applied::Changed => {
                out.changed = true;
                out.detail =
                    session_ops::describe(&out.id, &args.verb.past_tense(), &Done::Changed);
            }
            Applied::Already => {
                out.detail =
                    session_ops::describe(&out.id, &args.verb.past_tense(), &Done::AlreadyThere);
            }
            Applied::Refused(why) => {
                out.state = "failed";
                out.detail = why;
            }
        },
    }
    // SAVING A TASK IS NOT A SUPERVISOR RUNNING. Reported apart, because pmd is the only thing
    // that fires a task and a far caller needs both facts: `changed` says the file holds what was
    // asked, `pmd_ready` says something will act on it. The ensure mirrors the dashboard's own,
    // which starts pmd when a write leaves a task ON (`App::write_schedules`).
    let mut said_why = false;
    out.pmd_ready = if out.state == "done" && args.start_pmd && any_enabled(&reg) {
        let ensure = (deps.start_pmd)(&reg, &args.socket);
        // A FAILED START NEVER FAILS A COMMITTED EDIT: the task is saved either way, and hiding
        // the reason none could start is what leaves a human waiting for a task that cannot fire.
        if let crate::daemonctl::DaemonEnsure::Failed(why) = &ensure {
            out.detail
                .push_str(&format!(" (pmd could not be started: {why})"));
            said_why = true;
        }
        ensure.is_up()
    } else {
        pmd_holds_lease(&reg, &args.socket)
    };
    // AND THE PLAIN TEXT SAYS IT TOO. `render` prints `detail` ALONE without `--json`, so a caller
    // who saved a task on a host with no pmd read "scheduled daily at 23:59" and nothing else,
    // while the document beside it said `pmd_ready: false`. A far host lost a test run to exactly
    // that. Not repeated when the failed start above already named the reason.
    //
    // ABOUT THE TASK THIS VERB WROTE, not about the file: a delete or a disable leaves nothing of
    // its own to fire, and "nothing fires it" about a task just removed reads as a failure.
    if out.state == "done" && !out.pmd_ready && !said_why && wrote_a_live_task(&reg, &out.id) {
        out.detail
            .push_str(" (no pmd runs here, so nothing fires it)");
    }
    out
}

/// Whether the task this verb wrote is still there and ON — the one a human just arranged to run.
fn wrote_a_live_task(reg: &Path, id: &str) -> bool {
    load_schedules(reg)
        .map(|s| s.entries.iter().any(|e| e.id == id && e.enabled))
        .unwrap_or(false)
}

/// Whether any task is ON after the write — the dashboard's own condition for ensuring a pmd.
fn any_enabled(reg: &Path) -> bool {
    load_schedules(reg)
        .map(|s| s.entries.iter().any(|e| e.enabled))
        .unwrap_or(false)
}

/// `pmtui schedule --help`.
pub(crate) fn help() -> String {
    "\
pmtui schedule — one action on the daily tasks this host holds

Usage: pmtui schedule --list [--json] [--registry <path>]
       pmtui schedule --create --folder <path> --at HH:MM --task <text> --op-id <id>
                      [--agent claude|codex] [--model <id>]
       pmtui schedule --edit <entry-id> --expect <entry JSON> [--folder <path>] [--at HH:MM]
                      [--task <text>] [--agent claude|codex] [--model <id>]
       pmtui schedule --delete <entry-id> --expect <entry JSON>
       pmtui schedule --enable <entry-id> | --disable <entry-id>

A scheduled task belongs to a folder on THIS host and fires there. The host is where the file
lives, so this command is how a dashboard on another machine changes a task here.

Verbs (exactly one):
  --list                  print every task this host holds, and the registry they came from. A
                          READ verb: it writes nothing and takes no lease. The registry is named
                          even when there are no tasks, so a caller can offer this host.
  --create                add a task. Needs --folder, --at, --task and --op-id.
  --edit <entry-id>       change the fields given. Needs --expect.
  --delete <entry-id>     remove it. Needs --expect.
  --enable <entry-id>     turn it on. ABSOLUTE, so repeating it is not a toggle.
  --disable <entry-id>    turn it off. ABSOLUTE, so repeating it is not a toggle.

  --folder <path>         the folder the task runs in. It must already exist HERE, and ~ is this
                          host's own: this machine validates and completes it.
  --at HH:MM              the time of day, in THIS machine's local time.
  --task <text>           what the job is asked to do.
  --agent claude|codex    the CLI the job runs (default: the dashboard's own).
  --model <id>            the model the job runs on (default: the dashboard's own).
  --op-id <id>            a stable id for this create, up to 64 letters, digits, '-' and '_'. The
                          entry id becomes sched-<id>, so a retry after a lost reply finds the
                          first attempt and creates nothing.
  --expect <entry JSON>   the entry as --list printed it. The write lands only while the entry on
                          disk still matches it in every field, so an edit made against a stale
                          read is refused instead of overwriting somebody else's change.
  --start-pmd             with a write verb: start this host's pmd when the write leaves a task
                          on, rather than only report that none runs
  --registry <path>       registry JSON (default: PMTUI_REGISTRY, else ~/.config/pmd/registry.json)
  --socket <name>         tmux socket this host's pmd runs on (default: pmd)
  --json                  print one JSON document instead of one line

Exit codes: 0 applied (including already in that state) · 3 ask again under the same arguments
            1 will not work by retrying · 2 usage error

`changed` says the file holds what was asked. `pmd_ready` says a supervisor is running to fire
it. They are separate facts, and a task saved on a host with no pmd never runs.

The JSON document always carries \"command\": \"schedule\". A pmtui too old for this surface
cannot print that field, so a caller can tell \"this host needs an update\" from \"bad
arguments\" even though both exit 2.
"
    .to_string()
}

#[cfg(test)]
#[path = "tests/schedule_cli.rs"]
mod tests;
