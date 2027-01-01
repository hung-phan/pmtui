//! The lifecycle actions as functions — one implementation behind the dashboard's keys and
//! `pmtui session`.
//!
//! A remote row's actions write files on the host that owns it, and one pmtui owns a registry, so
//! that host's own pmtui performs them. Each action therefore needs a form with no `UiMode`, no
//! `self.status` and no selected row.
//!
//! Only the ACTION lives here. The dashboard keeps its guards, confirmations and refresh; the CLI
//! keeps its parsing and exit codes. `describe` is shared so a status line and a JSON `detail`
//! cannot drift into two vocabularies.

use std::path::Path;

use agent_manager::registry::{Registry, UpdateError, WriteLease};

/// An unopenable spawn-broker lock, worded the same wherever the attempt happened.
///
/// FAILS CLOSED, and retryable: an unopenable lock is not permission, and the next attempt opens it
/// again. One function because the message has to be identical on the FIRST attempt and on every
/// later one — `pmtui-codex` measured a broker path turned into a directory mid-wait being reported
/// as "the holder had not handed over within the wait", which blames a process that was never the
/// problem.
fn broker_lock_unopenable(id: &str, path: &Path, error: &std::io::Error) -> Refusal {
    Refusal::Retryable(format!(
        "{id} was not changed: the spawn-broker lock {} could not be opened ({error}), so nothing \
         was killed and nothing was deleted.",
        path.display()
    ))
}

/// How long a removal waits for a draining broker to hand the spawn-broker lease over.
///
/// A drain yields after the `refresh` that finishes a harvest, so the wait has to span FRAMES, not
/// instants — `pmtui-codex` measured removals 650ms apart finding the lease still held. Bounded so a
/// legitimately busy holder ends as exit 3 ("run this again") rather than a hang.
///
/// A BUDGET, NOT A PROGRESS GUARANTEE, and the difference is measured. An ordinary handover took
/// 428ms; against a stopped drain the attempt spent 3908ms and returned 3, and the retry succeeded
/// once the drain was back. 40 attempts carry 39 sleeps, so the ceiling is just under four seconds
/// of sleeping plus the attempts themselves. Exit 3 is the contract that covers the rest; do not
/// read a timeout here as "the holder is stuck".
///
/// ONE BUDGET FOR THE WHOLE ATTEMPT, and that is a correctness property rather than a tidiness one.
/// An earlier shape joined the waiters in one loop and then handed a FRESH allowance to a second
/// one, so a late-registering waiter slept 78 times: `pmtui-codex` measured 7.314s against the
/// 3.909s a permanently blocked join takes. Anything added here must stay inside the single loop.
const HANDOVER_TRIES: u32 = 40;
const HANDOVER_GAP: std::time::Duration = std::time::Duration::from_millis(100);
use agent_manager::state::{self, ProjectPaths, Tier};

/// `AlreadyThere` is a SUCCESS: it is the outcome the caller asked for, and failing on it would
/// make every retry an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Done {
    /// The files changed.
    Changed,
    /// The files already said this. Nothing was written.
    AlreadyThere,
}

/// Split by whether asking again could help: that split IS the exit-code contract (3 vs 1) and
/// must not be re-derived from prose.
#[derive(Debug)]
pub(crate) enum Refusal {
    /// Ask again under the same arguments: a write lease was contended and nothing was written.
    Retryable(String),
    /// Retrying cannot help: no such row, a job row, a corrupt registry, a missing goal.
    Terminal(String),
    /// The row is not the instance the asking confirmation was opened against, so NOTHING was
    /// touched. Terminal in every way that matters to an exit code — the answer to a stale
    /// confirmation is a new one, not a retry — and a SEPARATE VARIANT because the dashboard must
    /// tell it apart from "this row is already gone": the second means the human's typed draft has
    /// no session left to belong to, the first means their draft is for a session that still
    /// exists and the removal simply did not happen.
    /// → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
    Stale(String),
}

impl Refusal {
    pub(crate) fn message(&self) -> &str {
        match self {
            Self::Retryable(m) | Self::Terminal(m) | Self::Stale(m) => m,
        }
    }

    pub(crate) fn is_retryable(&self) -> bool {
        matches!(self, Self::Retryable(_))
    }

    /// Whether this refusal is about the row's IDENTITY rather than its state. A caller that
    /// discards human input on a failure must not discard it for one of these.
    pub(crate) fn is_stale(&self) -> bool {
        matches!(self, Self::Stale(_))
    }
}

/// Carried into the right family by the VARIANT, never the text.
fn refuse(e: UpdateError) -> Refusal {
    if e.is_retryable() {
        Refusal::Retryable(e.to_string())
    } else {
        Refusal::Terminal(e.to_string())
    }
}

/// The row, which must exist and be a session, never a job.
///
/// A job reports a result and exits, so it will never accept a lifecycle change — a retryable
/// answer would invite a caller to poll forever.
///
/// Returns the ROW so a caller needing it does not look it up a second time: the second lookup
/// carried its own unreachable not-found arm.
fn require_session<'a>(
    reg: &'a Registry,
    id: &str,
) -> Result<&'a agent_manager::registry::ProjectEntry, Refusal> {
    match reg.projects.iter().find(|p| p.id == id) {
        None => Err(Refusal::Terminal(format!("{id} is gone from the list"))),
        Some(p) if p.is_job() => Err(Refusal::Terminal(format!(
            "{id} is a child job, not a session — ask about it with `pmtui spawn --status`"
        ))),
        Some(p) => Ok(p),
    }
}

/// `--audit` — a READ verb. The session's decision history, for a dashboard on another
/// machine: the ledger is here and nowhere else, so `v` over there can only ask.
///
/// IT GOES THROUGH `require_session` LIKE EVERY WRITE, because a JOB IS NOT A SESSION: a job
/// reports a result and exits, `--list` omits job rows, and `spawn --status` is where a caller
/// asks about one. Reading the paths straight off the registry answered 0 with a document for a
/// job id, against this surface's own exit table. Found by review.
///
/// A missing or unreadable ledger is an EMPTY audit rather than a failure — that is what the
/// overlay shows for a fresh LOCAL row, and the two must agree.
pub(crate) fn audit(
    reg_path: &Path,
    id: &str,
) -> Result<agent_manager::view::SessionAudit, Refusal> {
    let reg = read(reg_path)?;
    let entry = require_session(&reg, id)?;
    let paths = ProjectPaths::for_session(&entry.root, id);
    let ledger = agent_manager::job::load(&paths).ok().flatten();
    let config =
        agent_manager::state::read_json_opt::<agent_manager::state::Config>(&paths.config())
            .ok()
            .flatten();
    Ok(agent_manager::view::SessionAudit::of(
        id,
        ledger.as_ref(),
        config.as_ref(),
    ))
}

/// `--job-log` — a READ verb, and THE INVERSE OF [`require_session`]: a `job.log` belongs to a JOB
/// row, so a SESSION row is refused here exactly as a job row is refused everywhere else.
///
/// THE FAR SIDE RENDERS. The answer is the rendered transcript tail, never the raw stream-json:
/// rendering on the owning host keeps the bytes that cross ssh down to what is drawn, and keeps the
/// reader from parsing another machine's JSON.
///
/// A MISSING OR EMPTY LOG IS AN EMPTY STRING, not a failure — a job that has started and reported
/// nothing is an ordinary state, and the caller draws its own placeholder for it. A log that is
/// there and cannot be READ is terminal, because retrying reads the same bytes.
pub(crate) fn job_log(reg_path: &Path, id: &str, lines: usize) -> Result<String, Refusal> {
    let reg = read(reg_path)?;
    // ONE refusal for "not a job" and "not here at all": the caller resolves the row's root before
    // it calls this, so an id that is in neither state reaches its own "gone from the list" first.
    let Some(entry) = reg
        .projects
        .iter()
        .find(|p| p.id == id)
        .filter(|p| p.is_job())
    else {
        return Err(Refusal::Terminal(format!(
            "{id} is not a child job — a session's transcript is its own pane"
        )));
    };
    let file = ProjectPaths::for_session(&entry.root, id).job_log();
    let raw = match std::fs::read_to_string(&file) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => {
            return Err(Refusal::Terminal(format!(
                "could not read {}: {e}",
                file.display()
            )));
        }
    };
    Ok(agent_manager::stream_json::render_transcript_tail(&raw, lines).join("\n"))
}

/// What steers a session, as `--steering` reads it: the goal (`brief.md`) and the directive
/// (`directive.md`), each empty when its file is absent. A READ verb, for a dashboard on another
/// machine whose `g` and `i` would otherwise open on an empty field.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Steering {
    pub(crate) goal: String,
    pub(crate) directive: String,
}

/// `--steering`: read both files. Through `require_session`, so a job row refuses here as it does
/// for every other verb.
pub(crate) fn steering(reg_path: &Path, id: &str) -> Result<Steering, Refusal> {
    let reg = read(reg_path)?;
    let entry = require_session(&reg, id)?;
    let paths = ProjectPaths::for_session(&entry.root, id);
    let text = |path: &Path| match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(Refusal::Terminal(format!(
            "could not read {}: {e}",
            path.display()
        ))),
    };
    Ok(Steering {
        goal: text(&paths.brief())?,
        directive: text(&paths.directive())?,
    })
}

/// Whether pmd drives this row now: enabled, and on a tier pmd drives. What `--start-pmd` asks
/// before it starts one for a restart, so a Standard or paused row never gets a daemon for nothing.
pub(crate) fn is_driven(reg_path: &Path, id: &str) -> bool {
    Registry::load(reg_path).is_ok_and(|reg| {
        reg.projects.iter().any(|row| {
            row.id == id
                && row.enabled
                && agent_manager::daemon::pmd_drives_row(
                    row.mode,
                    Some(session_tier(&row.root, id)),
                )
        })
    })
}

/// The session's own autonomy dial, defaulting to `Standard` when no `config.json` has been
/// written. The same read `resume` does, which is the shape to copy: a row's tier is NEVER
/// derivable from the registry alone, and passing `None` to `pmd_drives_row` is a constant
/// "nobody drives this" because driving is opt-in.
fn session_tier(root: &Path, id: &str) -> Tier {
    let paths = ProjectPaths::for_session(root, id);
    state::read_json::<agent_manager::state::Config>(&paths.config())
        .map(|c| c.autonomy)
        .unwrap_or(Tier::Standard)
}

/// Never `unwrap_or_default`: a corrupt registry would read as empty and the next write would
/// make that permanent, losing every row rather than the one being acted on.
fn read(path: &Path) -> Result<Registry, Refusal> {
    Registry::load(path).map_err(|e| Refusal::Terminal(format!("could not read the list: {e:#}")))
}

/// `enabled` — the switch that stops pmd. Only the REGISTRY half of `p`: the dial-off and the
/// pane kill stay with the caller that has a `Driver`.
pub(crate) fn set_enabled(path: &Path, id: &str, enabled: bool) -> Result<Done, Refusal> {
    let reg = read(path)?;
    require_session(&reg, id)?;
    if reg
        .projects
        .iter()
        .find(|p| p.id == id)
        .is_some_and(|p| p.enabled == enabled)
    {
        return Ok(Done::AlreadyThere);
    }
    Registry::try_update(path, |reg| {
        if let Some(p) = reg.projects.iter_mut().find(|p| p.id == id) {
            p.enabled = enabled;
        }
    })
    .map_err(refuse)?;
    Ok(Done::Changed)
}

/// What a pause finished, and what it could not.
///
/// The REGISTRY half is the outcome (`Done`); these two are reported beside it, because the row is
/// paused whatever they did and a caller must be able to say which half failed.
#[derive(Debug)]
pub(crate) struct Paused {
    pub(crate) done: Done,
    /// Autopilot could not be turned off — the half that would come back BY ITSELF the moment the
    /// row is resumed, so every caller names it first.
    pub(crate) dial: Result<(), String>,
    /// The agent's pane could not be ended.
    pub(crate) pane: Result<(), String>,
}

/// PAUSE WRITES BOTH SWITCHES AND ENDS THE AGENT. Neither switch alone is enough — see
/// `docs/decisions.md`, "`p` writes both switches" — and a delegated pause that wrote only
/// `registry.enabled` left the far agent running with autopilot still armed while reporting the
/// same word the local one does.
///
/// IDEMPOTENT, because this is also the CLI's `--pause` and a retry must not be an error: a row
/// already disabled still has its dial checked and its pane ended.
///
/// ORDER IS LOAD-BEARING: `enabled:false` first, because that is what actually stops the daemon,
/// so a failure in either half below can only leave a session that is stopped anyway.
pub(crate) fn pause(
    reg_path: &Path,
    root: &Path,
    id: &str,
    session: &str,
    driver: &dyn agent_manager::tmux::Driver,
) -> Result<Paused, Refusal> {
    let done = set_enabled(reg_path, id, false)?;
    let config = ProjectPaths::for_session(root, id).config();
    let dial = match state::read_json::<agent_manager::state::Config>(&config) {
        Ok(mut cfg) if cfg.autonomy == Tier::Autopilot => {
            cfg.autonomy = Tier::Standard;
            state::write_json_atomic(&config, &cfg).map_err(|e| e.to_string())
        }
        // Already Standard, or never written: nothing to turn off, and no pointless write on a
        // human's file.
        Ok(_) => Ok(()),
        Err(_) if !config.exists() => Ok(()),
        Err(e) => Err(e.to_string()),
    };
    let pane = driver
        .terminate(session)
        .map(|_| ())
        .map_err(|e| e.to_string());
    Ok(Paused { done, dial, pane })
}

