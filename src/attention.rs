//! How loud a row is allowed to be, and the glyphs and styles that say so.
//!
//! One module owns the whole attention palette, built from `crate::theme`'s roles.
//! Severity rides on the glyph and the word as well as the hue, because a theme's red can
//! fall to 2.69:1 (Gruvbox). Backgrounds are reached through `REVERSED`, never `.bg()`:
//! the list's `highlight_style` is applied AFTER the row's own spans, so an explicit
//! background inverts exactly when the human selects the row. `REVERSED` buys area, not
//! contrast.
//!
//! Measured on Catppuccin Mocha, the palette this was tuned against: every hue clears 7:1
//! there, and `DarkGray` at 2.46 is reserved for things that must recede.
//!
//! No blink. tmux normalises rapid blink (`SGR 6`) to slow (`SGR 5`), terminal honouring
//! is inconsistent, and it is a WCAG 2.2.2 / 2.3.1 hazard.
//!
//! The Log pane is the deliberate exception: `crate::ansi` mirrors the agent's own bytes,
//! indexed and RGB included.

use ratatui::style::{Color, Modifier, Style};

use crate::policy;
use crate::state::RiskClass;
use crate::view::{Posture, ProjectView};

/// How much visual force a row has earned.
///
/// Derived from a [`ProjectView`] and nothing else, so it is a pure function of what
/// is on disk and testable without a terminal.
///
/// `Stuck` folds into [`Level::Hard`] because a `Stuck` row reached through the driver's
/// timeout/repeated-failure path has NO stops (`view::derive_posture`) — deriving the
/// level from `v.stops` alone contradicted the row's own glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Wedged, or waiting on a decision the harness refuses to make for you.
    Hard,
    /// Waiting on you, but nothing about it is irreversible.
    Soft,
    /// Working right now. Needs nothing — and so is deliberately NOT filled.
    Live,
    /// Fresh, monitoring, idle, done. The resting state, and most rows most of
    /// the time.
    Calm,
    /// `enabled: false` — programmatically disabled. Drops the fill (a whole-row
    /// `DIM` stacked on a `BOLD` fill emits `\e[1m\e[2m`, whose intensity is
    /// implementation-defined) and keeps the hue.
    Off,
}

/// [`Level`] for one row.
///
/// Ordered to agree with `status_category`'s four-bucket partition, which the
/// header counts and the row glyphs share: `Stuck` is tested BEFORE
/// `needs_attention()`, which is true for both. `Off` shadows everything, because a
/// disabled row cannot be acted on.
pub fn level(v: &ProjectView) -> Level {
    if !v.enabled {
        return Level::Off;
    }
    level_active(v)
}

/// [`level`] as if the row were enabled.
///
/// A disabled row keeps the hue and the badge of the level underneath its `Off`.
pub fn level_active(v: &ProjectView) -> Level {
    if v.posture == Posture::Stuck {
        return Level::Hard;
    }
    if v.posture.needs_attention() {
        return if has_hard_stop(v) {
            Level::Hard
        } else {
            Level::Soft
        };
    }
    if matches!(v.posture, Posture::Running | Posture::Working) {
        return Level::Live;
    }
    Level::Calm
}

/// Does any open stop escalate to [`RiskClass::Hard`]?
///
/// `policy::effective_risk` — not the stop's declared risk — because
/// `Publish`/`Merge`/`ConfirmDone`/`Stuck`/`Capability` are forced Hard regardless
/// of what the agent asked for.
pub fn has_hard_stop(v: &ProjectView) -> bool {
    v.stops
        .iter()
        .any(|s| policy::effective_risk(s) == RiskClass::Hard)
}

impl Level {
    /// Does this level want a filled (reverse-video) label?
    pub fn is_filled(self) -> bool {
        matches!(self, Level::Hard | Level::Soft)
    }

