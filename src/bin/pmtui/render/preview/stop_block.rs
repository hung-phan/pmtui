//! The PREVIEW's `Stops` block: the decisions a human has to act on, built BEFORE the log
//! and so RESERVED out of its height. Its own file because the three caps that keep that
//! reservation honest — how many stops, how many rows each, and how much of the pane the
//! block may take at all — are the whole of its logic.

use crate::*;

/// At most this many stops are reserved in the PREVIEW's `Stops` tail; the rest
/// are summarised as `+N more` so a pile-up can never starve the log.
pub(crate) const PREVIEW_MAX_STOPS: usize = 5;

/// The rows of the PREVIEW's pinned `Stops` block, or an empty `Vec` when the row has no
/// open stop. Never grows past HALF of `inner`, because this block's height is taken out of
/// the transcript's.
pub(crate) fn preview_stop_block(
    v: &ProjectView,
    inner: Rect,
    lvl: attention::Level,
) -> Vec<Line<'static>> {
    let dim = Style::default().add_modifier(Modifier::DIM);
    let inner_w = inner.width;
    // NOTHING TO SHOW ON A ROW NOTHING DRIVES: `s`'s gate is `answer_reaches_the_agent`, so on an
    // undriven row this panel offered options to a key that refuses, and nothing reads `answers.json`
    // for that row — an answer would strand. The daemon's OWN predicate, so the panel cannot disagree
    // with the key. Two caps keep the free text from stealing the transcript's rows, since this
    // block's height is reserved out of the log's: at most PREVIEW_MAX_STOPS, and at most HALF the pane.
    let driven = agent_manager::daemon::pmd_drives_row(v.mode, v.tier);
    let mut stops: Vec<Line> = Vec::new();
    if !v.stops.is_empty() && driven {
        let text_w = usize::from(inner_w).saturating_sub(2);
        // Half the pane, minus the section rule and a possible `+N more` row; at least one row so a
        // single stop's header always survives a tiny pane. A squeezed stop degrades down the ladder in
        // `stop_preview_lines` (header, question, options — whole leading rows only), never a half-row.
        let row_budget = usize::from(inner.height / 2).saturating_sub(2).max(1);
        let mut shown = 0usize;
        let mut rows: Vec<Line> = Vec::new();
        let considered = v.stops.len().min(PREVIEW_MAX_STOPS);
        let mut left = row_budget;
        for (i, s) in v.stops.iter().take(PREVIEW_MAX_STOPS).enumerate() {
            // Reserve ONE row for every stop after this one, so a second decision can never be
            // swallowed whole by a verbose first one — the count in `+N more` is a poor
            // substitute for a row that names it. The first stop is the one being acted on, so
            // it gets everything that reservation leaves.
            let mine = left.saturating_sub(considered - i - 1);
            if mine == 0 {
                break; // out of budget — the rest fall into `+N more`
            }
            // A blank row BETWEEN stops, on the same terms as the one inside them: only when a
            // row is genuinely spare. Two decisions running flush together are harder to tell
            // apart than two paragraphs, because both start with a severity chip.
            let sep = usize::from(i > 0 && mine > 1);
            let entry = stop_preview_lines(s, text_w, mine - sep);
            if sep == 1 && !entry.is_empty() {
                rows.push(Line::raw(""));
                left = left.saturating_sub(1);
            }
            left = left.saturating_sub(entry.len());
            rows.extend(entry);
            shown += 1;
        }
        let hidden = v.stops.len().saturating_sub(shown);
        // The rule over the block a human must act on carries the ROW'S SEVERITY (it was the same quiet
        // accent as the `Log` rule) and NAMES THE KEY: the block is capped at half the pane with its
        // question and options truncated, so a human at a clipped decision needs the way to the rest.
        stops.push(section_line_styled(
            // Names what the key DOES, not `a answers` (which read as "a-answers", a noun). User:
            // *"It is confusing … update the message like Stops for answers"*.
            "stops \u{b7} press s to answer",
            inner_w,
            if lvl.is_filled() {
                lvl.label_style()
            } else {
                Style::default().fg(agent_manager::theme::accent())
            },
        ));
        stops.extend(rows);
        if hidden > 0 {
            stops.push(Line::styled(format!("  +{hidden} more"), dim));
        }
    }
    stops
}
