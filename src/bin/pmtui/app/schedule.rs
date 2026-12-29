//! `3` and `t`: the Scheduler view and the one field that creates or removes an appointment.
//! pmtui only writes the intent (`config.json`); pmd fires it and owns the fired-day latch.

use crate::*;
use agent_manager::schedule::{fmt_hhmm, parse_hhmm};
use agent_manager::state::Schedule;

impl App {
    pub(crate) fn open_schedule(&mut self) {
        self.board_detail_open = false;
        self.mode = UiMode::Schedule;
    }

    pub(crate) fn begin_schedule(&mut self) {
        let Some(v) = self.selected_view() else {
            self.status = "t schedules a session's daily task (nothing is selected)".into();
            return;
        };
        // Same order as `begin_send`: a far job is a job first.
        if v.job {
            self.status = super::forking::job_refusal(&v.id);
            return;
        }
        let (id, current) = (v.id.clone(), v.schedule.clone());
        if let Some(host) = v.host.clone() {
            self.status = format!(
                "{}{}: run pmtui on that machine to schedule it",
                self.shown_name(Some(&host), &id),
                host_chip(&host, OVERLAY_HOST_COLS)
            );
            return;
        }
        let reg = Registry::load(&self.registry_path).unwrap_or_default();
        let Some(entry) = reg.projects.iter().find(|p| p.id == id) else {
            self.status = format!("{id} is gone from the list");
            self.refresh();
            return;
        };
        if self.refuse_unstartable(entry) {
            return;
        }
        let input = current.map_or_else(Field::default, |s| {
            let line = format!("{} {}", fmt_hhmm(s.at_sod), s.task);
            Field::from(advise::sanitize_control_bytes(&line))
        });
        self.mode = UiMode::Scheduling {
            key: (None, id),
            input,
        };
    }

    /// A refusal leaves the field open with its text.
    pub(crate) fn submit_schedule(&mut self) {
        let UiMode::Scheduling { key, input } = &self.mode else {
            return;
        };
        let (key, text) = (key.clone(), input.as_str().trim().to_string());
        let (None, id) = key else {
            // `begin_schedule` never builds this; a by-id write here would hit a local namesake.
            self.status = "a remote row is scheduled on its own machine".into();
            return;
        };
        let schedule = if text.is_empty() {
            None
        } else {
            let (time, task) = text.split_once(' ').unwrap_or((&text, ""));
            let at_sod = match parse_hhmm(time) {
                Ok(at_sod) => at_sod,
                Err(error) => {
                    self.status = error;
                    return;
                }
            };
            let task = task.trim().to_string();
            if task.is_empty() {
                self.status = "add the task after the time: HH:MM task".into();
                return;
            }
            Some(Schedule { at_sod, task })
        };
        let name = self.shown_name(None, &id);
        let reg = Registry::load(&self.registry_path).unwrap_or_default();
        let Some(entry) = reg.projects.iter().find(|p| p.id == id) else {
            self.status = format!("{name} is gone from the list — nothing scheduled");
            self.mode = UiMode::Schedule;
            self.refresh();
            return;
        };
        let path = entry_state_paths(entry).config();
        let mut cfg = match state::read_json::<Config>(&path) {
            Ok(cfg) => cfg,
            Err(e) => {
                self.status = format!("{name}: config unreadable ({e}) — nothing scheduled");
                return;
            }
        };
        let done = match &schedule {
            Some(s) => format!("{name}: scheduled daily at {}", fmt_hhmm(s.at_sod)),
            None => format!("{name}: schedule removed"),
        };
        cfg.schedule = schedule;
        if let Err(e) = state::write_json_atomic(&path, &cfg) {
            self.status = format!("{name}: could not save the schedule: {e}");
            return;
        }
        self.status = done;
        self.mode = UiMode::Schedule;
        self.refresh();
    }
}
