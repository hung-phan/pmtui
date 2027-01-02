//! How a value becomes the text, glyph or colour on screen: the tier chips,
//! the status category a row sorts and colours by, the
//! age label, the width-aware string helpers (`text_cols`, `truncate`) every pane fits
//! its content with, and `input_line` (the shared one-row text field, caret and all).
//! The string helpers are pure, so what the screen says is asserted without drawing.

use crate::*;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// First meaningful line of human intent, normalized for one-line Task titles.
pub(crate) fn intent_title(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(advise::sanitize_control_bytes)
        .filter(|line| !line.is_empty())
}

/// The dashboard status shown when Enter finds no live wake to watch: explain
/// that the loop wakes on its cadence and point at the actions that apply.
/// Includes the cadence seconds when the registry entry records one.
pub(crate) fn no_wake_status(name: &str, cadence_s: Option<u64>) -> String {
    match cadence_s {
        Some(s) => format!(
            "{name}: no wake running right now — it runs every {s}s; Enter to watch when one is live · s answer · d close"
        ),
        None => format!(
            "{name}: no wake running right now — Enter to watch when one is live · s answer · d close"
        ),
    }
}

/// The SESSIONS row's one-letter tier chip — the scannable form, kept short because it
/// sits inside a fixed-width row. The preview spells it out (see [`autopilot_state`]).
pub(crate) fn tier_tag(t: Option<Tier>) -> &'static str {
    match t {
        Some(Tier::Autopilot) => "A",
        Some(Tier::Standard) => "S",
        None => "?",
    }
}

pub(crate) fn risk_str(rc: RiskClass) -> &'static str {
    match rc {
        RiskClass::Low => "low",
        RiskClass::Medium => "medium",
        RiskClass::Hard => "hard",
    }
}

/// The primary activity label shown in both the session row and selected preview.
/// A detached decider consult is active Autopilot work even while the worker itself is
/// parked in `Monitoring`, so name that work instead of exposing the implementation park.
pub(crate) fn primary_status_label(v: &ProjectView) -> &'static str {
    if v.enabled
        && v.tier == Some(Tier::Autopilot)
        && !v.posture.needs_attention()
        && v.decider_live
    {
        "reviewing"
    } else if v.enabled
        && v.tier == Some(Tier::Autopilot)
        && !v.posture.needs_attention()
        && v.advice_inflight.is_some()
    {
        "review pending"
    } else {
        posture_word(v.posture)
    }
}

/// A posture AS A PERSON READS IT, which is not always the word it travels as.
///
/// `Fresh` DRAWS AS `idle`. The two words answer different questions and the product was using the
/// wrong one: `fresh` reads as "this session is new", and what it reports is that the harness has
/// nothing in flight — no turn, no nap, no open decision. A Standard session somebody has worked in
/// all week draws it, because `pmd_drives_row` is false there and so nothing ever moves the ledger
/// off idle. `idle` is also what the top bar's own count already calls these rows.
///
/// THE WIRE WORD IS UNCHANGED. `SessionSummary::state` still carries `fresh`
/// (`src/view/summary.rs`), so `--json`, a remote listing and `Posture::from_label` all keep the
/// spelling every shipped build knows — an older dashboard reading a newer host would otherwise fall
/// back to `UNKNOWN_POSTURE`, which is `Running`, and draw a quiet far row as busy.
/// → `docs/decisions.md`, "fresh draws as idle, and travels as fresh".
pub(crate) fn posture_word(posture: Posture) -> &'static str {
    match posture {
        Posture::Fresh => "idle",
        other => other.label(),
    }
}

/// Compact, observable decider activity for the primary view. This contains only durable
/// harness facts: consult id, elapsed wall time, and sibling decisions still queued.
pub(crate) fn current_decider_activity(v: &ProjectView, now: Epoch) -> Option<String> {
    let Some(inflight) = v.advice_inflight.as_ref() else {
        let queued = v.advice_queue.len();
        return (queued > 0).then(|| {
            let noun = if queued == 1 { "decision" } else { "decisions" };
            format!("{queued} {noun} queued")
        });
    };
    let queued = v
        .advice_queue
        .iter()
        .filter(|queued| !inflight.stop_ids.contains(&queued.stop_id))
        .count();
    let elapsed = v
        .decider_runs
        .iter()
        .rev()
        .find(|run| run.seq == inflight.seq)
        .map(|run| format_duration_hms(now.saturating_sub(run.started_at).max(0)));
    let timing = elapsed
        .map(|elapsed| format!("{elapsed} elapsed"))
        .unwrap_or_else(|| "in progress".to_string());
    let activity = if v.decider_live {
        "reviewing"
    } else {
        "pending"
    };
    Some(format!(
        "decision #{} · {activity} {timing} · {queued} queued",
        inflight.seq
    ))
}

