use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use serde::de::DeserializeOwned;

use super::{
    AgentLoopState, Answer, Check, Config, Control, DriverState, Engine, ProjectPaths, Registry,
    RuntimeProbe, session_name, supervisor_session_name,
};
use crate::job::{WakeReport, WakeState};
use crate::state::{TurnSignalHealth, turn_signal_health};

/// The most a runtime JSON file may weigh before `doctor` reports it.
///
/// `pub(crate)` so a test can hold it against `job_engine::marker::MARKER_MAX_BYTES`: a marker
/// doctor calls fine but pmd ignores would make the human's only diagnostic contradict the
/// behaviour.
pub(crate) const RUNTIME_JSON_MAX_BYTES: u64 = 1024 * 1024;

pub(super) fn registry(path: &Path, checks: &mut Vec<Check>) -> Option<Registry> {
    match fs::read(path) {
        Ok(data) => match serde_json::from_slice(&data) {
            Ok(registry) => {
                checks.push(Check::pass(
                    "registry",
                    format!("loaded {}", path.display()),
                ));
                Some(registry)
            }
            Err(error) => {
                checks.push(
                    Check::fail("registry", "registry JSON is malformed")
                        .with_detail(error.to_string())
                        .with_remediation(
                            "restore valid registry JSON; pmtui must not overwrite a corrupt registry",
                        ),
                );
                None
            }
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            checks.push(
                Check::warn("registry", "registry does not exist")
                    .with_detail(path.display().to_string())
                    .with_remediation("create or import a session from pmtui"),
            );
            None
        }
        Err(error) => {
            checks.push(
                Check::fail("registry", "registry could not be read")
                    .with_detail(error.to_string())
                    .with_remediation("restore read access to the registry path"),
            );
            None
        }
    }
}

pub(super) fn projects(
    registry: &Registry,
    user_skills: &crate::skills::UserSkillDirs,
    checks: &mut Vec<Check>,
    expected_sessions: &mut BTreeMap<String, usize>,
    expected_supervisors: &mut BTreeMap<String, usize>,
    worker_engines: &mut HashSet<Engine>,
    decider_engines: &mut HashSet<Engine>,
) {
    let mut counts = BTreeMap::new();
    for project in &registry.projects {
        *counts.entry(project.id.as_str()).or_insert(0_usize) += 1;
    }

    for (index, project) in registry.projects.iter().enumerate() {
        let label = project_label(project.id.as_str(), index);
        let mut issues = Vec::new();
        if project.id.trim().is_empty() {
            issues.push("id is blank".to_string());
        }
        if !project.root.is_absolute() {
            issues.push("root is not absolute".to_string());
        }
        if counts.get(project.id.as_str()).copied().unwrap_or(0) > 1 {
            issues.push(format!("id {:?} is duplicated", project.id));
        }
        if issues.is_empty() {
            checks.push(Check::pass(
                format!("registry.entry.{index}"),
                format!("{label} registry entry is valid"),
            ));
        } else {
            checks.push(
                Check::fail(
                    format!("registry.entry.{index}"),
                    format!("{label} registry entry is invalid"),
                )
                .with_detail(issues.join("; "))
                .with_remediation("repair or remove the invalid entry through pmtui"),
            );
        }

        let engine = project.engine.unwrap_or(Engine::Claude);
        if project.enabled {
            worker_engines.insert(engine);
        }
        expected_sessions.insert(session_name(&project.id, &project.root), index);

        if !project.root.is_dir() {
            let root_check = if project.enabled {
                Check::fail(
                    format!("project.{index}.root"),
                    format!("{label} root is missing"),
                )
            } else {
                Check::warn(
                    format!("project.{index}.root"),
                    format!("{label} disabled root is missing"),
                )
            };
            checks.push(
                root_check
                    .with_detail(project.root.display().to_string())
                    .with_remediation(
                        "restore the project directory or remove the stale registry entry in pmtui",
                    ),
            );
            skip_project_files(index, &label, checks);
            continue;
        }
        checks.push(Check::pass(
            format!("project.{index}.root"),
            format!("{label} root exists"),
        ));

        let inspection = inspect_project_files(
            index,
            &label,
            &ProjectPaths::for_session(&project.root, &project.id),
            engine,
            project.enabled,
            user_skills,
            checks,
        );
        if let Some(engine) = inspection.decider_engine {
            decider_engines.insert(engine);
        }
        if let Some(supervisor) = inspection.supervisor {
            expected_supervisors.insert(supervisor, index);
        }
    }
    inspect_orphan_state_dirs(registry, checks);
}

fn project_label(id: &str, index: usize) -> String {
    if id.trim().is_empty() {
        format!("entry {index}")
    } else {
        id.to_owned()
    }
}

