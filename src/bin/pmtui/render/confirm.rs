//! The confirm overlay, for the two actions that END a running agent (`d` remove, `r`
//! restart). Both arms are prose a human reads before pressing `y`, and the column counts
//! in the notes below are why it is prose that must not be edited casually.

use crate::*;

/// Remove-confirmation overlay.
/// Columns the confirmation spends on the id before it appends the machine. 24 plus a 20-column
/// chip plus the longest lead-in (`Apply …'s commit to this checkout?`) wraps to a second row of
/// the seven `overlay_h(4)` grants for a three-line body, which it absorbs.
const CONFIRM_ID_COLS: usize = 24;

/// `driven` says whether pmd drives THIS row, because the restart arm promises a pmd cycle and a
/// Standard row never gets one — the dialog said "Stops pmd … restarts pmd" over an action that
/// does not touch pmd at all, which is the one line a human reads before pressing `y`.
///
/// `live` is the SAME DEFECT, found later in the remove arm: it claimed "The agent is still live"
/// for every row, offline ones included, having never been told. Its doc here even said it was only
/// shown for a live session. A far host read the opposite pair — a row drawn `offline` whose `d`
/// said live — and the row half of that is fixed separately.
/// → `docs/decisions.md`, "a confirmation states what this row's action does, not what the common
/// case does".
pub(crate) fn render_confirm(
    f: &mut Frame,
    area: Rect,
    id: &str,
    host: Option<&str>,
    what: Confirmable,
    driven: bool,
    live: bool,
) {
    // THE SUBJECT OF EVERY ARM BELOW, and the reason the first line's length is now VARIABLE: the
    // id is truncated to a budget and the machine appended after it, so `@host` is never the part
    // that gets cut. The column counts in the comments below are for the two FIXED lines.
    let id = overlay_title(id, host, CONFIRM_ID_COLS);
    // Red, and the only overlay whose accent is not its own idea: `attention`'s Hard
    // hue, because these are the modals that end a running agent.
    let (title, hint) = match what {
        Confirmable::Remove => ("Confirm remove", "y remove \u{b7} any other key cancels"),
        Confirmable::Restart => ("Confirm restart", "y restart \u{b7} any other key cancels"),
        Confirmable::Apply => ("Confirm apply", "y apply \u{b7} any other key cancels"),
    };
    let inner = draw_overlay_frame(
        f,
        area,
        64,
        // Four, not three: this overlay still `.wrap()`s its prose, and the "still
        // live" line runs to 54 columns against the 58 it gets — one wrap away from
        // pushing the last line out. The FIRST line is no longer countable here: it
        // carries the id and the machine, so it may take a second row of its own.
        overlay_h(4),
        title,
        agent_manager::theme::hard(),
        hint,
    );
    let body = Text::from(match what {
        Confirmable::Remove => vec![
            Line::styled(
                format!("Delete {id}?"),
                Style::default()
                    .fg(agent_manager::theme::hard())
                    .add_modifier(Modifier::BOLD),
            ),
            // 54 columns against the 58 this body gets, and the offline line is 43, so neither
            // wraps. See the `overlay_h(4)` note above for why that margin matters here.
            Line::raw(if live {
                "The agent is still live \u{2014} this kills its tmux session."
            } else {
                "No agent is running, so nothing is stopped."
            }),
            // IT NAMES WHAT IT DELETES, because this is the only warning. It used to read
            // "(.project-state kept…)" and that is no longer true: the session's own subtree —
            // its goal, answers, decision record and transcript — goes with the row, and no
            // screen can reach any of it afterwards. 53 columns against the 60 this body gets.
            Line::styled(
                "(deletes this session's state; source files untouched)",
                Style::default().add_modifier(Modifier::DIM),
            ),
        ],
        // Says what it COSTS (the turn in flight) and what it KEEPS (the
        // conversation), because "restart" alone tells you neither.
        Confirmable::Restart => vec![
            Line::styled(
                format!("Restart {id}'s agent?"),
                Style::default()
                    .fg(agent_manager::theme::hard())
                    .add_modifier(Modifier::BOLD),
            ),
            // Names the CHAT explicitly: it is a second claude the human may be in the middle
            // of, and it is not obvious that "restart the agent" reaches it. Both lines are
            // inside the 60 columns the frame gives this body (58 and 55).
            Line::raw(if driven {
                "Stops pmd, ends the agent + chat panes, restarts pmd."
            } else {
                "Ends the agent + chat panes and starts the agent again."
            }),
            // 57 columns against the 60 the frame gives it. The first draft ran to 61
            // and wrapped onto a second row mid-phrase ("a reply in flight is / lost"),
            // which a real render caught and no unit test would have.
            Line::styled(
                "(resumes the same conversation; a reply in flight is lost)",
                Style::default().add_modifier(Modifier::DIM),
            ),
        ],
        // The one confirm here that WRITES to the human's own files rather than ending an agent, so it
        // says which tree moves and that a conflict costs them nothing.
        Confirmable::Apply => vec![
            Line::styled(
                format!("Apply {id}'s commit to this checkout?"),
                Style::default()
                    .fg(agent_manager::theme::hard())
                    .add_modifier(Modifier::BOLD),
            ),
            Line::raw("Cherry-picks its commit onto the project's current branch."),
            Line::styled(
                "(a conflict is aborted; your checkout is left as it is)",
                Style::default().add_modifier(Modifier::DIM),
            ),
        ],
    });
    f.render_widget(Paragraph::new(body).wrap(Wrap { trim: true }), inner);
}

/// "Create directory?" — the create-flow confirm shown when the form names a folder that does not
/// exist yet. CYAN like the create overlay it interrupts (not the red of the destructive
/// [`render_confirm`]), because this MAKES a folder rather than ending an agent, and here `y`/enter
/// confirm. The path shows its TAIL when too long, since the new folder's name — the part worth
/// checking before you make it — sits at the end.
pub(crate) fn render_confirm_create_dir(f: &mut Frame, area: Rect, dir: &str) {
    let inner = draw_overlay_frame(
        f,
        area,
        72,
        overlay_h(4),
        "Create directory?",
        agent_manager::theme::accent(),
        "y / enter create \u{b7} any other key goes back",
    );
    let shown = truncate_left(dir, usize::from(inner.width));
    let body = Text::from(vec![
        Line::raw("This folder does not exist yet:"),
        Line::styled(
            shown,
            Style::default()
                .fg(agent_manager::theme::accent())
                .add_modifier(Modifier::BOLD),
        ),
        Line::styled(
            "Create it and set up the session here?",
            Style::default().add_modifier(Modifier::DIM),
        ),
    ]);
    f.render_widget(Paragraph::new(body).wrap(Wrap { trim: true }), inner);
}
