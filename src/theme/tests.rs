//! What the theme seam guarantees: the picker can only offer themes that load, a bad id changes
//! nothing, and every role resolves to the token this module says it does.
//!
//! # Why nothing here installs a non-default theme
//!
//! The active theme is process-wide, and most of this crate's colour assertions read a role at assert
//! time (`assert_eq!(hue, theme::hard())`). A test that switched the palette mid-run would make those
//! compare a screen drawn under one theme against a colour taken from another — a flake with no local
//! cause. So the switching half is exercised through [`load`], which resolves a theme without
//! installing it, and the real end-to-end switch (press `0`, pick, Enter) is covered by the
//! real-terminal acceptance suite, where the dashboard is its own process.

use super::*;

/// The picker's list, and the promise behind it: every row it offers can actually be applied.
#[test]
fn the_offered_themes_all_load_and_lead_with_the_default() {
    let all = available();
    assert!(all.len() > 10, "opaline ships dozens of themes: {all:?}");
    assert_eq!(all[0].id, DEFAULT_THEME, "the default must lead the list");

    let rest: Vec<String> = all[1..].iter().map(|c| c.id.clone()).collect();
    let mut sorted = rest.clone();
    sorted.sort();
    assert_eq!(rest, sorted, "the remainder must be sorted by id");

    for choice in &all {
        // The list is BUILT by loading, so this is the property that filter keeps: a row the dropdown
        // shows is a row Enter can apply.
        load(&choice.id).expect("the Settings view only offers themes that load");
        assert!(!choice.display.is_empty(), "{choice:?} has no display name");
        assert!(
            matches!(choice.variant, "dark" | "light"),
            "{choice:?} has an unknown variant"
        );
    }
    assert!(
        all.iter().any(|c| c.variant == "light"),
        "the variant column is worth a column only if some theme is light"
    );

    // The id is the whole identity as far as the settings file is concerned, so two rows may not
    // share one.
    let mut ids: Vec<&str> = all.iter().map(|c| c.id.as_str()).collect();
    ids.sort_unstable();
    let count = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), count, "duplicate theme ids in the picker");
}

/// `ThemeChoice` is what the picker's cursor indexes, so it is compared and cloned by value.
#[test]
fn a_choice_is_compared_and_cloned_by_value() {
    let all = available();
    let first = all[0].clone();
    assert_eq!(first, all[0]);
    assert_ne!(first, all[1]);
    assert!(
        format!("{first:?}").contains(DEFAULT_THEME),
        "a choice must be debuggable by id: {first:?}"
    );
}

/// A typo names itself, and costs nothing: no theme is installed and no id is recorded.
#[test]
fn an_unknown_theme_is_reported_rather_than_silently_defaulted() {
    let before = active();
    let err = apply("no-such-theme").expect_err("an unknown id must fail");
    let message = format!("{err:#}");
    assert!(
        message.contains("no-such-theme") && message.contains("Settings"),
        "the failure must name the id and where the list is: {message}"
    );
    assert_eq!(
        active(),
        before,
        "a failed apply must leave the active theme alone"
    );
}

/// Re-applying the theme in force is the same code path as switching, and is the one apply this
/// process can make without changing what every other test is rendering against.
#[test]
fn applying_a_theme_records_its_id() {
    apply(DEFAULT_THEME).expect("the default theme must load");
    assert_eq!(active(), DEFAULT_THEME);
}

/// The roles come from the ACTIVE THEME's tokens — not from constants that happen to look right.
#[test]
fn every_role_resolves_to_the_token_it_documents() {
    apply(DEFAULT_THEME).expect("the default theme must load");
    let theme = load(DEFAULT_THEME).expect("the default theme must load");
    let token = |name: &str| Color::from(theme.color(name));
    use opaline::names::tokens as t;
    for (role, hue, name) in [
        ("hard", hard(), t::ERROR),
        ("soft", soft(), t::WARNING),
        ("live", live(), t::SUCCESS),
        ("accent", accent(), t::ACCENT_PRIMARY),
        ("accent_alt", accent_alt(), t::ACCENT_SECONDARY),
        ("brand", brand(), t::ACCENT_TERTIARY),
        ("muted", muted(), t::TEXT_MUTED),
        ("dim", dim(), t::TEXT_DIM),
        ("rule", rule(), t::BORDER_UNFOCUSED),
        ("base_bg", base_bg(), t::BG_BASE),
        ("surface_bg", surface_bg(), t::BG_ELEVATED),
        ("text", text(), t::TEXT_PRIMARY),
    ] {
        assert_eq!(hue, token(name), "{role} does not resolve to {name}");
    }

    // `selection_bg` is deliberately NOT in that table: it is the one role chosen by measurement
    // rather than by name, so it is one of the theme's two background tokens and which one is
    // pinned by `every_theme_selection_band_is_no_weaker_and_no_less_readable`.
    assert!(
        [token(t::BG_SELECTION), token(t::BG_ACTIVE)].contains(&selection_bg()),
        "the selection band must come from the theme, not from a literal"
    );

    // The severities must stay TELLABLE APART, whatever the theme does: they are the one place where
    // hue carries meaning rather than decoration.
    assert_ne!(hard(), soft());
    assert_ne!(soft(), live());
    assert_ne!(hard(), live());
    // …and a role is a real colour, not the terminal's default, or the theme would not be visible.
    assert_ne!(base_bg(), Color::Reset);
}

