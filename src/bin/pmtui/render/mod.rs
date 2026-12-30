//! Drawing the screen. `render` is the one entry point: it short-circuits to the
//! full-screen wake view, refuses a terminal too small to be legible, then lays out
//! the status bar, the body and the keybar and draws whichever overlay the [`UiMode`]
//! asks for. The panes and the shared chrome live in the submodules beside it.
//!
//! ONE SEAM PER FILE: `status`, `rows`, `keybar` and `preview` are the dashboard's own
//! regions; `chrome` is the visual vocabulary they all share (overlay frames, section
//! rules, key chips); `stops` lays one stop out for both surfaces that show one; `wake` is
//! the full-screen follow view; and `answer`, `create`, `editing`, `sending`, `confirm` and
//! `help` are one file per [`UiMode`] overlay — so `render` stays a dispatcher, and each
//! overlay's geometry (the row budgets and column counts its comments justify) sits beside
//! the only code that spends it.

mod answer;
mod audit_source;
mod board;
mod chrome;
mod confirm;
mod create;
mod decisions;
mod editing;
mod help;
mod keybar;
mod model_picker;
pub(crate) mod preview;
mod rows;
mod schedule;
mod sending;
mod settings;
mod status;
mod stops;
mod switcher;
mod turns;
mod wake;

pub(crate) use answer::*;
pub(crate) use audit_source::AuditSource;
pub(crate) use board::*;
pub(crate) use chrome::*;
pub(crate) use confirm::*;
pub(crate) use create::*;
pub(crate) use decisions::*;
pub(crate) use editing::*;
pub(crate) use help::*;
pub(crate) use keybar::*;
pub(crate) use model_picker::*;
pub(crate) use preview::*;
pub(crate) use rows::*;
pub(crate) use schedule::*;
pub(crate) use sending::*;
pub(crate) use settings::*;
pub(crate) use status::*;
pub(crate) use stops::*;
pub(crate) use switcher::*;
pub(crate) use turns::*;
pub(crate) use wake::*;

use crate::*;

/// Responsive layout thresholds. Very narrow terminals show the list alone;
/// medium terminals stack list above detail; wide terminals use two columns.
pub(crate) const NARROW_W: u16 = 50;
pub(crate) const WIDE_W: u16 = 96;

/// The smallest terminal the dashboard will draw into. Below this even a bordered
/// list is illegible, so we render one honest centred line rather than a scrambled
/// frame. (The full-screen wake-follow view is line-based and stays usable at any
/// size, so it is deliberately NOT gated by this.)
pub(crate) const MIN_W: u16 = 24;
pub(crate) const MIN_H: u16 = 8;

