//! The `3 Scheduler` view's state, and the one writer of the schedules file.

use crate::*;
use agent_manager::schedule::{fmt_hhmm, parse_hhmm};
use agent_manager::scheduler::{ScheduleEntry, Schedules, schedules_path};

/// The `n` / `e` form. It IS a [`CreateForm`], so the folder row is the create form's own directory
/// completer: `dir` is the folder, `name` holds the time and `goal` the task.
#[derive(Clone, Debug)]
pub(crate) struct ScheduleForm {
    /// The entry being edited; `None` creates one.
    pub(crate) editing: Option<String>,
    /// WHAT THE FORM WAS OPENED WITH, so a save writes only the fields the human actually touched.
    ///
    /// Without it an edit wrote all three fields from a form that may be minutes old, so a second
    /// dashboard changing the time put the OLD task text back over the first one's change. Measured
    /// by `pmtui-codex` across two real `App` instances on one schedule file: "A saved a new task;
    /// B's time-only save restored the ORIGINAL task."
    /// → `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no session".
    opened_with: Option<ScheduleEntry>,
    pub(crate) form: CreateForm,
}

impl ScheduleForm {
    pub(crate) const FOLDER: usize = CreateForm::DIRECTORY;
    pub(crate) const TIME: usize = CreateForm::NAME;
    pub(crate) const TASK: usize = CreateForm::GOAL;

    fn new(entry: Option<&ScheduleEntry>) -> Self {
        let mut form = CreateForm::new();
        form.field = Self::FOLDER;
        if let Some(e) = entry {
            form.dir = Field::from(e.folder.display().to_string());
            form.name = Field::from(fmt_hhmm(e.at_sod));
            form.goal = Field::from(e.task.clone());
        }
        form.refresh_dir_completion();
        Self {
            editing: entry.map(|e| e.id.clone()),
            opened_with: entry.cloned(),
            form,
        }
    }

    /// Tab / Shift+Tab over the three rows, in the order they are drawn.
    pub(crate) fn step_field(&mut self, forward: bool) {
        const ORDER: [usize; 3] = [ScheduleForm::FOLDER, ScheduleForm::TIME, ScheduleForm::TASK];
        let at = ORDER
            .iter()
            .position(|f| *f == self.form.field)
            .unwrap_or(0);
        self.form.field = ORDER[(at + if forward { 1 } else { 2 }) % ORDER.len()];
    }
}

/// Everything the Scheduler view holds between frames.
#[derive(Debug, Default)]
pub(crate) struct ScheduleView {
    /// Cached in time order, so no frame reads the disk.
    // shortcut: reloaded on open and on every write here; poll it if a second writer ever appears.
    pub(crate) entries: Vec<ScheduleEntry>,
    /// Why the file could not be read. Drawn instead of an empty list that would be a lie.
    pub(crate) error: Option<String>,
    /// `$HOME` with its links resolved, as a saved folder is, so the list can write `~`.
    pub(crate) home: Option<PathBuf>,
    /// The selected entry BY ID, so a reload cannot move the cursor onto a neighbour.
    pub(crate) selected: Option<String>,
    pub(crate) form: Option<ScheduleForm>,
    /// The entry `d` is asking about.
    pub(crate) confirm: Option<String>,
}

impl ScheduleView {
    /// Where the selection is drawn. An id that left the list reads as the first row.
    pub(crate) fn selected_index(&self) -> usize {
        self.entries
            .iter()
            .position(|e| Some(&e.id) == self.selected.as_ref())
            .unwrap_or(0)
    }

    pub(crate) fn selected_entry(&self) -> Option<&ScheduleEntry> {
        self.entries.get(self.selected_index())
    }
}

/// Read the schedules; an absent file is no entries.
pub(crate) fn load_schedules(registry: &Path) -> Result<Schedules> {
    agent_manager::state::read_json_or(&schedules_path(registry), Schedules::default())
}

