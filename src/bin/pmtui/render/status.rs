//! The one-line top bar: the brand, the tallies over every row, and the daemon
//! chip. The tallies are counted here rather than cached on `App`, so the number on
//! screen is always over the rows on screen.

use crate::*;

/// The (needs-you, running, idle, stuck) tallies for the header, using the same
/// bucketing as the list glyphs so counts and rows always agree. Every row lands in
/// exactly one bucket, so the four always sum to `app.projects.len()`.
pub(crate) fn counts(app: &App) -> (usize, usize, usize, usize) {
    let (mut needs, mut running, mut idle, mut stuck) = (0, 0, 0, 0);
    for v in &app.projects {
        match status_category(v) {
            0 => needs += 1,
            1 => running += 1,
            3 => stuck += 1,
            _ => idle += 1,
        }
    }
    (needs, running, idle, stuck)
}

/// The bar's lead through the daemon chip: the brand, the VIEW TABS, the need-you call to action,
/// and daemon health. The top controls may never clip it.
fn lead_spans(app: &App, width: u16) -> Vec<Span<'static>> {
    let (needs, _, _, stuck) = counts(app);
    let (ng, _nc) = category_glyph(0); // glyph feeds the CTA chip; the need-you tally is gone (see below)
    let (sg, _sc) = category_glyph(3);
    let mut spans = vec![
        // Reverse video, not `fg(White).bg(Blue)` — that measured 1.06:1 on Catppuccin Mocha.
        // See `attention::chip_brand`.
        Span::styled(" pmtui ", attention::chip_brand()),
        Span::raw("  "),
    ];
    spans.extend(tab_spans(app, width));
    // THE CALL TO ACTION, before the tally: this line is a clipped `Paragraph` with no wrap, so what
    // comes first survives a narrow terminal. Absent entirely at zero, the same "zero is not news"
    // rule the stuck count follows.
    let wants_you = needs + stuck;
    if wants_you > 0 {
        let any_hard = app
            .projects
            .iter()
            .any(|v| attention::level(v) == attention::Level::Hard);
        // SHAPE FOLLOWS THE BUCKET, HUE FOLLOWS SEVERITY — the same rule the rows use, and why this is
        // two conditions rather than one: `✕` on a row drawing `◐` is the disagreement being avoided.
        let chip_glyph = if stuck > 0 { sg } else { ng };
        let chip_style = if any_hard {
            attention::fill_hard()
        } else {
            attention::fill_soft()
        };
        // THE CHIP SHEDS ITS WORDS BEFORE THE BAR CLIPS THE DAEMON FACT: `need you` costs nine columns,
        // and on a ~50-column terminal the third tab clipped `pmd DOWN` to `pmd DO`. Measured against
        // the columns already SPENT, not a width constant, because the count's own width varies.
        let spent: usize = spans.iter().map(Span::width).sum();
        let (daemon, _) = app.daemon_live().chip();
        let words = format!(" {chip_glyph} {wants_you} need you ");
        let chip = if spent + text_cols(&words) + 2 + text_cols(daemon) <= usize::from(width) {
            words
        } else {
            format!(" {chip_glyph} {wants_you} ")
        };
        spans.push(Span::styled(chip, chip_style));
        spans.push(Span::raw("  "));
    }
    // Daemon health precedes routine tallies so the persistent top controls can
    // never clip `pmd DOWN` into an ambiguous fragment on laptop-width screens.
    let (pmd_text, pmd_color) = app.daemon_live().chip();
    let pmd_style = if pmd_color == agent_manager::theme::hard() {
        attention::fill_hard()
    } else {
        Style::default().fg(pmd_color).add_modifier(Modifier::BOLD)
    };
    spans.push(Span::styled(pmd_text, pmd_style));
    spans
}

