//! The `3 Scheduler` view: the daily tasks of every machine in the fleet, and the form and
//! confirmation over them.

use crate::app::schedule::{ScheduleForm, ScheduleRow};
use crate::*;
use agent_manager::clock::{Epoch, SystemClock, local_day_index, local_seconds_of_day};
use agent_manager::schedule::fmt_hhmm;
use agent_manager::scheduler::ScheduleEntry;

/// Below this many columns inside the frame the folder shows its last component only.
const FULL_FOLDER_W: usize = 70;
/// `NEXT`, `ON` and the gaps between the columns. `NEXT` takes seven so a `+9` marker fits beside
/// `HH:MM` without the column shifting under it.
const FIXED_W: usize = 7 + 2 + ON_COLS + GAP.len() + 2;
/// What the state cell takes, which is exactly what [`attention::state_label`] returns: a chip's
/// own leading space, the glyph, a space, the longest word and the trailing space. BOTH labels are
/// this wide, so the two chips draw as one column of equal blocks rather than a ragged edge.
const ON_COLS: usize = 7;
/// The unstyled gap between two chips. Its own span on a row, because a chip's field would
/// otherwise run across it into its neighbour.
const GAP: &str = "  ";
/// What `NEXT` may take, which [`FIXED_W`] budgets EXACTLY. A format width is a minimum, not a cap,
/// so a wider value displaced every column after it: a leap-day Sunday drew `00:00+1886` and clipped
/// the folder at every pane width. Measured by `pmtui-codex` at 128 and 80 columns.
const NEXT_COLS: usize = 7;
/// Columns the `WHEN` column may take, where the pane has room for it at all. Sixteen, so
/// `0 9 * * mon-fri` fits whole — a weekday rule is the commonest thing anyone writes that is not a
/// plain daily time. A longer rule truncates; the form shows it whole.
const WHEN_COLS: usize = 16;
/// Below this many columns inside the frame the rule is dropped and `NEXT` answers alone.
const FULL_WHEN_W: usize = 86;
/// Columns the `LAST` column may take: the longest outcome word this draws plus its age.
const LAST_COLS: usize = 13;
/// Below this many columns inside the frame the last run is dropped. Shed BEFORE the rule, because
/// a rule says what a task IS and this says what it last did — the first is the task's identity and
/// the second is news about it.
const FULL_LAST_W: usize = 104;
/// What the empty When row offers, because the field takes either spelling.
const WHEN_GHOST: &str = "HH:MM or a cron rule";
/// The `▸ ` gutter.
const GUTTER_W: usize = 2;
/// Form rows reserved for directory candidates, so picking one never resizes the card.
const DIR_ROWS: usize = 4;
/// The most host conditions drawn under the list. Past it they are counted: a fleet where every
/// host is unreachable must not spend the whole pane saying so.
const MAX_NOTES: usize = 3;
/// Columns the `HOST` column may take. A chip is shortened the way every other one is
/// ([`host_chip`]), so the ladder — label, no `user@`, first component — runs inside this.
const HOST_COLS: usize = 14;
/// What the `HOST` column says for a task on THIS machine. Lowercase, so it can never be read as
/// one of the `@host` chips beside it.
const HERE: &str = "here";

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
    let rows = app.schedule_rows();
    // THE TITLE SAYS WHOSE DAY THIS IS. The tallies in the bar above cover the whole fleet, so a
    // list that covered one machine read as a statement about all of them — which is the defect
    // this view was rebuilt for. → `docs/decisions.md`, "a scheduled task's host is its registry,
    // not a field on the task".
    let block = Block::bordered()
        .border_style(attention::rule())
        .title(format!(" SCHEDULER \u{b7} {} ", scope(app)))
        .title_style(attention::pane_title());
    let inner = block.inner(body);
    f.render_widget(block, body);
    let notes = notes(app);
    let [list, foot] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(u16::try_from(notes.len()).unwrap_or(u16::MAX)),
    ])
    .areas(inner);
    if rows.is_empty() {
        render_empty(f, app, list);
    } else {
        render_list(f, app, &rows, list);
    }
    render_notes(f, &notes, foot);
    if let Some(open) = &view.form {
        render_form(f, area, open);
    } else if let Some((owner, entry)) = &view.confirm {
        // ITS OWN SSH TARGET WHEN THE ROW HAS LEFT THE LIST — a host dropped from `pmtui.json`
        // takes its rows with it, and a confirmation that then named no machine would ask about
        // "the 07:30 daily task" as if it were this one's.
        let host = rows
            .iter()
            .find(|row| &row.owner == owner)
            .and_then(|row| row.host.clone())
            .or_else(|| owner.ssh.clone());
        render_delete_confirm(f, area, app, host.as_deref(), entry);
    }
    // A view tab under an overlay would type its digit into the form, or cancel the confirmation.
    if view.form.is_some() || view.confirm.is_some() {
        app.top_hits.borrow_mut().clear();
    }
    render_keybar(f, app, keybar);
}

