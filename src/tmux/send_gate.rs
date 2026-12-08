//! What a pane must show, beyond the shared prompt predicate, before anything is typed into it.
//!
//! [`has_composer`](super::has_composer) answers "is there a prompt?". Typing also needs "will the
//! text land in it ALONE?", and two things can make that false while the prompt is drawn: Claude's
//! feedback survey above the box ([`feedback_survey`]), whose digit keys a typed Message would
//! answer, and a person's unsent draft already in the box ([`claude_draft_in_box`]), which the send
//! would join to ours and submit. pmtui's `s` and pmd's nudge both refuse on either.
//!
//! The draft check reads a STYLED capture (`capture-pane -e`): Claude's hint and a typed draft are
//! the same characters in the same place, and only the hint is drawn dim. Every other check reads
//! [`unstyled`] text. Both engines' "this is chrome, not typed text" rules live here together:
//! [`is_hint_style`] for Claude's dim hint, [`placeholder_drawn`] for Codex's rotating placeholder.
//!
//! [`classify_pane_styled`] is deliberately NOT widened to read Codex's composer: a drafted Codex
//! box would then classify Busy and draw the working glyph on an agent that is doing nothing.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;

use super::activity::{
    PaneActivity, classify_with, claude_box, is_box_top_rule, is_codex_composer, is_prompt_row,
    is_spinner_glyph,
};

/// How a feedback-survey row begins, lowercased. Taken from a production report of another tmux
/// supervisor typing into exactly this pane (Claudfather/Claudlobby#1598), not from a capture of
/// our own: replace it with captured text when one is taken. If the wording differs, the survey
/// is not seen and the send goes ahead, as it did before this check existed.
const SURVEY_LEAD: &str = "how is claude doing this session";

/// How many non-blank rows directly above the box's top rule can hold the survey.
const NOTICE_ROWS: usize = 4;