/// The one read-modify-write of the schedules file, with [`Registry::update`]'s discipline: a held
/// lease refuses, an unlockable filesystem proceeds, and a corrupt file is never overwritten.
pub(crate) fn update_schedules(registry: &Path, f: impl FnOnce(&mut Schedules)) -> Result<()> {
    let path = schedules_path(registry);
    let _lease = match lease::acquire_with_retry(
        &lease::write_lock_path(&path),
        100,
        Duration::from_millis(20),
    ) {
        Ok(Some(held)) => held,
        Ok(None) => anyhow::bail!("another process is writing {}", path.display()),
        // FAILS CLOSED. This used to proceed with NO lock, which is the one outcome that loses
        // another dashboard's edit silently. An unopenable lock is not permission.
        Err(error) => anyhow::bail!("could not lock {}: {error}", path.display()),
    };
    let mut schedules = load_schedules(registry)?;
    f(&mut schedules);
    agent_manager::state::write_json_atomic(&path, &schedules)
}

/// `~` and `~/…`, which `canonicalize` does not know.
/// `~` and `~/…`, which `canonicalize` does not know.
///
/// SHARED WITH `pmtui schedule`, deliberately: a folder typed into `3` and the same folder sent to
/// the CLI must resolve alike, and two copies of this rule is how they would drift.
pub(crate) fn expand_home(raw: &str) -> PathBuf {
    let rest = match raw {
        "~" => Some(""),
        _ => raw.strip_prefix("~/"),
    };
    match (rest, std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => PathBuf::from(raw),
    }
}

impl App {
    pub(crate) fn open_schedule(&mut self) {
        self.board_detail_open = false;
        self.mode = UiMode::Schedule;
        self.schedule.form = None;
        self.schedule.confirm = None;
        self.reload_schedules();
    }

    fn reload_schedules(&mut self) {
        self.schedule.home =
            std::env::var_os("HOME").and_then(|home| std::fs::canonicalize(home).ok());
        match load_schedules(&self.registry_path) {
            Ok(mut schedules) => {
                schedules
                    .entries
                    .sort_by(|a, b| (a.at_sod, &a.id).cmp(&(b.at_sod, &b.id)));
                self.schedule.entries = schedules.entries;
                self.schedule.error = None;
            }
            Err(error) => {
                self.schedule.entries.clear();
                self.schedule.error = Some(format!("could not read schedules: {error:#}"));
            }
        }
        self.schedule.selected = self.schedule.selected_entry().map(|e| e.id.clone());
    }

    /// Write, then show what the file now holds. Returns whether the write happened.
    fn write_schedules(&mut self, f: impl FnOnce(&mut Schedules)) -> bool {
        let written = update_schedules(&self.registry_path, f);
        if let Err(error) = &written {
            self.status = format!("could not save schedules: {error:#}");
        }
        self.reload_schedules();
        // SAVING A TASK STARTS pmd, because pmd is the only thing that fires one. Without this the
        // first task a human writes waits for the NEXT dashboard, and a human who writes one and
        // walks away gets nothing at all today. Silent: `ensure_daemon` is idempotent, and the
        // header already reports `pmd UP` or `pmd DOWN`, so a status line here would only compete
        // with the caller's own.
        // → `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no
        // session".
        if written.is_ok() && self.schedule.entries.iter().any(|entry| entry.enabled) {
            let _ = self.ensure_daemon();
        }
        written.is_ok()
    }

    pub(crate) fn schedule_move(&mut self, delta: isize) {
        let last = self.schedule.entries.len().saturating_sub(1);
        let next = self
            .schedule
            .selected_index()
            .saturating_add_signed(delta)
            .min(last);
        self.schedule.selected = self.schedule.entries.get(next).map(|e| e.id.clone());
    }

    pub(crate) fn begin_schedule_create(&mut self) {
        self.schedule.form = Some(ScheduleForm::new(None));
    }