fn skip_project_files(index: usize, label: &str, checks: &mut Vec<Check>) {
    for (name, noun) in [
        ("config", "config"),
        ("control", "control"),
        ("goal", "goal"),
        ("state", "ledger"),
        ("driver", "driver record"),
        ("marker", "worker marker"),
        ("checkpoint", "worker checkpoint"),
        ("answers", "answer inbox"),
    ]
    .into_iter()
    .chain(SKILLS.iter().map(|skill| (skill.check, skill.noun)))
    {
        checks.push(Check::skip(
            format!("project.{index}.{name}"),
            format!("{label} {noun} was not checked because the root is missing"),
        ));
    }
}

#[derive(Debug, Default)]
struct ProjectInspection {
    decider_engine: Option<Engine>,
    supervisor: Option<String>,
}

fn inspect_project_files(
    index: usize,
    label: &str,
    paths: &ProjectPaths,
    expected_engine: Engine,
    enabled: bool,
    user_skills: &crate::skills::UserSkillDirs,
    checks: &mut Vec<Check>,
) -> ProjectInspection {
    let mut inspection = ProjectInspection::default();
    let config_id = format!("project.{index}.config");
    let config = match read_optional::<Config>(&paths.config()) {
        Ok(Some(config)) => match config.validate() {
            Ok(()) => {
                if enabled {
                    inspection.decider_engine = Some(config.decider_engine);
                }
                checks.push(Check::pass(config_id, format!("{label} config is valid")));
                Some(config)
            }
            Err(error) => {
                checks.push(
                    Check::fail(config_id, format!("{label} config is invalid"))
                        .with_detail(error)
                        .with_remediation("repair config.json in pmtui before enabling Autopilot"),
                );
                None
            }
        },
        Ok(None) => {
            checks.push(
                Check::warn(config_id, format!("{label} config is missing"))
                    .with_remediation("configure the session in pmtui before enabling Autopilot"),
            );
            None
        }
        Err(error) => {
            checks.push(
                Check::fail(config_id, format!("{label} config could not be parsed"))
                    .with_detail(error)
                    .with_remediation("restore valid config.json before enabling Autopilot"),
            );
            None
        }
    };

    inspect_control(index, label, paths, checks);
    inspect_goal(index, label, paths, enabled, config.as_ref(), checks);

    let state_id = format!("project.{index}.state");
    let ledger = match read_optional::<AgentLoopState>(&paths.pmstate()) {
        Ok(Some(state)) if state.engine != expected_engine => {
            checks.push(
                Check::fail(
                    state_id,
                    format!("{label} ledger engine does not match registry"),
                )
                .with_detail(format!(
                    "registry={expected_engine:?}, ledger={:?}",
                    state.engine
                ))
                .with_remediation(
                    "restore the matching registry engine or explicitly create a new session",
                ),
            );
            Some(state)
        }
        Ok(Some(state)) => {
            checks.push(Check::pass(state_id, format!("{label} ledger is valid")));
            Some(state)
        }
        Ok(None) => {
            checks.push(Check::pass(state_id, format!("{label} has no ledger yet")));
            None
        }
        Err(error) => {
            checks.push(
                Check::fail(state_id, format!("{label} ledger could not be parsed"))
                    .with_detail(error)
                    .with_remediation(
                        "stop Autopilot for this row and restore a valid state.json from backup",
                    ),
            );
            None
        }
    };
    if let Some(inflight) = ledger
        .as_ref()
        .and_then(|state| state.advice_inflight.as_ref())
    {
        if enabled
            && config
                .as_ref()
                .is_some_and(|config| config.autonomy == crate::state::Tier::Autopilot)
        {
            inspection.supervisor = Some(supervisor_session_name(label, &paths.root, inflight.seq));
        } else {
            checks.push(
                Check::warn(
                    format!("project.{index}.decider"),
                    format!("{label} retains decider debt while Autopilot is not active"),
                )
                .with_detail(format!("consult #{}", inflight.seq))
                .with_remediation(
                    "keep the row stopped or Standard; pmd will interrupt the leftover consult before driving it again",
                ),
            );
        }
    }

    inspect_marker(index, label, paths, ledger.as_ref(), checks);
    inspect_turn_signal(
        index,
        label,
        paths,
        ledger.as_ref(),
        expected_engine,
        checks,
    );
    inspect_decider_latch(index, label, ledger.as_ref(), checks);
    inspect_checkpoint(index, label, paths, checks);
    inspect_answers(index, label, paths, checks);

    inspect_driver(index, label, paths, checks);

    for skill in SKILLS {
        let id = format!("project.{index}.{}", skill.check);
        let noun = skill.noun;
        checks.push(
            if crate::skills::installed(&paths.root, user_skills, expected_engine, skill.name) {
                Check::pass(id, format!("{label} {noun} is installed"))
            } else {
                Check::warn(id, format!("{label} {noun} is not installed"))
                    .with_remediation(crate::skills::INSTALL_COMMAND)
            },
        );
    }
    inspect_legacy_skills(index, label, &paths.root, user_skills, checks);
    inspection
}