pub(crate) fn render(f: &mut Frame, app: &App) {
    app.row_hits.borrow_mut().clear();
    app.create_hits.borrow_mut().clear();
    app.key_hits.borrow_mut().clear();
    app.top_hits.borrow_mut().clear();
    app.switch_hits.borrow_mut().clear();
    app.settings_hits.borrow_mut().clear();
    app.board_hits.borrow_mut().clear();
    app.board_column_hits.borrow_mut().clear();
    app.preview_attach_hit.set(Rect::ZERO);
    app.composer_hit.set(Rect::ZERO);
    app.panes.set(PaneRects::default());
    // THE CANVAS IS THE THEME'S. Every cell gets `bg.base` before anything else draws, so a theme owns
    // the background and not just the ink — without it a light theme's foregrounds land on whatever
    // the terminal's background happens to be, which is unreadable rather than merely off.
    //
    // The cost, stated because it is a real one: an opaque background defeats terminal transparency
    // and blur. That is the trade a theme engine makes — the alternative is themes that only half
    // apply.
    // Both sides of the pair, and this is what themes every PLAIN span in the tree: ratatui patches a
    // cell's style rather than replacing it, so text drawn with no foreground of its own keeps the one
    // painted here. Without the `fg` those spans fell through to the terminal's default ink — white on
    // near-white under a light theme. A span that names its own hue still wins over it.
    f.render_widget(Block::default().style(attention::canvas()), f.area());
    // Full-screen readable wake-follow view: when active, draw ONLY the wake view
    // over the whole area and return (skip the dashboard + overlays entirely).
    if let UiMode::WakeView { id, paths, scroll } = &app.mode {
        let max = render_wake_view(f, id, paths, *scroll, f.area());
        app.scroll_max.set(max); // `&App` + Cell::set is fine
        return;
    }
    // The DECISION LANE is a full-screen view like the wake follow: draw it over the whole area and
    // return, so the dashboard + overlays are skipped. `scroll_max` clamps its key handling, exactly
    // as the wake view does. (`&App` + Cell::set is fine.)
    if let UiMode::Decisions {
        tab,
        scroll,
        since,
        id,
        host,
        ..
    } = &app.mode
    {
        let audit = AuditSource::of(app, host.as_deref(), id);
        let max = match tab {
            AuditTab::Turns => render_turns(f, *scroll, *since, id, &audit, f.area()),
            AuditTab::Decisions => render_decisions(f, *scroll, *since, id, &audit, f.area()),
        };
        app.scroll_max.set(max);
        return;
    }
    // A Board-origin overlay draws over the Task view and then replaces its keybar with the
    // overlay's own chips.
    if app.return_to_board_after_create {
        let area = f.area();
        let drew_board = match &app.mode {
            UiMode::Creating(form) => {
                render_board(f, app, area);
                render_create_for_app(f, area, app, form);
                true
            }
            UiMode::ConfirmCreateDir { dir, .. } => {
                render_board(f, app, area);
                render_confirm_create_dir(f, area, dir);
                true
            }
            _ => false,
        };
        if drew_board {
            render_board_overlay_keybar(f, app, area);
            return;
        }
    }
    if app.return_to_board_after_send && matches!(app.mode, UiMode::Sending { .. }) {
        render_board(f, app, f.area());
        return;
    }
    if app.return_to_board_after_answer
        && let UiMode::Answering {
            input,
            choice,
            scroll,
        } = &app.mode
    {
        let area = f.area();
        render_board(f, app, area);
        render_answer(f, app, area, input, *choice, *scroll);
        render_board_overlay_keybar(f, app, area);
        return;
    }
    if app.return_to_board_after_switch
        && let UiMode::Switching {
            query,
            cursor,
            items,
        } = &app.mode
    {
        let area = f.area();
        render_board(f, app, area);
        render_switcher(f, app, area, query, *cursor, items);
        render_board_overlay_keybar(f, app, area);
        return;
    }
    if app.return_to_board_after_action {
        let area = f.area();
        let drew_board = match &app.mode {
            UiMode::EditingGoal {
                id,
                host,
                input,
                then_autopilot,
                ..
            } => {
                render_board(f, app, area);
                render_goal_field(f, area, id, host.as_deref(), input, *then_autopilot);
                true
            }
            UiMode::EditingCadence {
                id,
                current,
                input,
                then_autopilot,
                host,
                ..
            } => {
                render_board(f, app, area);
                render_cadence_field(
                    f,
                    area,
                    id,
                    host.as_deref(),
                    *current,
                    input,
                    *then_autopilot,
                );
                true
            }
            UiMode::Confirming { host, id, what, .. } => {
                render_board(f, app, area);
                let key = (host.clone(), id.clone());
                render_confirm(
                    f,
                    area,
                    id,
                    key.0.as_deref(),
                    *what,
                    confirm_row_is_driven(app, &key),
                    confirm_row_is_live(app, &key),
                );
                true
            }
            UiMode::Renaming {
                host,
                id,
                current,
                input,
            } => {
                render_board(f, app, area);
                render_rename_field(f, area, id, host.as_deref(), current.as_deref(), input);
                true
            }
            _ => false,
        };
        if drew_board {
            render_board_overlay_keybar(f, app, area);
            return;
        }
    }
    if matches!(app.mode, UiMode::Board) {
        render_board(f, app, f.area());
        return;
    }
    if let UiMode::Settings { cursor, open } = &app.mode {
        render_settings(f, app, f.area(), *cursor, *open);
        return;
    }
    if matches!(app.mode, UiMode::Schedule) {
        render_schedule(f, app, f.area());
        return;
    }
    let area = f.area();
    // Honest too-small state: one centred line instead of a scrambled frame.
    if area.width < MIN_W || area.height < MIN_H {
        render_too_small(f, area);
        return;
    }
    // agent-deck layout: a 1-line status bar, the body (SESSIONS list, plus the
    // PREVIEW when the terminal is wide enough for one), and a 1-line keybar.
    // `Min(0)` on the body means the two fixed 1-row bars can never starve it.
    // NO VERDICT ROW. One used to sit above the body naming WHICH sessions need you, on the
    // theory that the status bar carries the COUNT and the names are what the count cannot. It
    // spent a screen row restating its own neighbour: with a single needy session the same fact
    // read three times — the chip, the row, and the `NEEDS YOU` group.
    //
    // THAT GROUP IS GONE and the reasoning is thinner for it: a needy row is now FIRST inside its
    // machine's section with the count on that header, which is an accounting rather than the
    // sorted list of names the group was. Re-adding the row still needs a measurement of a human
    // missing a session, not this comment's absence of one. See `docs/decisions.md`.
    let areas = dashboard_areas(area);

    render_status_bar(f, app, areas.status);
    // The body is the list and the preview, all of it. A ` STATUS ` pane used to take the bottom rows
    // of it to show the status log; the log is a file now (`status_log`), so those rows go back to the
    // sessions it was covering and the keybar is the one surface carrying the transient line.
    render_body(f, app, areas.body);
    // ---- overlays: one arm per mode, one file per arm ----------------------
    // A `match` rather than a chain of `if let`s, because exactly one of these can be
    // true and the shape should say so. Each arm hands off to the module beside this
    // one; nothing about an overlay's geometry is decided here.
    match &app.mode {
        UiMode::Answering {
            input,
            choice,
            scroll,
        } => render_answer(f, app, area, input, *choice, *scroll),
        UiMode::Creating(form) => render_create_for_app(f, area, app, form),
        UiMode::ConfirmCreateDir { dir, .. } => render_confirm_create_dir(f, area, dir),
        UiMode::EditingCadence {
            host,
            id,
            current,
            input,
            then_autopilot,
            ..
        } => render_cadence_field(
            f,
            area,
            id,
            host.as_deref(),
            *current,
            input,
            *then_autopilot,
        ),
        // A REMOTE ROW opens both of these: `g`, `m` and `i` delegate the write to its host.
        UiMode::EditingGoal {
            id,
            host,
            input,
            then_autopilot,
            ..
        } => render_goal_field(f, area, id, host.as_deref(), input, *then_autopilot),
        UiMode::EditingDirective {
            id, host, input, ..
        } => render_directive_field(f, area, id, host.as_deref(), input),
        UiMode::Hosts { cursor } => render_hosts(f, app, area, *cursor),
        // Every host field borrows the rename overlay: all three are "one line, Enter saves, Esc
        // cancels". The TITLE is what distinguishes them, so the human can see which they opened.
        UiMode::EditingHost { input, edit } => {
            let (title, placeholder, hint) = host_field_words(app, *edit);
            render_one_line_field(
                f,
                area,
                &title,
                "enter save \u{b7} esc back",
                &placeholder,
                &hint,
                input,
            )
        }
        UiMode::Renaming {
            host,
            id,
            current,
            input,
        } => render_rename_field(f, area, id, host.as_deref(), current.as_deref(), input),
        UiMode::Switching {
            query,
            cursor,
            items,
        } => render_switcher(f, app, area, query, *cursor, items),
        // `?` key reference. Drawn like the other overlays, and the counterpart to the
        // ADAPTIVE keybar: whatever the bar drops for want of columns is listed here.
        // (`&App` + Cell::set is fine.)
        UiMode::Help { scroll } => {
            app.scroll_max
                .set(render_help(f, *scroll, area, &app.status_log))
        }
        UiMode::Confirming {
            host, id, what, ..
        } => {
            let key = (host.clone(), id.clone());
            render_confirm(
                f,
                area,
                id,
                key.0.as_deref(),
                *what,
                confirm_row_is_driven(app, &key),
                confirm_row_is_live(app, &key),
            )
        }
        UiMode::ModelPicker {
            target,
            id,
            stage,
            engine,
            cursor,
            stored_model,
        } => render_model_picker(
            f,
            area,
            app,
            id,
            *target,
            *stage,
            *engine,
            *cursor,
            stored_model.as_deref(),
        ),
        // `WakeView` returned at the top of this function (it owns the whole screen), and
        // `Normal` is the dashboard with nothing over it.
        UiMode::Normal
        | UiMode::Board
        // `Settings` and the Scheduler returned above with the other whole-screen views.
        | UiMode::Schedule
        | UiMode::Settings { .. }
        | UiMode::Sending { .. }
        | UiMode::WakeView { .. }
        | UiMode::Decisions { .. } => {}
    }
    // The keybar is the final visual layer because its click regions are already
    // published. On a minimum-size terminal a modal can overlap this row; drawing the
    // bar last keeps every active target visible instead of leaving hidden controls.
    render_keybar(f, app, areas.keybar);
}

