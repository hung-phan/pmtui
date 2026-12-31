//! The adaptive bottom bar: by CONTEXT it offers only the [`BINDINGS`] rows that apply to the
//! selected row, by WIDTH it sheds chips by rank then their labels until what is left fits. The
//! arithmetic lives here because a measured width that disagrees with the drawn one overflows.

use crate::*;

/// The keybar's chip separator, and the gap before the trailing status.
pub(crate) const KEYBAR_SEP: &str = " · ";

pub(crate) const KEYBAR_STATUS_GAP: &str = "   ";

/// Columns below which the trailing status is dropped rather than shown: a status
/// clipped to `"r…"` is noise, not feedback.
pub(crate) const KEYBAR_STATUS_MIN: usize = 6;

/// How long a status keeps its whole reservation. After this it has been read or missed, and a
/// non-failure one yields to the chips' words, truncated rather than hidden.
pub(crate) const STATUS_FRESH: std::time::Duration = std::time::Duration::from_secs(15);

/// The columns an old status keeps when the chips' words take the rest of its reservation.
pub(crate) const KEYBAR_STATUS_FLOOR: usize = 16;

/// Has this status stood for [`STATUS_FRESH`]? Measured from the first overlay frame that drew its
/// text since the last non-typing key (`keys::handle_key` restarts the clock), so every write site
/// stays a plain assignment and a refusal that key raised is never cut — the reason the label-first
/// attempt was reverted (`docs/decisions.md`). Errs late: an older status counts as fresh again.
pub(crate) fn status_is_stale(app: &App) -> bool {
    let now = std::time::Instant::now();
    let mut seen = app.status_seen.borrow_mut();
    if seen.0 != app.status {
        *seen = (app.status.clone(), now);
        return false;
    }
    now.duration_since(seen.1) >= STATUS_FRESH
}

/// Keybar width tiers, in terminal COLUMNS. At/above [`KEYBAR_LABELS_W`] chips carry `key + label`;
/// from [`KEYBAR_KEYS_W`] up to it they are KEY-ONLY badges, which buys the room to keep every
/// applicable key on screen in a tmux split. Below that the bar shrinks to `?` and `q` — a clipped
/// bar that silently hides its right-hand half is worse than a short one that admits it.
pub(crate) const KEYBAR_LABELS_W: u16 = 100;

pub(crate) const KEYBAR_KEYS_W: u16 = 50;

/// One resolved keybar chip: a [`BINDINGS`] row that applies right now, with its
/// context-sensitive label filled in.
pub(crate) struct Chip {
    pub(crate) key: &'static str,
    pub(crate) label: &'static str,
    pub(crate) rank: u8,
    pub(crate) click: Option<(KeyCode, KeyModifiers)>,
}

fn click_binding(key: &str) -> Option<(KeyCode, KeyModifiers)> {
    let plain = |code| Some((code, KeyModifiers::NONE));
    match key {
        "Enter" | "y/enter" => plain(KeyCode::Enter),
        "Esc" | "Esc/q" => plain(KeyCode::Esc),
        "Tab" => plain(KeyCode::Tab),
        "Space" => plain(KeyCode::Char(' ')),
        "End" => plain(KeyCode::End),
        "^E" => Some((KeyCode::Char('e'), KeyModifiers::CONTROL)),
        "^X" => Some((KeyCode::Char('x'), KeyModifiers::CONTROL)),
        "?" => plain(KeyCode::Char('?')),
        key if key.len() == 1 => plain(KeyCode::Char(key.chars().next()?)),
        _ => None,
    }
}

/// Columns a chip occupies: [`keychip`] renders `" {key} "` plus `" {label}"` when
/// labelled.
pub(crate) fn chip_cols(c: &Chip, labels: bool) -> usize {
    text_cols(c.key) + 2 + if labels { text_cols(c.label) + 1 } else { 0 }
}