/// The capture with every escape sequence removed: the plain text every classifier except
/// [`claude_draft_in_box`] reads.
pub fn unstyled(capture: &str) -> String {
    crate::ansi::styled_lines(capture)
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether Claude's feedback survey is drawn by its input box, in an UNSTYLED capture.
///
/// Only the box's surroundings are read: at most [`NOTICE_ROWS`] non-blank rows directly above
/// its top rule, and everything below it. The run above stops at the first row a transcript entry
/// leads (`⏺`, `●`, `⎿`, `❯`, `›`, `>` or a spinner glyph), because the transcript can abut the
/// rule with no blank row between them (see `FIXTURE_CLAUDE_STYLED_AFTER_TURN`). A row must
/// BEGIN with the survey's question, so an answer that quotes it mid-sentence cannot block.
pub fn feedback_survey(capture: &str) -> bool {
    let lines: Vec<&str> = capture.lines().collect();
    let Some(at) = (0..lines.len())
        .rev()
        .find(|&at| claude_box(&lines, at).is_some())
    else {
        return false;
    };
    let Some(top) = (0..at).rev().find(|&i| is_box_top_rule(lines[i])) else {
        return false;
    };
    let above = lines[..top]
        .iter()
        .rev()
        .filter(|line| !line.trim().is_empty())
        .take(NOTICE_ROWS)
        .take_while(|line| !is_transcript_entry(line));
    above.chain(&lines[at..]).any(|line| {
        line.trim_start()
            .to_ascii_lowercase()
            .starts_with(SURVEY_LEAD)
    })
}

/// A row that opens a transcript entry: the agent's answer, a tool result, an echoed message or a
/// spinner line.
fn is_transcript_entry(line: &str) -> bool {
    line.trim_start().chars().next().is_some_and(|lead| {
        matches!(lead, '⏺' | '●' | '⎿' | '❯' | '›' | '>') || is_spinner_glyph(lead)
    })
}

/// [`classify_pane`](super::classify_pane) for a STYLED capture: the same verdict, except that a
/// prompt whose box holds only Claude's dim hint is Idle, and a box holding a person's draft is
/// Busy.
///
/// Plain text cannot tell the hint from a draft, so the plain classifier counts only an EMPTY box
/// as Idle. This one can, so a fresh session showing its hint — or an engine whose box always holds
/// one — becomes nudgeable without making a drafted box nudgeable too. A capture with no styles
/// (a test driver's) reads every hint as a draft, which is the safe direction.
///
/// It also fails closed on a dialog. This is the verdict every typing path reads last, and it
/// accepts a box whatever it holds, so a dialog drawn inside a box must never reach the draft
/// check as a prompt.
pub fn classify_pane_styled(styled: &str) -> PaneActivity {
    let plain = unstyled(styled);
    if super::dialog::classify_dialog(&plain).is_some() {
        return PaneActivity::Busy;
    }
    match classify_with(&plain, is_prompt_row) {
        PaneActivity::Idle if claude_draft_in_box(styled) => PaneActivity::Busy,
        activity => activity,
    }
}

/// Whether the pane shows the agent EXECUTING.
///
/// NOT [`classify_pane_styled`], though it is assembled from the same parts, and the difference is
/// the QUESTION rather than the evidence. That one answers "may I type here?", where a dialog and a
/// human's unsent draft are both `Busy` because typing into either destroys something. This one
/// answers "is the agent working?", where a dialog is a question WAITING for a human — NOT work,
/// and reporting it as work is worse than saying nothing: the row that needs a human looks busy,
/// and the listing's frozen-ledger correction overwrites its `needs you` with `working`.
///
/// A DRAFT IN THE BOX IS NOT TESTED HERE, and the first cut of this predicate got that wrong. The
/// gate checks it because typing over a person's half-written message destroys it; but claude keeps
/// its composer on screen and QUEUES typed input for the whole turn, so a draft sitting above a
/// streaming transcript is the ordinary case — and excluding it called a plainly working agent
/// idle, which is the very symptom this predicate was written to fix. It also bought nothing: a
/// drafted box IS an `is_prompt_row`, so an idle drafted pane already answers `Idle` below. A
/// review caught it by deleting the branch and watching every test stay green.
///
/// AN EMPTY CAPTURE IS NOT WORK EITHER. `capture_tail_styled` maps a nonzero tmux exit to `Ok("")`
/// so the render path can degrade, and `classify_with` answers `Busy` for a capture with no content
/// so an unreadable pane is never called idle — each right for its own reader, and together a false
/// green on a pane that has gone.
/// → `docs/decisions.md`, "a blank capture is no evidence of work".
pub fn pane_is_executing(styled: &str) -> bool {
    if styled.trim().is_empty() {
        return false;
    }
    let plain = unstyled(styled);
    if super::dialog::classify_dialog(&plain).is_some() {
        return false;
    }
    classify_with(&plain, is_prompt_row) == PaneActivity::Busy
}

/// [`classify_pane_styled`] on a fresh styled capture of `session`, for a caller that reads the
/// pane's PLAIN capture for everything else. The two are separate captures on purpose: the plain
/// readers (dialog recognition, fingerprints) compare their text with later plain captures, and
/// text rebuilt from a styled capture need not match it byte for byte. A capture that fails is
/// Busy.
pub fn styled_activity(driver: &dyn super::Driver, session: &str, lines: usize) -> PaneActivity {
    driver
        .capture_tail_styled(session, lines)
        .map_or(PaneActivity::Busy, |styled| classify_pane_styled(&styled))
}

/// Whether Claude's input box holds unsent text, read from a STYLED capture.
///
/// Measured on Claude Code v2.1.296: an empty box's hint is drawn with SGR 2 (dim) — `❯
/// ESC[2mTry "how do I log an error?"` — while typed text carries no style, and a multi-line draft
/// continues on indented rows inside the box. So any non-whitespace, non-dim character after the
/// `❯` lead is a person's draft; a grey foreground counts as dim too ([`is_hint_style`]).
///
/// Reads the LAST box, the live one. With no Claude box (a bare prompt, or Codex) it reports no
/// draft. An unstyled capture shows the hint as plain text and so reads as a draft: the safe way.
pub fn claude_draft_in_box(styled: &str) -> bool {
    let lines = crate::ansi::styled_lines(styled);
    let rows: Vec<String> = lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect()
        })
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let Some((at, close)) = (0..rows.len())
        .rev()
        .find_map(|at| claude_box(&rows, at).map(|close| (at, close)))
    else {
        return false;
    };
    lines[at..close].iter().enumerate().any(|(offset, line)| {
        let cells = line
            .spans
            .iter()
            .flat_map(|span| span.content.chars().map(move |ch| (ch, span.style)));
        // The prompt row's first visible character is the `❯` lead itself.
        let skip = usize::from(offset == 0);
        cells
            .filter(|(ch, _)| !ch.is_whitespace())
            .skip(skip)
            .any(|(_, style)| !is_hint_style(style))
    })
}