fn format_duration_hms(total_seconds: i64) -> String {
    let hours = total_seconds / 3_600;
    let minutes = total_seconds % 3_600 / 60;
    let seconds = total_seconds % 60;
    format!("{hours:02}:{minutes:02}:{seconds:02}")
}

/// Which of the FOUR glanceable buckets a project falls into — the SAME partition [`counts`] uses,
/// so the list glyphs and the header counts can never disagree.
/// `0` = needs-you/waiting, `1` = running/live, `2` = idle/done, `3` = stuck.
pub(crate) fn status_category(v: &ProjectView) -> u8 {
    if !v.enabled {
        // A PAUSED row is doing nothing: idle bucket, dim `○`. Deliberately it also stops adding to
        // `◐ N need you` — that count is a call to action about what is live. The ROW still says
        // `paused !!`, so an unanswered question stays visible where it belongs.
        return 2;
    }
    if v.posture == Posture::Stuck {
        // BEFORE `needs_attention()`, which is true for Stuck as well as NeedsYou.
        3
    } else if v.posture.needs_attention() {
        0
    } else if crate::render::terminal_known_gone(v)
        && (v.host.is_some() || v.agent_working == Some(false))
    {
        // A TERMINAL THAT IS GONE CANNOT BE WORKING, so the header counts it idle and agrees with
        // the `offline` the row draws from the same predicate. The two disagreed on BOTH machines:
        // a remote autopilot row whose host no longer listed the pane, and a LOCAL autopilot row on
        // a `Running` posture its ledger froze — that one drew `○ offline` while being tallied
        // under `● N running`, seen on the UI gallery's own fleet, because the `Running | Working`
        // arm below reads the posture alone.
        //
        // The local conjunct is what `refresh` actually produces for a missing pane
        // (`merge_activity` maps `Missing` to `Some(false)`), NOT a second opinion about liveness:
        // dropping it would re-bucket every fixture that leaves `agent_working` unset.
        2
    } else if v.host.is_some() && !agent_manager::daemon::pmd_drives_row(v.mode, v.tier) {
        // AN UNDRIVEN REMOTE ROW IS RUNNING ONLY IF ITS HOST SAYS SO, WHATEVER ITS TIER — and the
        // tier is the part that bit. This rule used to live inside the `Standard` arm below, so it
        // was reached only for a row whose listing carried `tier: "standard"`.
        // `SessionSummary::tier` is an `Option` the far side OMITS when it cannot read a dial,
        // which is every session with no `config.json`, and such a row fell past every arm that
        // reads `agent_working` to the final `else` — idle, for ever, however hard it was working.
        // Reported from a real fleet: a remote claude mid-turn drew `○`.
        //
        // Its `posture` cannot answer instead: a far row's posture is a snapshot of ANOTHER
        // machine's files, and nothing advances an undriven row's ledger, so `Fresh` is what a
        // session with no ledger reports whatever its pane is doing. Only the pane can say, and
        // only the far side can see it. NOT KNOWN (`None`) is NOT green here — a stale host's rows
        // are blanked to `None` by `refresh` for exactly that reason.
        //
        // A DRIVEN ROW IS EXCLUDED, and that conjunct is the whole difference between this and the
        // version a review caught. Without it a far AUTOPILOT row on a `Monitoring` posture went
        // idle whenever its host answered `working: null` — which is the WHOLE FIRST NUDGED TURN of
        // every session (the hook appends on turn COMPLETION, so the signal file does not exist
        // yet) and for ever with the hook off. That contradicts the local rule for the same
        // session, pinned in `tests/chrome.rs` as "no turn-end hook ⇒ keep the running default":
        // one session would have read `●` on its own machine and `○` on the fleet dashboard, beside
        // a state line still counting down to its next check-in. A driven row keeps the posture
        // arms below, so both machines answer alike.
        // → `docs/decisions.md`, "a far row's glyph follows its host's answer".
        if v.agent_working == Some(true) { 1 } else { 2 }
    } else if v.tier == Some(Tier::Standard) {
        // A STANDARD agent-loop row is HUMAN-driven: pmd never nudges it, so it never advances
        // this session's ledger and `v.posture` is a FROZEN snapshot — stale in BOTH directions.
        // Bucket on observed activity instead: a dead pane or a confirmed idle-at-prompt is idle,
        // a working or not-yet-classified live pane is running. `refresh` classifies the pane's
        // CONTENT into `agent_working` using the same stability gate pmd uses for a driven row.
        // A blocked ask already won above via `needs_attention()`.
        // AN UNDRIVEN REMOTE ROW NEVER REACHES HERE — the host arm above answers for it, whatever
        // its tier, which is where "running only if its host says so" now lives. A `Standard` row
        // is undriven by definition, so what is left here is LOCAL: the pane is this machine's to
        // see, so a live one that is not CONFIRMED idle counts as running. A terminal that is KNOWN
        // gone was already bucketed idle above.
        let idle = !v.session_live || v.agent_working == Some(false);
        if idle { 2 } else { 1 }
    } else if v.posture == Posture::Monitoring && v.agent_working == Some(false) {
        // A DRIVEN session idle at its prompt between nudges is genuinely idle right now (`○`), per
        // the live turn-end signal; it flips back to `●` when the next turn starts.
        2
    } else if matches!(
        v.posture,
        Posture::Running | Posture::Working | Posture::Monitoring
    ) {
        // `Monitoring` = an autopilot session pmd is actively DRIVING. A persistent agent-loop
        // session is NEVER `Running` (that variant is vestigial), so this arm is what puts a driven
        // session in the running bucket at all.
        1
    } else {
        2
    }
}

