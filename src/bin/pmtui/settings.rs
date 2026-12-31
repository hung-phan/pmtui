//! The dashboard's own preferences: `pmtui.json`, beside the registry it belongs to.
//!
//! Beside the REGISTRY rather than at a fixed path, so a scratch `--registry` under `/tmp` gets its
//! own preferences and cannot rewrite the human's. Per-human, unlike the per-session `config.json`.

use std::path::{Path, PathBuf};

use agent_manager::state;
use anyhow::Result;
use serde::{Deserialize, Serialize};

/// The preferences file's name inside the dashboard's own directory.
const SETTINGS_FILE: &str = "pmtui.json";

/// Where the preferences live for the dashboard that owns `registry`.
pub(crate) fn settings_path(registry: &Path) -> PathBuf {
    match registry.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.join(SETTINGS_FILE),
        _ => PathBuf::from(SETTINGS_FILE),
    }
}

/// What the dashboard remembers between runs.
///
/// `#[serde(default)]` on the struct so a file written by an older or newer pmtui still parses: a
/// preferences file that failed to load would take the whole dashboard's look with it, and the right
/// answer to "this file is missing a field I know" is to keep the fields it does have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    /// The opaline theme id, e.g. `catppuccin-mocha`.
    pub(crate) theme: String,
    /// Other dashboards to show sessions from, read over ssh.
    ///
    /// HAND-EDITED, and deliberately not a Settings row: a `SettingKind` is one value plus one
    /// `Gesture`, and a host is four fields of free text. An editor for it would be a form, which
    /// is a whole surface to earn — whereas the ssh target itself belongs in `~/.ssh/config`
    /// anyway, where `ControlPersist` and the port and the user already live. Empty by default,
    /// so a local-only dashboard starts no threads and opens no connections.
    pub(crate) hosts: Vec<agent_manager::remote::RemoteHost>,
    /// The zone this dashboard reads and writes scheduled times in, as seconds EAST OF UTC.
    ///
    /// `None` reads the system, which is what every dashboard did before there was a setting, and
    /// is the right answer for a laptop that stays in one place. Set it when the machine's clock is
    /// not the zone you think in — a devbox kept on UTC that you drive from elsewhere.
    ///
    /// It changes what a time MEANS when you type one and how one is DRAWN. It does not change when
    /// anything fires: each entry carries the offset it was written with.
    /// → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tz_offset_secs: Option<i64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: agent_manager::theme::DEFAULT_THEME.to_string(),
            hosts: Vec::new(),
            tz_offset_secs: None,
        }
    }
}

/// Read the preferences at `path`, defaulting when the file is absent.
///
/// A file that is PRESENT but unparseable is an error rather than a silent default: it is a file the
/// human (or a previous pmtui) wrote, and quietly ignoring it would look like the setting had been
/// forgotten.
pub(crate) fn load(path: &Path) -> Result<Settings> {
    state::read_json_or(path, Settings::default())
}

/// Replace the preferences at `path` atomically.
pub(crate) fn save(path: &Path, settings: &Settings) -> Result<()> {
    state::write_json_atomic(path, settings)
}

/// One thing the Settings view can change.
///
/// A TABLE of settings, each with a dropdown. Adding one is a variant here plus one arm in
/// `App::setting_row` and one in `App::commit_setting`; neither the renderer nor the key handler grows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingKind {
    /// The dashboard's colours.
    Theme,
    /// The version this dashboard runs, and whether a newer release exists.
    ///
    /// The ODD ONE OUT: its gesture runs ACTIONS rather than storing a value, so nothing lands in
    /// `pmtui.json` — an action written there would run at every start.
    Updates,
    /// The pmtui on every CONFIGURED REMOTE HOST, and one keypress to bring them all current.
    ///
    /// `Act`, not `Pick`, for the reason the gesture exists: there is nothing to choose between.
    /// Updating one host and not another is how a fleet ends up with two versions of a wire
    /// contract, which is the failure this row exists to prevent — the remote lifecycle verbs
    /// only exist on a new enough build, so a half-updated fleet is a dashboard where the same
    /// key works on one host and not the next.
    ///
    /// NO MODAL CONFIRM, deliberately: it runs an installer on other machines, and what it gets
    /// instead is the REAL TERMINAL (every host's output on screen, `Ctrl+C` stops it) plus
    /// `--if-newer`, which makes an already-current host a no-op.
    RemoteUpdates,
    /// The remote hosts whose sessions appear in this dashboard.
    ///
    /// `Act` opens a one-line field to add one. REMOVING is still a `pmtui.json` edit.
    Hosts,
    /// The zone this dashboard reads and writes scheduled times in.
    ///
    /// TWO CHOICES, NOT A WORLD LIST. The question this answers is "is my clock the one my times
    /// mean", and a dashboard driving a devbox kept on UTC is the case that makes it a question at
    /// all. Offering 38 UTC offsets would be a timezone picker nobody asked for; an unusual zone is
    /// an explicit number in `pmtui.json`, exactly as `hosts` is a hand-edited list.
    /// → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
    Timezone,
}