/// What a resume did. A resume FLIPS A SWITCH AND STARTS THE AGENT, so like a restart its
/// failures arrive after the action is half taken — the row is enabled whatever happened next.
pub(crate) struct Resumed {
    pub(crate) done: Done,
    /// How it came back. `None` means pmd owns the launch and was woken to do it.
    pub(crate) started: Option<crate::app::StandardStart>,
    /// Whether anything will actually bring the agent back. `Err` when the row is driven and no
    /// pmd is there to do it: the switch is flipped and nothing is running, which is the state
    /// this verb used to report as plain success.
    pub(crate) woken: Result<(), String>,
    /// THE THIRD STATE, because `started: None` already means "pmd owns the launch and was woken".
    /// Overloading it made a Standard row with a live pane report "resumed on Autopilot". A live
    /// agent is left alone, which is neither a launch nor a pmd wake.
    pub(crate) already_running: bool,
}

impl Resumed {
    /// WHICH FAMILY THIS OUTCOME IS. `set_enabled` succeeding is not the question a caller asked:
    /// `--resume` used to be `set_enabled(true)` ALONE, so a paused remote row came back enabled
    /// with a dead pane — red status, empty preview — and on Standard nothing would ever start it.
    /// Reported as done, fixed only by walking to the host and pressing Enter there. See
    /// `docs/decisions.md`.
    pub(crate) fn outcome(&self) -> Result<Done, Refusal> {
        if let Err(why) = &self.woken {
            return Err(Refusal::Terminal(why.clone()));
        }
        use crate::app::StandardStart;

        // The same split `Restarted::outcome` makes: "already starting" is something else doing
        // this right now, which is ask-again; anything else that stopped the agent is terminal.
        match &self.started {
            Some(StandardStart::NotStarted(why)) if why.contains("already starting") => {
                Err(Refusal::Retryable(format!("resumed, but: {why}")))
            }
            Some(StandardStart::NotStarted(why)) => {
                Err(Refusal::Terminal(format!("resumed, but: {why}")))
            }
            Some(StandardStart::Running | StandardStart::RunningWithWarning(_)) | None => {
                Ok(self.done)
            }
        }
    }
}

/// What [`resume`] needs. Shaped like [`RestartRequest`] because it does the same second half:
/// something has to START the agent, and which something depends on the dial.
pub(crate) struct ResumeRequest<'a> {
    pub(crate) reg_path: &'a Path,
    pub(crate) root: &'a Path,
    pub(crate) id: &'a str,
    pub(crate) driver: &'a dyn agent_manager::tmux::Driver,
    pub(crate) pmtui_bin: &'a Path,
    pub(crate) claude_home: Option<&'a Path>,
    /// The CALLER's answer, for the reason `RestartRequest`'s is: a dashboard may start a pmd
    /// because a human pressed a key on this machine; a CLI on somebody else's machine may not.
    pub(crate) pmd_ready: bool,
}

/// Resume a paused session: enable the row AND start its agent.
///
/// THE ONE IMPLEMENTATION, shared by `Enter` on a paused row and `pmtui session --resume`, for the
/// same reason `pause` is shared by `p` and `--pause`. `pause` KILLS the agent, so enabling the row
/// on its own leaves a session with nothing running in it — and on Standard nothing ever will.
/// The delegated verb was `set_enabled(true)` alone, so a paused REMOTE row could only be revived
/// by walking to its host. IDEMPOTENT, because a retry must be safe: an already-enabled row still
/// has its agent started.
pub(crate) fn resume(req: ResumeRequest<'_>) -> Result<Resumed, Refusal> {
    let ResumeRequest {
        reg_path,
        root,
        id,
        driver,
        pmtui_bin,
        claude_home,
        pmd_ready,
    } = req;
    let reg = read(reg_path)?;
    let entry = require_session(&reg, id)?;
    // A staged spawn or a failed fork has nothing to resume, and the refusal names why.
    if let Some(why) = crate::app::start_refusal(entry) {
        return Err(Refusal::Terminal(why));
    }
    let engine = entry
        .engine
        .unwrap_or(agent_manager::registry::Engine::Claude);
    let (mode, model) = (entry.mode, entry.worker_model.clone());
    let done = set_enabled(reg_path, id, true)?;
    let paths = ProjectPaths::for_session(root, id);
    // THE DIAL AS IT STOOD WHEN THE SESSION WAS PAUSED — `pause` deliberately leaves `config.json`
    // alone, so this is the human's own setting rather than a default.
    let tier = state::read_json::<agent_manager::state::Config>(&paths.config())
        .map(|c| c.autonomy)
        .unwrap_or(Tier::Standard);
    if agent_manager::daemon::pmd_drives_row(mode, Some(tier)) {
        if !pmd_ready {
            return Ok(Resumed {
                done,
                started: None,
                already_running: false,
                woken: Err(format!(
                    "{id} is resumed on autopilot but no pmd is running there to start it — \
                     start pmd there, or turn autopilot off"
                )),
            });
        }
        // pmd's launch, so ask it to look NOW rather than at the next cadence.
        let woken = crate::edit::start_driving_now(&paths)
            .map_err(|e| format!("{id}: resumed, but could not wake pmd: {e:#}"));
        return Ok(Resumed {
            done,
            started: None,
            woken,
            already_running: false,
        });
    }
    // AN AGENT THAT IS ALREADY RUNNING IS LEFT ALONE — and the harm is a REGISTRY WRITE, not a
    // second process. `TmuxDriver::launch_interactive` is idempotent (`LaunchOutcome::AlreadyAlive`),
    // so real tmux never double-launches; but `start_undriven` does not distinguish that from a
    // fresh start, so with no recorded conversation id it treats the id as MINTED and
    // `seed_conversation_id` writes a brand-new uuid into `registry.json` as the live session's
    // conversation — an id that agent never had. The next `r`/`--restart` then resumes on that
    // bogus id and the human's chat is unreachable. Resume does NOT end the pane first (unlike
    // `restart`), so this is reachable by a retried `--resume` or a row whose agent never died.
    // The retired `start_after_lifecycle_key` carried this guard; folding it away dropped it.
    if driver
        .is_alive(&agent_manager::tmux::session_name(id, root))
        .unwrap_or(false)
    {
        return Ok(Resumed {
            done,
            started: None,
            woken: Ok(()),
            already_running: true,
        });
    }
    let deps = crate::launch::UndrivenLaunch {
        driver,
        env: agent_manager::tmux::ManagedEnv {
            session_id: id.to_string(),
            state_dir: paths.state_dir(),
            pmtui_bin: Some(pmtui_bin.to_path_buf()),
            registry: Some(reg_path.to_path_buf()),
        },
        claude_home,
        registry: reg_path,
    };
    let existing = crate::launch::effective_conversation_id(reg_path, id, &paths);
    Ok(Resumed {
        done,
        started: Some(crate::launch::start_undriven(
            &deps,
            id,
            root,
            engine,
            existing,
            model.as_deref(),
            None,
        )),
        woken: Ok(()),
        already_running: false,
    })
}

/// What a restart did, so a caller can report the parts that are not the outcome.
pub(crate) struct Restarted {
    pub(crate) done: Done,
    /// The pane teardown. A pane that was already gone is `Ok`: `terminate` is idempotent, so a
    /// row whose agent had died still gets restarted rather than refused.
    pub(crate) pane: Result<(), String>,
    /// How it came back. `None` means pmd owns the launch and was woken to do it.
    pub(crate) started: Option<crate::app::StandardStart>,
}

impl Restarted {
    /// WHICH FAMILY THIS OUTCOME IS, because "the pane is dead and nothing started" must never be
    /// reported as done. A restart ends a pane first, so its failures arrive AFTER the action is
    /// half taken and cannot be returned as a `Refusal` without losing that half.
    ///
    /// Contention on the per-session `driver.lock` is ask-again: something else is starting this
    /// session right now. Everything else that stopped the agent coming back is terminal.
    pub(crate) fn outcome(&self) -> Result<Done, Refusal> {
        use crate::app::StandardStart;

        if let Err(e) = &self.pane {
            return Err(Refusal::Terminal(format!("could not stop the agent: {e}")));
        }
        match &self.started {
            Some(StandardStart::NotStarted(why)) if why.contains("already starting") => {
                Err(Refusal::Retryable(format!("could not start it: {why}")))
            }
            Some(StandardStart::NotStarted(why)) => {
                Err(Refusal::Terminal(format!("could not start it: {why}")))
            }
            // The agent IS running; the warning is about what was not recorded.
            Some(StandardStart::Running | StandardStart::RunningWithWarning(_)) | None => {
                Ok(self.done)
            }
        }
    }
}

/// Restart the agent of one row WITHOUT changing its tier, its conversation or its goal.
///
/// THE ONE IMPLEMENTATION behind the dashboard's `r` (local and remote) and
/// `pmtui session --restart`. `App::restart_agent` keeps only what a dashboard alone can do:
/// cycle pmd for a driven row, and the status line.
///
/// WHO RELAUNCHES depends on who drives: for a row pmd drives, the pane is ended and pmd is WOKEN
/// (`control.json`), because pmd owns that launch and a second launcher would mint a second
/// conversation. For a row nothing drives, this launches it directly through
/// [`crate::launch::start_undriven`], on the conversation
/// [`crate::launch::effective_conversation_id`] resolves — the same rule `Enter` uses, so a
/// restart never abandons the human's chat.
///
/// ON CODEX the live rollout is PROVEN first and a restart that cannot prove it REFUSES, pane
/// untouched: codex has no caller-chosen id, so an unproven restart silently opens a fresh
/// conversation and the human's is gone with no way back.
pub(crate) struct RestartRequest<'a> {
    pub(crate) reg_path: &'a Path,
    pub(crate) root: &'a Path,
    pub(crate) id: &'a str,
    pub(crate) session: &'a str,
    pub(crate) driver: &'a dyn agent_manager::tmux::Driver,
    /// What the relaunched pane calls to reach this fleet again.
    pub(crate) pmtui_bin: &'a Path,
    /// A dashboard's mirror of `CLAUDE_CONFIG_DIR`; `None` lets the probe read the environment.
    pub(crate) claude_home: Option<&'a Path>,
    /// Whether a pmd will relaunch a row pmd drives. THE CALLER'S ANSWER, because the two surfaces
    /// differ in what they may do about it — see the refusal below.
    pub(crate) pmd_ready: bool,
}

pub(crate) fn restart(req: RestartRequest<'_>) -> Result<Restarted, Refusal> {
    let RestartRequest {
        reg_path,
        root,
        id,
        session,
        driver,
        pmtui_bin,
        claude_home,
        pmd_ready,
    } = req;
    let reg = read(reg_path)?;
    let entry = require_session(&reg, id)?;
    if let Some(why) = crate::app::start_refusal(entry) {
        return Err(Refusal::Terminal(why));
    }
    let engine = entry
        .engine
        .unwrap_or(agent_manager::registry::Engine::Claude);
    let (mode, model) = (entry.mode, entry.worker_model.clone());
    let registry_cid = entry.conversation_id.clone();
    let paths = ProjectPaths::for_session(root, id);
    let ledger_cid = agent_manager::job::load(&paths)
        .ok()
        .flatten()
        .and_then(|l| l.conversation_id);

    if engine == agent_manager::registry::Engine::Codex {
        prove_codex_conversation(
            reg_path,
            id,
            session,
            root,
            driver,
            ledger_cid.as_deref(),
            registry_cid.as_deref(),
        )?;
    }

    let tier = state::read_json::<agent_manager::state::Config>(&paths.config())
        .map(|c| c.autonomy)
        .unwrap_or(Tier::Standard);
    let driven = agent_manager::daemon::pmd_drives_row(mode, Some(tier));
    // WILL ANYTHING ACTUALLY BRING IT BACK? Checked BEFORE the pane is ended, because a restart
    // that kills an agent nothing will relaunch is worse than one that refuses. The deleted `r`
    // refusal ("needs a Pmd there") was right about this case and wrong only about the others.
    if driven {
        if !entry.enabled {
            return Err(Refusal::Terminal(format!(
                "{id} is paused, so pmd skips it — resume it first; its agent was left alone"
            )));
        }
        // `pmd_ready` IS THE CALLER'S ANSWER, because the two surfaces differ in what they may do
        // about it: the dashboard STARTS a pmd (a human pressed a key on this machine), while the
        // CLI only probes the daemon lease unless its caller passed `--start-pmd`.
        if !pmd_ready {
            return Err(Refusal::Terminal(format!(
                "{id} is on autopilot but no pmd is running to start it again — start pmd there, \
                 or turn autopilot off; its agent was left alone"
            )));
        }
    }

    let pane = driver
        .terminate(session)
        .map(|_| ())
        .map_err(|e| e.to_string());
    agent_manager::chat_lock::clear(&paths);

    let started = if driven {
        // pmd's launch, so ASK IT TO LOOK NOW rather than at the next cadence. Its own ledger is
        // untouched: `control.json` is the human-owned request file it already consumes.
        crate::edit::start_driving_now(&paths)
            .map_err(|e| Refusal::Terminal(format!("{id}: could not wake pmd: {e:#}")))?;
        None
    } else {
        let deps = crate::launch::UndrivenLaunch {
            driver,
            env: agent_manager::tmux::ManagedEnv {
                session_id: id.to_string(),
                state_dir: paths.state_dir(),
                pmtui_bin: Some(pmtui_bin.to_path_buf()),
                registry: Some(reg_path.to_path_buf()),
            },
            // A dashboard passes its mirror of `CLAUDE_CONFIG_DIR`; a CLI passes `None` and the
            // probe reads the environment itself.
            claude_home,
            registry: reg_path,
        };
        let existing = crate::launch::effective_conversation_id(reg_path, id, &paths);
        Some(crate::launch::start_undriven(
            &deps,
            id,
            root,
            engine,
            existing,
            model.as_deref(),
            None,
        ))
    };
    Ok(Restarted {
        done: Done::Changed,
        pane,
        started,
    })
}

