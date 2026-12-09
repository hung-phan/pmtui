//! An open stop as a human reads it: the question and its numbered options, laid out
//! into whatever row budget the caller has. Shared by the preview's compact block and
//! the answer overlay, together with the wrapping both do — one layout, so the screen
//! that shows a decision and the screen that takes it cannot disagree about it.

use crate::*;
// `stop_product_text` lives in `agent_manager::state` beside `Stop`, so the library's own
// `escalation::Escalation::for_stops` shares the bare-`kind` fallback rather than copying it — in
// two copies, a synthesized park once told a human `[stop-…] confirm_done` and nothing else.
use agent_manager::state::stop_product_text;
use unicode_segmentation::UnicodeSegmentation;

/// The rows one stop contributes to the pinned `Stops` block, laid out into the `budget` rows it has
/// been given. Never exceeds `budget`: this block's height is RESERVED out of the transcript's, so a
/// stop that grew freely would push the log off screen. There is no per-STOP cap — a flat 3 rows left
/// the block using 3 of the 11 rows it was entitled to on a 26-row pane.
///
/// A fixed priority ladder:
/// 1. the header — risk glyph, risk word, kind — with the id demoted to a dim tail;
/// 2. every option on its own row, when they fit with a row left over for the question;
/// 3. the question, WRAPPED into whatever remains.
///
/// Options outrank extra question rows (each is short and they are the actionable half), but the
/// question wins the very last spare row — and `a` shows all of it either way.
pub(crate) fn stop_preview_lines(s: &Stop, text_w: usize, budget: usize) -> Vec<Line<'static>> {
    if budget == 0 {
        return Vec::new();
    }
    let dim = Style::default().fg(agent_manager::theme::rule());
    let risk = policy::effective_risk(s);
    // A GLYPH PER RISK, from the same vocabulary the buckets use, so severity is a shape here too
    // and not only a hue.
    let (risk_glyph, risk_style) = match risk {
        RiskClass::Hard => ("\u{2715}", attention::fill_hard()),
        RiskClass::Medium => (
            "\u{25d0}",
            Style::default().fg(agent_manager::theme::soft()),
        ),
        RiskClass::Low => (attention::LOW_RISK, attention::text_dim()),
    };
    let question = stop_product_text(s);
    // Severity and subject FIRST, which is the order a human reads them in.
    //
    // The severity chip's padding lives INSIDE the styled span and the two-space gap OUTSIDE it:
    // `attention::fill_hard` is a REVERSED fill, so a gap inside the style is part of the coloured
    // block and `hard` and `confirm_done` render glued together. Same shape as `keychip`.
    let mut header = vec![
        Span::styled(format!(" {risk_glyph} {} ", risk_str(risk)), risk_style),
        Span::raw("  "),
    ];
    // The kind stays dim when there's a question beneath it and undimmed when it IS the
    // body — an older ledger with no text of any kind still reads as it always did.
    header.push(if question.is_empty() {
        Span::raw(s.kind.clone())
    } else {
        Span::styled(s.kind.clone(), dim)
    });
    // The id, DIM and last: reference material (it ties the row to `answers.json`, the pmd log and an
    // escalation), shown only when it does not crowd out the words. ` ✕ hard ` + gap + the kind.
    let used = 4 + risk_str(risk).len() + 2 + text_cols(&s.kind);
    if used + text_cols(&s.id) + 3 <= text_w {
        header.push(Span::styled(format!("   {}", s.id), dim));
    }
    let mut out = vec![Line::from(header)];

    let left = budget - 1;
    if left == 0 {
        return out;
    }
    // The body is indented two columns under the header, so the wrap width is not `text_w`.
    let body_w = text_w.saturating_sub(2);
    let q_want = if question.is_empty() {
        0
    } else {
        wrap_all(question, body_w).len()
    };
    let n = s.options.len();
    // ONE spare row goes to the question (see the ladder above). Otherwise all the options if they
    // fit with a row to spare, else compacted onto one — a PARTIAL list reads as a shorter list.
    let opt_rows = if n == 0 || (left == 1 && q_want > 0) {
        0
    } else if n < left {
        // `n < left`, i.e. `n + 1 <= left`: all the options AND a row left for the question.
        n
    } else {
        1
    };
    let q_rows = q_want.min(left - opt_rows);
    // A BLANK ROW between the prose and the choices, taken ONLY from a genuinely spare row: buying it
    // with a question row would trade a separator for an elided sentence, and with an option row it
    // would hide a choice. On a tight pane the rows stay flush and the spacing is the first to go.
    let gap = usize::from(q_rows > 0 && opt_rows > 0 && q_rows + opt_rows < left);
    for row in wrap_clamped(question, body_w, q_rows) {
        out.push(Line::raw(format!("  {row}")));
    }
    if gap == 1 {
        out.push(Line::raw(""));
    }
    if opt_rows == n && n > 0 {
        for (i, opt) in s.options.iter().enumerate() {
            out.push(Line::styled(
                format!("  {} {}", i + 1, truncate(opt, body_w.saturating_sub(2))),
                dim,
            ));
        }
    } else if opt_rows == 1 {
        out.push(Line::styled(
            format!("  {}", truncate(&numbered_options(&s.options), body_w)),
            dim,
        ));
    }
    out
}

