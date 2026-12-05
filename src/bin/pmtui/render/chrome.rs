//! The visual vocabulary every pane shares: overlay size and frame, the section divider, the key
//! chip. One module because five overlays each rolling their own "centre a rect, clear it, border
//! it" is how they drifted into looking like five different widgets.

use crate::*;

pub(crate) fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let [row] = Layout::vertical([Constraint::Length(height)])
        .flex(Flex::Center)
        .areas(area);
    let [col] = Layout::horizontal([Constraint::Length(width)])
        .flex(Flex::Center)
        .areas(row);
    col
}

/// The widest an overlay may grow, however big the terminal is. A one-line text field
/// 140 columns wide is not more usable than one 96 wide, it just looks unfinished.
pub(crate) const OVERLAY_MAX_W: u16 = 96;

/// The chrome an overlay spends on itself: its two border rows. The title rides ON the top
/// border and the hint on the bottom one, so neither costs a row of its own.
pub(crate) const OVERLAY_CHROME_H: u16 = 2;

/// How many rows of buffer the inline goal and directive fields grow to before the library scrolls
/// them. They are content-driven up to this, so a one-line mandate does not open a tall empty window
/// and a long one does not have to be read four rows at a time.
pub(crate) const GOAL_EDIT_LINES: usize = 8;

/// How tall a frame must be to hold `rows` body rows, with a floor so a one-line modal still reads
/// as a window. CONTENT-DRIVEN: a flat 12 rows gave a three-line body nine rows of nothing.
pub(crate) fn overlay_h(rows: usize) -> u16 {
    u16::try_from(rows)
        .unwrap_or(u16::MAX)
        .saturating_add(OVERLAY_CHROME_H)
        .max(9)
}

/// Does this status line report a FAILURE? The ONE predicate both the keybar and the status log
/// colour red by, so the two surfaces cannot disagree. It matches both ways this codebase phrases
/// one: `"… failed"` (a driver error echoed verbatim by `s`) and `"could not …"` (most
/// `self.status = …` error arms). Testing only `"failed"` rendered a "could not …" status GREEN.
pub(crate) fn status_is_failure(status: &str) -> bool {
    status.contains("failed") || status.contains("could not")
}

/// The columns a full-width one-line BAR keeps clear on each side, so its text starts in the column
/// the panes below use. Every other row starts its text at column 2 (a pane title sits one column
/// past its corner); the bar was the only one at column 0. Spent on BOTH sides.
pub(crate) const BAR_PAD_X: u16 = 1;

/// `area` inset by [`BAR_PAD_X`] on each side — what a bar draws into.
///
/// Returned UNCHANGED when the row is too narrow to spend the columns, because a bar that gives its
/// last columns to padding reports nothing at all, and the tiny-terminal sweeps expect a line.
pub(crate) fn bar_inset(area: Rect) -> Rect {
    if area.width <= 2 * BAR_PAD_X {
        return area;
    }
    Rect {
        x: area.x.saturating_add(BAR_PAD_X),
        width: area.width - 2 * BAR_PAD_X,
        ..area
    }
}

/// The columns [`bar_inset`] leaves inside `width`, so a caller holding only the row's width
/// reaches the same width-tier decisions as the bar that was drawn.
pub(crate) fn bar_width(width: u16) -> u16 {
    if width <= 2 * BAR_PAD_X {
        width
    } else {
        width - 2 * BAR_PAD_X
    }
}

/// A modal never sits flush against the terminal's edge: it keeps this much clear on the right and
/// below, so the frame reads as a window ON the screen rather than part of it.
pub(crate) const OVERLAY_MARGIN_X: u16 = 2;
pub(crate) const OVERLAY_MARGIN_Y: u16 = 1;

/// The width [`overlay_rect`] will grant, split out so a caller can know it BEFORE it draws. The
/// answer overlay needs that: its height depends on how many rows the question wraps to, which
/// depends on the width. One function, because a private copy would drift.
pub(crate) fn overlay_w(area: Rect, want_w: u16) -> u16 {
    let roomy = (u32::from(area.width) * 45 / 100) as u16;
    want_w
        .max(roomy)
        .min(OVERLAY_MAX_W)
        .min(area.width.saturating_sub(OVERLAY_MARGIN_X))
        .max(1)
        .min(area.width)
}

/// Horizontal padding [`draw_overlay_frame`] applies at a given popup width — the other half
/// of what a caller needs to predict its own inner width.
pub(crate) fn overlay_pad(popup_w: u16) -> u16 {
    if popup_w >= 32 {
        2
    } else if popup_w >= 24 {
        1
    } else {
        0
    }
}

/// The columns of TEXT an overlay of `want_w` will get: the granted width less its two border
/// columns and its padding on both sides.
pub(crate) fn overlay_text_w(area: Rect, want_w: u16) -> usize {
    let w = overlay_w(area, want_w);
    usize::from(w.saturating_sub(2 + 2 * overlay_pad(w)))
}