/// REFUSE a codex restart that cannot prove which conversation is live, and record the proof when
/// it is the only copy. Returns `Ok(())` when the pane is not live — there is nothing to lose.
///
/// A live pane's rollout id must agree with the ledger's if the ledger has one; if only the live
/// process knows it, it is written to the registry BEFORE the pane is torn down.
fn prove_codex_conversation(
    reg_path: &Path,
    id: &str,
    session: &str,
    root: &Path,
    driver: &dyn agent_manager::tmux::Driver,
    ledger_cid: Option<&str>,
    registry_cid: Option<&str>,
) -> Result<(), Refusal> {
    let refuse_codex = |why: String| {
        Refusal::Terminal(format!(
            "{id}: {why} — not restarted, so the conversation is still in its pane"
        ))
    };
    let exists = driver.is_alive(session).map_err(|e| {
        refuse_codex(format!(
            "could not determine whether the Codex pane is live ({e})"
        ))
    })?;
    let alive = if exists {
        !driver.pane_dead(session).map_err(|e| {
            refuse_codex(format!(
                "could not determine whether the Codex pane exited ({e})"
            ))
        })?
    } else {
        false
    };
    if !alive {
        return Ok(());
    }
    let captured = driver
        .codex_session_id(session, root)
        .map_err(|e| {
            refuse_codex(format!(
                "could not identify the live Codex conversation ({e})"
            ))
        })?
        .ok_or_else(|| refuse_codex("could not identify the live Codex conversation".into()))?;
    if let Some(ledger_id) = ledger_cid
        && ledger_id != captured
    {
        return Err(refuse_codex(format!(
            "live Codex conversation {captured} does not match ledger id {ledger_id}"
        )));
    }
    if ledger_cid.is_none() && registry_cid != Some(captured.as_str()) {
        crate::launch::seed_conversation_id(reg_path, id, &captured).map_err(|e| {
            refuse_codex(format!("could not save the live Codex conversation ({e})"))
        })?;
    }
    Ok(())
}

/// Through the registry's own normaliser, so the CLI cannot store a name the dashboard rejects.
/// An empty name CLEARS the label, and the row falls back to its id.
pub(crate) fn rename(path: &Path, id: &str, name: &str) -> Result<Done, Refusal> {
    let reg = read(path)?;
    require_session(&reg, id)?;
    let normalized = agent_manager::registry::normalize_display_name(name)
        .map_err(|e| Refusal::Terminal(format!("{name:?} is not a usable name: {e}")))?;
    if reg
        .projects
        .iter()
        .find(|p| p.id == id)
        .is_some_and(|p| p.display_name == normalized)
    {
        return Ok(Done::AlreadyThere);
    }
    Registry::try_update(path, |reg| {
        if let Some(p) = reg.projects.iter_mut().find(|p| p.id == id) {
            p.display_name = normalized.clone();
        }
    })
    .map_err(refuse)?;
    Ok(Done::Changed)
}

/// The autonomy dial, in the per-session `config.json` the daemon reads — not the registry,
/// which would give the daemon a second answer. The goal check belongs to the callers.
pub(crate) fn set_tier(
    root: &Path,
    reg_path: &Path,
    id: &str,
    tier: Tier,
) -> Result<Done, Refusal> {
    let paths = ProjectPaths::for_session(root, id);
    let config = paths.config();
    // `read_config` is the reader the daemon and the dashboard both use, so a config written by
    // another tool is tolerated here exactly as it is there. `Config` has no `Default` on purpose:
    // every field is serde-defaulted, and the tier's default direction is a safety property.
    // A MISSING config.json is a session that has never had its dial touched, not an error — and
    // a fresh remote row is exactly that. Every `Config` field is `#[serde(default)]`, so `{}` IS
    // the all-defaults config; that is the honest "nothing written yet" value and it is why this
    // does not need a `Default` impl. A PRESENT-but-corrupt file still refuses, because
    // overwriting it would silently reset the human's dial.
    let mut cfg = if config.exists() {
        state::read_json::<agent_manager::state::Config>(&config)
            .map_err(|e| Refusal::Terminal(format!("could not read {}: {e:#}", config.display())))?
    } else {
        // `{}` IS the all-defaults config, so this arm cannot be taken; it answers with a refusal
        // rather than a panic if serde ever disagrees.
        match serde_json::from_str::<agent_manager::state::Config>("{}") {
            Ok(cfg) => cfg,
            Err(e) => return Err(Refusal::Terminal(format!("default config: {e}"))),
        }
    };
    let dial_moves = cfg.autonomy != tier;
    // ARMING AUTOPILOT CLEARS THE PAUSE, which is the mirror of `pause` disarming autopilot — and
    // without it this surface reported "autopilot on" over a row the daemon skips. `pause` writes
    // BOTH switches (`enabled:false` and the dial back to Standard), so after `p` a row is paused
    // AND Standard; the dashboard's own `m` captures `paused` and calls `set_row_enabled(id, true)`
    // on its way into Autopilot. The delegated path sent only `--tier autopilot`, so a far row
    // came back Autopilot-with-`enabled:false` — and `Daemon`'s sweep returns on `!p.enabled`
    // before it ever reads the tier, so nothing drove it and nothing said so. Found by review of
    // the commit that introduced the delegated goal.
    //
    // ONE DIRECTION ONLY: turning autopilot OFF must not resume a paused row.
    let lifted = if tier == Tier::Autopilot {
        matches!(set_enabled(reg_path, id, true)?, Done::Changed)
    } else {
        false
    };
    // THE DIAL IS WRITTEN LAST, AFTER THE HALF THAT CAN BE REFUSED. It used to be written first and
    // `set_enabled`'s `?` returned past it, so a contended registry lease left `config.json` saying
    // autopilot while the row stayed `enabled:false` — and `Daemon`'s sweep returns on `!p.enabled`
    // before it reads the tier, so nothing drove that row and nothing said so.
    //
    // MEASURED 2026-12-31 by `pmtui-codex` on a real scratch registry: pause `alpha`, hold
    // `registry.json.write.lock`, then `session --tier autopilot` answered exit 3 `busy`
    // `changed:false` with the dial already on disk.
    //
    // THE REMAINING FAILURE IS THE BENIGN ONE. If this write fails after the pause was lifted, the
    // row is enabled and Standard: a running session its human drives, which is an ordinary visible
    // state and is what pressing again fixes. The reverse order can only produce a row that looks
    // driven and is not.
    //
    // ONLY the Autopilot direction has a half before it; turning the dial to Standard writes this
    // and nothing else, so its ordering is unchanged.
    // → `docs/decisions.md`, "a refused tier write must not leave the dial moved".
    if dial_moves {
        cfg.autonomy = tier;
        state::write_json_atomic(&config, &cfg).map_err(|e| {
            Refusal::Terminal(format!("could not write {}: {e:#}", config.display()))
        })?;
    }
    if dial_moves || lifted {
        Ok(Done::Changed)
    } else {
        Ok(Done::AlreadyThere)
    }
}

/// Write a session's GOAL -- the `brief.md` the nudge injects on every wake.
///
/// THIS EXISTS BECAUSE THE DIAL WAS DELEGATED AND THE GOAL WAS NOT. `m` on a remote row sent
/// `--tier autopilot` to the owning host and returned, skipping the goal prompt the LOCAL path
/// runs first -- and `g` refused on a remote row, because `brief.md` was resolved out of this
/// machine's registry. So a far session could be switched to autopilot and then never given a
/// direction from the dashboard, which is the directionless nudge the local path refuses outright.
/// Reported by a human: "it only turns on the mode but doesn't allow me to enter and set the goal".
///
/// Delegates to `edit::apply_goal_edit`, the ONE `brief.md` write path, so the atomic write that
/// keeps a concurrent nudge from reading half a mandate is not duplicated here. An EMPTY text is a
/// usage error at the CLI boundary rather than a silent keep: over ssh there is nobody to mean
/// "leave it alone", and the dashboard's own empty-save rule never reaches this far.
/// -> `docs/decisions.md`, "the goal is delegated like the dial".
pub(crate) fn set_goal(root: &Path, id: &str, text: &str) -> Result<Done, Refusal> {
    let brief = ProjectPaths::for_session(root, id).brief();
    match crate::edit::apply_goal_edit(&brief, text) {
        Ok(crate::edit::GoalEdit::Unchanged) => Ok(Done::AlreadyThere),
        Ok(crate::edit::GoalEdit::Written { .. }) => Ok(Done::Changed),
        Err(e) => Err(Refusal::Terminal(format!(
            "could not write {}: {e:#}",
            brief.display()
        ))),
    }
}

/// `--directive`: the same atomic write the dashboard's `i` uses.
pub(crate) fn set_directive(root: &Path, id: &str, text: &str) -> Result<Done, Refusal> {
    let directive = ProjectPaths::for_session(root, id).directive();
    match crate::edit::apply_directive_edit(&directive, text) {
        Ok(crate::edit::DirectiveEdit::Unchanged) => Ok(Done::AlreadyThere),
        Ok(crate::edit::DirectiveEdit::Written { .. }) => Ok(Done::Changed),
        Err(e) => Err(Refusal::Terminal(format!(
            "could not write {}: {e:#}",
            directive.display()
        ))),
    }
}

/// `--rescind-directive`: remove `directive.md`, as the dashboard's `^X^R` does. Idempotent.
pub(crate) fn rescind_directive(root: &Path, id: &str) -> Result<Done, Refusal> {
    let directive = ProjectPaths::for_session(root, id).directive();
    match crate::edit::rescind_directive(&directive) {
        Ok(true) => Ok(Done::Changed),
        Ok(false) => Ok(Done::AlreadyThere),
        Err(e) => Err(Refusal::Terminal(format!(
            "could not remove {}: {e:#}",
            directive.display()
        ))),
    }
}

/// Delegates to `edit::apply_cadence_edit`, which owns the clamp. A second clamp here is how a
/// human and an agent come to disagree about a legal cadence.
pub(crate) fn set_cadence(
    root: &Path,
    reg_path: &Path,
    id: &str,
    seconds: u64,
) -> Result<Done, Refusal> {
    let paths = ProjectPaths::for_session(root, id);
    match crate::edit::apply_cadence_edit(&paths, reg_path, id, seconds) {
        Ok(crate::edit::CadenceEdit::Unchanged(_)) => Ok(Done::AlreadyThere),
        Ok(_) => Ok(Done::Changed),
        Err(e) => Err(Refusal::Terminal(format!(
            "could not set the cadence: {e:#}"
        ))),
    }
}

/// Answer one open decision, the way the dashboard's `s` does: append to the session's own
/// `answers.json`, which is what `JobScheduler::on_blocked` reads to resume the loop.
///
/// THE ANSWER TEXT ARRIVES RESOLVED. The caller picked between a typed answer and a listed option
/// (`resolve_answer`), because only the caller knows which the human meant; this writes what it
/// was given. What it still checks is that the stop is OPEN here — a second answer to a settled
/// question is a stale overlay, not an instruction.
pub(crate) fn answer(root: &Path, id: &str, stop_id: &str, text: &str) -> Result<Done, Refusal> {
    if text.trim().is_empty() {
        return Err(Refusal::Terminal(format!(
            "{id}: an answer for {stop_id} cannot be empty"
        )));
    }
    let paths = ProjectPaths::for_session(root, id);
    // The ledger is the authority on what is open. A stop this host has already settled is
    // terminal: asking again cannot make it open.
    let open = agent_manager::job::load(&paths)
        .map_err(|e| Refusal::Terminal(format!("could not read {id}'s ledger: {e:#}")))?
        .map(|ledger| ledger.open_stops)
        .unwrap_or_default();
    if !open.iter().any(|stop| stop.id == stop_id) {
        return Err(Refusal::Terminal(format!(
            "{stop_id} is not an open question on {id} — it may already be answered"
        )));
    }
    let record = agent_manager::state::Answer {
        stop_id: stop_id.to_string(),
        answer: text.to_string(),
        note: None,
        answered_by: "user".to_string(),
        answered_at: agent_manager::clock::Clock::now(&agent_manager::clock::SystemClock),
    };
    // By the VARIANT, and NAMING WHAT FAILED: a contended inbox is ask-again, an unwritable one is
    // not, and either way a bare `write /…/answers.json: …` left both surfaces without the session
    // or the stop it is about.
    state::try_append_answer(&paths, &record).map_err(|e| {
        let said = format!("{id}: could not answer {stop_id}: {e}");
        if e.is_retryable() {
            Refusal::Retryable(said)
        } else {
            Refusal::Terminal(said)
        }
    })?;
    Ok(Done::Changed)
}