/// The agent's offered choices as one compact `1) a  2) b` line, in the order it
/// listed them, so a human can answer with a number instead of re-reading the pane.
pub(crate) fn numbered_options(options: &[String]) -> String {
    options
        .iter()
        .enumerate()
        .map(|(i, o)| format!("{}) {}", i + 1, o.trim()))
        .collect::<Vec<_>>()
        .join("  ")
}

/// Wrap `s` to `width` with no row budget, so every character remains available to the
/// scrolling Answer body. The computed ceiling is input-derived: even at width one, wrapping can
/// never require more rows than characters plus one. Reusing [`wrap_clamped`] keeps word breaks and
/// Unicode handling identical to fixed-budget surfaces without an arbitrary truncation threshold.
pub(crate) fn wrap_all(s: &str, width: usize) -> Vec<String> {
    wrap_clamped(s, width, s.chars().count().saturating_add(1))
}

/// Hard-wrap `s` into AT MOST `max_lines` rows of `width` columns, ellipsising the
/// last row when text remains. Breaks on whitespace where it can and mid-word only
/// for a word longer than the row. Used where the row budget is fixed and wrapping
/// must never grow the widget; [`wrap_all`] supplies an input-derived ceiling for scrolling
/// surfaces that preserve every character.
pub(crate) fn wrap_clamped(s: &str, width: usize, max_lines: usize) -> Vec<String> {
    if width == 0 || max_lines == 0 {
        return Vec::new();
    }
    let mut rows: Vec<String> = Vec::new();
    let mut rest = s.trim();
    while !rest.is_empty() && rows.len() < max_lines {
        // COLUMNS, NOT CHARS. `width` is a column budget — every caller passes one and draws the
        // result with no wrapping of its own — so counting chars overflowed the row by one cell
        // per double-width glyph, and ratatui clipped the overflow: those characters appeared on
        // NO row at all. The accumulation walks grapheme clusters, the same way `truncate` does,
        // because a cluster is what the buffer draws as a unit (`⚠` + U+FE0F is two cells as a
        // cluster and one as separate chars). The break is still the last whitespace that fits,
        // else a hard cut for a single word longer than the row.
        // → `docs/decisions.md`, "a row budget is columns".
        let mut fits_whole = true;
        let mut used = 0usize;
        // Byte offset of the cut, and of the last whitespace cluster that still fits.
        let mut cut = rest.len();
        let mut last_space: Option<usize> = None;
        for (offset, cluster) in rest.grapheme_indices(true) {
            let w = text_cols(cluster);
            let whitespace = cluster.chars().all(char::is_whitespace);
            if used + w > width {
                fits_whole = false;
                // THE OVERFLOWING CLUSTER IS ITSELF A BREAK when it is whitespace: the row ends
                // exactly full and the space is consumed by the `trim_start` below. The original
                // char loop got this from scanning `chars[..=width]` INCLUSIVELY, and dropping
                // that cost "one two three" at width 7 its "one two" first row.
                cut = offset;
                if !whitespace {
                    cut = last_space.unwrap_or(offset);
                }
                // A CLUSTER WIDER THAN THE WHOLE BUDGET STILL HAS TO BE CONSUMED. At `offset == 0`
                // with no earlier break the cut is zero, the row is EMPTY and `rest` is unchanged,
                // so every remaining row is blank and that cluster — and everything after it —
                // appears on no row at all: the very defect this function was fixed for, at the
                // narrow end. Measured: `wrap_clamped("日本語", 1, 4)` gave `["", "", "", "…"]`.
                // Taking it alone OVERFLOWS a one-column row, which is the honest choice: the
                // alternative loses the text, and `wrap_all`'s scrolling callers are promised
                // every character. The char loop could not reach this, because a char always fits.
                if cut == 0 {
                    cut = offset + cluster.len();
                }
                break;
            }
            if whitespace && offset > 0 {
                last_space = Some(offset);
            }
            used += w;
        }
        if fits_whole {
            rows.push(rest.to_string());
            rest = "";
            break;
        }
        rows.push(rest[..cut].trim_end().to_string());
        rest = rest[cut..].trim_start();
    }
    // Text left over with no rows to spare: mark the elision on the last row.
    if !rest.is_empty()
        && let Some(last) = rows.last_mut()
    {
        *last = truncate(&format!("{last} {rest}"), width);
    }
    rows
}
