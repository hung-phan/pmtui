//! The `3 Scheduler` view: the daily tasks, and the form and confirmation over them.

use crate::app::schedule::{ScheduleForm, ScheduleView};
use crate::*;
use agent_manager::schedule::fmt_hhmm;
use agent_manager::scheduler::ScheduleEntry;

/// Below this many columns inside the frame the folder shows its last component only.
const FULL_FOLDER_W: usize = 70;
/// `TIME`, `ON` and the gaps between the four columns.
const FIXED_W: usize = 5 + 2 + 3 + 2 + 2;
/// The `▸ ` gutter.
const GUTTER_W: usize = 2;
/// Form rows reserved for directory candidates, so picking one never resizes the card.
const DIR_ROWS: usize = 4;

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
    let view = &app.schedule;
    let block = Block::bordered()
        .border_style(attention::rule())
        .title(" SCHEDULER · daily ")
        .title_style(attention::pane_title());
    let inner = block.inner(body);
    f.render_widget(block, body);
    if let Some(error) = &view.error {
        let style = Style::default().fg(agent_manager::theme::hard());
        f.render_widget(
            Paragraph::new(Line::styled(error.clone(), style)).wrap(Wrap { trim: true }),
            inner,
        );
    } else if view.entries.is_empty() {
        render_empty(f, inner);
    } else {
        render_list(f, view, inner);
    }
    if let Some(open) = &view.form {
        render_form(f, area, open);
    } else if let Some(entry) = view
        .confirm
        .as_ref()
        .and_then(|id| view.entries.iter().find(|e| &e.id == id))
    {
        render_delete_confirm(f, area, view, entry);
    }
    // A view tab under an overlay would type its digit into the form, or cancel the confirmation.
    if view.form.is_some() || view.confirm.is_some() {
        app.top_hits.borrow_mut().clear();
    }
    render_keybar(f, app, keybar);
}

fn render_empty(f: &mut Frame, area: Rect) {
    let [middle] = Layout::vertical([Constraint::Length(2)])
        .flex(Flex::Center)
        .areas(area);
    let empty = vec![
        Line::styled("no scheduled tasks", Style::default().fg(attention::text())),
        Line::styled("press n to add one", attention::text_dim()),
    ];
    f.render_widget(Paragraph::new(empty).centered(), middle);
}

/// `folder` as the list names it: `~` for home, or the last component where columns are short.
fn folder_label(folder: &Path, home: Option<&Path>, full: bool) -> String {
    if !full && let Some(name) = folder.file_name() {
        return name.to_string_lossy().into_owned();
    }
    match home.and_then(|home| folder.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => folder.display().to_string(),
    }
}

fn render_list(f: &mut Frame, view: &ScheduleView, area: Rect) {
    let [head, rows] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas::<2>(area);
    let width = usize::from(area.width);
    let labels: Vec<String> = view
        .entries
        .iter()
        .map(|e| folder_label(&e.folder, view.home.as_deref(), width >= FULL_FOLDER_W))
        .collect();
    let space = width.saturating_sub(GUTTER_W + FIXED_W + 1);
    // The folder takes what it needs up to two fifths; the task gets the rest.
    let widest = labels.iter().map(|l| text_cols(l)).max().unwrap_or(0);
    let folder_w = widest.max("FOLDER".len()).min(space * 2 / 5);
    let task_w = space - folder_w;
    let columns = |time: &str, on: &str, task: &str, folder: &str| {
        format!(
            "{time:<5}  {on:<3}  {}  {}",
            pad_cols(task, task_w),
            truncate_left(folder, folder_w)
        )
    };
    let header = format!(
        "{}{}",
        " ".repeat(GUTTER_W),
        columns("TIME", "ON", "TASK", "FOLDER")
    );
    f.render_widget(
        Paragraph::new(Line::styled(header, attention::text_dim())),
        head,
    );
    let items: Vec<ListItem> = view
        .entries
        .iter()
        .zip(&labels)
        .map(|(e, folder)| {
            let style = if e.enabled {
                Style::default().fg(attention::text())
            } else {
                attention::text_dim()
            };
            let text = columns(
                &fmt_hhmm(e.at_sod),
                if e.enabled { "on" } else { "off" },
                // One row per entry, whatever a hand-edited file holds.
                &e.task.replace('\n', " "),
                folder,
            );
            ListItem::new(Line::styled(text, style))
        })
        .collect();
    let mut state = ListState::default().with_selected(Some(view.selected_index()));
    let list = List::new(items)
        .highlight_symbol("\u{25b8} ")
        .highlight_style(attention::selection());
    f.render_stateful_widget(list, rows, &mut state);
}