/// One published skill a managed session uses, as doctor names it.
struct Skill {
    /// The check-id suffix: `project.<index>.<check>`.
    check: &'static str,
    noun: &'static str,
    name: &'static str,
}

/// Skill folders an older pmd/pmtui wrote into the project. Claude and Codex still load them.
fn inspect_legacy_skills(
    index: usize,
    label: &str,
    root: &Path,
    user_skills: &crate::skills::UserSkillDirs,
    checks: &mut Vec<Check>,
) {
    let found = crate::skills::legacy_project_dirs(root, user_skills);
    if !found.is_empty() {
        let shown: Vec<String> = found
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        let quoted: Vec<String> = shown.iter().map(|path| crate::tmux::shq(path)).collect();
        checks.push(
            Check::warn(
                format!("project.{index}.legacy_skills"),
                format!("{label} holds skills an older pmtui wrote"),
            )
            .with_detail(shown.join(", "))
            .with_remediation(format!("rm -rf {}", quoted.join(" "))),
        );
    }
}

const SKILLS: [Skill; 4] = [
    Skill {
        check: "skill",
        noun: "worker skill",
        name: crate::skills::WORKER_SKILL_NAME,
    },
    Skill {
        check: "spawn_skill",
        noun: "spawn skill",
        name: crate::skills::SPAWN_SKILL_NAME,
    },
    Skill {
        check: "message_skill",
        noun: "message skill",
        name: crate::skills::MESSAGE_SKILL_NAME,
    },
    Skill {
        check: "coordinator_skill",
        noun: "coordinator skill",
        name: crate::skills::COORDINATOR_SKILL_NAME,
    },
];

fn inspect_marker(
    index: usize,
    label: &str,
    paths: &ProjectPaths,
    ledger: Option<&AgentLoopState>,
    checks: &mut Vec<Check>,
) {
    let id = format!("project.{index}.marker");
    match read_runtime_json::<WakeReport>(&paths.needs_you()) {
        Ok(Some(report)) => {
            let revision = crate::job::marker_revision(&paths.needs_you(), &report).ok();
            let accepted = ledger.is_some_and(|state| {
                state.last_marker_revision.as_ref() == revision.as_ref()
                    || (state.last_marker_revision.is_none()
                        && (state
                            .situation
                            .as_ref()
                            .is_some_and(|situation| situation.seq == report.seq)
                            || (state.last_marker_seq != 0
                                && state.last_marker_seq == report.seq)))
            });
            let disposition = match report.state {
                WakeState::Working => "working",
                WakeState::Monitoring => "monitoring",
                WakeState::Blocked => "blocked",
            };
            if ledger.is_some() && !accepted {
                checks.push(
                    Check::warn(
                        id,
                        format!(
                            "{label} worker marker is pending pmd acceptance ({disposition})"
                        ),
                    )
                        .with_detail(format!(
                            "worker audit seq={}, last accepted audit seq={}, report generation={}",
                            report.seq,
                            ledger.map_or(0, |state| state.last_marker_seq),
                            ledger.map_or(0, |state| state.report_generation)
                        ))
                        .with_remediation(
                            "if the session is blocked, answer or close its stop; otherwise verify pmd is running and can read the marker",
                        ),
                );
            } else {
                checks.push(Check::pass(
                    id,
                    format!(
                        "{label} worker marker is valid ({disposition}, audit seq {})",
                        report.seq
                    ),
                ));
            }
        }
        Ok(None) => checks.push(Check::pass(id, format!("{label} has no worker marker yet"))),
        Err(error) => checks.push(
            Check::warn(id, format!("{label} worker marker could not be parsed"))
                .with_detail(error)
                .with_remediation(
                    "inspect needs-you.json and let the worker replace it atomically with a valid report",
                ),
        ),
    }
}