/// WHICH MACHINES THIS LIST COVERS, for the pane title. The hosts are named while there is one, and
/// counted past that: a title is not the place to list a fleet.
fn scope(app: &App) -> String {
    let named: Vec<&str> = app
        .remote
        .hosts()
        .iter()
        .map(|host| host_name(host.display()))
        .collect();
    scope_over(&named)
}

/// THE MACHINES WHOSE ANSWER IS IN — this one, plus every host showing a fresh listing. A host that
/// could not be read, or that nobody has asked yet, is NOT part of "no scheduled tasks on …": the
/// note below says its tasks are unknown, and naming it here denies that note in the same frame.
/// Measured on a laptop against an unreachable host, which read "no scheduled tasks on this machine
/// and deadhost" directly above "its tasks are unknown".
///
/// The silent hosts are EXACTLY [`notes`]'s silent hosts, so between the two surfaces each machine
/// is spoken for once: either it is in this sentence, or it has a note of its own.
fn answered_scope(app: &App) -> String {
    let answered: Vec<&str> = app
        .remote
        .hosts()
        .iter()
        .filter(|host| {
            let far = app.schedule.far(&host.ssh);
            far.trouble.is_none() && far.listed.is_some()
        })
        .map(|host| host_name(host.display()))
        .collect();
    scope_over(&answered)
}

/// Named while there is one, counted past that.
fn scope_over(hosts: &[&str]) -> String {
    match hosts {
        [] => "this machine".to_string(),
        [one] => format!("this machine and {one}"),
        many => format!("this machine and {} hosts", many.len()),
    }
}

/// What each machine's last answer means, in one line apiece: this machine's own read failure
/// first, then every host that is not showing fresh tasks.
///
/// UNKNOWN IS NOT EMPTY. A host that could not be read keeps the rows it last listed, and this is
/// what says the rows are not fresh — without it an unreachable host's silence reads as a machine
/// with nothing scheduled.
fn notes(app: &App) -> Vec<(String, bool)> {
    // A FAILURE IS LOUD AND A PENDING ASK IS NOT: a host being asked is not a problem, and drawing
    // it in the attention hue would make every fresh frame look like an outage.
    let mut notes: Vec<(String, bool)> = app
        .schedule
        .error
        .iter()
        .map(|error| (error.clone(), true))
        .collect();
    let mut hidden = 0;
    for host in app.remote.hosts() {
        let far = app.schedule.far(&host.ssh);
        let note = match (&far.trouble, far.asking, far.listed.is_some()) {
            (Some(trouble), _, _) => (trouble.clone(), true),
            // SO A FIRST FRAME DOES NOT CLAIM ANYTHING. "no tasks" about a host nobody has asked
            // yet is a claim, exactly as `HostSnapshot::trouble` says "connecting" rather than
            // nothing.
            (None, true, false) => (format!("{}: asking\u{2026}", host.display()), false),
            (None, false, false) => (format!("{}: not asked yet", host.display()), false),
            (None, _, true) => continue,
        };
        if notes.len() < MAX_NOTES {
            notes.push(note);
        } else {
            hidden += 1;
        }
    }
    if hidden > 0 {
        notes.push((format!("and {hidden} more hosts"), true));
    }
    notes
}

fn render_notes(f: &mut Frame, notes: &[(String, bool)], area: Rect) {
    if notes.is_empty() {
        return;
    }
    let lines: Vec<Line> = notes
        .iter()
        .map(|(note, trouble)| {
            Line::styled(
                truncate(note, usize::from(area.width)),
                if *trouble {
                    Style::default().fg(agent_manager::theme::hard())
                } else {
                    attention::text_dim()
                },
            )
        })
        .collect();
    f.render_widget(Paragraph::new(lines), area);
}