/// Columns the whole bar occupies: a leading space, the chips, and the separators
/// between them.
pub(crate) fn chips_cols(chips: &[Chip], labels: bool) -> usize {
    1 + text_cols(KEYBAR_SEP) * chips.len().saturating_sub(1)
        + chips.iter().map(|c| chip_cols(c, labels)).sum::<usize>()
}

/// Shed the least important chips — highest `rank` first, right-most on a tie — until the bar fits
/// `budget`. DISPLAY order is untouched. Rank 0 (`?` and `q`) sheds LAST, so the way to see the full
/// list and the way out survive: at pmtui's [`MIN_W`] of 24 columns `? Help · q Quit` still fits.
/// Below that the bar empties out rather than overflowing.
pub(crate) fn fit_chips(mut chips: Vec<Chip>, labels: bool, budget: usize) -> Vec<Chip> {
    while chips_cols(&chips, labels) > budget {
        let Some(i) = chips
            .iter()
            .enumerate()
            .max_by_key(|(i, c)| (c.rank, *i))
            .map(|(i, _)| i)
        else {
            break; // nothing left to shed
        };
        chips.remove(i);
    }
    chips
}

/// The context-sensitive chip label for a binding.
///
/// `m` and `Enter` both name what the press will DO to the SELECTED row rather than the dial's name:
/// a bare "Mode" reads as "press m for autopilot ON" on a row already on Autopilot, and `Enter
/// Attach` in front of a paused row describes something that cannot happen. With no readable tier
/// the direction is unknown, so fall back to the bare noun.
pub(crate) fn chip_label(b: &Binding, sel: Option<&ProjectView>) -> &'static str {
    if b.scope != Scope::Normal {
        return b.label;
    }
    match b.key {
        "Enter" if sel.is_some_and(|v| !v.enabled) => "Resume",
        "s" if sel.is_some_and(|v| message_route(v) == MessageRoute::Answer) => "Answer",
        "m" => match sel.and_then(|v| v.tier) {
            Some(Tier::Autopilot) => "Mode \u{2192} standard",
            Some(Tier::Standard) => "Mode \u{2192} autopilot",
            None => "Mode",
        },
        _ => b.label,
    }
}

/// Does `binding` apply to the current selection — see [`Applies`].
fn binding_applies(app: &App, binding: &Binding) -> bool {
    let sel = app.selected_view();
    match binding.applies {
        Applies::Always => true,
        Applies::StopStillOpen => app.answering_stop().is_some(),
        // THE WHOLE FLEET'S TASKS, not this machine's cache: `e`, `d` and Space act on the selected
        // ROW, which may be a far host's, so gating on the local file alone offered no chip at all
        // on a dashboard whose only tasks live elsewhere.
        Applies::ScheduledTask => app.schedule_selection().is_some(),
        Applies::AnyRow => !app.projects.is_empty(),
        Applies::NotNative => sel.is_some(),
        Applies::Driven => sel.is_some_and(|v| pmd_drives(v.mode)),
        Applies::AgentLoop => sel.is_some(),
        Applies::Autopilot => {
            sel.is_some_and(|v| agent_manager::daemon::pmd_drives_row(v.mode, v.tier))
        }
        // ON THIS MACHINE as well, because these keys REFUSE a remote row rather than delegating.
        Applies::LocalAutopilot => sel.is_some_and(|v| {
            v.host.is_none() && agent_manager::daemon::pmd_drives_row(v.mode, v.tier)
        }),
        Applies::LocalAgentLoop => sel.is_some_and(|v| v.host.is_none()),
        Applies::JobCommit => sel.is_some_and(|v| v.job && v.job_commit.is_some()),
        Applies::ReachesAgent => sel.is_some_and(|v| {
            matches!(
                message_route(v),
                MessageRoute::Message | MessageRoute::Answer
            )
        }),
    }
}

/// The keys that start, pause or branch the selected row in Normal mode and on the Task Board. A
/// row a spawn request staged, or a failed fork left behind, refuses every one of them
/// (`start_refusal`, read through [`start_refused`]), so no chip offers them there; `d`, `R` and
/// `w` still act.
fn starts_the_row(key: &str) -> bool {
    matches!(key, "Enter" | "m" | "p" | "r" | "f")
}

