//! The active theme, and the ROLES the dashboard paints with.
//!
//! `opaline` resolves a theme in three layers — palette (raw hex) → semantic token
//! (`text.primary`, `accent.primary`, `error`) → style. This module is the seam: it names the
//! roles THIS dashboard has, maps each onto a token, and hands [`crate::attention`] ratatui
//! colours. RGB enters chrome only here, so re-pointing a role is one edit.
//!
//! The active theme lives in opaline's `global-state`, not on `App`: the palette accessors are
//! free functions called from ~90 render sites, for a value set once at startup.

use std::sync::RwLock;

use anyhow::{Context, Result};
use ratatui::style::{Color, Modifier, Style};

/// The theme a fresh dashboard uses: a real opaline theme rather than a surprise, and the one
/// the dashboard's contrast figures were measured against.
pub const DEFAULT_THEME: &str = "catppuccin-mocha";

/// One theme a human may choose: its id, how to print it, and whether it is dark or light.
///
/// The variant is a WORD, not a hue: it is what stops a light theme being picked for a dark terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeChoice {
    /// The kebab-case id that [`apply`] and the settings file use.
    pub id: String,
    /// The theme's own display name, e.g. `Catppuccin Mocha`.
    pub display: String,
    /// `dark` or `light`.
    pub variant: &'static str,
}

/// Every theme that can be applied, in a stable order: the default first, then the rest by id.
///
/// Sorted rather than left in opaline's embedding order, because a menu whose order shifts with a
/// dependency bump moves the row out from under the human's cursor. A theme that does not LOAD is
/// not offered, so every row here is a row `Enter` can apply.
pub fn available() -> Vec<ThemeChoice> {
    let mut all: Vec<ThemeChoice> = opaline::builtins::list_available_themes()
        .into_iter()
        .filter_map(|info| {
            // Loaded, not just listed: a row the dropdown offers is a row `Enter` can apply.
            load(&info.name).ok()?;
            Some(ThemeChoice {
                display: info.display_name,
                variant: match info.variant {
                    opaline::schema::ThemeVariant::Light => "light",
                    _ => "dark",
                },
                id: info.name,
            })
        })
        .collect();
    all.sort_by(|a, b| {
        let rank = |choice: &ThemeChoice| usize::from(choice.id != DEFAULT_THEME);
        rank(a).cmp(&rank(b)).then_with(|| a.id.cmp(&b.id))
    });
    all
}

/// The id of the theme in force, tracked here because opaline's `meta.name` is the DISPLAY name and
/// what the settings file needs to round-trip is the id.
static ACTIVE_ID: RwLock<Option<String>> = RwLock::new(None);

/// Resolve `id` to a theme WITHOUT installing it, so the fallible half can be exercised against
/// any theme without changing the palette the rest of the process is drawing with.
fn load(id: &str) -> Result<opaline::theme::Theme> {
    opaline::builtins::load_by_name(id)
        .with_context(|| format!("no theme named {id:?} (see the Settings view for the list)"))
}

/// Make `id` the active theme, or report that no such theme exists.
///
/// Fails LOUDLY, unlike most read paths here: silently drawing the default is a setting that
/// looks applied and is not. Nothing is installed or recorded on failure.
pub fn apply(id: &str) -> Result<()> {
    opaline::theme::set_theme(load(id)?);
    if let Ok(mut active) = ACTIVE_ID.write() {
        *active = Some(id.to_string());
    }
    Ok(())
}

/// The id of the active theme.
pub fn active() -> String {
    match ACTIVE_ID.read().ok().and_then(|id| id.clone()) {
        Some(id) => id,
        None => DEFAULT_THEME.to_string(),
    }
}

/// One token of the active theme as a ratatui colour.
///
/// Installs [`DEFAULT_THEME`] on first read. LAZY rather than an `init()` every entry point must
/// remember: opaline's global starts on ITS default (`silkcircuit-neon`), so a test that renders
/// without booting the dashboard would otherwise measure a palette the product never shows.
fn color(token: &str) -> Color {
    if ACTIVE_ID.read().is_ok_and(|id| id.is_none()) {
        let _ = apply(DEFAULT_THEME);
    }
    opaline::theme::current().color(token).into()
}

/// A failure — a stuck row, a refused key, a driver error.
pub fn hard() -> Color {
    color(opaline::names::tokens::ERROR)
}

/// Something the human must answer, though nothing is broken.
pub fn soft() -> Color {
    color(opaline::names::tokens::WARNING)
}

/// An agent working right now.
pub fn live() -> Color {
    color(opaline::names::tokens::SUCCESS)
}

/// The dashboard's own voice: pane titles, section rules, the view tabs.
pub fn accent() -> Color {
    color(opaline::names::tokens::ACCENT_PRIMARY)
}

/// A second accent, for metadata that must read as distinct from a title without competing with it.
pub fn accent_alt() -> Color {
    color(opaline::names::tokens::ACCENT_SECONDARY)
}

/// The brand chip's fill.
pub fn brand() -> Color {
    color(opaline::names::tokens::ACCENT_TERTIARY)
}

/// Text that is present but not the point.
pub fn muted() -> Color {
    color(opaline::names::tokens::TEXT_MUTED)
}