/// One labelled text row of the form, with the caret (and the folder's ghost) when focused.
fn form_row(
    open: &ScheduleForm,
    idx: usize,
    label: &str,
    field: &Field,
    cols: usize,
) -> Line<'static> {
    let focused = open.form.field == idx;
    let mut spans = vec![
        Span::raw(if focused { "> " } else { "  " }),
        Span::styled(format!("{label:<8}"), attention::text_dim()),
    ];
    if !focused {
        spans.push(Span::raw(if idx == ScheduleForm::FOLDER {
            truncate_left(field.as_str(), cols)
        } else {
            truncate(field.as_str(), cols)
        }));
        if idx == ScheduleForm::TIME && field.as_str().is_empty() {
            spans.push(Span::styled("HH:MM", attention::text_dim()));
        }
        return Line::from(spans);
    }
    let style = Style::default()
        .fg(agent_manager::theme::soft())
        .add_modifier(Modifier::BOLD);
    let view = field.caret_view(cols);
    let ghost = open.form.dir_ghost();
    let room = cols.saturating_sub(text_cols(&view.left));
    spans.push(Span::styled(view.left, style));
    let caret = style.add_modifier(Modifier::REVERSED);
    if let Some(ghost) = ghost {
        // The caret sits on the suggestion's first character, and the rest is dim.
        let ghost = truncate(ghost, room);
        let mut chars = ghost.chars();
        spans.push(Span::styled(chars.next().unwrap_or('_').to_string(), caret));
        spans.push(Span::styled(
            chars.collect::<String>(),
            attention::text_dim(),
        ));
    } else if view.at.is_empty() {
        spans.push(Span::styled("_", style));
        if idx == ScheduleForm::TIME && field.as_str().is_empty() {
            spans.push(Span::styled(" HH:MM", attention::text_dim()));
        }
    } else {
        spans.push(Span::styled(view.at, caret));
        spans.push(Span::styled(view.right, style));
    }
    Line::from(spans)
}

fn render_form(f: &mut Frame, area: Rect, open: &ScheduleForm) {
    let title = if open.editing.is_some() {
        "Edit scheduled task"
    } else {
        "New scheduled task"
    };
    let hint = if open.form.dir_pick().is_some() {
        "\u{2191}\u{2193} pick \u{b7} enter take \u{b7} esc back \u{b7} tab field"
    } else if open.form.field == ScheduleForm::FOLDER {
        "\u{2191}\u{2193} pick \u{b7} \u{2192} complete \u{b7} tab field \u{b7} enter save \u{b7} esc cancel"
    } else {
        "tab field \u{b7} enter save \u{b7} esc cancel"
    };
    let inner = draw_overlay_frame(
        f,
        area,
        72,
        overlay_h(3 + DIR_ROWS),
        title,
        agent_manager::theme::accent(),
        hint,
    );
    // Marker and label, and one column for the caret past the text.
    let cols = usize::from(inner.width).saturating_sub(11);
    let form = &open.form;
    let mut rows = vec![form_row(
        open,
        ScheduleForm::FOLDER,
        "Folder",
        &form.dir,
        cols,
    )];
    let paths = form.dir_option_paths();
    let pick = form.dir_pick();
    let start = pick.unwrap_or(0).saturating_sub(DIR_ROWS - 1);
    let picked_style = Style::default()
        .fg(agent_manager::theme::accent())
        .add_modifier(Modifier::BOLD);
    for i in 0..DIR_ROWS {
        rows.push(match paths.get(start + i) {
            Some(path) => Line::from(vec![
                Span::raw(" ".repeat(10)),
                Span::styled(
                    truncate_left(path, cols),
                    if pick == Some(start + i) {
                        picked_style
                    } else {
                        attention::text_dim()
                    },
                ),
            ]),
            None => Line::default(),
        });
    }
    rows.push(form_row(open, ScheduleForm::TIME, "Time", &form.name, cols));
    rows.push(form_row(open, ScheduleForm::TASK, "Task", &form.goal, cols));
    f.render_widget(Paragraph::new(rows), inner);
}

fn render_delete_confirm(f: &mut Frame, area: Rect, view: &ScheduleView, entry: &ScheduleEntry) {
    let inner = draw_overlay_frame(
        f,
        area,
        64,
        overlay_h(3),
        "Confirm remove",
        agent_manager::theme::hard(),
        "y remove \u{b7} any other key cancels",
    );
    let cols = usize::from(inner.width);
    let body = vec![
        Line::styled(
            format!("Delete the {} daily task?", fmt_hhmm(entry.at_sod)),
            Style::default()
                .fg(agent_manager::theme::hard())
                .add_modifier(Modifier::BOLD),
        ),
        Line::raw(truncate(&entry.task.replace('\n', " "), cols)),
        Line::styled(
            truncate_left(
                &folder_label(&entry.folder, view.home.as_deref(), true),
                cols,
            ),
            attention::text_dim(),
        ),
    ];
    f.render_widget(Paragraph::new(body), inner);
}