/// Top status bar: the ` pmtui ` chip, the view tabs, the need-you CTA, the `pmd up`/`pmd DOWN`
/// indicator, then the routine tallies and a dim socket hint.
///
/// The daemon indicator comes BEFORE the socket: `app.socket` is a tmux socket NAME, not liveness.
/// `app.daemon_live()` is CACHED ([`DAEMON_PROBE_TTL`]) — this bar redraws every ~500ms.
pub(crate) fn render_status_bar(f: &mut Frame, app: &App, area: Rect) {
    // One column clear each side ([`BAR_PAD_X`]). Every width tier and hit region downstream is
    // derived from THIS rect, so the tab a click lands on is the tab that was drawn.
    let area = bar_inset(area);
    let (_, running, idle, stuck) = counts(app);
    let dim = Style::default().add_modifier(Modifier::DIM);
    let (rg, rc) = category_glyph(1);
    let (ig, ic) = category_glyph(2);
    let (sg, sc) = category_glyph(3);
    let mut spans = lead_spans(app, area.width);
    // Columns through the daemon chip: the part of this line the top controls may never clip.
    let daemon_end: usize = spans.iter().map(Span::width).sum();
    spans.push(Span::styled("  · ", dim));
    // NO SEPARATE need-you TALLY: the loud CTA chip above already carries that count (`needs + stuck`).
    // Running is the tally's anchor; stuck (only when non-zero) and idle follow.
    spans.push(Span::styled(
        format!("{rg} {running} running"),
        Style::default().fg(rc),
    ));
    // Only when non-zero: this is a clipped `Paragraph` with the daemon chip to its right, so a
    // permanently-present fourth count would spend a narrow terminal's last columns on a zero.
    if stuck > 0 {
        spans.push(Span::styled(" · ", dim));
        spans.push(Span::styled(
            format!("{sg} {stuck} stuck"),
            Style::default().fg(sc).add_modifier(Modifier::BOLD),
        ));
    }
    spans.push(Span::styled(" · ", dim));
    spans.push(Span::styled(
        format!("{ig} {idle} idle"),
        Style::default().fg(ic),
    ));
    if !app.socket.is_empty() {
        // Labelled `sock`, because the default socket is itself NAMED "pmd": unlabelled
        // it rendered as "· pmd up  · pmd", which reads as the daemon being mentioned
        // twice rather than as a daemon state plus the tmux socket it drives.
        spans.push(Span::styled(format!("  · sock {}", app.socket), dim));
    }
    // A HOST THAT CANNOT BE SEEN MUST SAY SO: an unreachable host keeps showing the rows it last saw,
    // so without this a human acts on a stale row believing it current. ONLY the troubled ones are
    // named — the `@host` tag on a working host's rows already says where they live.
    for host in app.remote.hosts() {
        let snapshot = app.remote.snapshot(&host.ssh);
        if let Some(trouble) = snapshot.trouble(std::time::Instant::now()) {
            spans.push(Span::styled(
                format!("  · {} {}", host.display(), trouble),
                Style::default().fg(sc).add_modifier(Modifier::BOLD),
            ));
        }
    }
    // The tabs are drawn as part of the lead, so their hit regions are published even where the
    // action controls yield — they are location, and they survive longest.
    let mut hits = tab_hits(app, area);
    let Some(controls) = top_controls(app, area.width, daemon_end) else {
        f.render_widget(Paragraph::new(Line::from(spans)), area);
        *app.top_hits.borrow_mut() = hits;
        return;
    };
    let key_style = Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD);
    let action_cols = controls_cols(&controls);
    let action_width = u16::try_from(action_cols)
        .unwrap_or(u16::MAX)
        .min(area.width);
    let [main, controls_area] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(action_width)]).areas(area);
    f.render_widget(Paragraph::new(Line::from(spans)), main);
    let mut action_spans = vec![Span::styled(" │ ", dim)];
    let mut x = controls_area.x.saturating_add(3);
    for (index, (key, label, code)) in controls.iter().enumerate() {
        if index > 0 {
            action_spans.push(Span::styled(KEYBAR_SEP, dim));
            x = x.saturating_add(u16::try_from(text_cols(KEYBAR_SEP)).unwrap_or(u16::MAX));
        }
        action_spans.push(Span::styled(*key, key_style));
        if !label.is_empty() {
            action_spans.push(Span::styled(format!(" {label}"), dim));
        }
        let width = u16::try_from(control_cols(key, label)).unwrap_or(u16::MAX);
        hits.push(KeyHit {
            area: Rect::new(
                x,
                controls_area.y,
                width.min(controls_area.right().saturating_sub(x)),
                1,
            ),
            code: *code,
            modifiers: KeyModifiers::NONE,
        });
        x = x.saturating_add(width);
    }
    f.render_widget(Paragraph::new(Line::from(action_spans)), controls_area);
    *app.top_hits.borrow_mut() = hits;
}