/// IS THE TURN-END HOOK ACTUALLY FIRING? One byte is appended to `turn-complete` per completed
/// turn, and for claude that file is the ONLY proof a turn ended — a dead hook silently leaves a
/// session holding until the report-debt ceiling. The worker cannot have reported more times than
/// it finished turns, so many more reports than signal bytes means the hook is not invoked (seen
/// live on codex: the file advanced once across ~7 accepted reports). A WARNING, never a failure.
/// `engine` IS TAKEN, because pmd itself disregards this signal for codex.
///
/// `drive.rs:619-621` returns `None` from `blind_turn_signal_reason` for codex, and both drive
/// gates that read the turn byte exempt that engine by name — codex's notify is documented as not
/// dependable, with one resumed session growing `turn-complete` once across about seven reports and
/// holding it 51 minutes. So warning a human that the hook is intermittent, and telling them to
/// restart, describes a fault pmd has already decided not to act on and a remedy that cannot fix an
/// engine-side notify. The caller held `expected_engine` and the ledger carries `engine`; this
/// check simply never asked. → `docs/decisions.md`, "a shortfall is a ratio, not a count".
fn inspect_turn_signal(
    index: usize,
    label: &str,
    paths: &ProjectPaths,
    ledger: Option<&AgentLoopState>,
    engine: Engine,
    checks: &mut Vec<Check>,
) {
    let id = format!("project.{index}.turn_signal");
    if engine == Engine::Codex {
        // ADVISORY, NOT A WARNING: codex reports a turn end through its own `notify` hook and the
        // engine is the authority, so pmd cannot repair a shortfall here.
        // → `docs/DESIGN.md`, "Codex identity".
        //
        // BOTH COUNTS STILL PRINT, and an unreadable file is not reported as a zero. The first cut
        // of this arm printed the byte count alone with `unwrap_or(0)`, which made 1-of-40 and
        // 1-of-1 read alike and a permission error read as "never fired" — `pmtui-codex` caught
        // that. The number is still worth having: the Monitoring view consumes the same byte
        // (`view/agent_loop.rs`) and the same notify writes the resume identity
        // (`worker/launch.rs`).
        let reports = ledger.map(|l| l.report_generation).unwrap_or(0);
        let turns = match std::fs::metadata(paths.turn_signal()) {
            Ok(m) => format!("{} fired", m.len()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "none yet".into(),
            Err(e) => format!("unreadable: {e}"),
        };
        checks.push(Check::pass(
            id,
            format!("{label} turn-end signal is advisory on codex ({turns}, {reports} reports)"),
        ));
        return;
    }
    let reports = ledger.map(|l| l.report_generation).unwrap_or(0);
    // The SAME classifier the report-debt backstop acts on, so this check can never describe a
    // healthier hook than the one the scheduler is holding a session open for.
    match turn_signal_health(&paths.turn_signal(), reports) {
        // Never wired, or no turn has finished yet. Nothing to compare against, and nothing is wrong
        // with a session that has not reported either.
        TurnSignalHealth::Fresh => checks.push(Check::pass(
            id,
            format!("{label} has no turn-end signal yet"),
        )),
        TurnSignalHealth::NeverFired { reports } => checks.push(
            Check::warn(
                id,
                format!("{label} turn-end hook has never fired despite {reports} reports"),
            )
            .with_remediation(
                "restart the session so it relaunches with the turn-end hook; without it an \
                 awaiting-report hold ends only at the report-debt ceiling",
            ),
        ),
        TurnSignalHealth::Partial { turns, reports } => checks.push(
            Check::warn(
                id,
                format!("{label} turn-end hook is firing for only some turns"),
            )
            .with_detail(format!(
                "{turns} turn-end signals against {reports} accepted reports"
            ))
            .with_remediation(
                "the worker is reporting more often than its turn-end hook fires, so recovery \
                 nudges are being missed; restart the session, and check the engine still honours \
                 the hook this build passes it",
            ),
        ),
        TurnSignalHealth::Healthy { turns } => checks.push(Check::pass(
            id,
            format!("{label} turn-end hook has fired {turns} times"),
        )),
    }
}

/// WHETHER THE DECIDER IS SWITCHED OFF FOR THIS ROW, which nothing used to say.
///
/// `AdviseHealth::latch_off` prints ONE stderr line, once per run, and then every policy-eligible
/// decision escalates with no verdict. A human watching the dashboard sees only that decisions keep
/// needing them. Measured on this machine: `start-up` carried `decider_latched: true` while a stream
/// of `[escalation:Urgent] start-up: 1 decision needs you` went out, and the reason was three
/// CORRECT refusals of three different questions.
/// → `docs/decisions.md`, "three right refusals are not a broken decider".
fn inspect_decider_latch(
    index: usize,
    label: &str,
    ledger: Option<&AgentLoopState>,
    checks: &mut Vec<Check>,
) {
    let id = format!("project.{index}.decider_latch");
    let Some(ledger) = ledger.filter(|l| l.decider_latched) else {
        return;
    };
    checks.push(
        Check::warn(
            id,
            format!("{label} has the decider latched off, so every decision escalates unreviewed"),
        )
        .with_detail(
            ledger
                .decider_latch_reason
                .clone()
                .unwrap_or_else(|| "no reason was recorded".to_string()),
        )
        .with_remediation(
            "a latched row retries itself: one probe consult an hour, and a usable verdict turns \
             the decider back on. A latch inherited from a build before this one starts its hour at \
             the next pmd tick. To undo it immediately, stop pmd and set `decider_latched` to false \
             in this session's state.json",
        ),
    );
}

fn inspect_checkpoint(index: usize, label: &str, paths: &ProjectPaths, checks: &mut Vec<Check>) {
    let id = format!("project.{index}.checkpoint");
    match crate::state::read_checkpoint(&paths.checkpoint()) {
        Ok(Some(checkpoint)) => checks.push(Check::pass(
            id,
            format!("{label} worker checkpoint is valid (seq {})", checkpoint.seq),
        )),
        Ok(None) => checks.push(Check::pass(
            id,
            format!("{label} has no worker checkpoint yet"),
        )),
        Err(error) => checks.push(
            Check::warn(id, format!("{label} worker checkpoint is invalid"))
                .with_detail(format!("{error:#}"))
                .with_remediation(
                    "inspect checkpoint.json and let the worker replace it; checkpoint data is continuity only",
                ),
        ),
    }
}

fn inspect_answers(index: usize, label: &str, paths: &ProjectPaths, checks: &mut Vec<Check>) {
    let id = format!("project.{index}.answers");
    match read_runtime_json::<Vec<Answer>>(&paths.answers()) {
        Ok(Some(answers)) if answers.len() > crate::state::ANSWERS_MAX => checks.push(
            Check::warn(id, format!("{label} answer inbox exceeds its retention bound"))
                .with_detail(format!(
                    "{} answers; expected at most {}",
                    answers.len(),
                    crate::state::ANSWERS_MAX
                ))
                .with_remediation(
                    "answer the next decision through pmtui so the normal bounded rewrite can prune old entries",
                ),
        ),
        Ok(Some(answers)) => checks.push(Check::pass(
            id,
            format!("{label} answer inbox is valid ({} entries)", answers.len()),
        )),
        Ok(None) => checks.push(Check::pass(id, format!("{label} has no answer inbox yet"))),
        Err(error) => checks.push(
            Check::fail(id, format!("{label} answer inbox could not be parsed"))
                .with_detail(error)
                .with_remediation(
                    "restore valid answers.json before answering another dashboard decision",
                ),
        ),
    }
}

fn inspect_driver(index: usize, label: &str, paths: &ProjectPaths, checks: &mut Vec<Check>) {
    let id = format!("project.{index}.driver");
    match read_optional::<DriverState>(&paths.driver()) {
        Ok(Some(_)) => checks.push(Check::pass(id, format!("{label} driver record is valid"))),
        Ok(None) => checks.push(Check::pass(id, format!("{label} has no driver record yet"))),
        Err(error) => checks.push(
            Check::fail(id, format!("{label} driver record could not be parsed"))
                .with_detail(error)
                .with_remediation(
                    "preserve driver.json for diagnosis and restart the session from pmtui",
                ),
        ),
    }
}

fn inspect_control(index: usize, label: &str, paths: &ProjectPaths, checks: &mut Vec<Check>) {
    let id = format!("project.{index}.control");
    match read_optional::<Control>(&paths.control()) {
        Ok(Some(control)) => match control.human_cadence_s {
            Some(cadence)
                if !(crate::job_engine::CADENCE_MIN_S..=crate::job_engine::CADENCE_MAX_S)
                    .contains(&cadence) =>
            {
                checks.push(
                    Check::fail(
                        id,
                        format!("{label} control cadence is outside supported bounds"),
                    )
                    .with_detail(format!(
                        "{cadence}s; expected {}..={}s",
                        crate::job_engine::CADENCE_MIN_S,
                        crate::job_engine::CADENCE_MAX_S
                    ))
                    .with_remediation("reset cadence through pmtui with the c key"),
                );
            }
            _ => checks.push(Check::pass(id, format!("{label} control is valid"))),
        },
        Ok(None) => checks.push(Check::pass(id, format!("{label} has no control requests"))),
        Err(error) => checks.push(
            Check::fail(id, format!("{label} control could not be parsed"))
                .with_detail(error)
                .with_remediation("restore valid control.json before changing Autopilot settings"),
        ),
    }
}

fn inspect_goal(
    index: usize,
    label: &str,
    paths: &ProjectPaths,
    enabled: bool,
    config: Option<&Config>,
    checks: &mut Vec<Check>,
) {
    let id = format!("project.{index}.goal");
    if !enabled || !config.is_some_and(|config| config.autonomy == crate::state::Tier::Autopilot) {
        checks.push(Check::pass(
            id,
            format!("{label} does not require an Autopilot goal"),
        ));
        return;
    }
    match fs::read_to_string(paths.brief()) {
        Ok(goal) if !goal.trim().is_empty() => {
            checks.push(Check::pass(
                id,
                format!("{label} Autopilot goal is present"),
            ));
        }
        Ok(_) => checks.push(
            Check::fail(id, format!("{label} Autopilot goal is blank"))
                .with_remediation("set a non-empty goal in pmtui with the g key"),
        ),
        Err(error) if error.kind() == io::ErrorKind::NotFound => checks.push(
            Check::fail(id, format!("{label} Autopilot goal is missing"))
                .with_remediation("set a non-empty goal in pmtui with the g key"),
        ),
        Err(error) => checks.push(
            Check::fail(id, format!("{label} Autopilot goal could not be read"))
                .with_detail(error.to_string())
                .with_remediation("restore read access, then edit the goal in pmtui"),
        ),
    }
}

fn read_runtime_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    let file = match open_runtime_file(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("could not open as a regular file: {error}")),
    };
    let metadata = match file.metadata() {
        Ok(metadata) => metadata,
        Err(error) => return Err(error.to_string()),
    };
    if !metadata.file_type().is_file() {
        return Err("path is not a regular file".into());
    }
    if metadata.len() > RUNTIME_JSON_MAX_BYTES {
        return Err(format!(
            "file is {} bytes; maximum diagnostic size is {RUNTIME_JSON_MAX_BYTES}",
            metadata.len()
        ));
    }
    let mut bytes = Vec::with_capacity(
        usize::try_from(metadata.len().min(RUNTIME_JSON_MAX_BYTES)).unwrap_or(0),
    );
    if let Err(error) = file
        .take(RUNTIME_JSON_MAX_BYTES + 1)
        .read_to_end(&mut bytes)
    {
        return Err(error.to_string());
    }
    if bytes.len() as u64 > RUNTIME_JSON_MAX_BYTES {
        return Err(format!(
            "file grew beyond the maximum diagnostic size of {RUNTIME_JSON_MAX_BYTES} bytes"
        ));
    }
    match serde_json::from_slice(&bytes) {
        Ok(value) => Ok(Some(value)),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(unix)]