    /// The hue this level speaks in, or `None` for the levels that don't have one.
    pub fn hue(self) -> Option<Color> {
        match self {
            Level::Hard => Some(crate::theme::hard()),
            Level::Soft => Some(crate::theme::soft()),
            Level::Live => Some(crate::theme::live()),
            Level::Calm | Level::Off => None,
        }
    }

    /// The style for this level's SECONDARY LABEL — the row's `needs you` / `stuck` /
    /// `working` column, and the preview's matching badge.
    pub fn label_style(self) -> Style {
        match self {
            Level::Hard => fill_hard(),
            Level::Soft => fill_soft(),
            Level::Live => text_live(),
            Level::Calm => text_dim(),
            Level::Off => text_dim(),
        }
    }
}

/// The secondary label's style for one row, `Off` included.
///
/// A disabled row keeps the hue of the level underneath and drops the fill — see [`Level::Off`].
pub fn label_style_for(v: &ProjectView) -> Style {
    let lvl = level(v);
    if lvl != Level::Off {
        return lvl.label_style();
    }
    match level_active(v).hue() {
        Some(c) => Style::default().fg(c),
        None => text_dim(),
    }
}

/// Waiting on a human, and irreversible or undecidable: a red field, bold.
pub fn fill_hard() -> Style {
    crate::theme::fill(crate::theme::hard())
}

/// Waiting on a human, reversibly: a yellow field, bold. 4.68 worst case.
pub fn fill_soft() -> Style {
    crate::theme::fill(crate::theme::soft())
}

/// Working. Hued text on the theme's own background, deliberately NOT filled: a fill means
/// "act on me", and a working agent needs nothing.
pub fn text_live() -> Style {
    Style::default().fg(crate::theme::live())
}

/// The resting style for secondary text.
pub fn text_dim() -> Style {
    Style::default()
        .fg(crate::theme::dim())
        .add_modifier(Modifier::DIM)
}

/// Secondary text that must stay FINDABLE: the body ink, with less weight.
///
/// NOT [`text_dim`], which dims the already-quietest token — the sum is a colour a reader has to
/// hunt for, and on a list it erases the column rather than subordinating it. Every hue role
/// measured worse as text than the ink ([`state_off`] carries the figures), so a quieter column can
/// only be the SAME ink with less weight.
/// → `docs/decisions.md`, "a column a reader cannot find is not a column".
pub fn text_quiet() -> Style {
    Style::default()
        .fg(crate::theme::text())
        .add_modifier(Modifier::DIM)
}

/// Secondary text ON AN OVERLAY. NOT [`text_dim`], whose theme token is picked against the page: on
/// the raised [`surface`] it is 1.0:1 in `tokyo-night-moon`, so it vanishes.
/// → `docs/decisions.md`, "an overlay never draws with the page's dim ink".
pub fn overlay_dim() -> Style {
    text_quiet()
}

/// A list's COLUMN HEADER: the body ink, weighted.
///
/// Headers drawn in [`text_dim`] were unreadable on a real terminal, which costs the whole list its
/// structure — a reader who cannot find `WHEN` cannot tell which cell is the rule. Weight separates
/// the header from the rows beneath it; no hue can (see [`state_off`]).
/// → `docs/decisions.md`, "a column a reader cannot find is not a column".
pub fn column_head() -> Style {
    Style::default()
        .fg(crate::theme::text())
        .add_modifier(Modifier::BOLD)
}

/// The ` pmtui ` brand chip, and any other label that wants to read as a chip without
/// claiming a severity. Not `fg(White).bg(Blue)`: that measured 1.06:1 on Catppuccin Mocha,
/// 1.56 on TokyoNight, 2.34 on Nord.
pub fn chip_brand() -> Style {
    crate::theme::fill(crate::theme::brand())
}