// ── The view tabs ────────────────────────────────────────────────────────────────
// The views LEAD the bar, right after the brand chip, and the active one is underlined as well as
// bold and cyan. The underline is the terminal ATTRIBUTE, never a drawn `─` row: a tab strip that
// cost a second row would take it from the session list.

/// Columns the brand chip and its gap occupy — the first tab's x offset inside the bar. A constant
/// because the tabs sit BEFORE the need-you chip, which must not slide a click target as it appears.
const TAB_X: u16 = 9;

/// Tab labels from this width; below it the tabs keep their `1`/`2`/`0` badges, which still carry the
/// underline. Raised with the third tab — ` Settings ` plus its badge is eleven more columns.
const TAB_LABELS_W: u16 = 84;

/// Below this the tabs yield: even the bare badges and their rule would push `pmd DOWN` off the end,
/// and an ambiguous daemon fragment is worse than no tab strip. 33 = the brand chip and its gap (9)
/// + three badges, two gaps and the rule (16) + a whole `pmd DOWN` (8).
const TAB_MIN_W: u16 = 33;

/// The dim vertical rule that separates the tabs from the state readout.
const TAB_RULE: &str = " │ ";

/// One view tab: its key badge, its label (empty on the badge-only tier), the key it selects the
/// view with, and whether it is the view on screen.
type ViewTab = (&'static str, &'static str, KeyCode, bool);

/// How many view tabs there are: `1 Sessions`, `2 Tasks`, `0 Settings`.
const TABS: usize = 3;

/// The style that says WHERE YOU ARE: bold, cyan and underlined.
fn active_tab_style() -> Style {
    Style::default()
        .fg(agent_manager::theme::accent())
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
}

/// The two view tabs at `width`, or `None` outside the two projections (an overlay's `1`/`2` type
/// into its field, so publishing a clickable tab there would not route to the same key) or where
/// they yield.
fn view_tabs(app: &App, width: u16) -> Option<[ViewTab; TABS]> {
    // `0 Settings` sits AFTER the two working views and is numbered last on purpose: the views a human
    // spends the day in keep `1` and `2`, and a preference is somewhere you visit.
    let here = match &app.mode {
        UiMode::Normal => 0,
        UiMode::Board => 1,
        UiMode::Settings { .. } => 2,
        _ => return None,
    };
    if width < TAB_MIN_W {
        return None;
    }
    let labelled = width >= TAB_LABELS_W;
    Some(
        [
            (" 1 ", "Sessions", KeyCode::Char('1')),
            (" 2 ", "Tasks", KeyCode::Char('2')),
            (" 0 ", "Settings", KeyCode::Char('0')),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (key, label, code))| {
            (key, if labelled { label } else { "" }, code, index == here)
        })
        .collect::<Vec<_>>()
        .try_into()
        .expect("one tab per view"),
    )
}