/// ONE vocabulary for both surfaces: the status line and the JSON `detail`.
pub(crate) fn describe(id: &str, what: &str, done: &Done) -> String {
    match done {
        Done::Changed => format!("{id}: {what}"),
        Done::AlreadyThere => format!("{id} was already {what}"),
    }
}

#[cfg(test)]
#[path = "tests/session_ops.rs"]
mod tests;

/// What a removal did, and what it declined to do.
#[derive(Debug, Default)]
pub(crate) struct Removed {
    /// A worktree that would not prune, a receipt that would not write. None stop the removal.
    pub(crate) warnings: Vec<String>,
    /// The session's own state subtree was kept because its worktree held uncommitted work.
    pub(crate) state_kept: bool,
    /// THE ROW IS STILL LISTED. An automatic retirement whose worktree would not prune keeps the
    /// row deliberately, and a caller that read that as a removal said "retired" about a row still
    /// on screen and threw away its drafts. `pmtui-codex` measured exactly that, by locking a clean
    /// scratch worktree while its job finished.
    pub(crate) row_kept: bool,
}

/// Close a session for good: end its terminal, answer its parent, drop its row, delete its state.
///
/// Shared by `d` and `pmtui session --remove`; the caller keeps the confirmation and the status.
///
/// THE ORDER IS LOAD-BEARING: the terminal dies first, the parent's receipt is written while the
/// row still exists to describe it, and the row is dropped LAST under the write lease so a row
/// another writer added meanwhile survives.
///
/// A worktree that refuses to prune KEEPS the session's state: that work exists nowhere else.
/// Why this process must not KILL AND REMOVE `row` itself.
///
/// Read through the SAME row-then-receipt rule the harvest uses, because a row whose own endpoint
/// is absent may still have a receipt that attests where its child went — and an earlier version of
/// this check read the row alone, so it let the legacy case through and killed a namesake on the
/// wrong server with no human asking for anything.
///
/// ABSENT EVIDENCE REFUSES, for a row whose launch got past `pending`: something was started for it
/// and nothing records where, so a kill here is aimed at a NAME rather than at that child — UNLESS a
/// person names the server themselves (`launched_on`), which is the one thing that turns that
/// silence into an answer. A row with no launch at all is a human's own session, which lives on the
/// server its dashboard runs on, and a driver that reports no socket cannot disagree with anything.
/// What this process may do about `row`'s terminal.
enum Reach {
    /// This row's terminal is on this server, or the row never had one: end it.
    ///
    /// `bound` is the server INCARNATION the kill must be bound to — the identity this verdict was
    /// reached on. `None` where there is none to bind to (a chat child records none by design, and a
    /// row with no launch is a person's own session), which keeps those rows' behaviour exactly as it
    /// was. → `docs/decisions.md`, "a kill reaches the server the probe cleared".
    EndIt { bound: Option<String> },
    /// The launch's OWN server already said the pane is gone, so there is nothing to kill.
    ///
    /// A kill here could only hit a session that took this name on that same incarnation between the
    /// attestation and the kill — `pmtui-codex` raised exactly that as a residual. Issuing it proved
    /// nothing either way, because the absence was already proved on the server that owns this
    /// launch, one command earlier and by the identity-aware listing rather than by a diagnostic. So
    /// the speculative kill is not a safety net; it is the only way this path can destroy something.
    /// → `docs/decisions.md`, "a proved absence is not killed again".
    AlreadyEnded,
    /// Nothing here may touch it. Either another server owns it, or nothing records which server
    /// does and no person has said — and a removal is not a row-only operation, so "leave the
    /// terminal and drop the row"
    /// is not a safe middle. `drop_row` publishes a final answer, prunes a clean worktree and
    /// purges the session's output: against a child still RUNNING somewhere, that destroys the
    /// working checkout under it and tells its parent it was cancelled here. Measured by
    /// `pmtui-codex` over real tmux, against a live job in its own clean worktree.
    Refuse(Refusal),
}

/// How far this process may go in removing `row`, read through the SAME row-then-receipt identity
/// rule the harvest uses. An earlier version read the row alone, so it let the legacy case through
/// and killed a namesake on the wrong server with no human asking for anything.
/// → `docs/decisions.md`, "retirement proves an exit, removal ends one".
fn reach_for_removal(
    reg_path: &Path,
    row: &agent_manager::registry::ProjectEntry,
    reg: &Registry,
    driver: &dyn agent_manager::tmux::Driver,
    launched_on: Option<&str>,
) -> Reach {
    use crate::app::spawning::{Attested, Endpoint};
    use agent_manager::registry::LaunchState;
    // A driver that reports no socket cannot disagree about WHICH SOCKET — so the mismatch check
    // below is skipped for one, and nothing else is.
    //
    // IT USED TO RETURN HERE, which skipped the identity attestation as well and handed back an
    // UNBOUND kill for a row that records an identity perfectly well. `pmtui-codex` found it and
    // called it a driver-contract hole rather than a live bug, because `session_cli.rs` always
    // builds the driver `with_socket`. That is true today and is exactly the kind of claim that
    // rots: the guard would vanish silently the first time a destructive path met a driver without
    // one. Comparing sockets and proving an incarnation are different questions, and only the first
    // needs `ours`. → `docs/decisions.md`, "a driver with no socket still has an identity to prove".
    let ours = driver.socket();
    let launched_something = row.launch.as_ref().is_some_and(|launch| {
        !matches!(
            launch.state,
            LaunchState::Pending | LaunchState::FailedBeforeStart
        )
    });
    // A PERSON ANSWERS A SILENCE, and only a silence. `--launched-on` fills in the endpoint for a
    // launched row whose records name NONE — the one case nothing could clear — and is ignored
    // everywhere else, so it can neither overrule a record nor stand in for the asking process's
    // own socket, which `endpoint_of` forbids. The named socket then goes through the SAME mismatch
    // and server-identity checks a recorded one does, so a person on the wrong pmtui is still
    // refused by name. → `docs/decisions.md`, "a person may name the server a record never did".
    //
    // AND A LOOKUP THAT FAILED IS NOT A LOOKUP THAT FOUND NOTHING. `pmtui-codex` found that
    // `endpoint_of` erases a receipt READ ERROR with `.ok().flatten()`, so an unreadable receipt is
    // indistinguishable from an absent one — and this vouch is what made that difference
    // load-bearing: `Unknown` used to mean only "refuse", and now it also means "a person may name
    // the server". If the receipt would have named a DIFFERENT server, admitting the vouch removes
    // against the person's own while the real child keeps running, which is the exact loss the
    // gating exists to prevent. So a failed read refuses, and says so rather than inviting a vouch
    // it would not honour. → `docs/decisions.md`, "a receipt nobody could read names no server".
    //
    // ONE READ, because two disagreed. The first version asked `receipt_lookup_failed` and then let
    // `endpoint_of` read the receipt AGAIN: `pmtui-codex` found that a valid FOREIGN receipt on read
    // one and an I/O error on read two answer "the read was fine" then "nothing names a server",
    // which is the exact pair that admits a local vouch over a record naming somewhere else. A
    // fallible resolver answers both questions from one read, so they cannot disagree.
    let placed = match crate::app::spawning::try_endpoint_of(
        row,
        parent_requests_dir(reg_path, reg, row),
    ) {
        Err(error) => {
            return Reach::Refuse(Refusal::Terminal(format!(
                "{} was not changed: its launch receipt could not be read ({}), so nothing here \
                 can tell whether a record already names its tmux server. Naming one with \
                 --launched-on would not be honoured while that read fails. Kept: its row, its \
                 log and state under {}.",
                row.id,
                crate::display::truncate(&error.to_string(), 80),
                row.root.display(),
            )));
        }
        Ok(Endpoint::Unknown) if launched_something => {
            launched_on.map_or(Endpoint::Unknown, Endpoint::from_recorded)
        }
        Ok(found) => found,
    };
    match placed {
        // The socket comparison, and the ONLY thing a driver without a socket skips.
        Endpoint::At(ref named) if ours.is_some_and(|ours| named != ours) => {
            Reach::Refuse(Refusal::Terminal(format!(
                "{} runs on tmux server {named}, not {}, so it must be removed from a pmtui on \
                 that server. Nothing here was changed. If {named} is gone for good, drop the row \
                 and claim nothing about the child: pmtui session --id {} --forget --yes.",
                row.id,
                ours.unwrap_or_default(),
                row.id,
            )))
        }
        // THE NAME MATCHES; THE SERVER BEHIND IT MIGHT NOT. A socket name is an ADDRESS, and the
        // server answering it can be a replacement: `pmtui-codex` reproduced a removal taking a live
        // job's checkout against a stable replacement with no same-named pane, where the kill
        // answered `AlreadyGone` and `kill_is_settled` was therefore satisfied. That predicate rules
        // out silence and cannot rule out substitution, so the identity has to be checked HERE,
        // before anything is killed.
        //
        // SCOPED TO ROWS THAT CARRY AN IDENTITY BY DESIGN, on `pmtui-codex`'s warning: a chat child
        // deliberately records none (`launch_interactive` reports `None`), so an unconditional rule
        // would refuse every NEW chat row and not merely a legacy job. `launch.server` IS that scope,
        // which is why this needs no new concept. `attest` is reused rather than reimplemented so one
        // place decides what an identity match means.
        // → `docs/decisions.md`, "a kill on a stranger is not a kill".
        Endpoint::At(_) => match row.launch.as_ref().and_then(|l| l.server.as_deref()) {
            // NOTHING TO BIND TO, so the kill stays unbound and this row keeps its old path — but
            // ONLY WHERE THE ADDRESS WAS STILL COMPARED. `pmtui-codex` found the gap this leaves
            // once a socket-less driver no longer returns early: with neither `driver.socket()` nor
            // `launch.server`, a NAMED endpoint got an unbound kill having passed no check at all —
            // not the address comparison above, which needs `ours`, and not an identity proof, which
            // needs a record. One of the two must have happened. A chat child records no identity by
            // design, which is why this is not an unconditional rule; its removal still compares
            // addresses, because the real CLI always knows its own socket.
            None if ours.is_none() => Reach::Refuse(Refusal::Terminal(format!(
                "{} was not changed: it names tmux server {}, and nothing here can either compare \
                 that against this process's own server or prove the terminal's identity, so a \
                 kill could land anywhere. Kept: its row, its log and state under {}.",
                row.id,
                match &placed {
                    Endpoint::At(named) => named.as_str(),
                    _ => "(unknown)",
                },
                row.root.display(),
            ))),
            None => Reach::EndIt { bound: None },
            Some(recorded) => {
                let answer = driver
                    .observe_server(&agent_manager::tmux::session_name(&row.id, &row.root))
                    .unwrap_or(agent_manager::tmux::ServerAnswer::Unasked);
                match crate::app::spawning::attest(Some(recorded), &answer) {
                    // The launch's OWN server still holds the pane, and the identity travels with
                    // the verdict so the kill below lands on the server THIS answer came from.
                    Attested::StillRunning => Reach::EndIt {
                        bound: Some(recorded.to_string()),
                    },
                    // AND IT SAYS THE PANE IS GONE, so nothing is killed. This used to share the arm
                    // above and issue the kill anyway.
                    Attested::ThisLaunchIsGone => Reach::AlreadyEnded,
                    verdict => Reach::Refuse(Refusal::Terminal(format!(
                        "{} was not changed: {}, so nothing here can prove the terminal it would \
                         kill is its own. Kept: its row, its log and state under {}{}, and its \
                         parent was not told it was cancelled. If that server is gone for good, \
                         drop the row without any claim about the child: pmtui session --id {} \
                         --forget --yes.",
                        row.id,
                        match &verdict {
                            Attested::AnotherServer { answered } => format!(
                                "tmux server {answered} answers at that socket, not the one it was \
                                 launched on"
                            ),
                            Attested::Unverifiable { reason } => (*reason).to_string(),
                            _ => "no tmux server answered at its socket".to_string(),
                        },
                        row.root.display(),
                        row.launch
                            .as_ref()
                            .and_then(|l| l.branch.as_deref())
                            .map(|b| format!(", and its branch {b}"))
                            .unwrap_or_default(),
                        row.id,
                    ))),
                }
            }
        },
        // A row with no launch at all is a person's own session, which lives on the server its
        // dashboard runs on. Only a row something was LAUNCHED for can have gone elsewhere.
        //
        // AN UNPLACEABLE LAUNCHED ROW IS REFUSED UNTIL A PERSON PLACES IT. Refusing alone left a
        // row nothing could clear, which is the dead end that made an earlier version drop the row
        // anyway — and that version destroyed a running child's worktree and published `cancelled`
        // naming this server. The product does not guess, and a person CAN look: `--launched-on`
        // takes the socket they name and runs the ordinary removal against it, so the refusal is
        // answerable rather than terminal. Forgetting a row while its child keeps running is still
        // a verb this product does not have, and still needs a receipt state that says "abandoned,
        // whereabouts unknown" rather than "stopped". → `docs/review-backlog.md`.
        // NAMES ALL THREE LOSSES, AND LEADS WITH THE ID. An independent audit of the previous
        // wording found it overclaimed one loss and omitted two: `prune` REFUSES a dirty worktree
        // (`worktree.rs`) and then `state_kept` skips the purge, so "would delete a checkout" is
        // true only of a CLEAN one — while the log and state subtree go whenever the prune does
        // not fail, and the parent is answered `cancelled` naming THIS server, which is
        // job-terminal and so permanent. For a row with no recorded worktree the purge is the
        // ONLY destruction, and the old sentence mentioned none of it.
        // LEADING WITH THE ID is not cosmetic: this lands in `self.status`, which truncates, so a
        // reader saw only "nothing records which tmux server alpha was launched on. Ending a ter"
        // and never reached a single consequence. It also lets `lead_with_name` swap in the
        // display name, which it could not do while the id sat mid-sentence.
        Endpoint::Unknown if launched_something => Reach::Refuse(Refusal::Terminal(format!(
            "{id} was not changed: nothing records which tmux server it ran on, so removing it \
             here could end an unrelated terminal, delete its log, state and any clean checkout, \
             and answer its parent as cancelled here. Once you have found that server, name it: \
             pmtui session --id {id} --remove --yes --socket NAME --launched-on NAME. If it is \
             gone for good, drop the row and claim nothing: pmtui session --id {id} --forget \
             --yes.",
            id = row.id
        ))),
        Endpoint::Unknown => Reach::EndIt { bound: None },
    }
}