pub(crate) fn status_is_working(v: &ProjectView) -> bool {
    status_category(v) == 1
}

/// The status vocabulary: one colored glyph per bucket, used by both the top counts and the list
/// rows. Every bucket has its own SHAPE, not just its own hue — hue alone is no distinction for a
/// colour-blind reader or a theme that flattens red and yellow. The table itself lives in `attention`.
pub(crate) fn category_glyph(cat: u8) -> (&'static str, Color) {
    attention::bucket_glyph(cat)
}

/// A PAUSED row's own shape. Paused buckets as IDLE on purpose — it adds to no call to action, and
/// [`status_category`] says why — but that gave it the idle `○` in the idle hue, so the only things
/// separating "switched off" from "quiet but alive" were the row's dim and the word `paused` on its
/// SECOND line. User, scanning the list: *"the color is not that good to know whether it is active
/// or pause when you look fast"*. A fast look is line ONE, which is the glyph and the name, and
/// line one said the same thing for both.
///
/// The slash is the point: it reads as DISABLED rather than merely quiet, where a dotted `◌` would
/// have been one more subtle shape and subtlety is the complaint. It stays inside the `●`/`○`/`◐`
/// circle family so a row still reads as one system, and it is one column — the same width class
/// as those three, so no row's arithmetic moves.
pub(crate) const PAUSED_GLYPH: &str = "\u{2298}";

/// The glyph+color for one project: its [`status_category`] bucket, except that a paused row gets
/// [`PAUSED_GLYPH`] — see there for the shape the idle bucket could not give it.
///
/// THE HEADER TALLIES DO NOT COME THROUGH HERE. They call [`category_glyph`] with a bucket directly,
/// so `○ N idle` and its count are untouched and a paused row still adds to no call to action. This
/// is the ROW's glyph: the SESSIONS list, the Task board's cards, and the preview head.
///
/// The `Stuck` recolour that used to live here is a bucket of its own now, so there is no longer a
/// way for a row to render something the header did not count.
pub(crate) fn status_glyph(v: &ProjectView) -> (&'static str, Color) {
    let (glyph, color) = category_glyph(status_category(v));
    if v.enabled {
        return (glyph, color);
    }
    (PAUSED_GLYPH, color)
}

/// `s` cut to at most `n` terminal columns, ending in `…` when anything was dropped. A wide
/// glyph that would straddle the ellipsis is dropped whole, so the result never overflows.
///
/// The cut walks grapheme clusters, each measured as ratatui's buffer draws it: an emoji
/// presentation sequence (`⚠` + U+FE0F) is two cells as a cluster but one as separate chars.
pub(crate) fn truncate(s: &str, n: usize) -> String {
    if text_cols(s) <= n {
        return s.to_string();
    }
    // A ZERO BUDGET TAKES NOTHING, not an ellipsis: the `…` is one column wide, so returning it
    // would make every caller one column wider than the budget it asked for.
    if n == 0 {
        return String::new();
    }
    let budget = n - 1;
    let mut used = 0;
    let mut t = String::new();
    for grapheme in s.graphemes(true) {
        let w = text_cols(grapheme);
        if used + w > budget {
            break;
        }
        used += w;
        t.push_str(grapheme);
    }
    format!("{t}…")
}

/// [`truncate`] from the OTHER end, for a PATH: two candidate directories share their parent and
/// differ in their last segment, so cutting the tail hides the only part worth reading. Walks
/// grapheme clusters from the right, so a wide glyph is never split.
pub(crate) fn truncate_left(s: &str, n: usize) -> String {
    if text_cols(s) <= n {
        return s.to_string();
    }
    let budget = n.saturating_sub(1);
    let mut used = 0;
    let mut kept: Vec<&str> = Vec::new();
    for grapheme in s.graphemes(true).rev() {
        let w = text_cols(grapheme);
        if used + w > budget {
            break;
        }
        used += w;
        kept.push(grapheme);
    }
    let mut out = String::from("\u{2026}");
    out.extend(kept.into_iter().rev());
    out
}