/// The keys a JOB row refuses, local or far: `s`, `m`, `r` and `f` up front (`App::refuse_if_job`,
/// `fork_refusal`), `p` at `session_ops::pause`, and `Enter` on a finished one, which would be a
/// resume. `Enter` still watches a running job, so it stays there.
fn job_refuses(view: &ProjectView, key: &str) -> bool {
    view.job && (matches!(key, "s" | "m" | "r" | "f" | "p") || (key == "Enter" && !view.enabled))
}

/// The [`Scope::Normal`] chips that APPLY to the current selection — see
/// [`Applies`]. Everything filtered out here stays discoverable through `?`.
pub(crate) fn normal_chips(app: &App) -> Vec<Chip> {
    let sel = app.selected_view();
    let unstartable = sel.is_some_and(start_refused);
    BINDINGS
        .iter()
        .filter(|b| b.scope == Scope::Normal)
        .filter(|b| binding_applies(app, b))
        .filter(|b| !(unstartable && starts_the_row(b.key)))
        .filter(|b| !sel.is_some_and(|v| job_refuses(v, b.key)))
        .map(|b| Chip {
            key: b.key,
            label: chip_label(b, sel),
            rank: b.rank,
            click: click_binding(b.key),
        })
        .collect()
}

/// The chips for a non-Normal mode: every [`BINDINGS`] row in that mode's scope.
///
/// `confirming` is the pending [`Confirmable`], because ONE overlay serves two destructive actions
/// and its `y` chip must name the one in front of the human — it once drew `y Remove` over a restart
/// confirm. `chip_label` does the same job for `m` in Normal mode.
pub(crate) fn scope_chips(
    app: &App,
    scope: Scope,
    confirming: Option<Confirmable>,
    goal_turns_on_autopilot: bool,
    create_uses_message: bool,
) -> Vec<Chip> {
    BINDINGS
        .iter()
        .filter(|b| b.scope == scope && !b.label.is_empty())
        // THE `applies` GATE IS CONSULTED FOR BOARD, GOAL AND ANSWER ONLY, and that is deliberate
        // rather than tidy: every other overlay scope declares `Applies::Always` for every chip, so
        // calling it there would be a no-op, and widening it would silently re-gate chips nobody
        // examined. `Goal` joined the list when `^X^E` became local-only — the editor path writes
        // THIS machine's `brief.md`, so on a far goal the chord can only refuse, and a chip for a
        // key that can only refuse is a lie AND IS CLICKABLE. `Answer` joined it on the same rule:
        // once a tick retires the captured stop, `Submit` can only report that nothing was sent.
        .filter(|b| {
            !matches!(
                scope,
                Scope::Board | Scope::Goal | Scope::Answer | Scope::Schedule
            ) || binding_applies(app, b)
        })
        .map(|b| Chip {
            key: b.key,
            label: match (b.key, confirming) {
                ("y", Some(Confirmable::Restart)) => "Restart",
                ("y", Some(Confirmable::Remove)) => "Delete",
                // The goal field reached from `m` hands pmd the wheel, which `Save` does not describe
                // — the one press in the UI where getting that wrong starts a drive nobody asked for.
                // Both prompts in `m`'s chain relabel the same two keys, so the condition is scope-agnostic.
                ("Enter", _) if goal_turns_on_autopilot => "Autopilot ON",
                ("Esc", _) if goal_turns_on_autopilot => "Stay Standard",
                ("^E", _) if create_uses_message => "Edit message",
                _ => b.label,
            },
            rank: b.rank,
            click: click_binding(b.key),
        })
        .collect()
}

struct KeybarLayout {
    chips: Vec<Chip>,
    labels: bool,
    full: usize,
    budget: usize,
}