/// Nothing is scheduled ANYWHERE this dashboard can see — which is a different sentence from "this
/// machine has none", and the one the old view could not say.
fn render_empty(f: &mut Frame, app: &App, area: Rect) {
    let [middle] = Layout::vertical([Constraint::Length(2)])
        .flex(Flex::Center)
        .areas(area);
    let empty = vec![
        Line::styled(
            format!("no scheduled tasks on {}", answered_scope(app)),
            Style::default().fg(attention::text()),
        ),
        Line::styled("press n to add one", attention::text_dim()),
    ];
    f.render_widget(Paragraph::new(empty).centered(), middle);
}

/// What a task's last run says in its column: the outcome, and how long ago it was.
///
/// THE OUTCOME WORD, NOT THE RECEIPT'S STATE VERBATIM. `ended_without_result` is not a phrase to put
/// in a column, and the in-flight states all mean the same thing to a reader here — that this run
/// has not finished. A task that has never run gets an em dash, exactly as `NEXT` does for a rule
/// that will never fire.
/// → `docs/decisions.md`, "a scheduled task's last run is read from the receipt it left".
fn last_cell(run: Option<&agent_manager::scheduler::LastRun>, now: Epoch) -> String {
    use agent_manager::spawn::ReceiptState as R;
    let Some(run) = run else {
        return "\u{2014}".to_string();
    };
    let word = match run.state {
        R::Done => "done",
        R::Failed => "failed",
        R::NeedsHuman => "needs you",
        R::EndedWithoutResult => "no result",
        R::Cancelled => "cancelled",
        R::OutcomeUnknown => "unknown",
        // EVERY IN-FLIGHT STATE IS ONE WORD HERE. A reader of this column wants to know whether the
        // task worked; "claimed" and "staged" are the broker's vocabulary, not an answer to that.
        R::Unclaimed | R::Claimed | R::Staged | R::Launching | R::Ready | R::NeedsAttention => {
            return "running".to_string();
        }
    };
    // `age_label`'s own ladder, which is the one every other age on the dashboard uses and is
    // never wider than three columns.
    format!("{word} {}", age_label(Some(run.occurrence), now))
}

/// `folder` as the list names it: `~` for home, or the last component where columns are short.
///
/// A FAR FOLDER IS NEVER SHORTENED TO `~`: home is that machine's, and this machine's `$HOME` is
/// not it.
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

/// The chip naming a row's machine, in the column the list reserves — [`host_chip`]'s own ladder,
/// so a chip here and a chip on tabs 1 and 2 shorten a long target the same way.
fn host_label(host: Option<&str>) -> String {
    match host {
        None => HERE.to_string(),
        Some(host) => host_chip(host, HOST_COLS).trim_start().to_string(),
    }
}