/// A scheduled task that will NOT run: the row's own ink, weighted.
///
/// `off` drawn as dim text inside an already-dim row said "unimportant" when it means "this will
/// never fire", and the whole row dimming left the task itself the hardest text on the page to
/// read. So the state is a LABEL — but weight is what makes it one, not colour.
///
/// NOT A FILLED CHIP, which is what this was first. `theme::fill` is REVERSED, and reversing SWAPS
/// two colours rather than improving the pair: `pmtui-codex` measured the selected chip at 2.999:1
/// on `catppuccin-mocha`, 1.439:1 on `rose-pine-moon`, and below 4.5:1 on 36 of 39 themes. I had
/// argued it was acceptable because `fill_hard`, `fill_soft` and `chip_brand` measure no better —
/// which is an argument that those are also weak, not that this one is legible.
///
/// NO HUE CAN CARRY IT. Across all 39 themes the worst case as text is `muted` 1.44:1, `soft`
/// 1.14:1, `accent` 1.77:1, `brand` 1.45:1 and `live` 1.42:1; the ordinary ink is the only one that
/// holds up, at 3.64:1. And on a SELECTED row [`selection`] sets only the background, so this ink is
/// exactly what every other cell of that row already uses — the one choice that makes no legibility
/// claim the product was not making anyway.
///
/// There is no `state_on` beside this: an enabled task is the resting case and adds nothing.
/// → `docs/decisions.md`, "a disabled task is a label, not faded text".
pub fn state_off() -> Style {
    Style::default()
        .fg(crate::theme::text())
        .add_modifier(Modifier::BOLD)
}

/// A scheduled task's state as a CHIP, where the theme can carry one.
///
/// A user asked for "highlights for ON/OFF and host" after the weight-and-shape label still did not
/// stand out enough on their terminal. They are right for their theme and most others, and a flat
/// hue chip would have been wrong for the rest: measured across all 39, `live` as a chip field
/// clears 3:1 against BOTH the page and the selection band on 30 of them, failing almost only on
/// light themes. So the chip is asked for per theme ([`crate::theme::chip_field`]) and the label
/// falls back to [`state_off`]'s ink and weight where it cannot be had.
///
/// ONLY `on` IS EVER A CHIP. No hue carries `off`: `muted` clears the bar on 12 themes of 39 and
/// `dim` on 3, bottoming out at 1.00:1 on `nord`. `off` is the hollow ring and the weight, which is
/// contrast enough BESIDE a filled green chip and needs no colour of its own.
/// → `docs/decisions.md`, "a chip is measured per theme, or it is not a chip".
pub fn state_style(enabled: bool) -> Style {
    match enabled {
        true => crate::theme::chip_field(crate::theme::live()).unwrap_or_else(state_off),
        false => state_off(),
    }
}

/// A scheduled task's HOST as a chip, where the theme can carry one.
///
/// `accent.secondary` is the role for "metadata that must read as distinct from a title without
/// competing with it", which is exactly what a row's machine is, and it clears the chip bar on 30
/// themes of 39. Falls back to the ordinary ink.
pub fn host_style() -> Style {
    crate::theme::chip_field(crate::theme::accent_alt())
        .unwrap_or_else(|| Style::default().fg(crate::theme::text()))
}

/// A scheduled task's state, as a word WITH ITS OWN SHAPE.
///
/// The word alone was not a label on a real terminal: `on` in the row's ink sat among five other
/// cells of the same ink, and weight alone is not a difference a reader finds by glancing. Shape is
/// the one axis left once no hue survives the palette ([`state_off`]) — a filled ring against a
/// hollow one reads at any contrast, and it is the vocabulary [`bucket_glyph`] already uses.
/// → `docs/decisions.md`, "a column a reader cannot find is not a column".
/// PADDED TO ONE WIDTH, and the padding is INSIDE the label: both strings are 7 columns, so the two
/// chips draw as equal blocks in one column instead of a ragged edge. A caller that padded them
/// outside would extend one field by a column and not the other.
pub fn state_label(enabled: bool) -> &'static str {
    match enabled {
        true => " \u{25cf} on  ",
        false => " \u{25cb} off ",
    }
}