fn keybar_layout(app: &App, width: u16) -> Option<KeybarLayout> {
    if width == 0 {
        return None;
    }
    let full = usize::from(width).saturating_sub(1);
    let want = if app.status.is_empty() {
        0
    } else {
        text_cols(&app.status) + text_cols(KEYBAR_STATUS_GAP)
    };
    // HALF the bar for the status, not a third: the ` STATUS ` pane that could show it in full is
    // gone, so this row is the only place a status is read. The chips still win the remainder — a
    // truncated status is recoverable from the log file, a missing `?` is not.
    let reserved = want.min(full / 2);
    let budget = full.saturating_sub(reserved);
    let (chips, labels) = match &app.mode {
        UiMode::Normal => {
            let all = normal_chips(app);
            if width >= KEYBAR_LABELS_W {
                (fit_chips(all, true, budget), true)
            } else if width >= KEYBAR_KEYS_W {
                // Key-only buys room for a full bar; a sparse one (an empty list's `? Help` and
                // `q Quit`) keeps its labels, so the help chip still reads as help.
                if chips_cols(&all, true) <= budget {
                    (all, true)
                } else {
                    (fit_chips(all, false, budget), false)
                }
            } else {
                let min: Vec<Chip> = all.into_iter().filter(|c| c.rank == 0).collect();
                if chips_cols(&min, true) <= budget {
                    (min, true)
                } else {
                    (fit_chips(min, false, budget), false)
                }
            }
        }
        other => {
            let scope = match other {
                UiMode::Answering { .. } => Scope::Answer,
                UiMode::Creating(_) => Scope::Create,
                UiMode::ConfirmCreateDir { .. } => Scope::ConfirmCreateDir,
                UiMode::EditingGoal { .. } => Scope::Goal,
                UiMode::EditingDirective { .. } => Scope::Directive,
                UiMode::EditingCadence { .. } => Scope::Cadence,
                UiMode::Sending { .. } => Scope::Send,
                // The same one-line-field scope as Rename: Enter saves, Esc cancels. A scope of
                // its own would publish the identical two chips under a second name.
                UiMode::Renaming { .. } | UiMode::EditingHost { .. } => Scope::Rename,
                UiMode::Schedule if app.schedule.form.is_some() => Scope::ScheduleForm,
                UiMode::Schedule if app.schedule.confirm.is_some() => Scope::Confirm,
                UiMode::Schedule => Scope::Schedule,
                UiMode::Hosts { .. } => Scope::Hosts,
                UiMode::Switching { .. } => Scope::Switcher,
                UiMode::Board => Scope::Board,
                // An open dropdown has its own keys, and the keybar says which: a row's `Enter`
                // OPENS, a list's `Enter` SELECTS, and `Esc` there closes the list rather than the
                // view.
                UiMode::Settings { open: Some(_), .. } => Scope::SettingsPick,
                UiMode::Settings { .. } => Scope::Settings,
                UiMode::ModelPicker { .. } => Scope::ModelPicker,
                UiMode::Confirming { .. } => Scope::Confirm,
                UiMode::WakeView { .. } | UiMode::Decisions { .. } => Scope::Wake,
                UiMode::Help { .. } => Scope::Help,
                UiMode::Normal => unreachable!("Normal is handled above"),
            };
            let mut chips = scope_chips(
                app,
                scope,
                match &app.mode {
                    UiMode::Confirming { what, .. } => Some(*what),
                    UiMode::Schedule => app.schedule.confirm.as_ref().map(|_| Confirmable::Remove),
                    _ => None,
                },
                matches!(
                    app.mode,
                    UiMode::EditingGoal {
                        then_autopilot: true,
                        ..
                    } | UiMode::EditingCadence {
                        then_autopilot: true,
                        ..
                    }
                ),
                matches!(
                    app.mode,
                    UiMode::Creating(ref form) if form.tier == Tier::Standard
                ),
            );
            // A SETTINGS ROW WHOSE `Enter` ACTS names the act: "Change" is a value's word.
            if let UiMode::Settings { cursor, .. } = &app.mode
                && scope == Scope::Settings
                && let Some(kind) = crate::settings::SettingKind::ALL.get(*cursor).copied()
            {
                let label = match kind {
                    crate::settings::SettingKind::Updates => {
                        match crate::update::next(&app.update_status) {
                            crate::update::Next::Check => "Check for updates",
                            crate::update::Next::Install { .. } => "Install it",
                            crate::update::Next::FixInstaller => "Repair the installer",
                        }
                    }
                    // With no host configured it says so rather than offering a run that touches nothing.
                    crate::settings::SettingKind::RemoteUpdates => {
                        if app.remote.is_empty() {
                            "No hosts to update"
                        } else {
                            "Update every host"
                        }
                    }
                    crate::settings::SettingKind::Hosts => "Add a host",
                    crate::settings::SettingKind::Theme
                    | crate::settings::SettingKind::Timezone => "Change",
                };
                for chip in chips.iter_mut().filter(|chip| chip.key == "Enter") {
                    chip.label = label;
                }
            }
            if scope == Scope::Board {
                let paused = app.selected_view().is_some_and(|view| !view.enabled);
                // The same route `s` takes (`message_route`), so the chip names what the press does.
                let answer_required = app
                    .selected_view()
                    .is_some_and(|view| message_route(view) == MessageRoute::Answer);
                // The lane's `Enter` only opens the detail, so it survives on such a row; every
                // chip that starts it goes, as in Normal mode.
                let unstartable = app.selected_view().is_some_and(start_refused);
                chips.retain(|chip| {
                    !(unstartable
                        && starts_the_row(chip.key)
                        && (app.board_detail_open || chip.key != "Enter"))
                        // Lane `Enter` only opens the detail, so it survives a job too.
                        && !(app
                            .selected_view()
                            .is_some_and(|view| job_refuses(view, chip.key))
                            && (app.board_detail_open || chip.key != "Enter"))
                });
                if !app.board_detail_open {
                    let sel = app.selected_view();
                    let column = sel.map(board_column);
                    // A lane chip is published exactly where its Board key acts: `s` by the key
                    // guard's own predicate, `f` by `fork_selected`'s own refusal rule.
                    let message = sel.is_some_and(board_lane_message_applies);
                    let fork = sel.is_some_and(|view| fork_refusal(view).is_none());
                    // The Board binds no `?`, so where the top controls yield `Esc` stays as the
                    // way back to the Session view, whose keybar keeps Help.
                    let back = !top_controls_shown(app, width);
                    chips.retain(|chip| match chip.key {
                        "Enter" | "r" | "d" | "R" => true,
                        "Esc" => back,
                        "s" => message,
                        "f" => fork,
                        "p" => matches!(
                            column,
                            Some(
                                BoardColumn::Paused | BoardColumn::Autopilot | BoardColumn::Working
                            )
                        ),
                        "v" => column == Some(BoardColumn::Autopilot),
                        _ => false,
                    });
                    for chip in &mut chips {
                        if chip.key == "p" && paused {
                            chip.label = "Resume";
                        } else if chip.key == "s" && answer_required {
                            chip.label = "Answer";
                        }
                    }
                } else {
                    chips.retain(|chip| matches!(chip.key, "Enter" | "R" | "s" | "m" | "Esc"));
                    for chip in &mut chips {
                        chip.label = match chip.key {
                            "Enter" if paused => "Resume",
                            "Enter" => "Attach",
                            "s" if answer_required => "Answer",
                            "Esc" => "Back",
                            _ => chip.label,
                        };
                    }
                }
            }
            let labelled = chips_cols(&chips, true);
            let old = !status_is_failure(&app.status) && status_is_stale(app);
            if labelled <= budget || (old && labelled + want.min(KEYBAR_STATUS_FLOOR) <= full) {
                (chips, true)
            } else {
                (fit_chips(chips, false, budget), false)
            }
        }
    };
    Some(KeybarLayout {
        chips,
        labels,
        full,
        budget,
    })
}