/// Quieter still: a hint, a placeholder, an inactive tab.
pub fn dim() -> Color {
    color(opaline::names::tokens::TEXT_DIM)
}

/// A border or divider that must recede.
pub fn rule() -> Color {
    color(opaline::names::tokens::BORDER_UNFOCUSED)
}

/// The dashboard's own canvas, painted over every cell before anything else draws.
pub fn base_bg() -> Color {
    color(opaline::names::tokens::BG_BASE)
}

/// The raised background an overlay sits on, so a modal reads as a card rather than a hole.
pub fn surface_bg() -> Color {
    color(opaline::names::tokens::BG_ELEVATED)
}

/// The selected row's background: the theme's own `bg.selection`, or its `bg.active` when that
/// stands further off the page background AND still carries body text at 4.5:1.
///
/// MEASURED across the 39 shipped themes, and here rather than at a render site because it is the
/// ROLE being decided. Figures and the rejected alternatives: docs/decisions.md.
pub fn selection_bg() -> Color {
    let selection = color(opaline::names::tokens::BG_SELECTION);
    let active = color(opaline::names::tokens::BG_ACTIVE);
    let page = color(opaline::names::tokens::BG_BASE);
    let text = color(opaline::names::tokens::TEXT_PRIMARY);
    if contrast(active, page) > contrast(selection, page) && contrast(text, active) >= 4.5 {
        active
    } else {
        selection
    }
}

/// WCAG relative-luminance contrast between two colours, for the one decision in this module that
/// is made by measurement. A non-RGB colour (a terminal's own 16, which a theme never ships) has no
/// luminance to compute, so it reads as the lowest possible ratio and never wins a comparison.
fn contrast(a: Color, b: Color) -> f32 {
    let luminance = |c: Color| match c {
        Color::Rgb(r, g, b) => {
            let channel = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.03928 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            Some(0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b))
        }
        _ => None,
    };
    match (luminance(a), luminance(b)) {
        (Some(la), Some(lb)) => (la.max(lb) + 0.05) / (la.min(lb) + 0.05),
        _ => 1.0,
    }
}

/// Ordinary foreground text, for the rare span that must state it rather than inherit it.
pub fn text() -> Color {
    color(opaline::names::tokens::TEXT_PRIMARY)
}

/// The least contrast a chip's FIELD may stand at, against both the page and the selection band.
///
/// 3.0 rather than 4.5: a chip is a solid block of colour carrying a short label, which WCAG reads
/// as a large-text / non-text case, and the word inside it is legible by weight and shape as well.
/// Below 3.0 the field stops being visible as a field at all, which is the failure this guards.
const CHIP_MIN: f32 = 3.0;

/// A chip's field in `hue` — or `None` where this theme cannot carry one, so the caller falls back
/// to a label made of ink, weight and shape.
///
/// THE SECOND MEASURED ROLE, for [`selection_bg`]'s reason: the decision is the ROLE's, not a render
/// site's, and it can only be made by measurement. A chip is drawn twice over — once on the page and
/// once under the selection band — and a hue that clears the page can still vanish under the band.
/// Both are therefore required.
///
/// MEASURED across the 39 shipped themes. `live` and `accent.secondary` clear this on 30, `brand`
/// on 29, and the failures are almost entirely LIGHT themes, where a pale hue field leaves the
/// glyphs showing through it with nothing to stand against. `muted` clears it on 12 and `dim` on 3
/// — bottoming out at 1.00:1 on `nord` — so neither can ever be a chip, whatever a render site
/// would like.
/// → `docs/decisions.md`, "a chip is measured per theme, or it is not a chip".
pub fn chip_field(hue: Color) -> Option<Style> {
    chip_field_against(hue, base_bg(), selection_bg())
}

/// [`chip_field`]'s rule, with the two backgrounds PASSED IN rather than read from the active theme.
///
/// THE DECISION IS PURE AND THE GLOBAL READ IS NOT, and keeping them in one function made the rule
/// untestable. A test that measured `contrast(hue, base_bg())` itself and compared the answer to
/// `chip_field(hue)` was reading the global TWICE, once on each side — and `cargo test` runs the
/// theme sweeps in parallel, so another test's `apply` between those two reads desynchronised them.
/// Measured: `gruvbox-dark` reported a field where its own figures (2.54 page, 2.11 band) refuse
/// one, in a full run only. Splitting the rule out lets the sweep take each theme's colours ONCE and
/// compare against a function that cannot read anything else.
/// → `docs/decisions.md`, "a chip is measured per theme, or it is not a chip".
pub fn chip_field_against(hue: Color, page: Color, band: Color) -> Option<Style> {
    let clears = contrast(hue, page) >= CHIP_MIN && contrast(hue, band) >= CHIP_MIN;
    clears.then(|| fill(hue))
}

/// A filled badge in `hue`: the colour as the FIELD, with the theme's own background showing
/// through the glyphs. `REVERSED` rather than `.bg()` — a `.bg()` flips under the list's
/// `highlight_style`, and reverse video cannot get the fg/bg pairing wrong.
pub fn fill(hue: Color) -> Style {
    Style::default()
        .fg(hue)
        .add_modifier(Modifier::REVERSED | Modifier::BOLD)
}

#[cfg(test)]
mod tests;