/// [`truncate`] padded with spaces to exactly `n` terminal columns — the fixed-width field a
/// user-chosen label fills. `format!("{:<n}")` pads by chars, which overflows on wide glyphs.
pub(crate) fn pad_cols(s: &str, n: usize) -> String {
    let mut out = truncate(s, n);
    let pad = n.saturating_sub(text_cols(&out));
    out.extend(std::iter::repeat_n(' ', pad));
    out
}

/// The one-row text-input line every overlay draws: a `> ` prompt, the field's text, and a visible
/// caret — a reversed cell, or a trailing `_` at the end. Windowed by [`Field::caret_view`] so the
/// caret stays on screen; `cols` is the budget AFTER the two-column prompt.
/// Shared by all five text overlays, so the scroll-and-caret rule exists in exactly one place.
pub(crate) fn input_line(field: &Field, cols: usize) -> Line<'static> {
    let view = field.caret_view(cols);
    let base = Style::default().fg(agent_manager::theme::soft());
    let mut spans = vec![Span::raw("> "), Span::styled(view.left, base)];
    // The caret cell: the character under it, drawn REVERSED so its position is unmistakable,
    // or a trailing `_` when the caret is at the end (the same glyph the field always showed).
    if view.at.is_empty() {
        spans.push(Span::styled("_", base));
    } else {
        spans.push(Span::styled(view.at, base.add_modifier(Modifier::REVERSED)));
    }
    spans.push(Span::styled(view.right, base));
    Line::from(spans)
}

/// The create-form Goal row's single-line value: a hint when empty, the text plus an inline cursor
/// for one line, else the first non-empty line plus `(+N more lines)`. NEVER returns a newline.
pub(crate) fn goal_field_display(goal: &str) -> String {
    if goal.is_empty() {
        return "(required → type inline, or Ctrl+E to edit in $EDITOR)".to_string();
    }
    if !goal.contains('\n') {
        // Single line: show it verbatim with the inline text cursor.
        return format!("{goal}_");
    }
    let first = goal
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let extra = goal.lines().count().saturating_sub(1);
    format!("{} (+{extra} more lines)", truncate(first, 48))
}

/// A compact relative age, never wider than 3 columns: `12s`, `5m`, `3h`, `6d`, `9w`, `2y`. The unit
/// ladder rather than a `99d+` clamp, so a stale session is never under-reported in 3 columns.
/// `None` reads `—`; a FUTURE timestamp (clock skew, another host's ledger) floors at `0s`.
pub(crate) fn age_label(last: Option<Epoch>, now: Epoch) -> String {
    const MIN: i64 = 60;
    const HOUR: i64 = 60 * MIN;
    const DAY: i64 = 24 * HOUR;
    const WEEK: i64 = 7 * DAY;
    const YEAR: i64 = 365 * DAY;
    let Some(t) = last else {
        return "—".to_string();
    };
    let d = (now - t).max(0);
    if d < MIN {
        format!("{d}s")
    } else if d < HOUR {
        format!("{}m", d / MIN)
    } else if d < DAY {
        format!("{}h", d / HOUR)
    } else if d < WEEK {
        format!("{}d", d / DAY)
    } else if d < YEAR {
        format!("{}w", d / WEEK)
    } else {
        // A century-old timestamp is a corrupt one; 99y is as much as the column can say.
        format!("{}y", (d / YEAR).min(99))
    }
}

/// Format an [`Epoch`] as a FIXED local `HH:MM:SS` — WHEN it happened, not how long ago, so a feed
/// of past decisions reads as a log rather than counters ticking upward.
pub(crate) fn clock_label(at: Epoch) -> String {
    fmt_clock(at, agent_manager::clock::local_utc_offset_secs())
}

/// [`clock_label`] with the offset passed in — the testable core.
pub(crate) fn fmt_clock(at: Epoch, offset_secs: i64) -> String {
    let sod = at.saturating_add(offset_secs).rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", sod / 3600, (sod % 3600) / 60, sod % 60)
}

pub(crate) fn tier_name(t: Tier) -> &'static str {
    match t {
        Tier::Autopilot => "autopilot",
        Tier::Standard => "standard",
    }
}

/// The plain-language descriptor for each Autonomy level — say who holds the wheel, since on an
/// agent-loop row Standard means pmd never drives the session at all.
pub(crate) fn autonomy_descriptor(t: Tier) -> &'static str {
    match t {
        Tier::Standard => "you drive it (pmd never types into it)",
        Tier::Autopilot => "hands-off (pmd drives it on its cadence)",
    }
}

/// Display width of `s` in terminal COLUMNS, measured the way ratatui draws it — session display
/// names are user text, and a CJK or emoji label takes two cells per glyph.
pub(crate) fn text_cols(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}