fn open_runtime_file(path: &Path) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags};

    let fd = rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|error| io::Error::from_raw_os_error(error.raw_os_error()))?;
    Ok(fd.into())
}

#[cfg(not(unix))]
fn open_runtime_file(path: &Path) -> io::Result<File> {
    File::open(path)
}

fn inspect_orphan_state_dirs(registry: &Registry, checks: &mut Vec<Check>) {
    let mut roots: BTreeMap<&Path, BTreeSet<_>> = BTreeMap::new();
    for project in registry
        .projects
        .iter()
        .filter(|project| project.root.is_absolute() && project.root.is_dir())
    {
        roots
            .entry(project.root.as_path())
            .or_default()
            .insert(ProjectPaths::for_session(&project.root, &project.id).state_dir());
    }
    for (root_index, (root, expected)) in roots.into_iter().enumerate() {
        let id = format!("project-state.orphans.{root_index}");
        let sessions_dir = root.join(crate::state::STATE_DIR).join("sessions");
        let entries = match fs::read_dir(&sessions_dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                checks.push(Check::pass(id, "no orphan session-state directories"));
                continue;
            }
            Err(error) => {
                checks.push(
                    Check::fail(id, "session-state inventory could not be read")
                        .with_detail(error.to_string())
                        .with_remediation("restore read access to the .project-state directory"),
                );
                continue;
            }
        };
        let mut orphaned = Vec::new();
        for entry in entries {
            match entry {
                Ok(entry) if !expected.contains(&entry.path()) => {
                    orphaned.push(entry.file_name().to_string_lossy().into_owned());
                }
                Ok(_) => {}
                Err(error) => orphaned.push(format!("<unreadable entry: {error}>")),
            }
        }
        orphaned.sort();
        checks.push(if orphaned.is_empty() {
            Check::pass(id, "no orphan session-state directories")
        } else {
            Check::warn(
                id,
                format!("{} orphan session-state directorie(s)", orphaned.len()),
            )
            .with_detail(orphaned.join(", "))
            .with_remediation(
                "confirm the sessions are no longer needed, then archive or remove those directories manually",
            )
        });
    }
}

