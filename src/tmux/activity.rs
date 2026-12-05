//! Is the agent mid-response, or waiting at its prompt? The pure, panic-free
//! heuristics that read a `capture_tail` snapshot: [`classify_pane`], the spinner
//! and prompt predicates it is built from, and [`has_composer`]. They are one unit
//! because a false Idle is the dangerous direction — it types a nudge into a
//! working agent — so no predicate here can be changed without the others in view.

use super::dialog::{classify_dialog, dialog_option_text};
use super::send_gate::feedback_survey;

/// Whether an interactive claude pane is mid-response or idle at its prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneActivity {
    Busy,
    Idle,
}

/// How many trailing non-empty lines are scanned for activity signals.
///
/// 16: the measured Claude v2.1.x layout puts 8 lines of footer, prompt and separators BELOW the
/// prompt, and older builds print `esc to interrupt` above them. Larger risks a stale spinner from
/// a previous turn vetoing Idle.
pub(super) const PANE_TAIL_LINES: usize = 16;

/// Classify a `capture_tail` snapshot of an interactive claude pane. Pure, panic-free and
/// CONSERVATIVE: `Idle` only at a confidently empty prompt, anything ambiguous `Busy`, so a nudge
/// is never typed mid-response.
///
/// Order matters and must not change: Busy signals are tested FIRST, because the prompt is drawn
/// mid-response too (and is never the last line — a statusline footer sits below it), so only a
/// busy signal can prevent a false Idle.
///   1. Busy on `esc to interrupt`/`ctrl+c to interrupt`, a Braille spinner glyph, or an
///      in-progress spinner line ([`is_busy_spinner_line`]).
///   2. Else Idle if any line is an EMPTY prompt ([`is_empty_prompt_row`]). A claude box holding
///      text is not Idle: plain text cannot tell Claude's dim hint from a draft, and a nudge typed
///      onto a draft submits both — [`classify_pane_styled`](super::classify_pane_styled) can tell.
///   3. Else Busy.
///
/// A feedback survey ([`feedback_survey`]) is always Busy: its options are digit keys.
pub fn classify_pane(capture: &str) -> PaneActivity {
    classify_with(capture, is_empty_prompt_row)
}

/// The body of [`classify_pane`], with clause (2)'s prompt predicate supplied by the caller: the
/// plain classifier accepts only an empty prompt, the styled one any prompt it has then checked
/// for a draft.
pub(super) fn classify_with(capture: &str, prompt_row: fn(&[&str], usize) -> bool) -> PaneActivity {
    let non_empty: Vec<&str> = capture.lines().filter(|l| !l.trim().is_empty()).collect();
    // No content at all ⇒ we cannot confirm an idle prompt ⇒ stay conservative.
    if non_empty.is_empty() {
        return PaneActivity::Busy;
    }
    let start = non_empty.len().saturating_sub(PANE_TAIL_LINES);
    let window = &non_empty[start..];
    // (1) Busy FIRST: the prompt is on screen mid-response too, so these are the
    // only signals that separate "generating" from "waiting". Never reorder.
    for &line in window {
        let lower = line.to_ascii_lowercase();
        if lower.contains("esc to interrupt") || lower.contains("ctrl+c to interrupt") {
            return PaneActivity::Busy;
        }
        if line.chars().any(|c| matches!(c, '\u{2800}'..='\u{28FF}')) {
            return PaneActivity::Busy;
        }
        if is_busy_spinner_line(line) {
            return PaneActivity::Busy;
        }
    }
    // (2) Confident-Idle: an input prompt anywhere in the window awaits input. The row's
    // neighbours are read from the whole capture, so a box rule just above the window still
    // counts.
    if (start..non_empty.len()).any(|at| prompt_row(&non_empty, at)) && !feedback_survey(capture) {
        PaneActivity::Idle
    } else {
        PaneActivity::Busy
    }
}

/// The claude spinner's leading glyph. A RANGE, not a list: the glyph is ANIMATED and cycles
/// through the Dingbats asterisk/sparkle block (U+2722..=U+2743) plus `*` and `·`, so enumerating
/// the glyphs seen so far reads the unseen frames as Idle and nudges a mid-response agent.
///
/// The block deliberately excludes the leads of other claude rows — `●` U+25CF (tool header), `⎿`
/// U+23BF (tool result), box drawing, arrows — so a widened lead cannot pin a transcript row Busy.
pub(super) fn is_spinner_glyph(first: char) -> bool {
    matches!(first, '*' | '·') || ('\u{2722}'..='\u{2743}').contains(&first)
}