fn render_list(f: &mut Frame, app: &App, rows: &[ScheduleRow], area: Rect) {
    let [head, body] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas::<2>(area);
    let width = usize::from(area.width);
    let viewer_zone = app.viewer_utc_offset_secs();
    let now = SystemClock.now();
    let view = &app.schedule;
    let labels: Vec<String> = rows
        .iter()
        .map(|row| {
            folder_label(
                &row.entry.folder,
                // Only a LOCAL folder may be drawn against this machine's home.
                row.host.is_none().then_some(view.home.as_deref()).flatten(),
                width >= FULL_FOLDER_W,
            )
        })
        .collect();
    let hosts: Vec<String> = rows
        .iter()
        .map(|row| host_label(row.host.as_deref()))
        .collect();
    // THE COLUMN EXISTS ONLY WHERE THERE IS A MACHINE TO NAME. A local-only dashboard draws exactly
    // the list it always did, and `here` appears only beside an `@host` it is contrasted with.
    // THE WIDEST CHIP, PLUS A GAP. The `+ 2` is the chip's OWN leading and trailing space and the
    // `GAP` is the unstyled column between that chip and the task, so a machine's name never sits
    // against the text of the task it runs.
    let host_w = match rows.iter().any(|row| row.host.is_some()) {
        false => 0,
        true => hosts.iter().map(|h| text_cols(h)).max().unwrap_or(0).max(4) + 2 + GAP.len(),
    };
    // THE RULE IS THE FIRST THING SHED, because `NEXT` already answers "when does this run" and the
    // rule only says how that answer repeats. A narrow pane keeps the answer and drops the grammar.
    let when_w = match width >= FULL_WHEN_W {
        false => 0,
        true => {
            rows.iter()
                .map(|row| text_cols(&row.entry.cron))
                .max()
                .unwrap_or(0)
                .clamp("WHEN".len(), WHEN_COLS)
                + 2
        }
    };
    // WHAT EACH TASK LAST DID, shed before the rule on a narrow pane.
    let last_w = match width >= FULL_LAST_W {
        false => 0,
        true => {
            rows.iter()
                .map(|row| text_cols(&last_cell(row.last_run.as_ref(), now)))
                .max()
                .unwrap_or(0)
                .clamp("LAST".len(), LAST_COLS)
                + 2
        }
    };
    let space = width.saturating_sub(GUTTER_W + FIXED_W + host_w + when_w + last_w + 1);
    // The folder takes what it needs up to two fifths; the task gets the rest.
    let widest = labels.iter().map(|l| text_cols(l)).max().unwrap_or(0);
    let folder_w = widest.max("FOLDER".len()).min(space * 2 / 5);
    let task_w = space - folder_w;
    // THREE PIECES, BECAUSE THE MIDDLE ONE CARRIES ITS OWN STYLE. The ON cell is a state LABEL and
    // has to be drawn in its own span; the widths either side are unchanged, so nothing shifts.
    // → `docs/decisions.md`, "a disabled task is a label, not faded text".
    let before_on = |next: &str, when: &str| {
        format!(
            "{}  {}",
            // A STRUCTURAL CAP, AND DELIBERATELY UNREACHABLE: `row_next` already bounds what it
            // returns, so no test can distinguish this truncate from a bare pad. It is here so a
            // later change to the marker cannot silently displace every column again, which is the
            // defect it answers. shortcut: untested by construction, and the reason it may stay.
            pad_cols(&truncate(next, NEXT_COLS), NEXT_COLS),
            pad_cols(&truncate(when, when_w.saturating_sub(2)), when_w),
        )
    };
    // A CHIP CARRIES ITS OWN LEADING AND TRAILING SPACE, or its field touches the neighbouring text
    // and the two read as one block. Empty where no row has a machine to name, so a local-only
    // dashboard still draws exactly the list it always did.
    let host_chip = |host: &str| match host_w {
        0 => String::new(),
        _ => format!(" {host} "),
    };
    // THE FIELD HUGS ITS LABEL AND THE COLUMN IS PADDED AROUND IT. Padding inside the styled span
    // would stretch a short machine's field to the width of the longest one, so `here` beside
    // `@devbox` would draw a block four columns wider than its own word.
    let host_pad = |host: &str| " ".repeat(host_w.saturating_sub(text_cols(&host_chip(host))));
    // One string for the HEADER, whose cells carry no field and so need no split.
    let host_cell = |host: &str| format!("{}{}", host_chip(host), host_pad(host));
    let after_host = |last: &str, task: &str, folder: &str| {
        format!(
            "{}{}  {}",
            pad_cols(&truncate(last, last_w.saturating_sub(2)), last_w),
            pad_cols(task, task_w),
            truncate_left(folder, folder_w)
        )
    };
    let columns =
        |next: &str, when: &str, on: &str, host: &str, last: &str, task: &str, folder: &str| {
            format!(
                "{}{}{}{}{}",
                before_on(next, when),
                pad_cols(on, ON_COLS),
                GAP,
                host_cell(host),
                after_host(last, task, folder)
            )
        };
    let header = format!(
        "{}{}",
        " ".repeat(GUTTER_W),
        columns("NEXT", "WHEN", "ON", "HOST", "LAST", "TASK", "FOLDER")
    );
    f.render_widget(
        Paragraph::new(Line::styled(header, attention::column_head())),
        head,
    );
    let items: Vec<ListItem> = rows
        .iter()
        .zip(labels.iter().zip(&hosts))
        .map(|(row, (folder, host))| {
            // THE TASK STAYS READABLE WHEN THE TASK IS OFF. Dimming the WHOLE row said "unimportant"
            // about the one row a person had deliberately changed, and made its text the hardest to
            // read on the page. Only the schedule facts dim — they are the part that no longer
            // applies — and the state says itself, in its own cell.
            // A QUIETER COLUMN IS THE SAME INK WITH LESS WEIGHT, never a quieter token: the rule and
            // the next run of a disabled row were drawn in `text_dim()`, which dims the palette's
            // quietest colour, and on a real terminal the two columns were simply gone.
            let (when_style, body_style) = if row.entry.enabled {
                let ink = Style::default().fg(attention::text());
                (ink, ink)
            } else {
                (
                    attention::text_quiet(),
                    Style::default().fg(attention::text()),
                )
            };
            // A DISABLED RULE HAS NO NEXT RUN, so the column must not name an instant that will
            // never arrive. It used to compute and show one exactly as an enabled row does.
            let next = match row.entry.enabled {
                true => row_next(row, viewer_zone, now),
                false => "\u{2014}".to_string(),
            };
            // FIVE SPANS, BECAUSE THREE CELLS CARRY THEIR OWN STYLE. The state and the host are
            // CHIPS where the theme can field one, so each needs its own span — and the GAP between
            // them must be its own unstyled span, or a chip's field bleeds across it.
            // → `docs/decisions.md`, "a chip is measured per theme, or it is not a chip".
            ListItem::new(Line::from(vec![
                Span::styled(before_on(&next, &row.entry.cron), when_style),
                // BY COLUMNS, NOT BY CHARACTERS: the glyph is outside ASCII, so a `{:<7}` pad would
                // budget it by `char` count and shift every column after it.
                Span::styled(
                    pad_cols(attention::state_label(row.entry.enabled), ON_COLS),
                    attention::state_style(row.entry.enabled),
                ),
                Span::styled(GAP, body_style),
                Span::styled(host_chip(host), attention::host_style()),
                Span::styled(host_pad(host), body_style),
                Span::styled(
                    after_host(
                        &last_cell(row.last_run.as_ref(), now),
                        // One row per entry, whatever a hand-edited file holds.
                        &row.entry.task.replace('\n', " "),
                        folder,
                    ),
                    body_style,
                ),
            ]))
        })
        .collect();
    let mut state = ListState::default().with_selected(Some(app.schedule_index(rows)));
    let list = List::new(items)
        .highlight_symbol("\u{25b8} ")
        .highlight_style(attention::selection());
    f.render_stateful_widget(list, body, &mut state);
}