/// RETIREMENT, WHICH IS NOT REMOVAL: the row and its state go, and NO terminal is killed.
///
/// The harvest calls this only after it has PROVEN at the authoritative endpoint that the child
/// exited, and after it has written the answer itself. Routing it through [`remove`] instead meant
/// either killing a namesake on the wrong server, or — once that was refused — leaving a finished
/// row enabled for ever, because the already-final receipt stops any later attempt from completing.
/// Measured both ways by `pmtui-codex` over two real servers.
/// → `docs/decisions.md`, "retirement proves an exit, removal ends one".
pub(crate) fn retire(reg_path: &Path, id: &str, request_id: &str) -> Result<Removed, Refusal> {
    let reg = read(reg_path)?;
    let Some(row) = reg.projects.iter().find(|p| p.id == id).cloned() else {
        return Err(Refusal::Terminal(format!("{id} is gone from the list")));
    };
    // THE SAME LAUNCH, revalidated before anything is deleted. An id is reused — a person can
    // create a session at the id a retired job had — and this runs frames after the exit it is
    // acting on, so purging state and dropping a row by id alone could clear a NEW session that
    // merely inherited the name. The request id names the launch this retirement proved finished.
    if row
        .launch
        .as_ref()
        .is_none_or(|launch| launch.request_id != request_id)
    {
        return Err(Refusal::Terminal(format!(
            "{id} is no longer the launch that finished, so nothing was cleared"
        )));
    }
    // A RETIREMENT DELETES FILES TOO, so it takes the same leased scope. It kills nothing — the
    // exit is already proved — so the lease is taken here rather than around a kill.
    let lease = Registry::lease(reg_path).map_err(refuse)?;
    refuse_an_unlocked_deletion(&lease, id)?;
    drop_row(reg_path, &reg, &row, id, None, false, lease)
}

/// WHETHER THE LEASED READ DISAGREES WITH THE HINT THAT CHOSE NOT TO TAKE THE BROKER LEASE — a job
/// about to be ended with no broker lease in hand, which is the one thing the ordering cannot fix in
/// place (reaching for the broker lease here is the forbidden order).
///
/// `Broker::Held` is never this: the caller holds the lease already, so `false` for it is the point
/// rather than an omission.
///
/// Pure, AND IT CARRIES ITS OWN WORDING, so the rule and the sentence a human reads are tested
/// together. The race that reaches it needs a writer to stage a job between the hint read and the
/// lease: `pmtui-codex` reproduced that interleaving with a scratch flock harness, and re-staging it
/// here with threads would pin a timing window rather than the decision. Returning the refusal
/// rather than a `bool` is what keeps the message reachable from a test at all — as a predicate, the
/// `format!` in the caller was dead code no test could run.
fn a_job_the_hint_missed(
    broker: Broker,
    broker_lease_held: bool,
    is_job: bool,
    id: &str,
) -> Option<Refusal> {
    (broker == Broker::Take && !broker_lease_held && is_job).then(|| {
        Refusal::Retryable(format!(
            "{id} was not changed: it became a job while this removal was deciding, and a job is \
             ended under the spawn-broker lease. Nothing was killed and nothing was deleted; \
             remove it again."
        ))
    })
}

/// A LEASE THAT HOLDS NO LOCK DOES NOT AUTHORISE A DELETION.
///
/// `Registry::lease` hands back an unlocked lease when the lock file cannot be created, and for an
/// ordinary mutation that is the measured choice — a dashboard that cannot pause a session on a
/// read-only mount is worse than one unserialised write
/// (`docs/decisions.md`, "Every registry mutation takes a write lease").
///
/// A removal is not an ordinary mutation. Its scope deletes a resume marker, a worktree and a state
/// subtree, and the launch re-check inside the final write is a belt for the ROW only: nothing can
/// hold back a writer re-creating a session at this id and root while the files go. So this path
/// alone refuses, and it refuses as RETRYABLE, because the next attempt opens the lock again.
fn refuse_an_unlocked_deletion(lease: &WriteLease<'_>, id: &str) -> Result<(), Refusal> {
    if lease.is_locked() {
        return Ok(());
    }
    Err(Refusal::Retryable(format!(
        "{id} was not changed: its registry write lock could not be created, so nothing was \
         killed and no files were deleted."
    )))
}

/// Whether the caller of [`remove`] already holds the spawn-broker lease.
///
/// `flock` is held per open file description, so a SECOND `try_acquire` inside the process that
/// already holds the lock refuses ITSELF. A dashboard takes the broker role before it removes, so
/// it has to say so rather than contend with its own lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Broker {
    /// The caller holds the lease, and keeps holding it across the removal.
    Held,
    /// The caller does not hold it. [`remove`] takes it for the removal, or refuses.
    Take,
}

/// What a [`forget`] left behind, so the caller can name it.
#[derive(Debug, Default)]
pub(crate) struct Forgotten {
    /// The session's state subtree, kept. Always set — `forget` never purges.
    pub(crate) state_dir: std::path::PathBuf,
    /// The job worktree's branch, when the row had one. Kept, with its commits.
    pub(crate) branch: Option<String>,
    /// The tmux server the running-terminal probe asked, when the driver names one.
    pub(crate) checked: Option<String>,
}

/// DROP THE ROW AND SAY NOTHING ABOUT THE CHILD.
///
/// For the row whose recorded server has died: `--launched-on` is read only for a row whose records
/// name NO socket, and a scheduled entry's socket is reoccupied by its next firing, so
/// [`remove`]'s `AnotherServer` refusal is permanent rather than transient and a person has no way
/// to say the server is gone. Measured on a user's own fleet, 2026-12-31: the row recorded
/// `3962112:1798736400`, its socket was answered by `941706:1798746001`, `/proc/3962112` was
/// absent, and every route refused.
///
/// NOT A RELAXED `remove`, AND THAT IS THE WHOLE POINT. Two fixes that read an empty address or an
/// absent pid as proof of death were tried and reverted, because each let a removal destroy a LIVE
/// job's checkout and publish `cancelled` for it. This kills nothing, writes no receipt, prunes no
/// worktree and purges no state, so it needs no proof about the server at all — there is nothing
/// for a wrong guess to destroy. What it costs is that the files stay, which the caller reports.
/// → `docs/decisions.md`, "a row is forgotten without a claim about its child".
///
/// AN UNLOCKED WRITE LEASE IS ACCEPTED HERE, unlike in [`remove`]. `refuse_an_unlocked_deletion`
/// exists because a removal deletes a resume marker, a worktree and a state subtree while nothing
/// holds back a writer re-creating the session underneath it. A forget deletes no file, so its
/// whole scope is the row, and the launch re-check inside the final write covers that.
pub(crate) fn forget(
    reg_path: &Path,
    id: &str,
    session: &str,
    driver: &dyn agent_manager::tmux::Driver,
    // `--expect-instance`: the row-instance token the confirmation was opened against, as
    // [`remove`] takes it. Forgetting the wrong instance is the harm this guards.
    expect_instance: Option<&str>,
    broker: Broker,
) -> Result<Forgotten, Refusal> {
    // The broker lease first and the registry lease second, never the other way round: a broker
    // mid-harvest holds the broker lease and reaches for the registry.
    // → `docs/decisions.md`, "a job is removed under the broker lease, whoever asked".
    let hint = read(reg_path)?;
    let hinted = hint.projects.iter().find(|p| p.id == id).cloned();
    let _broker_lease = match hinted.as_ref() {
        Some(row) if row.is_job() && broker == Broker::Take => {
            let path = agent_manager::lease::spawn_broker_lock_path(reg_path);
            match agent_manager::lease::try_acquire(&path) {
                Ok(Some(held)) => Some(held),
                Ok(None) => {
                    return Err(Refusal::Retryable(format!(
                        "{id} was not changed: another process holds the spawn-broker lease, and a job \
                         row is dropped under it. Nothing was touched; forget it again."
                    )));
                }
                Err(error) => {
                    return Err(Refusal::Retryable(format!(
                        "{id} was not changed: the spawn-broker lock could not be opened ({error}). \
                         Nothing was touched; forget it again."
                    )));
                }
            }
        }
        _ => None,
    };
    let lease = Registry::lease(reg_path).map_err(refuse)?;
    // A GUARD IS ONLY A GUARD UNDER A HELD LOCK. `Registry::lease` hands back an UNLOCKED lease
    // when the lock file cannot be created, and an unguarded forget accepts that deliberately —
    // its whole scope is the row and it deletes no file, so one unserialised write is better than
    // refusing a person their only way out. `--expect-instance` is a different promise: it says the
    // row did not change under the confirmation, and nothing can say that while another writer is
    // unrestrained. So the guarded form alone refuses, and RETRYABLY, because the next attempt
    // opens the lock again. → `docs/decisions.md`, "a guarded verb compares a row instance, not a
    // row address".
    if expect_instance.is_some() && !lease.is_locked() {
        return Err(Refusal::Retryable(format!(
            "{id} was not changed: its registry write lock could not be created, so the instance \
             this was deciding about cannot be held still. Nothing was dropped."
        )));
    }
    let reg = read(reg_path)?;
    let Some(row) = reg.projects.iter().find(|p| p.id == id).cloned() else {
        return Err(Refusal::Terminal(format!("no session called {id}")));
    };
    if let Some(refusal) = a_job_the_hint_missed(broker, _broker_lease.is_some(), row.is_job(), id)
    {
        return Err(refusal);
    }
    // THE SAME COMPARISON EVERY GUARDED VERB MAKES, which is the row's `instance_id` and NOT the
    // launch's request id. This compared the request id first: with a row's real instance token it
    // REFUSED, with the request id it dropped the row, and a chat row with no launch could never
    // match at all. Measured on macOS by the `pmtui` session.
    // → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
    let expected = expect_instance.map(str::to_string);
    if let Some(want) = expected.as_deref()
        && let Some(refusal) = a_row_that_is_not_the_one_confirmed(want, Some(&row), id)
    {
        return Err(refusal);
    }

    // A FORGET MUST NOT BECOME A DELAYED KILL, which is what it was until this gate.
    //
    // `daemon::reap::sweep_orphan_loops` ends every `pm-*` session with no row, so dropping the row
    // of a LIVE terminal hands it to the next pmd start — and an install restarts pmd. Measured on
    // macOS with real panes: a forgotten job row and a forgotten chat row both kept running, then
    // `pmd` logged "startup swept 2 orphan project terminal(s)" and both were gone. The control,
    // the same rows without a forget, survived the same start.
    //
    // THE CONDITION IS THE SWEEP'S OWN: IS A SESSION OF THAT NAME PRESENT ON THIS SOCKET?
    //
    // ATTESTATION IS THE WRONG QUESTION HERE, and asking it left a hole. This first gated on
    // `reach_for_removal` returning `Reach::EndIt`, which is a verdict about whether a KILL could
    // be bound to the right server — so a live pane whose row recorded no socket answered `Refuse`
    // (unknown endpoint), fell straight past the gate, and was swept by the next pmd start. That is
    // the very row whose `--remove` refusal now recommends `--forget`. The `AnotherServer` verdict
    // had the same hole wherever the replacement server held a pane of that name. Both found on
    // macOS with real panes by the `pmtui` session; the second by reading, after the first.
    //
    // `sweep_orphan_loops` kills BY NAME on the socket it runs against, so the name being present
    // there is exactly the condition and nothing about identity bears on it. A dead or silent
    // server answers nothing and still passes, which is the dead end this verb exists for, and a
    // live child on ANOTHER server is outside that sweep's reach as well as this probe's.
    // → `docs/decisions.md`, "a row is forgotten without a claim about its child".
    let answer = driver.observe_server(session);
    if let Ok(agent_manager::tmux::ServerAnswer::Answered {
        present: true,
        identity,
    }) = &answer
    {
        let here = driver.socket().unwrap_or("this pmtui's tmux server");
        // NEITHER VERB MAY SEND A PERSON TO THE OTHER AND BACK. `--remove` refuses a row whose
        // recorded server is not this one and recommends `--forget`; this refuses because a pane of
        // that name is here. Recommending a bare `--remove` then closes a CIRCLE, and the person
        // walks it until one of the two terminals ends by itself. So the way out is named for the
        // case at hand. Found by the `pmtui` session, by reading, after it had cleared the rest.
        let recorded = row.launch.as_ref().and_then(|l| l.socket.as_deref());
        // A SOCKET NAME IS AN ADDRESS, SO THE NAME MATCHING IS NOT THE ROW'S SERVER ANSWERING. A row
        // recording THIS socket name, whose server process has since been replaced, took the
        // same-server arm below and was told to use `--remove` — which refuses on the identity
        // mismatch and recommends `--forget`. A third circle, found the same way as the first two.
        // → `docs/decisions.md`, "a socket path is an address, not a server process".
        let replaced = matches!(
            (row.launch.as_ref().and_then(|l| l.server.as_deref()), identity),
            (Some(recorded), Some(answered)) if recorded != answered
        );
        let way_out = match recorded {
            // The pane here is NOT this row's child: its own records name another server. Removing
            // it needs a pmtui on that server; nothing here can speak for it.
            Some(theirs) if theirs != here => format!(
                "That terminal is NOT this row's child — the row records {theirs}, so something \
                 else answers to the same name here. Remove the row from a pmtui on {theirs}, or \
                 end that other terminal first and forget this row then."
            ),
            // Same socket NAME, different server PROCESS: the server this row ran on is gone and a
            // replacement holds the name. Nothing here can speak for the row either, and `--remove`
            // refuses on exactly that identity mismatch.
            Some(_) if replaced => format!(
                "That terminal is NOT this row's child — {here} is answered by a DIFFERENT server \
                 process than the one the row records, so the name is all they share. End that \
                 terminal first and forget this row then; no verb here can close it while it runs."
            ),
            // The row names no server, so a person may vouch that it ran here; `--remove` reads
            // `--launched-on` for exactly this row and no other.
            None => format!(
                "This row records no server, so say it ran here and close it properly: pmtui \
                 session --id {id} --remove --yes --launched-on {here}."
            ),
            _ => format!("Close it properly instead: pmtui session --id {id} --remove --yes."),
        };
        return Err(Refusal::Terminal(format!(
            "{id} was not changed: a terminal named {session} is running on {here}, so forgetting \
             the row would leave a terminal no row owns and the next pmd start would end it. \
             {way_out}"
        )));
    }

    let out = Forgotten {
        state_dir: ProjectPaths::for_session(&row.root, id).state_dir(),
        branch: crate::app::job_worktree(&row).map(|w| w.branch),
        // THE SOCKET THE PROBE ASKED, NAMED. A chat row records no socket, so a forget run with the
        // wrong `--socket` cannot see a live pane and pmd on the right one then sweeps it. The verb
        // has no way to know; saying which server it checked is what lets a person notice.
        checked: driver.socket().map(str::to_string),
    };
    // A BELT WHOSE RESULT IS DISCARDED IS NOT A BELT. This ran the `retain` and returned `Ok`
    // whatever it did, so a guarded forget whose row changed identity between the check above and
    // this write reported "forgotten" about a row still listed. `pmtui-codex` found it by reading
    // the merged code; the `retain` returns `()`, which is why nothing complained.
    //
    // The count is taken INSIDE the closure, against the registry this write actually saw, and
    // `Cell` rather than a plain `let` because the closure is `FnOnce` behind a `&mut`.
    let dropped = std::cell::Cell::new(false);
    lease
        .update(|reg| {
            let before = reg.projects.len();
            reg.projects
                .retain(|p| p.id != id || (expected.is_some() && p.instance_id != expected));
            dropped.set(reg.projects.len() < before);
        })
        .map_err(refuse)?;
    if !dropped.get() {
        // STALE, not terminal: the answer to a confirmation that went stale is a new one, and the
        // row at that id now may be a different session a person has not looked at.
        return Err(Refusal::Stale(format!(
            "{id} was not changed: the row at that id is no longer the one this was deciding \
             about, so nothing was dropped. Look at the session now at that name first."
        )));
    }
    Ok(out)
}