/// Whether CODEX's live composer holds anything that is not its own rotating placeholder.
///
/// The text-free question `pane_refusal` can ask, so a send is refused onto a Codex box that is
/// already holding unsent text instead of being appended to it. Without this, a `send_keys` that
/// bailed on an unsubmittable draft is reported as "ask again under the same arguments", and
/// asking again DOUBLES the text in that box.
///
/// Reads the last `›` row, the live one. A dialog-option row is never a draft
/// ([`is_codex_composer`] is false on it); a `[Pasted Content ` label always is; the dim
/// placeholder never is ([`placeholder_drawn`]).
pub fn codex_draft_in_box(styled: &str) -> bool {
    let lines = crate::ansi::styled_lines(styled);
    let rows: Vec<String> = lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect()
        })
        .collect();
    let Some(at) = (0..rows.len())
        .rev()
        .find(|&at| is_codex_composer(&rows[at]))
    else {
        return false;
    };
    let draft = rows[at]
        .trim()
        .strip_prefix('›')
        .map(str::trim)
        .unwrap_or_default();
    if draft.starts_with("[Pasted Content ") {
        return true;
    }
    // A ROW WITH NO STYLE AT ALL ANSWERS NOTHING, so it is not a draft. Failing closed here made
    // the real-tmux dispatch acceptance (a stub printing a plain `› Ready`) refuse every send
    // forever at exit 3 — a refusal on pane CONTENT is not retryable. Production always passes a
    // styled capture, where codex's placeholder is dim and typed text is not.
    if lines[at]
        .spans
        .iter()
        .all(|span| span.style == Style::default())
    {
        return false;
    }
    if placeholder_drawn(&lines[at]) {
        return false;
    }
    !draft.is_empty()
}

/// Whether the composer row's first visible character after its `›` lead is drawn dim, the style
/// Codex gives its placeholder and never typed text.
///
/// Codex's answer to the question [`is_hint_style`] answers for Claude. Both engines draw chrome
/// in the composer that a naive "is the box non-empty" check reads as a human's draft.
pub(super) fn placeholder_drawn(row: &Line<'_>) -> bool {
    row.spans
        .iter()
        .flat_map(|span| span.content.chars().map(move |ch| (ch, span.style)))
        .skip_while(|(ch, _)| ch.is_whitespace())
        .skip(1)
        .find(|(ch, _)| !ch.is_whitespace())
        .is_some_and(|(_, style)| style.add_modifier.contains(Modifier::DIM))
}

/// Whether a cell is drawn the way a hint is: dim (SGR 2), or in a grey foreground.
///
/// v2.1.296 draws its hint with SGR 2, but a build that greys it with a colour instead
/// (`ESC[38;5;244m`, as the box rules are drawn) must not read as a permanent draft. Typed text
/// is drawn in the default colour; a highlighted slash command keeps a saturated one, so only a
/// grey counts. White is not a hint colour.
fn is_hint_style(style: Style) -> bool {
    if style.add_modifier.contains(Modifier::DIM) {
        return true;
    }
    match style.fg {
        Some(Color::DarkGray | Color::Gray) => true,
        Some(Color::Indexed(index)) => index == 8 || (232..=250).contains(&index),
        Some(Color::Rgb(r, g, b)) => {
            let (lo, hi) = (r.min(g).min(b), r.max(g).max(b));
            hi - lo <= 16 && hi <= 200
        }
        _ => false,
    }
}