/// The tab strip's spans, including its trailing rule. Empty where the tabs yield, so the lead then
/// reads exactly as it did before they existed.
fn tab_spans(app: &App, width: u16) -> Vec<Span<'static>> {
    let Some(tabs) = view_tabs(app, width) else {
        return Vec::new();
    };
    let mut spans = Vec::with_capacity(6);
    for (index, (key, label, _, active)) in tabs.iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw("  "));
        }
        // The badge carries the underline ONLY on the badge-only tier, where there is no label to carry
        // it — the location cue must not be the thing narrowness removes.
        let mut badge = Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD);
        if *active && label.is_empty() {
            badge = badge.add_modifier(Modifier::UNDERLINED);
        }
        spans.push(Span::styled(*key, badge));
        if !label.is_empty() {
            spans.push(Span::styled(
                format!(" {label}"),
                if *active {
                    active_tab_style()
                } else {
                    Style::default().add_modifier(Modifier::DIM)
                },
            ));
        }
    }
    spans.push(Span::styled(
        TAB_RULE,
        Style::default().add_modifier(Modifier::DIM),
    ));
    spans
}

/// Where each tab was drawn, so a click routes through the same `handle_key` its badge advertises.
/// Empty where the tabs yield, and clamped to `area`, because a hit region over text the bar never
/// drew is a lie.
fn tab_hits(app: &App, area: Rect) -> Vec<KeyHit> {
    let Some(tabs) = view_tabs(app, area.width) else {
        return Vec::new();
    };
    let mut hits = Vec::with_capacity(tabs.len());
    let mut x = area.x.saturating_add(TAB_X);
    for (index, (key, label, code, _)) in tabs.iter().enumerate() {
        if index > 0 {
            x = x.saturating_add(2);
        }
        let width = u16::try_from(control_cols(key, label)).unwrap_or(u16::MAX);
        hits.push(KeyHit {
            area: Rect::new(x, area.y, width.min(area.right().saturating_sub(x)), 1),
            code: *code,
            modifiers: KeyModifiers::NONE,
        });
        x = x.saturating_add(width);
    }
    hits
}

/// One top-right control: its key badge, its label (empty when key-only), and the key it sends.
type TopControl = (&'static str, &'static str, KeyCode);

/// The `/` and `n` controls at `width` beside a lead `daemon_end` columns wide, or `None` when this
/// mode has none or they yield. ACTIONS only — the views are tabs in the lead. Labelled from 72
/// columns and only while the labels leave the daemon chip whole, since the lead includes the tab
/// strip; otherwise key-only badges, and only then do they yield together.
fn top_controls(app: &App, width: u16, daemon_end: usize) -> Option<[TopControl; 2]> {
    let new_label = match &app.mode {
        UiMode::Normal => "New",
        UiMode::Board => "+ Task",
        _ => return None,
    };
    let tier = |labelled: bool| {
        [
            (" / ", "Switch", KeyCode::Char('/')),
            (" n ", new_label, KeyCode::Char('n')),
        ]
        .map(|(key, label, code)| (key, if labelled { label } else { "" }, code))
    };
    let fits =
        |controls: &[TopControl; 2]| daemon_end + controls_cols(controls) <= usize::from(width);
    let labelled = tier(true);
    if width >= 72 && fits(&labelled) {
        return Some(labelled);
    }
    let keys_only = tier(false);
    fits(&keys_only).then_some(keys_only)
}

/// Whether the status bar draws its top-right controls at `width`. The Task view binds no `?`, so
/// its keybar keeps the way back where the controls yield.
pub(crate) fn top_controls_shown(app: &App, width: u16) -> bool {
    // `width` is the whole row, as the keybar sees it; the bar draws inside [`bar_inset`], and
    // answering from the full width would let the two bars disagree by two columns.
    let width = bar_width(width);
    let daemon_end = lead_spans(app, width).iter().map(Span::width).sum();
    top_controls(app, width, daemon_end).is_some()
}

fn control_cols(key: &str, label: &str) -> usize {
    text_cols(key)
        + if label.is_empty() {
            0
        } else {
            1 + text_cols(label)
        }
}

/// Columns the controls take, including the ` │ ` rule that sets them apart.
fn controls_cols(controls: &[TopControl]) -> usize {
    3 + text_cols(KEYBAR_SEP) * controls.len().saturating_sub(1)
        + controls
            .iter()
            .map(|(key, label, _)| control_cols(key, label))
            .sum::<usize>()
}