pub(crate) fn remove(
    reg_path: &Path,
    id: &str,
    session: &str,
    driver: &dyn agent_manager::tmux::Driver,
    // `--launched-on`: the tmux server a PERSON says this row ran on, for the one row whose own
    // records name none. Read only in that case, by [`reach_for_removal`].
    launched_on: Option<&str>,
    // `--expect-instance`: the row-instance token the confirmation was opened against. `Some` IS
    // the request for the guard; `None` keeps the unguarded behaviour this surface always had.
    expect_instance: Option<&str>,
    broker: Broker,
) -> Result<Removed, Refusal> {
    // WHOSE SERVER IS THIS? ASKED BEFORE ANYTHING IS KILLED. A tmux session is named from the
    // row's id and root alone, so the SAME NAME exists on every server, and terminating it here
    // for a row launched elsewhere kills whatever unrelated thing answers to that name while the
    // real child keeps running — then removes the row and answers the parent. `pmtui-codex`
    // measured exactly that over two real servers: exit 0, "removed", the wrong pane dead, the
    // intended child alive, and a final `cancelled` receipt naming this server.
    //
    // A row that is GONE still falls through to the kill below: there is nothing to compare
    // against, the caller's own server is all there is, and reaping that pane is the only thing
    // `d` would ever do for it.
    // → `docs/superpowers/specs/2026-12-21-broker-host-port.md`.
    // A HINT, AND ONLY A HINT: it decides whether to reach for the BROKER lease, and the broker
    // lease must be taken before the registry one. Never the other way round — waiting on the
    // broker while holding the registry is the deadlock, because a broker mid-harvest holds the
    // broker lease and reaches for the registry.
    let hint = read(reg_path)?;
    let hinted = hint.projects.iter().find(|p| p.id == id).cloned();
    // A JOB IS THE BROKER'S TO END, AND THE LEASE IS HELD ACROSS THE WHOLE REMOVAL — the kill, the
    // receipt and the checkout. The harvest writes a finished job's answer and prunes its worktree,
    // and `harvesting` serializes those two only INSIDE one process. The dashboard's `d` carried
    // this gate alone, so `pmtui session --remove` reached this function without it, and `pmtui
    // broker` turned a second brokering process into a routine thing to have running. The gate
    // belongs at the shared boundary, under the lease, and not at one key's handler.
    // → `docs/decisions.md`, "a job is removed under the broker lease, whoever asked".
    let broker_lease = match hinted.as_ref() {
        Some(row) if row.is_job() && broker == Broker::Take => {
            let path = agent_manager::lease::spawn_broker_lock_path(reg_path);
            match agent_manager::lease::try_acquire(&path) {
                Ok(Some(held)) => Some(held),
                // ASK FOR IT, THEN SAY ASK AGAIN. This was `Terminal` — exit 1, "retrying will not
                // help" — and told the human to STOP the holder, which is the opposite of true: a
                // `--drain` broker hands the lease over on its next frame, before it looks at its
                // own debt (`broker_loop.rs`), so retrying is exactly what helps. The dashboard's
                // `d` had asked all along (`take_broker_role`); only this path refused without
                // asking.
                //
                // Measured, on a live fleet, as the cost of that wording: the holder could not
                // reach a final receipt because its job's tmux server was gone, so it held the
                // lease for 2h30m, and the message sent a human to kill it. It was willing to hand
                // over the whole time.
                // → `docs/decisions.md`, "a refusal that says stop a process must have tried
                // asking it first".
                // ASK, THEN WAIT FOR THE ANSWER. Asking alone was not enough and telling the
                // caller to run it again was not either: `pmtui-codex` measured four real removals
                // 650ms apart all returning 3 while the holder kept its lease, because each one
                // published its request and EXITED before the broker next sampled. A marker nobody
                // is waiting behind is not a request. So this process stays for the handover it
                // asked for, and takes its request back whatever happens — which is also what stops
                // an abandoned marker moving an unrelated later broker.
                //
                // BOUNDED, because a holder may be legitimately busy: `broker_loop` yields after
                // the refresh that finishes a harvest, never mid-harvest, so the wait spans frames
                // rather than instants. On expiry this is still exit 3 — running it again IS the
                // documented answer and the next attempt asks afresh.
                // → `docs/decisions.md`, "the asker waits, rather than the holder guessing who
                // asked".
                Ok(None) => {
                    // ONE LOOP, ONE BUDGET. Each pass tries the thing actually wanted — the broker
                    // lock — and then registers as waiting if it has not managed to yet. The shared
                    // lock IS the request, held for exactly as long as this process waits, so a
                    // holder's probe sees a waiter that is really there, two concurrent removals
                    // cannot cancel each other's claim, and a `SIGKILL` leaves nothing behind.
                    //
                    // IT WAS TWO PHASES AND THAT RESTARTED THE BUDGET. Joining spent up to the whole
                    // allowance and then handed a FRESH allowance to `acquire_with_retry`, so a
                    // late-registering waiter could sleep 78 times against a documented 39:
                    // `pmtui-codex` measured exit 3 at 7.314s where a permanently blocked join took
                    // 3.909s. One loop cannot do that.
                    //
                    // AND BOTH PATHS REPORT THEIR OWN FAULTS. A contended join is retried; an I/O
                    // error on either lock returns with its cause, because codex measured a broker
                    // path turned into a directory being reported as "the holder had not handed
                    // over within the wait" while the lock could not be opened at all.
                    // → `docs/decisions.md`, "a waiter proves itself by holding a lock, not by
                    // describing itself".
                    let mut joined = None;
                    let mut came_free = None;
                    for attempt in 0..HANDOVER_TRIES {
                        match agent_manager::lease::try_acquire(&path) {
                            Ok(Some(held)) => {
                                came_free = Some(held);
                                break;
                            }
                            Ok(None) => {}
                            Err(error) => return Err(broker_lock_unopenable(id, &path, &error)),
                        }
                        if joined.is_none() {
                            match crate::app::drain::join_the_waiters(reg_path) {
                                Ok(Some(held)) => joined = Some(held),
                                // Contended by a holder's own probe: try again this budget.
                                Ok(None) => {}
                                Err(error) => {
                                    return Err(Refusal::Retryable(format!(
                                        "{id} was not changed: it is a job, and the waiters file \
                                         for the spawn-broker lock could not be opened ({error}), \
                                         so this removal could not register as waiting for it. \
                                         Nothing was killed and nothing was deleted."
                                    )));
                                }
                            }
                        }
                        if attempt + 1 < HANDOVER_TRIES {
                            std::thread::sleep(HANDOVER_GAP);
                        }
                    }
                    // The waiter lock drops with `joined` at the end of this arm, whatever happened.
                    match (came_free, joined.is_some()) {
                        (Some(held), _) => Some(held),
                        // Registered, waited the budget, and the holder kept it: busy, not stuck.
                        (None, true) => {
                            return Err(Refusal::Retryable(format!(
                                "{id} was not changed: it is a job, and another pmtui (a dashboard \
                                 or `pmtui broker`) holds the spawn-broker lock. It was asked to \
                                 hand the lease over and had not done so within the wait, so it is \
                                 busy rather than stuck: run this again. Nothing was killed and \
                                 nothing was deleted."
                            )));
                        }
                        // NEVER REGISTERED, and says so rather than claiming a wait on a holder
                        // that was never told anybody wanted the lease.
                        (None, false) => {
                            return Err(Refusal::Retryable(format!(
                                "{id} was not changed: it is a job, and this removal could not \
                                 register as waiting for the spawn-broker lock, which another \
                                 pmtui holds — every attempt met that holder's own liveness probe. \
                                 Run this again. Nothing was killed and nothing was deleted."
                            )));
                        }
                    }
                }
                // FAILS CLOSED, and retryable: an unopenable lock is not permission, and the next
                // attempt opens it again.
                Err(error) => return Err(broker_lock_unopenable(id, &path, &error)),
            }
        }
        _ => None,
    };
    // THE FENCE, AND IT IS THE REGISTRY WRITE LEASE — NOT THE BROKER LOCK. Every staging write goes
    // through `Registry::update`, so this is the one thing a remover and a broker both pass
    // through. Held from here through the kill and every deletion.
    //
    // THE BROKER LOCK CANNOT BE THE FENCE, and reasoning from the code said otherwise until
    // `pmtui-codex` built the counterexample: broker B holds the broker lock, this removal's probe
    // fails, the read above finds NO ROW — and a row that is gone legitimately falls through to the
    // kill — then B stages and launches a job at this id and root, and the kill lands on B's fresh
    // child. Winning the broker lock was never the dangerous case.
    // → `docs/decisions.md`, "a removal's fence is the registry write lease, not the broker lock".
    let lease = Registry::lease(reg_path).map_err(refuse)?;
    refuse_an_unlocked_deletion(&lease, id)?;
    // AND THE DECISIVE READ IS THE LEASED ONE. The hint above is already stale by this line.
    let reg = read(reg_path)?;
    let row = reg.projects.iter().find(|p| p.id == id).cloned();
    // BEFORE ANY KILL, RECEIPT OR PRUNE, and under the lease that fences the replacement. The row
    // this resolves is the one that will be ended, so comparing identity anywhere earlier compares
    // a row that may already have been replaced.
    if let Some(expected) = expect_instance
        && let Some(refusal) = a_row_that_is_not_the_one_confirmed(expected, row.as_ref(), id)
    {
        return Err(refusal);
    }
    // A ROW THE HINT MISSED CAN STILL BE A JOB, which is the whole hazard above: the hint decided
    // not to reach for the broker lease, and under the lease the truth is a job. Refuse before
    // anything is killed. RETRYABLE, because the next attempt hints correctly and takes the broker
    // lease first — rather than reaching for it HERE, which would be the forbidden order.
    if let Some(refusal) = a_job_the_hint_missed(
        broker,
        broker_lease.is_some(),
        row.as_ref().is_some_and(|row| row.is_job()),
        id,
    ) {
        return Err(refusal);
    }
    let reach = match row.as_ref() {
        // A row that is GONE leaves nothing to compare against, the caller's own server is all
        // there is, and reaping that pane is the only thing `d` would ever do for it.
        None => Reach::EndIt { bound: None },
        Some(row) => reach_for_removal(reg_path, row, &reg, driver, launched_on),
    };
    let kill = match reach {
        Reach::Refuse(refusal) => return Err(refusal),
        Reach::EndIt { bound } => Some(bound),
        // The launch's own server already proved the pane gone; see `Reach::AlreadyEnded`.
        Reach::AlreadyEnded => None,
    };

    // THE TERMINAL DIES FIRST — before the row is dropped. A row that has already left the
    // registry can still have a LIVE pane (removed out of band, or a registry rewritten under it),
    // and `d` is the only thing that would ever reap it. Returning early for a missing row left
    // that terminal running, which a test caught.
    //
    // The caller's name is used rather than one derived from the row, because when the row is
    // gone there is nothing to derive from.
    //
    // AND WHEN THE ROW EXISTS, THE TWO MUST AGREE — CHECKED, NOT ASSUMED. This comment used to
    // claim they always do, "both are `session_name(id, root)`". `pmtui-codex` disproved it: the
    // caller's name came from a registry snapshot the CLI read earlier, while `reach_for_removal`
    // attested the name derived from the row RELOADED above. If the id is reused with a DIFFERENT
    // ROOT between those two reads, the attestation clears one session and the kill lands on
    // another — on the same server, so no identity check catches it. SPEC already refuses this: "If
    // a new session takes that id and folder first, the removal MUST change nothing, and it MUST
    // report that the session is no longer the one it was deciding about." The lease recheck below
    // cannot stand in for this, because it revalidates the NEW launch.
    // → `docs/decisions.md`, "the row we cleared is the row we kill".
    if let Some(row) = row.as_ref() {
        let derived = agent_manager::tmux::session_name(&row.id, &row.root);
        if derived != session {
            return Err(Refusal::Terminal(format!(
                "{id} was not changed: it now names terminal {derived}, not the {session} this \
                 removal was deciding about, so it is no longer the session it was asked about. \
                 Nothing was killed and nothing was deleted."
            )));
        }
    }
    // AND A KILL THAT WAS NOT PROVED STOPS THE REMOVAL. Two arms, and the SECOND is the one that
    // was measured. `let _ =` used to discard `Err`, so `permission denied` or an unrunnable tmux
    // left the agent running while `drop_row` published a final `cancelled`, purged the state subtree
    // and pruned a clean checkout. Guarding `Err` alone was NOT enough: `pmtui-codex` reproduced the
    // same loss with no replacement server by moving a live child's socket PATHNAME, because
    // `error connecting to` is normalized to a SUCCESS for idempotence and so never reached that
    // guard. `Killed::kill_is_settled` is the authority — exit 0 or a server that answered "no such
    // session". NOT the authority on deleting files, which the type says plainly: it rules out
    // SILENCE and cannot rule out SUBSTITUTION, because a replacement server at the same address
    // answers just as well. Terminal rather than Retryable: `Retryable` means a contended write
    // lease, and neither a denied kill nor an unreachable socket clears by asking again.
    // AND IT IS THE SAME SERVER THE CHECK ABOVE CLEARED. The verdict came from `observe_server`, and
    // a plain `terminate` is a SECOND connection to the same ADDRESS: measured on 3.6a, a kill bound
    // to a wrong incarnation exits 0 with the target alive, so the exit code cannot say which server
    // answered. `terminate_bound` tests the identity and kills in ONE connection; a row with nothing
    // recorded passes `None` and keeps the unbound path.
    // → `docs/decisions.md`, "a kill reaches the server the probe cleared".
    //
    // AND A PROVED ABSENCE IS NOT KILLED AGAIN. `kill` is `None` only when the launch's OWN server
    // answered the identity-aware listing saying the pane is gone, which is strictly better evidence
    // than a kill's own diagnostic — so issuing one could only hit a session that took this name on
    // that incarnation in between. → `docs/decisions.md`, "a proved absence is not killed again".
    match kill.map_or(Ok(agent_manager::tmux::Killed::AlreadyGone), |bound| {
        driver.terminate_bound(session, bound.as_deref())
    }) {
        Err(error) => {
            return Err(Refusal::Terminal(format!(
                "{id} was not changed: its terminal could not be stopped ({}), so nothing was \
                 deleted and its parent was not told it was cancelled.",
                crate::display::truncate(&error.to_string(), 120)
            )));
        }
        Ok(outcome) if !outcome.kill_is_settled() => {
            return Err(Refusal::Terminal(format!(
                "{id} was not changed: nothing proved its terminal was killed, so its files are \
                 kept. It may still be open, here or on another server."
            )));
        }
        Ok(_) => {}
    }

    let Some(row) = row else {
        return Err(Refusal::Terminal(format!("{id} is gone from the list")));
    };
    drop_row(
        reg_path,
        &reg,
        &row,
        id,
        // THE DRIVER'S OWN SOCKET: the check above proved this row's terminal is on it, so that is
        // the socket the answer should record.
        Some(driver.socket().unwrap_or_default()),
        true,
        lease,
    )
}