/// The keybar row of a Board-origin overlay: the overlay's chips plus the transient status, which
/// this bar always carries — there is no longer a pane that could hold it instead.
fn render_board_overlay_keybar(f: &mut Frame, app: &App, area: Rect) {
    let keybar = Rect::new(
        area.x,
        area.bottom().saturating_sub(1),
        area.width,
        area.height.min(1),
    );
    render_keybar(f, app, keybar);
}

struct DashboardAreas {
    status: Rect,
    body: Rect,
    keybar: Rect,
}

/// Two fixed 1-row bars and the body between them. `Min(0)` on the body means the bars
/// can never starve it.
fn dashboard_areas(area: Rect) -> DashboardAreas {
    let [status, body, keybar] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);
    DashboardAreas {
        status,
        body,
        keybar,
    }
}

/// The dashboard body: narrow list-only, medium stacked, wide two-column.
pub(crate) fn render_body(f: &mut Frame, app: &App, area: Rect) {
    if area.width < NARROW_W {
        if matches!(app.mode, UiMode::Sending { .. }) {
            app.panes.set(PaneRects {
                detail: area,
                ..PaneRects::default()
            });
            render_detail_with_composer(f, app, area);
            return;
        }
        app.panes.set(PaneRects {
            sessions: area,
            ..PaneRects::default()
        });
        render_sessions(f, app, area);
        return;
    }
    if area.width < WIDE_W {
        let list_height = if matches!(app.mode, UiMode::Sending { .. }) {
            (area.height / 3).max(6).min(area.height)
        } else {
            stacked_sessions_height(&app.projects, area.height)
        };
        let [list, detail] =
            Layout::vertical([Constraint::Length(list_height), Constraint::Min(0)]).areas(area);
        app.panes.set(PaneRects {
            sessions: list,
            detail,
        });
        render_sessions(f, app, list);
        render_detail_with_composer(f, app, detail);
        return;
    }
    // Wide: SESSIONS on the left (~35%, clamped), PREVIEW fills the rest.
    let [left, preview] = Layout::horizontal([
        Constraint::Length(sessions_width(area.width)),
        Constraint::Min(0),
    ])
    .areas(area);
    // The left column is the list, all of it. The status log used to take its bottom rows as a
    // ` STATUS ` pane; it is a file now, so the list keeps the whole column.
    app.panes.set(PaneRects {
        sessions: left,
        detail: preview,
    });
    render_sessions(f, app, left);
    render_detail_with_composer(f, app, preview);
}