    pub(crate) fn begin_schedule_edit(&mut self) {
        if let Some(entry) = self.schedule.selected_entry() {
            self.schedule.form = Some(ScheduleForm::new(Some(entry)));
        }
    }

    /// Validate and save the open form. A refusal keeps the form up with what was typed.
    pub(crate) fn submit_schedule(&mut self) {
        let Some(open) = &self.schedule.form else {
            return;
        };
        let refuse = |why: String| format!("could not save: {why}");
        let raw = open.form.dir.trim();
        if raw.is_empty() {
            self.status = refuse("name a folder".into());
            return;
        }
        let at_sod = match parse_hhmm(&open.form.name) {
            Ok(at_sod) => at_sod,
            Err(why) => {
                self.status = refuse(why);
                return;
            }
        };
        let task = open.form.goal.trim().to_string();
        if task.is_empty() {
            self.status = refuse("describe the task".into());
            return;
        }
        let folder = match std::fs::canonicalize(expand_home(raw)) {
            Ok(folder) if folder.is_dir() => folder,
            _ => {
                self.status = refuse(format!("{raw} is not a folder"));
                return;
            }
        };
        let editing = open.editing.clone();
        let base = open.opened_with.clone();
        let id = editing.clone().unwrap_or_else(|| {
            let now = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
            format!("sched-{:x}", now.as_nanos())
        });
        let mut gone = false;
        let written = self.write_schedules(|schedules| {
            match schedules.entries.iter_mut().find(|e| e.id == id) {
                // FIELD BY FIELD, against what the form was opened with. Assigning all three
                // would put a stale value back over another dashboard's change to a field this
                // human never touched.
                Some(e) => {
                    if base.as_ref().is_none_or(|b| b.folder != folder) {
                        e.folder = folder;
                    }
                    if base.as_ref().is_none_or(|b| b.at_sod != at_sod) {
                        e.at_sod = at_sod;
                    }
                    if base.as_ref().is_none_or(|b| b.task != task) {
                        e.task = task;
                    }
                }
                None if editing.is_none() => schedules.entries.push(ScheduleEntry {
                    id: id.clone(),
                    folder,
                    at_sod,
                    task,
                    enabled: true,
                }),
                None => gone = true,
            }
        });
        if !written {
            return;
        }
        self.schedule.form = None;
        if gone {
            self.status = "could not save: that task was deleted".into();
            return;
        }
        self.schedule.selected = Some(id);
        self.status = format!("scheduled daily at {}", fmt_hhmm(at_sod));
    }

    pub(crate) fn begin_schedule_delete(&mut self) {
        self.schedule.confirm = self.schedule.selected_entry().map(|e| e.id.clone());
    }

    pub(crate) fn confirm_schedule_delete(&mut self) {
        let Some(id) = self.schedule.confirm.take() else {
            return;
        };
        // The neighbour the cursor lands on, chosen before the row leaves.
        let entries = &self.schedule.entries;
        let next = entries.iter().position(|e| e.id == id).and_then(|at| {
            entries
                .get(at + 1)
                .or_else(|| entries.get(at.checked_sub(1)?))
                .map(|e| e.id.clone())
        });
        self.schedule.selected = next;
        if self.write_schedules(|s| s.entries.retain(|e| e.id != id)) {
            self.status = "scheduled task deleted".into();
        }
    }

    pub(crate) fn cancel_schedule_delete(&mut self) {
        self.schedule.confirm = None;
        self.status = "removal cancelled".into();
    }

    pub(crate) fn toggle_schedule(&mut self) {
        let Some(id) = self.schedule.selected_entry().map(|e| e.id.clone()) else {
            return;
        };
        let mut now_on = None;
        let written = self.write_schedules(|s| {
            if let Some(e) = s.entries.iter_mut().find(|e| e.id == id) {
                e.enabled = !e.enabled;
                now_on = Some(e.enabled);
            }
        });
        if written && let Some(on) = now_on {
            self.status = format!("scheduled task {}", if on { "on" } else { "off" });
        }
    }
}