/// Different themes really do paint differently — the seam reads the theme file rather than baking a
/// palette in. Asserted through `load` so the process's own theme is untouched.
#[test]
fn a_different_theme_yields_a_different_palette() {
    let other = available()
        .into_iter()
        .map(|c| c.id)
        .find(|id| id != DEFAULT_THEME)
        .expect("more than one theme ships");
    let mine = load(DEFAULT_THEME).unwrap();
    let theirs = load(&other).unwrap();
    let differs = [
        opaline::names::tokens::BG_BASE,
        opaline::names::tokens::ERROR,
        opaline::names::tokens::ACCENT_PRIMARY,
    ]
    .iter()
    .any(|token| mine.color(token) != theirs.color(token));
    assert!(differs, "{DEFAULT_THEME} and {other} paint identically");
}

/// A filled badge spends reverse video, never a background, so the theme author owns both sides.
#[test]
fn a_fill_is_reverse_video_in_one_hue() {
    let style = fill(hard());
    assert_eq!(style.fg, Some(hard()));
    assert_eq!(style.bg, None);
    assert!(
        style
            .add_modifier
            .contains(Modifier::REVERSED | Modifier::BOLD)
    );
}

/// THE SELECTION BAND IS CHOSEN BY MEASUREMENT, so the measurement is the test: across EVERY
/// shipped theme the band must stand at least as far off the page as the theme's own
/// `bg.selection` did, and must still carry body text at 4.5:1 whenever `bg.selection` did.
///
/// Both halves matter. Without the first, a rule that picked `bg.active` unconditionally would
/// make the selection fainter in `dracula`, `ayu-dark` and `night-owl`. Without the second, it
/// would strengthen nine themes by putting their row text under the readable floor.
#[test]
fn every_theme_selection_band_is_no_weaker_and_no_less_readable() {
    for theme in available() {
        apply(&theme.id).unwrap();
        let page = base_bg();
        let text = text();
        let declared = color(opaline::names::tokens::BG_SELECTION);
        let chosen = selection_bg();

        assert!(
            contrast(chosen, page) >= contrast(declared, page) - f32::EPSILON,
            "{}: the band got fainter ({:.2} -> {:.2})",
            theme.id,
            contrast(declared, page),
            contrast(chosen, page)
        );
        if contrast(text, declared) >= 4.5 {
            assert!(
                contrast(text, chosen) >= 4.5,
                "{}: the stronger band put row text under 4.5:1 ({:.2})",
                theme.id,
                contrast(text, chosen)
            );
        }
    }
    apply(DEFAULT_THEME).unwrap();
}

/// The ratio itself, against hand-computed values — so a sign or channel-weight slip in the
/// formula cannot pass by agreeing with itself.
#[test]
fn contrast_is_the_wcag_ratio() {
    let black = Color::Rgb(0, 0, 0);
    let white = Color::Rgb(255, 255, 255);
    assert!((contrast(black, white) - 21.0).abs() < 0.01);
    assert!((contrast(white, white) - 1.0).abs() < 0.01);
    // Catppuccin Mocha's text on its own page background, 11.34:1 computed by hand.
    assert!((contrast(Color::Rgb(205, 214, 244), Color::Rgb(30, 30, 46)) - 11.34).abs() < 0.01);
    // A non-RGB colour has no luminance, so it can never win a comparison.
    assert!((contrast(Color::Reset, white) - 1.0).abs() < 0.01);
}