pub(crate) fn render_detail_with_composer(f: &mut Frame, app: &App, area: Rect) {
    const MIN_PREVIEW_ROWS: u16 = 16;
    const MIN_ACTIVE_PREVIEW_ROWS: u16 = 6;
    const MIN_COMPOSER_ROWS: u16 = 3;
    let active = matches!(app.mode, UiMode::Sending { .. });
    let show_composer = active
        || (app.selected_view().is_some()
            && area.height >= COMPOSER_ROWS.saturating_add(MIN_PREVIEW_ROWS));
    let [preview_body, composer] = if show_composer {
        let available = area.height.saturating_sub(MIN_ACTIVE_PREVIEW_ROWS);
        let composer_rows = if active && available >= MIN_COMPOSER_ROWS {
            available.min(COMPOSER_ROWS)
        } else {
            COMPOSER_ROWS.min(area.height)
        };
        Layout::vertical([Constraint::Min(0), Constraint::Length(composer_rows)]).areas(area)
    } else {
        [area, Rect::ZERO]
    };
    render_preview(f, app, preview_body);
    if composer.width > 0 {
        match &app.mode {
            UiMode::Sending { target, input } => {
                // The target, not the selection: the band names the session Enter delivers to —
                // and the MACHINE, because the send is performed by that host's own pmtui.
                // BY THE PAIR, and the HOST comes from the TARGET. `SendTarget` resolves its host
                // once when the field opens, for exactly this reason (see its own doc) — and this
                // threw it away and re-looked-up by id, so a local namesake lent the band its
                // display name and the chip vanished. Measured: `Message · THE-LOCAL-ONE`.
                let view = app
                    .projects
                    .iter()
                    .find(|view| view.id == target.id && view.host == target.host);
                let label = view.map_or(target.id.as_str(), ProjectView::label);
                render_send_field(f, composer, label, target.host.as_deref(), input);
            }
            _ => {
                if let Some(view) = app.selected_view() {
                    render_send_shelf(
                        f,
                        composer,
                        view.label(),
                        view.host.as_deref(),
                        app.message_drafts
                            .get(&(view.host.clone(), view.id.clone())),
                        message_route(view),
                    );
                    app.composer_hit.set(composer);
                }
            }
        }
    }
}