/// Whether the row at `id` is still the one this cleanup was decided against.
///
/// Re-read immediately before the destructive steps, and UNDER [`drop_row`]'s held write lease, so
/// no writer can re-create a session at this id between this read and the row's removal. The read
/// itself takes no lock — every WRITE goes through the lease the caller holds, so this sees the
/// registry nobody can be changing.
fn still_the_same_launch(reg_path: &Path, id: &str, expected: Option<&str>) -> Result<(), Refusal> {
    // FAILS CLOSED. An unreadable list is not permission: this gate stands between a caller and
    // deleting a working checkout, and "I could not check" has to stop it rather than wave it
    // through. Retryable, because the next frame reads the list again.
    let reg = read(reg_path).map_err(|_| {
        Refusal::Retryable(format!(
            "the session list could not be read, so {id}'s files were left alone"
        ))
    })?;
    match reg.projects.iter().find(|p| p.id == id) {
        // GONE ALREADY is its own outcome, and not this caller's to act on: another writer removed
        // the row, so whatever is left on disk is theirs to finish or to keep.
        None => Err(Refusal::Terminal(format!(
            "{id} left the session list while this was deciding, so its files were left alone"
        ))),
        Some(found) if found.launch.as_ref().map(|l| l.request_id.as_str()) == expected => Ok(()),
        Some(_) => Err(Refusal::Terminal(format!(
            "{id} is no longer the session this was deciding about, so its files were left alone"
        ))),
    }
}

/// Everything a removal does once the terminal is settled: the parent's answer, the resume marker,
/// the worktree, the state purge and the row itself. `answer` carries the socket to record when
/// this process should answer the parent, and is `None` for a retirement, whose caller has already
/// written the durable answer.
fn drop_row(
    reg_path: &Path,
    reg: &Registry,
    row: &agent_manager::registry::ProjectEntry,
    id: &str,
    answer: Option<&str>,
    // A PERSON ASKED, so the row goes even when its worktree would not prune: they can see the
    // warning and the kept checkout. An automatic retirement KEEPS the row instead, because nobody
    // is watching and a row is the only thing on screen that points at work left behind. An earlier
    // version dropped the row either way while this file claimed the opposite; `pmtui-codex` read
    // the code and said so.
    asked_by_a_person: bool,
    // ONE LEASED SCOPE OVER THE DELETIONS AND THE ROW, taken by the CALLER. The identity check
    // below protects the registry ENTRY; it cannot protect the FILES unless no other writer can run
    // between it and the row's removal, because a session re-created at this id and root owns the
    // same resume marker, the same worktree path and the same state subtree.
    //
    // THE CALLER'S, because the kill is inside the scope too: `remove` used to kill a terminal
    // before this function took the lease, so a row read as absent before the kill could be staged
    // and launched as a job in that gap and have its fresh child killed. `pmtui-codex` reproduced
    // that interleaving with a scratch flock harness.
    // → `docs/decisions.md`, "the files a row names are deleted under its lease" and "a removal's
    // fence is the registry write lease, not the broker lock".
    lease: WriteLease<'_>,
) -> Result<Removed, Refusal> {
    let mut out = Removed::default();
    let expected = row.launch.as_ref().map(|launch| launch.request_id.clone());

    // FIRST OF ALL, BEFORE THE RECEIPT TOO. A receipt is a WRITE, and a final one at that: a stale
    // snapshot could publish `cancelled` for a session this process is no longer deciding about and
    // only then refuse the cleanup. `pmtui-codex` read that ordering off the source; the automatic
    // path writes no receipt, so no test of it could have caught the manual one.
    still_the_same_launch(reg_path, id, expected.as_deref())?;

    // THE PARENT IS ANSWERED BEFORE THE ROW GOES, whichever form the child was. Otherwise an
    // agent polls `ready` for a child that no longer exists.
    if let Some(socket) = answer
        && let Err(e) = write_cancel_receipt(
            reg_path,
            reg,
            row,
            &format!("{} was stopped and removed by a human", row.id),
            socket,
        )
    {
        out.warnings.push(e);
    }

    // The resume marker must go, or a NEW session created later at the same path would find it
    // and resume this deleted conversation instead of starting fresh.
    let _ = std::fs::remove_file(ProjectPaths::new(&row.root).session());
    if row.mode == agent_manager::registry::Mode::AgentLoop {
        agent_manager::chat_lock::clear(&ProjectPaths::for_session(&row.root, id));
    }

    // THE WORKTREE GOES THROUGH GIT, and only when it holds nothing but commits: `git worktree
    // remove` is what makes the repository forget it. A dirty one REFUSES, and then the state
    // purge is skipped too. The branch goes only once its commits are on the checkout's HEAD, as
    // after the child landed them; an unlanded branch is a commit's last home, and stays. Never on a
    // detached HEAD: a commit reachable only from there is lost at the next checkout.
    // shortcut: a branch that fails to drop stays silently; it costs only clutter.
    if let Some(worktree) = crate::app::job_worktree(row) {
        match agent_manager::worktree::prune(&row.root, &worktree) {
            Ok(()) => {
                if agent_manager::worktree::checked_out_branch(&row.root).is_some() {
                    let _ = agent_manager::worktree::drop_branch(&row.root, &worktree.branch);
                }
            }
            Err(error) => {
                out.state_kept = true;
                out.warnings.push(format!(
                    "{id}'s worktree is kept on {} ({error:#})",
                    worktree.branch
                ));
            }
        }
    }
    if !out.state_kept
        && let Err(error) =
            agent_manager::state::purge_session_state(&ProjectPaths::for_session(&row.root, id))
    {
        out.warnings
            .push(format!("could not clear {id}'s state ({error:#})"));
    }
    if !out.state_kept {
        tidy_empty_state_dirs(&row.root);
    }

    // LAST, under the lease taken above: `retain` inside the closure, so the drop is decided
    // against the registry as it is NOW rather than against the snapshot read above. The LAUNCH is
    // checked there too — redundant while the lease holds, and the belt that makes the drop safe if
    // the lock file itself could not be created.
    if out.state_kept && !asked_by_a_person {
        // KEPT, AND SAID SO. The caller reports what happened and keeps the row's drafts, because
        // the row is still there to type into.
        out.row_kept = true;
        return Ok(out);
    }
    lease
        .update(|reg| {
            reg.projects.retain(|p| {
                p.id != id
                    || (expected.is_some()
                        && p.launch.as_ref().map(|launch| launch.request_id.clone()) != expected)
            })
        })
        .map_err(refuse)?;
    Ok(out)
}