/// An overlay's frame: how big it gets, given what it WANTS and what the terminal has. Grows toward
/// `want_w` and, on a roomy terminal, a little past it (45%, capped at [`OVERLAY_MAX_W`]). HEIGHT
/// never grows past `want_h` — extra rows would be empty ones. Every step is saturating and clamped
/// INTO `area`, so a 1x1 terminal yields a 1x1 rect (pinned by the tiny-terminal sweeps).
pub(crate) fn overlay_rect(area: Rect, want_w: u16, want_h: u16) -> Rect {
    let w = overlay_w(area, want_w);
    let h = want_h
        .min(area.height.saturating_sub(OVERLAY_MARGIN_Y))
        .max(1)
        .min(area.height);
    centered_rect(w, h, area)
}

/// Draw a modal overlay's whole frame and return the INNER area its body goes in.
///
/// One function for all five overlays: a rounded accent border over [`attention::surface`] (on
/// Catppuccin Mocha `surface1` `#45475a`, the colour that theme uses for popups), a reverse-video
/// title CHIP, the hint on the BOTTOM border (so it costs the body no row), and padding dropped
/// automatically when the terminal is too small — that is what keeps a text field's input row
/// inside the frame at [`MIN_H`].
pub(crate) fn draw_overlay_frame(
    f: &mut Frame,
    area: Rect,
    want_w: u16,
    want_h: u16,
    title: &str,
    accent: Color,
    hint: &str,
) -> Rect {
    draw_overlay_frame_in(f, overlay_rect(area, want_w, want_h), title, accent, hint)
}

/// Draw the shared modal card chrome INTO a caller-chosen `popup` rect and return the inner body
/// area. Split out of [`draw_overlay_frame`] so the create overlay can size itself LARGE (past
/// [`OVERLAY_MAX_W`]) via [`centered_rect`] while every other overlay keeps the shared width policy.
pub(crate) fn draw_overlay_frame_in(
    f: &mut Frame,
    popup: Rect,
    title: &str,
    accent: Color,
    hint: &str,
) -> Rect {
    f.render_widget(Clear, popup);
    // HORIZONTAL ONLY. `Block::inner` already reserves a row for a top title and a row
    // for a bottom one when there are no borders to hang them on
    // (`ratatui-widgets`'s `block.rs`: `borders.intersects(TOP) || has_title_at_position`),
    // so vertical padding here DOUBLE-COUNTS the chrome — it cost the answer overlay two
    // rows and evicted its input caret, which is exactly what
    // `answer_overlay_truncates_a_long_question_without_resizing_or_panicking` caught.
    let pad = Padding::horizontal(overlay_pad(popup.width));
    let mut block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(accent))
        .style(attention::surface())
        .title(Line::from(Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(accent)
                .add_modifier(Modifier::REVERSED | Modifier::BOLD),
        )))
        .padding(pad);
    // The hint needs two border corners plus its own width; below that it is dropped
    // rather than drawn as a stub (`Block` would clip it mid-word).
    if !hint.is_empty() && usize::from(popup.width) >= text_cols(hint) + 6 {
        block = block.title_bottom(
            Line::styled(
                format!(" {hint} "),
                Style::default().add_modifier(Modifier::DIM),
            )
            .centered(),
        );
    }
    let inner = block.inner(popup);
    f.render_widget(block, popup);
    inner
}

/// The smallest middle region the answer overlay asks for, so it still reads as a decision
/// screen on a short terminal even when the stop is one line with no options.
pub(crate) const ANSWER_MIN_MIDDLE_H: usize = 4;

/// Rows one PgUp/PgDn moves the answer overlay's question. Deliberately smaller than a full
/// screen: overlapping context is what makes paged prose readable rather than a flipbook.
pub(crate) const ANSWER_PAGE_ROWS: usize = 5;

/// A centered agent-deck section rule: `──────── Session ────────`, dim dashes
/// with the label in a subtle accent, sized exactly to `width` columns.
pub(crate) fn section_line(label: &str, width: u16) -> Line<'static> {
    section_line_styled(
        label,
        width,
        Style::default().fg(agent_manager::theme::accent()),
    )
}

/// [`section_line`] with the label's style chosen by the caller, so the `Stops` rule can wear the
/// row's own attention fill while `Log` stays a quiet accent. The `" {label} "` FORMAT must not
/// change — several tests assert `" Stops "` and `" Log "` with their surrounding spaces.
pub(crate) fn section_line_styled(label: &str, width: u16, label_style: Style) -> Line<'static> {
    let w = width as usize;
    let label_text = format!(" {label} ");
    let label_len = label_text.chars().count();
    if w <= label_len {
        // No room for rules — just show the (accented) label, truncated by render.
        return Line::styled(label_text, label_style);
    }
    let dashes = w - label_len;
    let left = dashes / 2;
    let right = dashes - left;
    let dim = Style::default().fg(agent_manager::theme::rule());
    Line::from(vec![
        Span::styled("─".repeat(left), dim),
        Span::styled(label_text, label_style),
        Span::styled("─".repeat(right), dim),
    ])
}

/// One keybar chip: the key in a reversed/bold badge, then its dim label. With an
/// empty `label` the badge stands alone — that is the MEDIUM keybar tier, where
/// dropping labels is what buys the room to keep every key on screen.
pub(crate) fn keychip(key: &str, label: &str) -> Vec<Span<'static>> {
    let badge = Span::styled(
        format!(" {key} "),
        Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD),
    );
    if label.is_empty() {
        return vec![badge];
    }
    vec![
        badge,
        Span::styled(
            format!(" {label}"),
            Style::default().add_modifier(Modifier::DIM),
        ),
    ]
}
