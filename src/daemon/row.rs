//! What pmd reads about one registry row before it drives that row: where the
//! row's state lives on disk, the autonomy tier recorded there — and, from the mode
//! plus that tier, whether pmd drives the row at all.
//!
//! One unit because all three are pure reads of a [`ProjectEntry`] plus the disk:
//! each answers one question and changes nothing, which is what keeps the
//! drive-or-skip decision directly testable apart from the sweep that asks it.

use crate::registry::{Mode, ProjectEntry};
use crate::state::{self, Config, ProjectPaths, Tier};

/// Whether `pmd` should DRIVE this row this sweep — the TIER half of the enablement decision.
/// Driving is OPT-IN: only an explicit `Autopilot` drives, so a missing or unreadable config
/// (`None`) means DON'T. Kept pure, so the decision is directly testable. The cost is silence,
/// which [`Daemon`](super::Daemon)'s reconcile pays by warning once per id it skips for an
/// unreadable tier.
pub fn pmd_drives_row(mode: Mode, tier: Option<Tier>) -> bool {
    match mode {
        Mode::AgentLoop => tier == Some(Tier::Autopilot),
    }
}

/// The autonomy tier on disk for `p`, read through the same per-session path pmtui's `m`
/// (`cycle_tier`) WRITES. `None` only when the config is absent or malformed, since
/// `Config::autonomy` is defaulted. Re-read EVERY sweep so an `m` flip needs no daemon restart.
pub(super) fn entry_tier(p: &ProjectEntry) -> Option<Tier> {
    state::read_json::<Config>(&entry_paths(p).config())
        .ok()
        .map(|c| c.autonomy)
}

/// The state paths a runner drives through. An agent-loop session re-bases under
/// `.project-state/sessions/<id>/` (so two sessions can share a folder, each with
/// its own ledger, driver.json and lease).
pub(super) fn entry_paths(p: &ProjectEntry) -> ProjectPaths {
    ProjectPaths::for_session(&p.root, &p.id)
}

/// Whether this registry row still requires a resident pmd process.
///
/// `tier` is the current sweep's single config read. `last_known_tier` is used only when that read
/// fails: a row previously observed on Autopilot remains a pmd responsibility while its config
/// recovers if its runner is already waiting for a human, but the drive path still receives `None`
/// and therefore cannot type. A known Standard tier remains off, and a new row with no trustworthy
/// tier fails closed.
pub(super) fn entry_needs_pmd(
    p: &ProjectEntry,
    tier: Option<Tier>,
    last_known_tier: Option<Tier>,
    waiting_for_human: bool,
) -> bool {
    p.enabled
        && (pmd_drives_row(p.mode, tier)
            || (tier.is_none() && waiting_for_human && pmd_drives_row(p.mode, last_known_tier)))
}