/// A spawned child's `cancelled` receipt, for a job or a session alike. `Ok(())` when there was
/// nothing to write.
pub(crate) fn write_cancel_receipt(
    reg_path: &Path,
    reg: &Registry,
    row: &agent_manager::registry::ProjectEntry,
    reason: &str,
    // THE SOCKET THIS CHILD RUNS ON, recorded so a later reader probes the right server rather
    // than its own. → [`agent_manager::spawn::ReceiptSession::socket`].
    socket: &str,
) -> Result<(), String> {
    use agent_manager::spawn::{self, ReceiptState, SpawnReceipt};
    let Some(launch) = row.launch.as_ref() else {
        return Ok(());
    };
    // `None` is a row with no parent, or a parent no longer in the registry: nobody to tell.
    // An `Err` keeps the cancel pending, as an unreadable receipt below does.
    let found = find_requests_dir(reg_path, reg, row).map_err(|why| why.message().to_string())?;
    let Some(dir) = found else {
        return Ok(());
    };
    // A job's RECORDED outcome is never overwritten: it is the durable answer the parent already
    // has. Only a session's `ready`, which is not terminal, is replaced.
    // AND A RECORDED OUTCOME IT CANNOT READ IS STILL A RECORDED OUTCOME. As "no receipt" this
    // overwrote a receipt it had just failed to parse with `cancelled`, destroying a durable answer
    // the parent may already hold.
    //
    // `Err`, NOT `Ok(())`: the two are different answers to the caller. `Ok` means the parent has
    // been told, and the harvest clears the cancel marker on it — which would lose the intent along
    // with the answer, the very write-order regression `a_cancel_on_a_stranger_keeps_its_intent…`
    // guards. `Err` keeps the marker there and reaches a human's `d` as a warning, so their removal
    // still goes through.
    let disposition = spawn::read_receipt_disposition(&dir, &launch.request_id);
    if let Some(detail) = disposition.hold_reason() {
        return Err(format!(
            "{}'s parent already has a receipt this pmtui cannot read, so it was left alone: \
             {detail}",
            row.id
        ));
    }
    if disposition
        .understood()
        .is_some_and(|found| found.state.is_job_terminal())
    {
        return Ok(());
    }
    let receipt = SpawnReceipt {
        schema_version: spawn::RECEIPT_SCHEMA_VERSION,
        request_id: launch.request_id.clone(),
        state: ReceiptState::Cancelled,
        claimed_by: Some(format!("pid:{}", std::process::id())),
        session: Some(crate::app::spawning::receipt_session(
            row,
            &crate::app::spawning::Endpoint::from_recorded(socket),
        )),
        launch_state: Some(launch.state),
        error: Some(agent_manager::spawn::SpawnError {
            code: agent_manager::spawn::ErrorCode::JobFailed,
            message: reason.to_string(),
        }),
        next_action: None,
        kind: launch.kind,
        args_hash: Some(launch.args_hash.clone()),
        result: None,
        work: None,
        updated_at: agent_manager::clock::Clock::now(&agent_manager::clock::SystemClock),
    };
    spawn::write_receipt(&dir, &receipt)
        .map_err(|e| format!("could not record {}'s cancellation ({e:#})", row.id))
}

/// `remove_dir`, never `remove_dir_all`: a non-empty directory REFUSES, which is how a sibling
/// session and the project ledger keep the folder alive without this knowing what they are.
fn tidy_empty_state_dirs(root: &Path) {
    let state = root.join(agent_manager::state::STATE_DIR);
    let _ = std::fs::remove_dir(state.join("sessions"));
    let _ = std::fs::remove_dir(state);
}

/// Type one message into the session's pane, through the same gate as the dashboard's `s`.
///
/// NOT `pmtui message`: that is the agent-to-agent path and demands `PMTUI_SESSION`, wrapping the
/// text in a sender envelope and charging a hop. A human's `s` has no sender to name.
///
/// The gate is unchanged — `send_decision` over a real probe, then `write_to_pane` holding
/// `input.lock`. The checks simply run where the pane is.
pub(crate) fn send_message(
    reg_path: &Path,
    id: &str,
    text: &str,
    // `--expect-instance`: the row instance the composer was opened against. `Some` IS the request
    // for the guard, exactly as for `--remove`.
    expect_instance: Option<&str>,
    driver: &dyn agent_manager::tmux::Driver,
) -> Result<Done, Refusal> {
    let reg = read(reg_path)?;
    let row = require_session(&reg, id)?;
    // BEFORE THE PANE IS TOUCHED. `require_session` has already answered row absence, so what is
    // left here is the token: missing on the current row, or different from the one the composer
    // captured. A message is not a registry mutation and takes no lease — what it needs is the same
    // precondition, asked against the row this send is about to type into.
    //
    // MEASURED by `pmtui-codex` with scratch far-side controls: with `alpha` recreated under a
    // DIFFERENT root, `session --message` reported `Changed` against the REPLACEMENT, whose new
    // pane was the only one live, while the composer still held the old root.
    // → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
    if let Some(expected) = expect_instance
        && let Some(refusal) = a_row_that_is_not_the_one_confirmed(expected, Some(row), id)
    {
        return Err(refusal);
    }

    let target = crate::send::SendTarget {
        instance: None,
        // This core runs ON the owning host, so the pane is always local to it.
        host: None,
        id: row.id.clone(),
        root: row.root.clone(),
        session: agent_manager::tmux::session_name(&row.id, &row.root),
        agent_loop: row.mode == agent_manager::registry::Mode::AgentLoop,
        // THE TIER IS IN THE SESSION'S OWN `config.json`, and passing `None` made this a constant
        // `false` — driving is opt-in, so `pmd_drives_row(_, None)` never says yes. The dashboard
        // reads the real dial; this surface told a caller "press Enter to open one" about a row
        // pmd was driving, and asked the pane the wrong question. Found by a repo-wide review.
        driven: row.enabled
            && agent_manager::daemon::pmd_drives_row(row.mode, Some(session_tier(&row.root, id))),
        in_chat: false,
        engine: row.engine,
    };
    // THE PANE DECIDES. A refusal here is usually RETRYABLE — a human may detach, a dialog may be
    // answered, a draft may be cleared.
    //
    // EXCEPT WHEN NOTHING WILL START THE AGENT, which `send::refusal_is_terminal` decides for
    // BOTH surfaces — from the probe, never from the refusal's wording.
    let probe = crate::send::probe(driver, &target);
    let nothing_will_start_it = !target.driven && (probe.pane_dead || probe.alive == Some(false));
    let receipt = match crate::send::send_decision(&target, &probe) {
        crate::send::SendPlan::Refuse(why) if nothing_will_start_it => {
            return Err(Refusal::Terminal(why));
        }
        crate::send::SendPlan::Refuse(why) => return Err(Refusal::Retryable(why)),
        crate::send::SendPlan::Send(receipt) => receipt,
    };
    crate::send::write_to_pane(driver, &target, text).map_err(|e| {
        let text = format!("{e:#}");
        if text.contains(agent_manager::tmux::SUBMIT_UNPROVEN) {
            Refusal::Terminal(text)
        } else {
            Refusal::Retryable(text)
        }
    })?;
    // The gate's own receipt is the words the dashboard shows; the CLI reports through `describe`
    // instead, so both surfaces still get one vocabulary.
    let _ = receipt;
    Ok(Done::Changed)
}

/// [`find_requests_dir`] for a caller that only skips or holds on `None`; anything that answers a
/// parent or deletes something asks that one.
pub(crate) fn parent_requests_dir(
    reg_path: &Path,
    reg: &Registry,
    row: &agent_manager::registry::ProjectEntry,
) -> Option<std::path::PathBuf> {
    find_requests_dir(reg_path, reg, row).unwrap_or_default()
}

/// The `spawn-requests/` that holds this row's request and receipt: its parent's, or the
/// scheduler's for a parentless row whose request or receipt is there. Derived from the registry
/// and its path alone so the dashboard and this core resolve it identically.
///
/// FAILS CLOSED. `Ok(None)` is "nobody to answer"; `Err` is "that could not be read", and is never
/// grounds to retire a row.
pub(crate) fn find_requests_dir(
    reg_path: &Path,
    reg: &Registry,
    row: &agent_manager::registry::ProjectEntry,
) -> Result<Option<std::path::PathBuf>, Refusal> {
    use agent_manager::spawn;
    let Some(parent) = row.spawned_by.as_deref() else {
        // EVIDENCE, not the missing parent: a hand-edited row lacks one too.
        let Some(launch) = row.launch.as_ref() else {
            return Ok(None);
        };
        let id = &launch.request_id;
        let dir = spawn::requests_dir(&agent_manager::scheduler::request_root(reg_path));
        let unreadable = |why: std::io::Error| {
            Refusal::Retryable(format!("{} could not be read ({why})", dir.display()))
        };
        // THE DIRECTORY FIRST: one that is missing or not a directory says nothing about its files.
        std::fs::read_dir(&dir).map_err(unreadable)?;
        for file in [spawn::receipt_path(&dir, id), spawn::request_path(&dir, id)] {
            match std::fs::symlink_metadata(file) {
                Ok(_) => return Ok(Some(dir)),
                Err(why) if why.kind() == std::io::ErrorKind::NotFound => {}
                Err(why) => return Err(unreadable(why)),
            }
        }
        return Ok(None);
    };
    let Some(entry) = reg.projects.iter().find(|p| p.id == parent) else {
        return Ok(None);
    };
    Ok(Some(spawn::requests_dir(
        &crate::seed::entry_state_paths(entry).state_dir(),
    )))
}

/// What [`create`] asks for: the spec, and how a Standard row is started on this host.
pub(crate) struct CreateRequest<'a> {
    pub(crate) reg_path: &'a Path,
    pub(crate) spec: &'a crate::create_core::CreateSpec,
    pub(crate) driver: &'a dyn agent_manager::tmux::Driver,
    pub(crate) pmtui_bin: &'a Path,
    /// Whether a pmd holds this registry's daemon lease. The CALLER's answer: a CLI starts one
    /// only when `--start-pmd` asks, and then after the row exists.
    pub(crate) pmd_ready: bool,
}

/// A row [`create`] registered, and what became of its agent.
pub(crate) struct CreatedSession {
    pub(crate) created: crate::create_core::Created,
    /// `None` on Autopilot, whose launch is pmd's.
    pub(crate) started: Option<crate::app::StandardStart>,
    pub(crate) pmd_ready: bool,
}

/// Create one session on THIS host: the directory must already exist here, because over ssh
/// there is nobody to ask before making one. Shares `create_core` with the dashboard's `n`.
pub(crate) fn create(req: CreateRequest<'_>) -> Result<CreatedSession, Refusal> {
    let dir = std::fs::canonicalize(&req.spec.dir).map_err(|e| {
        Refusal::Terminal(format!(
            "no usable directory {} on this host ({e}) — create it there first",
            req.spec.dir.display()
        ))
    })?;
    if !dir.is_dir() {
        return Err(Refusal::Terminal(format!(
            "{} is not a directory on this host",
            dir.display()
        )));
    }
    let created = crate::create_core::create(req.reg_path, req.spec, &dir)?;
    let started = (req.spec.tier == Tier::Standard).then(|| {
        let paths = agent_manager::state::ProjectPaths::for_session(&dir, &created.id);
        let deps = crate::launch::UndrivenLaunch {
            driver: req.driver,
            env: agent_manager::tmux::ManagedEnv {
                session_id: created.id.clone(),
                state_dir: paths.state_dir(),
                pmtui_bin: Some(req.pmtui_bin.to_path_buf()),
                registry: Some(req.reg_path.to_path_buf()),
            },
            claude_home: None,
            registry: req.reg_path,
        };
        crate::launch::start_undriven(
            &deps,
            &created.id,
            &dir,
            req.spec.engine,
            None,
            req.spec.worker_model.as_deref(),
            created.initial_prompt.as_deref(),
        )
    });
    Ok(CreatedSession {
        created,
        started,
        pmd_ready: req.pmd_ready,
    })
}

impl CreatedSession {
    /// The outcome line, shared by the CLI's `detail` and anything that reports it.
    pub(crate) fn describe(&self) -> String {
        let c = &self.created;
        let what = format!("created {} in {}", c.id, c.dir.display());
        match &self.started {
            Some(crate::app::StandardStart::Running) => format!("{what}; its agent is running"),
            Some(crate::app::StandardStart::RunningWithWarning(why)) => {
                format!("{what}; its agent is running, but {why}")
            }
            Some(crate::app::StandardStart::NotStarted(why)) => {
                // `r`, not Enter: on an enabled far row Enter attaches, and only a PAUSED one may be
                // told to press it. The initial Message is not replayed by a restart.
                format!(
                    "{what}; its agent did not start ({why}) — r restarts it, without the Message"
                )
            }
            None if self.pmd_ready => format!("{what}; pmd will start it"),
            None => format!("{what}; no pmd is running on this host, so nothing drives it yet"),
        }
    }
}

/// Whether the row under the lease is the one a confirmation was opened against.
///
/// THREE OF THE FOUR CASES, and the order is the rule. Row absence is asked FIRST, then whether the
/// CURRENT row carries a token, and only then whether the two differ — so two missing tokens can
/// never read as a replacement. The fourth case, a confirmation that captured no token against a row
/// that now has one, cannot be seen from here: a caller with nothing to compare passes `None`, which
/// is indistinguishable from "no guard asked for". The dashboard decides that one at `y`.
///
/// `expected` being `Some` IS the request for the guard. An unguarded `--remove` keeps its old
/// behaviour exactly, including falling through to reap the orphan pane of a row that is already
/// gone — a CLI invocation has no confirmation window to go stale in, which is the window this
/// guards.
///
/// TERMINAL, never retryable: the answer to a stale confirmation is a new confirmation, and asking
/// again under the same arguments gives the same answer. Each message states that this action
/// removed nothing, because the row the human is looking at did NOT change.
/// → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
fn a_row_that_is_not_the_one_confirmed(
    expected: &str,
    row: Option<&agent_manager::registry::ProjectEntry>,
    id: &str,
) -> Option<Refusal> {
    let Some(row) = row else {
        return Some(Refusal::Stale(format!(
            "{id} is no longer listed, so nothing was changed. Nothing was killed and nothing \
             was deleted."
        )));
    };
    let Some(current) = row.instance_id.as_deref() else {
        return Some(Refusal::Stale(format!(
            "{id} has no instance id, so nothing was changed. Complete the registry migration on \
             this host, then reopen the confirmation."
        )));
    };
    if current != expected {
        return Some(Refusal::Stale(format!(
            "{id} is not the session this was deciding about — its identity changed, so nothing \
             was changed. Review the session now at that name first."
        )));
    }
    None
}