fn read_optional<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    crate::state::read_json_opt(path).map_err(|error| format!("{error:#}"))
}

pub(super) fn binaries(
    probe: &dyn RuntimeProbe,
    worker_engines: &HashSet<Engine>,
    decider_engines: &HashSet<Engine>,
    checks: &mut Vec<Check>,
) {
    for engine in Engine::ALL
        .into_iter()
        .filter(|engine| worker_engines.contains(engine))
    {
        let binary = engine.bin();
        checks.push(if probe.binary_on_path(binary) {
            Check::pass(
                format!("worker.{binary}"),
                format!("{binary} worker executable is on PATH"),
            )
        } else {
            Check::fail(
                format!("worker.{binary}"),
                format!("{binary} worker executable is not on PATH"),
            )
            .with_remediation(format!(
                "install and authenticate {binary}, then rerun pmd doctor"
            ))
        });
    }
    for engine in Engine::ALL
        .into_iter()
        .filter(|engine| decider_engines.contains(engine))
    {
        let binary = engine.bin();
        checks.push(if probe.binary_on_path(binary) {
            Check::pass(
                format!("decider.{binary}"),
                format!("{binary} decider executable is on PATH"),
            )
        } else {
            Check::warn(
                format!("decider.{binary}"),
                format!("{binary} decider executable is not on PATH"),
            )
            .with_remediation(format!(
                "install {binary} or choose an available decider engine in pmtui"
            ))
        });
    }
}

/// The oldest tmux whose `new-session -e KEY=VALUE` gives a managed launch its session
/// environment (`PMTUI_SESSION`, `PMTUI_STATE_DIR`, `PMTUI_BIN`).
const MANAGED_ENV_TMUX: (u32, u32) = (3, 0);