/// When a row NEXT RUNS, as the person reading it keeps time.
///
/// The column held each machine's own clock face, so a `09:00` on a UTC host sat beside a `09:00`
/// on a laptop seven hours east with nothing to tell them apart — two different instants, one
/// column. It now holds the next occurrence, which is a real instant and therefore comparable
/// between machines however each one writes its rule.
///
/// AN INSTANT CONVERTS AND A RULE DOES NOT, which is why the two are separate columns. A weekday
/// afternoon rule read in `+07:00` has no five-field equivalent in another zone once its
/// day-of-week can shift, so the WHEN column shows the rule exactly as its own machine stores it.
///
/// TWO MARKERS. `+1` when the occurrence falls on tomorrow in this zone, because a bare `02:00`
/// reads as this morning rather than tonight's run. `?` when there is nothing to answer with — an
/// unknown zone from a host that publishes none, or a rule this build cannot read — where inventing
/// a clock face would be worse than admitting there is none.
/// → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
fn row_next(row: &ScheduleRow, viewer: i64, now: Epoch) -> String {
    let Some(next) = row.zone.and_then(|zone| {
        agent_manager::schedule::cron::parse(&row.entry.cron)
            .ok()?
            .next_after(now, zone)
    }) else {
        return "?".to_string();
    };
    let shown = fmt_hhmm(local_seconds_of_day(next, viewer));
    // A BARE `+` FOR ANYTHING PAST NINE DAYS, because the number is what overflowed the column and a
    // precise count is not what a reader wants from it: `00:00+1886` says less than "a later day"
    // and cost every column after it. The rule itself is in WHEN, and the form shows it whole.
    match local_day_index(next, viewer) - local_day_index(now, viewer) {
        0 => shown,
        d if (1..=9).contains(&d) => format!("{shown}+{d}"),
        _ => format!("{shown}+"),
    }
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
        Span::styled(format!("{label:<8}"), attention::overlay_dim()),
    ];
    if !focused {
        spans.push(Span::raw(if idx == ScheduleForm::FOLDER {
            truncate_left(field.as_str(), cols)
        } else {
            truncate(field.as_str(), cols)
        }));
        if idx == ScheduleForm::WHEN && field.as_str().is_empty() {
            spans.push(Span::styled(WHEN_GHOST, attention::overlay_dim()));
        }
        return Line::from(spans);
    }
    let style = Style::default()
        .fg(agent_manager::theme::soft())
        .add_modifier(Modifier::BOLD);
    let ghost = open.form.dir_ghost();
    // THE GHOST'S ROOM IS RESERVED BEFORE THE VALUE IS WINDOWED. `caret_view` fills whatever width
    // it is given, so asking for the whole field and then offering the ghost "what is left" leaves
    // it NOTHING once the value is longer than the field — and the completion then vanishes on any
    // deep folder path, which on macOS is every path, because its temp and home roots are long.
    // Reproduced on Linux by nesting a folder under `/private/var/folders/zz/…`: `/alpha/` was drawn
    // only in the candidate list and never as the inline ghost the Folder row promises.
    //
    // CAPPED AT HALF THE FIELD, so a long suggestion cannot squeeze out the text a human is typing.
    // → `docs/decisions.md`, "a completion nobody can see is not a completion".
    let reserved = ghost.map_or(0, |g| text_cols(g).min(cols / 2));
    let view = field.caret_view(cols.saturating_sub(reserved));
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
            attention::overlay_dim(),
        ));
    } else if view.at.is_empty() {
        spans.push(Span::styled("_", style));
        if idx == ScheduleForm::WHEN && field.as_str().is_empty() {
            spans.push(Span::styled(
                format!(" {WHEN_GHOST}"),
                attention::overlay_dim(),
            ));
        }
    } else {
        spans.push(Span::styled(view.at, caret));
        spans.push(Span::styled(view.right, style));
    }
    Line::from(spans)
}