/// The bottom keybar as one clipped-proof [`Line`], so a test can measure it.
///
/// ADAPTIVE twice: by WIDTH, the tiers around [`KEYBAR_LABELS_W`]/[`KEYBAR_KEYS_W`] plus a final
/// [`fit_chips`] pass that guarantees the line fits; by CONTEXT, Normal mode offers only what
/// applies to the selected row (see [`Applies`]). Anything dropped is still listed by `?`.
pub(crate) fn keybar_line(app: &App, width: u16) -> Line<'static> {
    let Some(KeybarLayout {
        chips,
        labels,
        full,
        budget,
    }) = keybar_layout(app, width)
    else {
        return Line::default();
    };

    let dim = Style::default().add_modifier(Modifier::DIM);
    let mut spans: Vec<Span> = vec![Span::raw(" ")];
    for (i, c) in chips.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(KEYBAR_SEP, dim));
        }
        spans.extend(keychip(c.key, if labels { c.label } else { "" }));
    }
    let mut used = chips_cols(&chips, labels);
    if matches!(app.mode, UiMode::Confirming { .. }) {
        // The confirm overlay PROMISES this, so spend the columns on it before the
        // status — but only if they exist.
        let note = "   any other key cancels";
        // Labels that outgrew `budget` (an old status yielded) still leave the note its room.
        let note_room = if used > budget {
            full.saturating_sub(KEYBAR_STATUS_FLOOR)
        } else {
            budget
        };
        if used + text_cols(note) <= note_room {
            used += text_cols(note);
            spans.push(Span::styled(note, dim));
        }
    }
    // The status trails the chips, taking its reservation plus whatever the chips left
    // over, and is truncated into that. Too few columns to read and it is dropped
    // entirely — the bar stays honest either way, and `?` is always still on it.
    if !app.status.is_empty() {
        let room = full
            .saturating_sub(used)
            .saturating_sub(text_cols(KEYBAR_STATUS_GAP));
        if room >= KEYBAR_STATUS_MIN {
            spans.push(Span::raw(KEYBAR_STATUS_GAP));
            // A FAILURE IS NOT GREEN — see [`status_is_failure`] for the two phrasings it matches.
            let failed = status_is_failure(&app.status);
            spans.push(Span::styled(
                truncate(&app.status, room),
                if failed {
                    Style::default()
                        .fg(agent_manager::theme::hard())
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(agent_manager::theme::live())
                },
            ));
        }
    }
    Line::from(spans)
}