/// What `Enter` on a settings row does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gesture {
    /// Open the row's list of values and commit the one the cursor lands on. Two presses, with the
    /// list on screen for the second, because picking a value is a choice.
    Pick,
    /// Do the one thing the row's state says is next. ONE press, because there is nothing to choose
    /// between: a list of one option is ceremony, and the row's third column already says what will
    /// happen.
    Act,
}

impl SettingKind {
    /// Whether `Enter` on this row opens a list or acts.
    pub(crate) fn gesture(self) -> Gesture {
        match self {
            Self::Theme | Self::Timezone => Gesture::Pick,
            Self::Updates | Self::RemoteUpdates | Self::Hosts => Gesture::Act,
        }
    }

    /// Every setting, in the order the view lists them.
    ///
    /// APPEND, never insert: the Settings cursor is an INDEX into this array, and several tests
    /// (and a human's muscle memory) reach a row by pressing Down a fixed number of times.
    /// Putting `Hosts` second shifted `Updates` and broke five of them. It also reads better
    /// here, next to `Host updates`, which is the row it feeds.
    pub(crate) const ALL: [Self; 5] = [
        Self::Theme,
        Self::Updates,
        Self::RemoteUpdates,
        Self::Hosts,
        Self::Timezone,
    ];

    /// The setting's name — the row's first column.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Theme => "Theme",
            Self::Updates => "Updates",
            Self::RemoteUpdates => "Host updates",
            Self::Hosts => "Remote hosts",
            Self::Timezone => "Time zone",
        }
    }

    /// What it governs, in one dim phrase after the value, so a table of settings reads without help.
    pub(crate) fn summary(self) -> &'static str {
        match self {
            Self::Theme => "every colour the dashboard draws",
            Self::Updates => "the version this dashboard runs",
            Self::RemoteUpdates => "the pmtui every remote host runs",
            Self::Hosts => "sessions from other machines",
            Self::Timezone => "the clock scheduled times use",
        }
    }
}

/// A UTC offset as `+07:00` / `-05:30` / `+00:00`, for a label a person reads.
///
/// Its own function because the Settings row and any status line that names a zone must spell it
/// the same way; two spellings of one offset read as two zones.
/// → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
pub(crate) fn fmt_utc_offset(secs: i64) -> String {
    let sign = if secs < 0 { '-' } else { '+' };
    let abs = secs.abs();
    format!("{sign}{:02}:{:02}", abs / 3_600, (abs % 3_600) / 60)
}

/// One choice inside a setting's dropdown: what it is called, an optional dim note, and the value it
/// commits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SettingOption {
    /// The name, which is all a dropdown row needs.
    pub(crate) label: String,
    /// A dim suffix for a fact the name does not carry — a theme's `dark`/`light`.
    pub(crate) note: String,
    /// What gets written when this row is chosen.
    pub(crate) value: String,
}

/// One row of the Settings view, resolved for the frame that draws it.
///
/// No `kind`: every caller already has one (it asked for this row by kind), and a copy on the row is
/// a second source of truth for the same fact.
pub(crate) struct SettingRow {
    /// The value in force, as a human reads it.
    pub(crate) value: String,
    /// Which option is in force, or `None` when the stored value is not one this build offers.
    pub(crate) current: Option<usize>,
    pub(crate) options: Vec<SettingOption>,
}