/// The Host stepper, drawn FIRST because every row below it is answered on that machine.
/// One `< value >` stepper row — Host, Agent and Model all draw through this, so the marker, the
/// label column and the focused hue cannot drift apart between them.
fn toggle_row(open: &ScheduleForm, idx: usize, label: &str, on: &str) -> Line<'static> {
    let focused = open.form.field == idx;
    Line::from(vec![
        Span::raw(if focused { "> " } else { "  " }),
        Span::styled(format!("{label:<8}"), attention::overlay_dim()),
        Span::styled(
            format!("< {on} >"),
            if focused {
                Style::default()
                    .fg(agent_manager::theme::soft())
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(attention::text())
            },
        ),
    ])
}

fn render_form(f: &mut Frame, area: Rect, open: &ScheduleForm) {
    let host = open.form.shows_field(CreateForm::HOST);
    // AN EDIT NAMES ITS MACHINE IN THE TITLE, because a far task's fields are changed where it
    // lives — so the form offers no Host row, and `form.host` is carrying the label for this.
    let title = match (open.editing.is_some(), open.form.host.as_deref()) {
        (false, _) => "New scheduled task".to_string(),
        (true, None) => "Edit scheduled task".to_string(),
        (true, Some(label)) => {
            format!("Edit scheduled task{}", host_chip(label, OVERLAY_HOST_COLS))
        }
    };
    let hint = if open.form.dir_pick().is_some() {
        "\u{2191}\u{2193} pick \u{b7} enter take \u{b7} esc back \u{b7} tab field"
    } else if open.form.field == CreateForm::HOST {
        "\u{2190}\u{2192} machine \u{b7} tab field \u{b7} enter save \u{b7} esc cancel"
    // THE COMPLETION WORDS ONLY WHERE A COMPLETION HAPPENS: a far folder is completed by its own
    // host, which this form does not ask, so offering `↑↓ pick` there names keys that do nothing.
    } else if open.form.field == ScheduleForm::FOLDER && open.form.host.is_none() {
        "\u{2191}\u{2193} pick \u{b7} \u{2192} complete \u{b7} tab field \u{b7} enter save \u{b7} esc cancel"
    // THE EDITOR WORDS ONLY ON THE ROW THAT HAS ONE: `^E` is gated on the Task row, so naming it
    // over Folder or Time would offer a key that does nothing.
    } else if open.form.field == ScheduleForm::TASK {
        "^E $EDITOR \u{b7} tab field \u{b7} enter save \u{b7} esc cancel"
    // A MODEL NEEDS AN ENGINE TO BELONG TO, so with the Agent row on `(default)` there is no
    // catalog and ←→ here does nothing. The words say which row to set first, rather than
    // offering a key that cannot move.
    } else if open.form.field == ScheduleForm::MODEL && open.form.model_choices.is_empty() {
        "name an agent first \u{b7} tab field \u{b7} enter save \u{b7} esc cancel"
    } else if open.form.field == ScheduleForm::AGENT || open.form.field == ScheduleForm::MODEL {
        "\u{2190}\u{2192} value \u{b7} tab field \u{b7} enter save \u{b7} esc cancel"
    } else {
        "tab field \u{b7} enter save \u{b7} esc cancel"
    };
    let inner = draw_overlay_frame(
        f,
        area,
        72,
        overlay_h(5 + DIR_ROWS + usize::from(host)),
        &title,
        agent_manager::theme::accent(),
        hint,
    );
    // Marker and label, and one column for the caret past the text.
    let cols = usize::from(inner.width).saturating_sub(11);
    let form = &open.form;
    let mut rows = Vec::new();
    if host {
        rows.push(toggle_row(
            open,
            CreateForm::HOST,
            "Host",
            form.host.as_deref().unwrap_or("this machine"),
        ));
    }
    rows.push(form_row(
        open,
        ScheduleForm::FOLDER,
        "Folder",
        &form.dir,
        cols,
    ));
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
                        attention::overlay_dim()
                    },
                ),
            ]),
            // A FAR FOLDER IS COMPLETED BY ITS OWN HOST, so these rows stay empty while the Host
            // row names one: a path completed from this machine's disk would offer a folder that
            // may not exist over there.
            None => Line::default(),
        });
    }
    rows.push(form_row(open, ScheduleForm::WHEN, "When", &form.name, cols));
    rows.push(form_row(open, ScheduleForm::TASK, "Task", &form.goal, cols));
    rows.push(toggle_row(
        open,
        ScheduleForm::AGENT,
        "Agent",
        open.agent.map_or("(default)", |e| e.label()),
    ));
    rows.push(toggle_row(
        open,
        ScheduleForm::MODEL,
        "Model",
        form.worker_model.as_deref().unwrap_or("(default)"),
    ));
    f.render_widget(Paragraph::new(rows), inner);
}