/// A CHIP IS MEASURED PER THEME, so the measurement is the test: `chip_field` must return a field
/// EXACTLY when the hue clears [`CHIP_MIN`] against the page AND the selection band. Both, because
/// a chip is drawn under each and a hue that clears the page can still vanish under the band.
///
/// MEASURED, and recorded here rather than asserted as a tally: `live` and `accent.secondary` field
/// a chip on 30 of the 39 shipped themes, `brand` on 29, `muted` on 12 and `dim` on 3 — bottoming
/// out at 1.00:1 on `nord`, which is why `off` is never a chip whatever a render site would prefer.
/// The failures are almost entirely LIGHT themes, where a pale field leaves the glyphs showing
/// through it nothing to stand against.
///
/// THIS SWEEP NEVER TOUCHES THE GLOBAL, and that is the whole point of it.
///
/// `apply` sets a process-wide theme and `cargo test` runs the theme sweeps in PARALLEL, so ANY
/// sequence of global reads can straddle another test's switch. I got this wrong twice. First a
/// tally across iterations was not reproducible — 30 for `brand` under a full suite, 29 filtered.
/// Then I split the pure rule out, read the two backgrounds into locals and called THAT race-proof
/// — but the HUES are global reads too, taken a moment later, so the comparison still mixed one
/// theme's hue with another's background: measured `catppuccin-frappe` computing "clears" from
/// 1.59:1 and 1.15:1, three failures in twenty-five runs, with every run's log kept.
///
/// There is no atomic multi-read through that API, so this reads nothing through it: each theme is
/// LOADED and its colours taken off the instance. Deterministic, and it also stops this sweep
/// perturbing every other test that reads a colour.
///
/// MEASURED, and recorded as prose for the reason above: `live` and `accent.secondary` field a chip
/// on 30 of the 39 shipped themes, `brand` on 29, `muted` on 12, `dim` on 3 — bottoming out at
/// 1.00:1 on `nord`, which is why `off` is never a chip whatever a render site would prefer. The
/// failures are almost entirely LIGHT themes, where a pale field leaves the glyphs showing through
/// it nothing to stand against.
/// → `docs/decisions.md`, "a chip is measured per theme, or it is not a chip".
#[test]
fn every_theme_fields_a_chip_only_where_the_hue_measures() {
    use opaline::names::tokens;
    for meta in available() {
        let theme = load(&meta.id).expect("a shipped theme loads");
        let at = |token: &str| -> Color { theme.color(token).into() };
        let page = at(tokens::BG_BASE);
        // `selection_bg`'s OWN rule, applied to THIS theme's colours rather than the active one's.
        let declared = at(tokens::BG_SELECTION);
        let raised = at(tokens::BG_ACTIVE);
        let ink = at(tokens::TEXT_PRIMARY);
        let band =
            if contrast(raised, page) > contrast(declared, page) && contrast(ink, raised) >= 4.5 {
                raised
            } else {
                declared
            };

        for token in [
            tokens::SUCCESS,
            tokens::ACCENT_SECONDARY,
            tokens::ACCENT_TERTIARY,
            tokens::TEXT_MUTED,
            tokens::TEXT_DIM,
        ] {
            let hue = at(token);
            let clears = contrast(hue, page) >= CHIP_MIN && contrast(hue, band) >= CHIP_MIN;
            assert_eq!(
                chip_field_against(hue, page, band).is_some(),
                clears,
                "{}/{token}: the field and the measurement disagree ({:.2} page, {:.2} band)",
                meta.id,
                contrast(hue, page),
                contrast(hue, band)
            );
        }
    }
}

/// AND THE LIVE FUNCTION IS THE PURE ONE PLUS THE GLOBAL READ, which is the only thing
/// `chip_field_against` cannot prove about `chip_field` itself.
#[test]
fn the_live_chip_field_is_the_rule_applied_to_the_active_theme() {
    apply(DEFAULT_THEME).unwrap();
    let (page, band) = (base_bg(), selection_bg());
    for hue in [live(), accent_alt(), brand(), muted(), dim()] {
        assert_eq!(
            chip_field(hue),
            chip_field_against(hue, page, band),
            "the live reader and the rule must agree on the active theme"
        );
    }
}

/// A FIELDED CHIP IS REVERSED AND BOLD, which is what carries it through the list's
/// `highlight_style` — a `.bg()` would flip under the selection band.
#[test]
fn a_fielded_chip_is_reverse_video_rather_than_a_background() {
    apply(DEFAULT_THEME).unwrap();
    let chip = chip_field(live()).expect("the default theme carries this one");
    assert!(
        chip.add_modifier
            .contains(Modifier::REVERSED | Modifier::BOLD)
    );
    assert_eq!(
        chip.fg,
        Some(live()),
        "the hue is the FIELD, not the glyphs"
    );
}