/// Bottom keybar: adaptive per [`UiMode`] and per terminal width (see
/// [`keybar_line`]), rendered as reversed key chips with dim labels, plus the
/// transient `app.status` (green) when it fits.
pub(crate) fn render_keybar(f: &mut Frame, app: &App, area: Rect) {
    // The bar is the final layer: clear its whole row so a compact modal's border cannot remain
    // between chips, then paint the theme's pair back — `Clear` leaves the TERMINAL's default one,
    // and this row is mostly gaps, so without it the keybar was a stripe of the wrong background.
    f.render_widget(Clear, area);
    f.render_widget(Block::default().style(attention::canvas()), area);
    f.render_widget(Paragraph::new(keybar_line(app, area.width)), area);
    let mut hits = Vec::new();
    if let Some(layout) = keybar_layout(app, area.width) {
        let mut x = area.x.saturating_add(1);
        for (index, chip) in layout.chips.iter().enumerate() {
            if index > 0 {
                x = x.saturating_add(u16::try_from(text_cols(KEYBAR_SEP)).unwrap_or(u16::MAX));
            }
            let width = u16::try_from(chip_cols(chip, layout.labels)).unwrap_or(u16::MAX);
            if let Some((code, modifiers)) = chip.click {
                hits.push(KeyHit {
                    area: Rect::new(x, area.y, width, area.height.min(1)),
                    code,
                    modifiers,
                });
            }
            x = x.saturating_add(width);
        }
    }
    *app.key_hits.borrow_mut() = hits;
}