/// One centred dim-yellow line stating the real size and the minimum — the honest
/// alternative to a frame whose panes have all collapsed to borders. Three rows are
/// reserved (with wrapping) so the message still reads on a very narrow terminal;
/// `Flex::Center` + `Wrap` keep a 1x1 area panic-free.
pub(crate) fn render_too_small(f: &mut Frame, area: Rect) {
    let msg = format!(
        "Terminal too small ({}x{}) · min {MIN_W}x{MIN_H}",
        area.width, area.height
    );
    let [row] = Layout::vertical([Constraint::Length(3)])
        .flex(Flex::Center)
        .areas(area);
    f.render_widget(
        Paragraph::new(
            Line::styled(
                msg,
                Style::default()
                    .fg(agent_manager::theme::soft())
                    .add_modifier(Modifier::DIM),
            )
            .centered(),
        )
        .wrap(Wrap { trim: true }),
        row,
    );
}

/// Columns an overlay gives the host chip, on top of the budget it already spends on the id.
pub(crate) const OVERLAY_HOST_COLS: usize = 20;

/// An overlay title that names a session and, when it is elsewhere, the machine: the id truncated
/// to `id_cols` FIRST, then the chip appended.
///
/// THE ORDER IS THE WHOLE POINT. The first cut decorated the id and left each overlay to truncate
/// the result against its own hand-counted budget (18–28 columns), which put the host at the TAIL —
/// so it was mangled for an ordinary id (`pmtui-9a2adb90 @d…`) and dropped entirely for a long one,
/// which is the bug the naming exists to prevent. Found by review, not by a test: every fixture
/// used a five-column id. See `docs/decisions.md`.
pub(crate) fn overlay_title(id: &str, host: Option<&str>, id_cols: usize) -> String {
    match host {
        Some(host) => format!(
            "{}{}",
            truncate(id, id_cols),
            host_chip(host, OVERLAY_HOST_COLS)
        ),
        None => truncate(id, id_cols),
    }
}

/// `"4"`, or `"4 of 212"` when the list was cut to fit the wire.
///
/// PER LIST, not per document. The audit overlay draws ONE list per tab, so a document-wide
/// "(newest only)" note read as a lie on the tab whose list had not been cut — the Turns tab said
/// `0 (newest only)` while only the decisions were over the bound. Seen on a live two-machine
/// render, not in a test.
pub(crate) fn counted(drawn: usize, total: usize) -> String {
    if total > drawn {
        format!("{drawn} of {total}")
    } else {
        drawn.to_string()
    }
}

/// Does pmd drive the row this confirmation is about? Read from the listing, so a remote row
/// answers for ITS machine — the dialog's restart line promises a pmd cycle only when one happens.
fn confirm_row_is_driven(app: &App, key: &crate::app::RowKey) -> bool {
    app.projects
        .iter()
        .find(|view| view.host == key.0 && view.id == key.1)
        .is_some_and(|view| agent_manager::daemon::pmd_drives_row(view.mode, view.tier))
}

/// Whether THIS row's agent is live, for the remove arm's one warning. Read from the current frame
/// by `RowKey`, not captured when the dialog opened, so an agent that ends while the dialog is up
/// stops being warned about.
///
/// A row that is gone reads NOT live, which is the right answer: there is no agent to stop. `d`
/// refuses a vanished row before opening this dialog anyway (`ConfirmTarget::Gone`). A remote row
/// whose far panes could not be listed reads LIVE, because `session_live` spends its unknown on the
/// safe side — and warning about a kill that may happen is the safe side here too.
fn confirm_row_is_live(app: &App, key: &crate::app::RowKey) -> bool {
    app.projects
        .iter()
        .find(|view| view.host == key.0 && view.id == key.1)
        .is_some_and(|view| view.session_live)
}