/// A spinner-LED status line (see [`is_spinner_glyph`]) that reports work IN PROGRESS.
///
/// Three measured forms, and only the last means done:
///   1. `✻ Mustering…`                      warm-up: ellipsis, no counter ⇒ BUSY
///   2. `✻ Quantumizing… (3s · ↓ 5 tokens)` streaming: + counter          ⇒ BUSY
///   3. `✻ Cogitated for 20s`               FINISHED summary              ⇒ not busy
///
/// The discriminator is the IN-PROGRESS ELLIPSIS, not the counter: the counter appears only once
/// tokens stream, so keying on it reads the first seconds of every turn as Idle. The spinner lead
/// keeps this narrow — ordinary ellipsis-bearing footer and transcript text is not spinner-led.
pub(super) fn is_busy_spinner_line(line: &str) -> bool {
    let line = line.trim_start();
    let spinner_led = line.chars().next().is_some_and(is_spinner_glyph);
    spinner_led
        && (line.contains('…')
            || line.contains("...")
            || line.contains('↓')
            || line.contains('↑')
            || line.to_ascii_lowercase().contains("tokens"))
}

/// Is a COMPOSER on screen — i.e. is there anything in this pane that would accept a
/// typed message?
///
/// Exactly clause (2) of [`classify_pane`]'s activity window, factored out so a caller
/// that needs to know "would `send_keys` land in a text field?" cannot drift from the
/// classifier's prompt vocabulary.
///
/// Deliberately independent of Busy/Idle: claude and codex both keep their composer on
/// screen while generating, so a mid-response pane still has one.
pub fn has_composer(capture: &str) -> bool {
    has_composer_in_tail(capture, PANE_TAIL_LINES)
}

/// Like [`has_composer`], but lets a caller use the full pane tail it explicitly captured.
///
/// Used by pmtui's `s` key, whose trailing `Enter` must never be delivered to a select widget:
/// with a numbered dialog on screen there is no composer, the characters go to the widget's
/// keyboard accelerators, and the Enter CONFIRMS whatever option was pre-highlighted (see
/// [`classify_dialog`](super::classify_dialog), and `job_engine`'s `park_dialog`, which exists
/// because "typing a choice into a live agent is the riskiest action in the system").
pub fn has_composer_in_tail(capture: &str, tail_lines: usize) -> bool {
    let non_empty: Vec<&str> = capture.lines().filter(|l| !l.trim().is_empty()).collect();
    if non_empty.is_empty() {
        return false;
    }
    if classify_dialog(capture).is_some() {
        return false;
    }
    let start = non_empty.len().saturating_sub(tail_lines);
    (start..non_empty.len()).any(|at| is_prompt_row(&non_empty, at))
}

/// A content fingerprint of the TRANSCRIPT REGION of an Idle capture — the lines ABOVE the input
/// prompt — for the heartbeat's two-observation gate to tell a pane that is WAITING from one that
/// only looks idle because its busy marker is off-screen.
///
/// [`classify_pane`] is a single-snapshot heuristic and claude streams with no per-line busy
/// marker, so it reports Idle for a working agent; a working pane's transcript GROWS between two
/// captures while a waiting pane's is byte-stable.
///
/// The footer MUST stay excluded: its counters tick every second even while the agent waits, so a
/// hash covering them is never byte-stable and a genuinely idle session is never nudged. The hash
/// therefore stops at the last [`is_prompt_row`]; with no prompt row it hashes the whole capture.
/// Trailing whitespace is trimmed per line because tmux pads row tails inconsistently.
pub fn idle_fingerprint(capture: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let lines: Vec<&str> = capture.lines().collect();
    let boundary = last_prompt_row(&lines).unwrap_or(lines.len());
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for line in &lines[..boundary] {
        line.trim_end().hash(&mut hasher);
    }
    hasher.finish()
}

/// Stable fingerprint of meaningful pane transcript progress while a worker is Busy.
///
/// The composer and footer are excluded exactly as in [`idle_fingerprint`]. Recognized live
/// spinner/interrupt rows are also excluded because their elapsed seconds, token counters, and
/// animated glyphs change while the underlying work may be completely stuck. New command output,
/// tool results, or response text remains in the hash and therefore restarts the inactivity window.
pub fn progress_fingerprint(capture: &str) -> u64 {
    const FNV_OFFSET: u64 = 0xcbf29ce484222325;
    const FNV_PRIME: u64 = 0x100000001b3;

    let lines: Vec<&str> = capture.lines().collect();
    let boundary = last_prompt_row(&lines).unwrap_or(lines.len());
    let mut hash = FNV_OFFSET;
    for line in &lines[..boundary] {
        let line = line.trim_end();
        if line.trim().is_empty() || is_volatile_busy_line(line) {
            continue;
        }
        for byte in line
            .as_bytes()
            .iter()
            .copied()
            .chain(std::iter::once(b'\n'))
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    hash
}

fn is_volatile_busy_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("esc to interrupt")
        || lower.contains("ctrl+c to interrupt")
        || line.chars().any(|c| matches!(c, '\u{2800}'..='\u{28FF}'))
        || is_busy_spinner_line(line)
}

/// A bare claude prompt: `>` or `❯` followed only by whitespace. The real UI pads
/// it with U+00A0, which `char::is_whitespace` already accepts (as does `trim`).
pub(super) fn is_bare_prompt(line: &str) -> bool {
    let mut chars = line.trim().chars();
    matches!(chars.next(), Some('>') | Some('❯')) && chars.all(char::is_whitespace)
}

