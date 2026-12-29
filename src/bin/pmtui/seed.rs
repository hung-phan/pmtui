//! Bringing a session into existence on disk: where its state lives
//! (`entry_state_paths`, which MUST match the daemon's), how its id is minted, and the
//! initial `config.json`/`control.json`/`brief.md` a create writes. Pure and file-only, so a
//! create is unit-tested without a TTY.

use crate::*;

/// The on-disk state paths pmtui reads/writes for a project. This MUST match the daemon's
/// `src/daemon/row.rs::entry_paths`, or pmtui renders the session Fresh and writes files the loop
/// never reads.
pub(crate) fn entry_state_paths(p: &ProjectEntry) -> ProjectPaths {
    ProjectPaths::for_session(&p.root, &p.id)
}

/// Keep only id-safe chars; fall back to a default if nothing survives.
pub(crate) fn sanitize_id(s: &str) -> String {
    let out: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let t = out.trim_matches('-').to_string();
    if t.is_empty() { "session".into() } else { t }
}

/// Atomically reserve a registry id with no preserved session history (`base`, `base-2`, …). Reusing
/// a closed row's id would make a new lifecycle inherit its ledger, marker, conversation and
/// checkpoint. `create_dir` is the cross-registry claim: two dashboards cannot both reserve one id.
pub(crate) fn reserve_unique_id(reg: &Registry, root: &Path, base: &str) -> Result<String> {
    let sessions_dir = root.join(state::STATE_DIR).join("sessions");
    std::fs::create_dir_all(&sessions_dir)
        .with_context(|| format!("create {}", sessions_dir.display()))?;
    let mut n = 1;
    loop {
        let candidate = if n == 1 {
            base.to_string()
        } else {
            format!("{base}-{n}")
        };
        n += 1;
        if reg.projects.iter().any(|project| project.id == candidate) {
            continue;
        }
        let state_dir = ProjectPaths::for_session(root, &candidate).state_dir();
        match std::fs::create_dir(&state_dir) {
            Ok(()) => return Ok(candidate),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => {
                return Err(error).with_context(|| format!("create {}", state_dir.display()));
            }
        }
    }
}

/// Write the initial per-session state: `config.json` (tier + decider settings), `control.json`
/// (human cadence and wake requests), `brief.md` (the goal). pmd creates `state.json` on its first
/// driven tick, preserving the single-writer ledger invariant.
#[allow(clippy::too_many_arguments)]
pub(crate) fn seed_agent_loop(
    paths: &ProjectPaths,
    tier: Tier,
    _engine: Engine,
    // Decider engine and model are AUTOPILOT-only inputs: the decider consult only runs on a row
    // pmd drives, so both are inert on Standard. `None` = the decider engine's own default.
    decider_engine: Engine,
    decider_model: Option<String>,
    brief: &str,
    // `None` = UNSET, which is what a Standard session gets: the cadence means nothing until
    // autopilot is on, and `job_engine` falls back to its own default.
    cadence_s: Option<u64>,
    _now: Epoch,
) -> Result<()> {
    std::fs::create_dir_all(paths.state_dir())
        .with_context(|| format!("create {}", paths.state_dir().display()))?;

    // config.json: the chosen tier + the standard harness defaults
    // (JobScheduler::tick requires a readable config).
    let cfg = Config {
        autonomy: tier,
        step_timeout_s: 1800,
        max_failures: 3,
        stuck_threshold: 3,
        coordinator_lease_s: 1860,
        decider_engine,
        decider_model,
        // A new session carries no appointment. `t` on its row is how one arrives, so creation and
        // scheduling stay separate decisions.
        schedule: None,
    };
    state::write_json_atomic(&paths.config(), &cfg)?;
    state::write_control(
        paths,
        &state::Control {
            human_cadence_s: cadence_s,
            wake_generation: 0,
        },
    )?;

    // brief.md: the goal, re-read by `JobScheduler::nudge` on EVERY heartbeat with
    // `read_to_string(..).unwrap_or_default()`. ATOMIC and not negotiable — a plain `fs::write`
    // truncates first, so a nudge inside that window silently loses the mandate for that wake.
    state::write_text_atomic(&paths.brief(), brief)
        .with_context(|| format!("write {}", paths.brief().display()))?;

    // pmd creates state.json on its first driven tick. pmtui never writes the ledger.
    Ok(())
}