/// The dashboard's own base pair: the theme's canvas and its ordinary ink.
///
/// Repainted over any rect a widget `Clear`s. `Clear` resets cells to the TERMINAL's default
/// pair and ratatui PATCHES styles, so plain text over a cleared rect inherits the wrong ink.
pub fn canvas() -> Style {
    Style::default()
        .bg(crate::theme::base_bg())
        .fg(crate::theme::text())
}

/// A RAISED PANEL: the theme's elevated background, so an overlay reads as a card.
///
/// Goes flat on a theme whose elevated background equals the base, which is why the modal's
/// BORDER is not optional. Carries the theme's INK too, for the reason [`canvas`] does.
pub fn surface() -> Style {
    Style::default()
        .bg(crate::theme::surface_bg())
        .fg(crate::theme::text())
}

/// Structural lines that must recede: pane borders and section rules. At 2.46 on Mocha a
/// line is still legible as structure without competing with the content.
pub fn rule() -> Style {
    Style::default().fg(crate::theme::rule())
}

/// A pane's own title (` SESSIONS `, ` PREVIEW `). Blue, bold — an accent that names
/// the region without shouting, and the one place the dashboard uses index 4.
pub fn pane_title() -> Style {
    Style::default()
        .fg(crate::theme::accent())
        .add_modifier(Modifier::BOLD)
}

/// The SELECTED row: a raised surface, like [`surface`].
///
/// The `▸ ` gutter stays the PRIMARY indicator, which is what makes this safe on a theme
/// whose selection background equals the base.
pub fn selection() -> Style {
    Style::default().bg(crate::theme::selection_bg())
}

/// Ordinary foreground text — the colour an id, a label or a value wears when it is stating itself
/// rather than a state. Re-exported from [`crate::theme`] so the render tree keeps reaching the
/// palette through ONE module.
pub fn text() -> Color {
    crate::theme::text()
}

/// The four glanceable bucket glyphs — `status_category`'s partition, in its order:
/// `0` needs-you, `1` running, `2` idle/done, `3` stuck.
///
/// Every bucket has its own SHAPE, not just its own hue, because "the agent is
/// wedged" is not the same call to action as "the agent asked you something" and a
/// reader who cannot separate red from yellow still has to be able to tell them
/// apart.
pub fn bucket_glyph(cat: u8) -> (&'static str, Color) {
    match cat {
        0 => ("◐", crate::theme::soft()),
        1 => ("●", crate::theme::live()),
        3 => ("✕", crate::theme::hard()),
        _ => ("○", crate::theme::rule()),
    }
}

/// Selection gutter. TWO columns, and that is load-bearing: `sessions_width`'s
/// documented floor counts 2 for the marker and `render_sessions` subtracts them in
/// `content_w` (`area.width - 8`: 2 borders + 4 inner padding + 2 marker), while ratatui
/// derives the item area from `highlight_symbol.width()`. A one-column marker would
/// silently desynchronise those two.
pub const GUTTER: &str = "▸ ";

/// "This has been waiting for you" (preview). U+29D7 — one column, and carries no
/// Unicode `Emoji` property, unlike the tempting `⏳`, which font fallback draws two
/// cells wide.
pub const WAITING: &str = "⧗";

/// Low-risk marker in the preview's stop list. U+00B7.
pub const LOW_RISK: &str = "·";

/// Every glyph this module hands to the renderer.
///
/// Pinned one column wide by `every_glyph_is_one_column`, which can only go so far: `◐ ● ○ ·`
/// are East-Asian-Width Ambiguous, so a terminal configured to draw ambiguous characters WIDE
/// still takes two cells. What the test closes is a glyph whose display width exceeds its char
/// count, which makes `text_cols` undercount and the truncator evict a chip.
pub const GLYPHS: &[&str] = &["◐", "●", "○", "✕", "⧗", "·", "▸"];

#[cfg(test)]
mod tests;