/// Whether the installed tmux (its `tmux -V` line) can start managed sessions with their
/// environment: without it, a worker cannot request a child session with `pmtui spawn`.
fn managed_env(version: &str) -> Check {
    let (major, minor) = MANAGED_ENV_TMUX;
    let remediation = format!("install tmux {major}.{minor} or newer");
    match tmux_release(version) {
        Some(release) if release >= MANAGED_ENV_TMUX => Check::pass(
            "tmux.managed_env",
            "tmux passes the session environment to managed launches (new-session -e)",
        ),
        Some((found_major, found_minor)) => Check::fail(
            "tmux.managed_env",
            format!(
                "tmux {found_major}.{found_minor} is older than {major}.{minor}, so managed \
                 launches cannot pass their session environment (new-session -e)"
            ),
        )
        .with_remediation(remediation),
        None => Check::warn(
            "tmux.managed_env",
            "the tmux version could not be read, so managed-launch support is unverified",
        )
        .with_detail(version)
        .with_remediation(remediation),
    }
}

/// `(major, minor)` from a `tmux -V` line such as `tmux 3.5a`, `tmux next-3.6` or `tmux 2.9`.
fn tmux_release(version: &str) -> Option<(u32, u32)> {
    let start = version.find(|c: char| c.is_ascii_digit())?;
    let (major, rest) = leading_number(&version[start..])?;
    let (minor, _) = leading_number(rest.strip_prefix('.')?)?;
    Some((major, minor))
}

/// The decimal number `text` starts with, and what follows it.
fn leading_number(text: &str) -> Option<(u32, &str)> {
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    Some((text[..end].parse().ok()?, &text[end..]))
}

pub(super) fn tmux(
    probe: &dyn RuntimeProbe,
    socket: &str,
    registry: Option<&Registry>,
    expected_sessions: &BTreeMap<String, usize>,
    expected_supervisors: &BTreeMap<String, usize>,
    checks: &mut Vec<Check>,
) {
    if socket.trim().is_empty() {
        checks.push(
            Check::fail("tmux.socket", "tmux socket name is empty")
                .with_remediation("pass the same non-empty --socket name used by pmtui and pmd"),
        );
        checks.push(Check::skip(
            "tmux.sessions",
            "tmux sessions were not checked",
        ));
        return;
    }
    match probe.tmux_version() {
        Ok(version) => {
            let managed = managed_env(&version);
            checks.push(Check::pass("tmux.version", version));
            checks.push(managed);
        }
        Err(error) => {
            checks.push(
                Check::fail("tmux.version", "tmux is unavailable")
                    .with_detail(error)
                    .with_remediation("install tmux and ensure it is on PATH"),
            );
            checks.push(Check::skip(
                "tmux.sessions",
                "tmux sessions were not checked",
            ));
            return;
        }
    }

    let sessions = match probe.tmux_sessions(socket) {
        Ok(sessions) => sessions,
        Err(error) => {
            checks.push(
                Check::fail("tmux.sessions", "tmux sessions could not be listed")
                    .with_detail(error)
                    .with_remediation(
                        "verify the socket name and tmux socket permissions, then rerun doctor",
                    ),
            );
            return;
        }
    };
    checks.push(Check::pass(
        "tmux.sessions",
        format!("{} session(s) on socket {socket}", sessions.len()),
    ));
    let sessions: BTreeSet<_> = sessions.into_iter().collect();

    if let Some(registry) = registry {
        for (index, project) in registry.projects.iter().enumerate() {
            if !project.enabled {
                continue;
            }
            let expected = session_name(&project.id, &project.root);
            checks.push(if sessions.contains(&expected) {
                Check::pass(
                    format!("tmux.session.{index}"),
                    format!("{} terminal is present", project_label(&project.id, index)),
                )
            } else {
                Check::warn(
                    format!("tmux.session.{index}"),
                    format!(
                        "{} terminal is not running",
                        project_label(&project.id, index)
                    ),
                )
                .with_detail(expected)
                .with_remediation("restart the session from pmtui if it should be running")
            });
        }
    }

    let unregistered: Vec<_> = sessions
        .iter()
        .filter(|session| session.starts_with("pm-") && !expected_sessions.contains_key(*session))
        .cloned()
        .collect();
    checks.push(if unregistered.is_empty() {
        Check::pass("tmux.unregistered", "no unregistered project terminals")
    } else {
        Check::warn(
            "tmux.unregistered",
            format!("{} unregistered project terminal(s)", unregistered.len()),
        )
        .with_detail(unregistered.join(", "))
        .with_remediation(
            "attribute these terminals to the correct registry before restarting pmd on this socket",
        )
    });

    for (session, index) in expected_supervisors {
        let check = if !sessions.contains(session) {
            Check::warn(
                format!("tmux.supervisor.{index}"),
                "ledger records an in-flight decider but its terminal is missing",
            )
            .with_detail(session.clone())
            .with_remediation(
                "keep pmd running so it can recover or escalate the interrupted decision",
            )
        } else {
            match probe.tmux_pane_dead(socket, session) {
                Ok(false) => Check::pass(
                    format!("tmux.supervisor.{index}"),
                    format!("decider terminal {session} is active"),
                ),
                Ok(true) => Check::warn(
                    format!("tmux.supervisor.{index}"),
                    "decider terminal exists but its pane has exited",
                )
                .with_detail(session.clone())
                .with_remediation(
                    "keep pmd running so it can reap the dead pane and escalate the interrupted decision",
                ),
                Err(error) => Check::warn(
                    format!("tmux.supervisor.{index}"),
                    "decider terminal liveness could not be verified",
                )
                .with_detail(error)
                .with_remediation("verify the tmux socket, then rerun pmd doctor"),
            }
        };
        checks.push(check);
    }

    let supervisors: Vec<_> = sessions
        .iter()
        .filter(|session| {
            session.starts_with("pmsup-") && !expected_supervisors.contains_key(*session)
        })
        .cloned()
        .collect();
    checks.push(if supervisors.is_empty() {
        Check::pass("tmux.supervisors.stale", "no stale decider terminals")
    } else {
        Check::warn(
            "tmux.supervisors.stale",
            format!("{} stale decider terminal(s)", supervisors.len()),
        )
        .with_detail(supervisors.join(", "))
        .with_remediation(
            "restart pmd on this registry and socket to reap stale decider terminals without touching project terminals",
        )
    });
}