fn render_delete_confirm(
    f: &mut Frame,
    area: Rect,
    app: &App,
    host: Option<&str>,
    entry: &ScheduleEntry,
) {
    // IT NAMES THE MACHINE IT WILL DELETE ON. `docs/DESIGN.md`: an overlay that acts names its host.
    let title = match host {
        None => "Confirm remove".to_string(),
        Some(host) => format!("Confirm remove{}", host_chip(host, OVERLAY_HOST_COLS)),
    };
    let inner = draw_overlay_frame(
        f,
        area,
        64,
        overlay_h(3),
        &title,
        agent_manager::theme::hard(),
        "y remove \u{b7} any other key cancels",
    );
    let cols = usize::from(inner.width);
    let where_ = match host {
        None => "scheduled task".to_string(),
        Some(host) => format!("scheduled task on {}", host_name(host)),
    };
    let body = vec![
        Line::styled(
            format!("Delete the {} {where_}?", entry.cron),
            Style::default()
                .fg(agent_manager::theme::hard())
                .add_modifier(Modifier::BOLD),
        ),
        Line::raw(truncate(&entry.task.replace('\n', " "), cols)),
        Line::styled(
            truncate_left(
                &folder_label(
                    &entry.folder,
                    host.is_none()
                        .then_some(app.schedule.home.as_deref())
                        .flatten(),
                    true,
                ),
                cols,
            ),
            attention::overlay_dim(),
        ),
    ];
    f.render_widget(Paragraph::new(body), inner);
}
