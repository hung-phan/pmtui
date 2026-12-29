//! The `3 Scheduler` view: one line per session, saying when its daily task runs.

use crate::*;
use agent_manager::clock::{local_day_index, local_utc_offset_secs};
use agent_manager::schedule::{Due, due, fmt_hhmm};

const NAME_COLS: usize = 20;
const TIME_COLS: usize = 7;
const STATE_COLS: usize = 20;

/// What the state column says, and its colour.
pub(crate) fn schedule_state(v: &ProjectView, now: Epoch, offset_secs: i64) -> (String, Color) {
    let quiet = agent_manager::theme::muted();
    let wants = agent_manager::theme::soft();
    if v.host.is_some() {
        return ("remote".into(), quiet);
    }
    // A job takes no appointment, and `m` refuses it, so it must not be told to press `m`.
    if v.job {
        return ("\u{2014}".into(), quiet);
    }
    if v.spawn_staged {
        return ("starting\u{2026}".into(), quiet);
    }
    // pmd never drives a disabled row, so no appointment on it fires.
    if !v.enabled {
        return ("paused".into(), quiet);
    }
    if !daemon::pmd_drives_row(v.mode, v.tier) {
        return ("needs Autopilot (m)".into(), wants);
    }
    let Some(s) = &v.schedule else {
        return ("\u{2014}".into(), quiet);
    };
    // The stamp means pmd spent the day, not that a task ran: a missed or failed one is stamped too.
    // shortcut: store the outcome in the ledger to tell them apart.
    //
    // THE SAME RELATION `due` USES, and `==` was measured wrong here. `pmtui-codex` set the stamp to
    // day 2 and the clock to day 1 at 08:00 with a 09:00 appointment: this read "next 09:00" while
    // `due` returned `Idle` and would keep returning it, so the view promised a run that is
    // suppressed. A spent day is a HIGH-WATER MARK on both sides or on neither.
    // → `docs/decisions.md`, "a spent day is a high-water mark, and Autopilot is read at the stamp".
    if v.schedule_fired_day
        .is_some_and(|fired| local_day_index(now, offset_secs) <= fired)
    {
        ("day processed".into(), quiet)
    } else if due(s.at_sod, v.schedule_fired_day, now, offset_secs) == Due::Missed {
        ("missed today".into(), wants)
    } else {
        (format!("next {}", fmt_hhmm(s.at_sod)), quiet)
    }
}

pub(crate) fn render_schedule(f: &mut Frame, app: &App, area: Rect) {
    if area.width < MIN_W || area.height < MIN_H {
        render_too_small(f, area);
        return;
    }
    let [status, body, keybar] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);
    render_status_bar(f, app, status);
    render_rows(f, app, body);
    if let UiMode::Scheduling { key, input } = &app.mode {
        render_one_line_field(
            f,
            area,
            &format!(
                "Schedule \u{b7} {}",
                overlay_title(
                    &app.shown_name(key.0.as_deref(), &key.1),
                    key.0.as_deref(),
                    24
                )
            ),
            "enter save \u{b7} empty removes \u{b7} esc cancel",
            "HH:MM task, for example 09:00 triage the queue",
            "runs daily while pmd is up and the row is on Autopilot",
            input,
        );
    }
    render_keybar(f, app, keybar);
}

fn render_rows(f: &mut Frame, app: &App, area: Rect) {
    let block = Block::bordered()
        .border_style(attention::rule())
        .title(" SCHEDULER ")
        .title_style(attention::pane_title())
        .padding(Padding::horizontal(1));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let [head, list] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(inner);
    // Two columns for the cursor, which the header steps over too.
    let task_cols = usize::from(inner.width).saturating_sub(2 + NAME_COLS + TIME_COLS + STATE_COLS);
    let header = format!(
        "  {}{}{}State",
        pad_cols("Session", NAME_COLS),
        pad_cols("Time", TIME_COLS),
        pad_cols("Task", task_cols)
    );
    f.render_widget(
        Paragraph::new(Line::styled(header, attention::pane_title())),
        head,
    );
    if app.projects.is_empty() {
        f.render_widget(
            Paragraph::new(Line::styled(" no sessions", attention::text_dim())),
            list,
        );
        return;
    }
    let (now, offset) = (SystemClock.now(), local_utc_offset_secs());
    let items: Vec<ListItem> = app
        .projects
        .iter()
        .enumerate()
        .map(|(index, v)| {
            // The host is never the part that gets cut.
            let chip = v
                .host
                .as_deref()
                .map_or_else(String::new, |h| host_chip(h, NAME_COLS / 2));
            let name_cols = NAME_COLS - 1 - text_cols(&chip);
            let name = format!("{}{chip}", truncate(v.label(), name_cols));
            let (time, task) = v.schedule.as_ref().map_or_else(
                || ("\u{2014}".to_string(), String::new()),
                |s| {
                    let first = s.task.lines().next().unwrap_or_default();
                    (fmt_hhmm(s.at_sod), advise::sanitize_control_bytes(first))
                },
            );
            let (state, color) = schedule_state(v, now, offset);
            let cursor = if index == app.selected { CURSOR } else { "  " };
            let text = Style::default().fg(attention::text());
            ListItem::new(Line::from(vec![
                Span::styled(
                    cursor,
                    Style::default()
                        .fg(agent_manager::theme::accent())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(pad_cols(&name, NAME_COLS), text),
                Span::styled(pad_cols(&time, TIME_COLS), text),
                Span::styled(
                    pad_cols(&truncate(&task, task_cols.saturating_sub(1)), task_cols),
                    text,
                ),
                Span::styled(state, Style::default().fg(color)),
            ]))
        })
        .collect();
    // The list scrolls to keep the selection on screen.
    let mut selected = ListState::default().with_selected(Some(app.selected));
    f.render_stateful_widget(List::new(items), list, &mut selected);
}