/// Can a desktop escalation actually reach the human?
///
/// FOUR ANSWERS, NOT TWO, and each earlier count was wrong in the case that mattered. The program
/// being installed was reported as a PASS on its own, which is false over SSH or in a container
/// where `notify-send` exists and every delivery fails with the D-Bus `ServiceUnknown` error. Then
/// the env reading was added — and that is ALSO false on a box where `DBUS_SESSION_BUS_ADDRESS` is
/// set but NOTHING ON THE BUS SERVES NOTIFICATIONS, which was measured on exactly the machine this
/// was written on: a PASS, and `notify-send` failing with `ServiceUnknown` one command later.
///
/// So the last reading asks the bus who owns the name, and keeps its "could not ask" apart from
/// both verdicts — the same shape as the installer's four answers, where an unreachable GitHub is
/// never "up to date". `escalation::transport` already knows this failure (it warns once and
/// latches the transport off), so the doctor was the only part of the tool claiming escalations
/// were fine while they silently went nowhere. Escalation is HOW a human learns a session is
/// waiting for them, so a false pass here costs more than most.
pub(super) fn notifications(probe: &dyn RuntimeProbe, checks: &mut Vec<Check>) {
    if !probe.binary_on_path("notify-send") {
        checks.push(
            Check::warn(
                "notification.notify-send",
                "notify-send is not on PATH; ledger escalations still work",
            )
            .with_remediation(
                "install notify-send only if desktop escalation notifications are desired",
            ),
        );
        return;
    }
    checks.push(match (probe.desktop_session(), probe.notification_daemon()) {
        // A bus with nothing on it. THE CASE THE ENV READING ALONE GETS WRONG.
        (Some(named), Some(false)) => Check::warn(
            "notification.notify-send",
            format!(
                "{named} names a session but nothing owns org.freedesktop.Notifications, so \
                 every delivery will fail with ServiceUnknown; ledger escalations still work"
            ),
        )
        .with_remediation(
            "start a notification daemon on this session bus, or read escalations in pmtui and \
             the session ledger",
        ),
        (Some(named), Some(true)) => Check::pass(
            "notification.notify-send",
            format!("notify-send is available and a daemon on {named} owns org.freedesktop.Notifications (no notification was sent)"),
        ),
        // COULD NOT ASK is a fact, not a verdict: it passes, and says so, rather than
        // claiming either that notifications work or that they are broken.
        (Some(named), None) => Check::pass(
            "notification.notify-send",
            format!("notify-send is available and {named} names a session to deliver to; delivery is unverified (gdbus is absent, and no notification was sent)"),
        ),
        (None, _) => Check::warn(
            "notification.notify-send",
            "notify-send is installed but no desktop session is reachable \
             (DBUS_SESSION_BUS_ADDRESS, WAYLAND_DISPLAY and DISPLAY are all unset), so every \
             notification will fail; ledger escalations still work",
        )
        .with_remediation(
            "read escalations in pmtui or the session ledger over SSH; desktop toasts need a \
             logged-in desktop session",
        ),
    });
    // The OTHER program transport. Not a failure when absent — `pmd --notify` has to name it
    // before it is used at all — but a doctor that can only see one of two transports cannot
    // answer "will an escalation reach me".
    checks.push(if probe.binary_on_path("cmux") {
        Check::pass(
            "notification.cmux",
            "cmux is on PATH; `pmd --notify log,notify-send,cmux` delivers through it",
        )
    } else {
        Check::pass(
            "notification.cmux",
            "cmux is not on PATH; the cmux transport is unavailable and off by default",
        )
    });
}