/// Is the row at `at` an input prompt that is EMPTY — nothing in it a nudge could be glued onto?
/// Clause (2) of [`classify_pane`]. Claude's empty box draws a bare `❯`, so this is a bare prompt
/// or codex's composer.
fn is_empty_prompt_row(lines: &[&str], at: usize) -> bool {
    is_bare_prompt(lines[at]) || is_codex_composer(lines[at])
}

/// Is the row at `at` an input prompt, whatever it holds? The prompt predicate shared by
/// [`has_composer`], the fingerprints and [`classify_pane_styled`](super::classify_pane_styled). It takes the row's neighbours
/// because claude's prompt is recognised by where it sits, not by what it says.
pub(super) fn is_prompt_row(lines: &[&str], at: usize) -> bool {
    let line = lines[at];
    is_bare_prompt(line) || is_codex_composer(line) || claude_box(lines, at).is_some()
}

/// The index of the last prompt row in `lines`, if any.
fn last_prompt_row(lines: &[&str]) -> Option<usize> {
    (0..lines.len()).rev().find(|&at| is_prompt_row(lines, at))
}

/// Claude's prompt INSIDE ITS INPUT BOX: when the row at `at` is one, the index of the rule that
/// closes the box.
///
/// Recognised by PLACE, not words: the `❯` row's content varies (empty, a rotating dim hint, a
/// draft), so matching its wording broke on every rewording, while a submitted message echoed in
/// the transcript carries the same `❯` lead but never sits between two rules. The top rule may
/// carry a title ([`is_box_top_rule`]).
///
/// Blank rows are skipped, so a raw and a non-empty-filtered capture read alike. A numbered
/// `❯ 1. Yes` row is a dialog choice, never a prompt. Whether the box holds a draft needs a STYLED
/// capture; see `send_gate::claude_draft_in_box`.
pub(super) fn claude_box(lines: &[&str], at: usize) -> Option<usize> {
    let row = lines[at].trim();
    if !row.starts_with('❯') || dialog_option_text(row).is_some() {
        return None;
    }
    let above = lines[..at].iter().rev().find(|l| !l.trim().is_empty())?;
    if !is_box_top_rule(above) {
        return None;
    }
    for (offset, line) in lines[at + 1..].iter().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if is_box_rule(line) {
            return Some(at + 1 + offset);
        }
        // A draft's continuation row is indented; anything else means this is no box.
        if !line.starts_with(char::is_whitespace) {
            return None;
        }
    }
    None
}

/// A horizontal box rule: a run of at least eight `─` and nothing else.
pub(super) fn is_box_rule(line: &str) -> bool {
    let rule = line.trim();
    rule.chars().count() >= 8 && rule.chars().all(|c| c == '─')
}

/// The TOP rule of an input box: a plain [`is_box_rule`], or one with a title set into it — eight+
/// `─`, a space, a title of at most [`BOX_TITLE_MAX`] characters with no `─`, a space, and a
/// closing `─` run, as in `──────── Fix the parser ─`. TraeX labels its box this way on idle boxes
/// too (traex 0.209.1), so requiring a plain rule read such a pane as having no prompt at all. The
/// narrow shape keeps a markdown separator with text in it from opening a box.
pub(super) fn is_box_top_rule(line: &str) -> bool {
    let rule = line.trim();
    if is_box_rule(rule) {
        return true;
    }
    let lead = rule.chars().take_while(|&c| c == '─').count();
    let rest = rule.trim_start_matches('─');
    let tail = rest.trim_end_matches('─');
    let close = rest.chars().count() - tail.chars().count();
    let Some(title) = tail
        .strip_prefix(' ')
        .and_then(|title| title.strip_suffix(' '))
    else {
        return false;
    };
    lead >= 8
        && close >= 1
        && !title.trim().is_empty()
        && title.trim() == title
        && title.chars().count() <= BOX_TITLE_MAX
        && !title.contains('─')
}

/// The longest title [`is_box_top_rule`] accepts in a box's top rule.
const BOX_TITLE_MAX: usize = 80;

/// codex's COMPOSER line — the analogue of claude's bare prompt, and the reason [`is_bare_prompt`]
/// can never detect an idle codex.
///
/// codex leads it with `›` U+203A and NEVER draws it bare: it always carries a rotating
/// placeholder, so the text is a hint and never input.
///
/// A NUMBERED line is excluded: codex marks the selected dialog choice with the same `›`, and
/// without the exclusion the harness would type free text at a pane waiting on a digit (the
/// exclusion keeps both the approval and trust dialogs at `Busy`, routing them to
/// [`classify_dialog`]).
///
/// Presence is the signal, never a count: codex echoes submitted user turns with a `›` lead too.
pub(super) fn is_codex_composer(line: &str) -> bool {
    let trimmed = line.trim();
    match trimmed.strip_prefix('›') {
        // `› 1. Yes, proceed (y)` is a dialog CHOICE, not a prompt awaiting text.
        Some(_) => dialog_option_text(trimmed).is_none(),
        None => false,
    }
}
