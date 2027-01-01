//! The SESSIONS list: which section a row belongs to (and therefore how the list sorts), the
//! fixed-width columns a row is built from, and the list widget. Widths and row text must agree.

use crate::*;

/// Columns a row needs before it can afford the age column, on the LIST PANE's inner width.
/// Test-only: the pinned TOTAL. `project_row_line` admits each trailing item against the room
/// actually left; `the_rows_trailing_widths_still_add_up_to_the_age_threshold` holds the two equal.
#[cfg(test)]
pub(crate) const ROW_AGE_W: u16 = ROW_FIXED_W + ROW_AGE_COL_W;

/// The identity line's FIXED head, in columns: `"{glyph} "` — and that is all.
pub(crate) const ROW_FIXED_W: u16 = 2;

/// `" {:>3}"` — the age column, the identity line's one trailing item.
pub(crate) const ROW_AGE_COL_W: u16 = 4;

/// `" user"` — the human-attached chip, on the STATE line.
pub(crate) const ROW_CHAT_W: u16 = 5;

/// The state line's indent: it hangs under the NAME, not the glyph — 2 columns of selection gutter
/// (pushed by `render_sessions`) plus the identity line's own 2-column glyph.
pub(crate) const ROW_DETAIL_INDENT: u16 = 4;

/// The selection gutter `render_sessions` pushes ahead of the identity line's spans. The state
/// line carries none (its indent replaces it), so it is handed `content_w + ROW_GUTTER_W`.
pub(crate) const ROW_GUTTER_W: u16 = 2;

/// How many lineage levels a row may be indented by. Depth is unbounded, but the indent is paid out
/// of the name field ([`ROW_INDENT_W`]) and the preview head's `from <parent>` cue carries deeper.
pub(crate) const ROW_MAX_INDENT: usize = 2;

/// Columns one lineage level costs. TAKEN FROM THE NAME FIELD, never added to the head, so
/// [`ROW_FIXED_W`] and every trailing admission threshold are unchanged by the indent.
pub(crate) const ROW_INDENT_W: usize = 2;

/// Which section of the SESSIONS list a row belongs to: THE MACHINE IT LIVES ON. `None` is this
/// one.
///
/// The sections used to be urgency (`NeedsYou → Autopilot → Standard → Paused`), which made the
/// list answer "what is wrong" and nothing else. With a fleet the first question became "whose
/// box is this", a session's STATE is already on its own second line in its own colour, and the
/// four sections scattered one machine's sessions across all of them. State is now carried by the
/// row; the section carries the machine. See `docs/decisions.md`.
pub(crate) fn row_group(v: &ProjectView) -> Option<&str> {
    v.host.as_deref()
}

/// The sections present in `views`, in the order they are drawn: THIS MACHINE first, then each
/// host by name.
///
/// Derived from the rows rather than from the configured host list, so a host with nothing on it
/// draws no empty section and an unreachable one keeps its rows (`RemoteFleet` holds its last
/// answer). The order matches [`row_order`]'s first key exactly — `Option<&str>` orders `None`
/// before `Some`, which is local-first for free — because the sort and the screen must agree or
/// `j`/`k` walk a different list than the eye does.
pub(crate) fn row_groups(views: &[ProjectView]) -> Vec<Option<String>> {
    let groups: Vec<Option<String>> = views
        .iter()
        .map(|v| v.host.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    groups
}

/// Is this row's own terminal KNOWN to be gone?
///
/// `session_live` IS NOT THE LISTING'S `live` FOR A REMOTE ROW, and that is what makes this safe to
/// ask of one. The listing's flag is computed from `$TMUX` on the far side, which an ssh command
/// never has, so it arrives `false` for every remote row INCLUDING ONE THAT IS WORKING — reading it
/// once marked a healthy session "terminal offline", which the user found on `prototypes` while it
/// was monitoring and mid-turn. `App::refresh` now overwrites it with what that host's OWN tmux
/// listed, asked in the same round trip as the listing, and a host that could not be asked yields
/// `true` — not known means present. So a remote row reads offline only when its host SAID the pane
/// is gone. See `docs/decisions.md`.
pub(crate) fn terminal_known_gone(v: &ProjectView) -> bool {
    !v.session_live
}

/// Does this row want a human RIGHT NOW? A paused row does not, whatever posture it froze on:
/// nothing is driving it, so nobody is waiting on the answer.
///
/// THE ONE PREDICATE for the header's `N need you` count and for `row_order`'s attention key, and
/// it matches `display::status_category`, which has always kept a paused row out of the status
/// bar's needy chip because "that count is a call to action about what is live". Seen on the real
/// fleet after the machine grouping landed: a paused session with a frozen needs-you posture sorted
/// to the TOP of its machine and was counted on its header, above a live session that had moved
/// more recently. The row still says `paused`, so the unanswered question stays visible where it
/// belongs. See `docs/decisions.md`.
pub(crate) fn row_wants_you(v: &ProjectView) -> bool {
    v.enabled && v.posture.needs_attention()
}

/// An enabled row whose terminal is gone and that is not waiting on the human: it cannot be
/// working, so the row reads `offline`. A Task card leads with the same OFFLINE cue.
pub(crate) fn row_offline(v: &ProjectView) -> bool {
    v.enabled && terminal_known_gone(v) && !v.posture.needs_attention()
}

/// How many of `row`'s ancestors are in `members` — its drawn indent level.
///
/// An ancestor OUTSIDE the group does not count, so a row never indents under a parent that is not
/// on the screen above it. Bounded by `members.len()`
/// so a lineage pointing in a circle costs one pass instead of hanging the frame.
pub(crate) fn row_depth(views: &[ProjectView], members: &[usize], row: usize) -> usize {
    let mut depth = 0;
    let mut parent = views[row].spawned_by.as_deref();
    while let Some(id) = parent {
        let Some(&at) = members.iter().find(|&&i| views[i].id == id) else {
            break;
        };
        depth += 1;
        if depth > members.len() {
            break;
        }
        parent = views[at].spawned_by.as_deref();
    }
    depth
}

/// The indices of `views`, grouped as the list draws them and with each child directly after its
/// own parent.
///
/// The groups stay exactly as [`row_order`] put them — one machine at a time — and this settles
/// order only WITHIN one group. A member whose parent is not in the group is a root here, which in
/// practice means a child always indents under its parent: a spawn happens on the parent's own
/// machine, so the two are never in different sections.
pub(crate) fn lineage_order(views: &[ProjectView]) -> Vec<usize> {
    let mut order = Vec::with_capacity(views.len());
    for group in row_groups(views) {
        let members: Vec<usize> = (0..views.len())
            .filter(|i| row_group(&views[*i]) == group.as_deref())
            .collect();
        let mut placed = vec![false; members.len()];
        for (n, &i) in members.iter().enumerate() {
            if placed[n] || row_depth(views, &members, i) != 0 {
                continue;
            }
            placed[n] = true;
            order.push(i);
            push_descendants(
                views,
                &members,
                &views[i].id.clone(),
                &mut placed,
                &mut order,
            );
        }
        // Defensive, and it keeps the two orders equal in length: anything left unplaced (only
        // reachable from a lineage that points in a circle) keeps its sorted position at the end.
        for (n, &i) in members.iter().enumerate() {
            if !placed[n] {
                order.push(i);
            }
        }
    }
    order
}

/// Append every member whose parent is `parent`, then that member's own descendants.
fn push_descendants(
    views: &[ProjectView],
    members: &[usize],
    parent: &str,
    placed: &mut [bool],
    order: &mut Vec<usize>,
) {
    for (n, &i) in members.iter().enumerate() {
        if placed[n] || views[i].spawned_by.as_deref() != Some(parent) {
            continue;
        }
        placed[n] = true;
        order.push(i);
        push_descendants(views, members, &views[i].id.clone(), placed, order);
    }
}

/// Reorder `views` in place so the list reads as the tree it is. Called once per refresh, after
/// [`row_order`]; the keyboard walks this vec and the render filters it in this order, so screen
/// order and `j`/`k` cannot come apart.
pub(crate) fn arrange_lineage(views: &mut Vec<ProjectView>) {
    let order = lineage_order(views);
    let mut taken: Vec<Option<ProjectView>> = views.drain(..).map(Some).collect();
    for i in order {
        if let Some(view) = taken[i].take() {
            views.push(view);
        }
    }
}

/// The header line for one machine's section: the machine, how many sessions it holds, and how
/// many of them want a human.
///
/// THE NEEDY COUNT IS WHY THIS IS NOT JUST A NAME. Dropping the `NEEDS YOU` section removed the
/// only place needy sessions were NAMED (`docs/decisions.md`, "No VERDICT row", whose consequence
/// was that the group ordering carried discoverability), so the count moves here, in the attention
/// colour, and the row keeps its own word and hue.
///
/// BOTH ARMS HONOUR `w`, which the first cut got wrong twice over. The name is what shortens and
/// the count is what stays, so the tail is sized FIRST — but `THIS MACHINE (n)` was a fixed literal
/// that ignored the budget entirely, so at `MIN_W` (24) the count was clipped away by ratatui on
/// the one section every user has. And the host arm leaned on [`host_chip`], which returns EMPTY
/// below its floor, so a narrow remote section was headed `" (3)"` and named no machine at all.
/// Found by review; see `docs/decisions.md`.
pub(crate) fn group_header(group: Option<&str>, n: usize, needy: usize, w: u16) -> Line<'static> {
    let tail = (needy > 0).then(|| format!(" \u{b7} {needy} need you"));
    // What the NAME itself gets: the line, minus the count's tail, minus the ` ({n})` below.
    let for_name = usize::from(w)
        .saturating_sub(tail.as_deref().map_or(0, text_cols))
        .saturating_sub(n.to_string().len() + 3);
    let name = match group {
        // Named rather than left blank: with one remote host configured, an unlabelled section
        // and a labelled one read as "sessions" and "that other box".
        None => truncate("THIS MACHINE", for_name),
        // `truncate_left`, NOT `host_chip`: a header must name its machine at every width, and a
        // name has no floor below which saying nothing is better — this is the only place the
        // machine appears in the narrow tier, where no preview is drawn.
        Some(host) => format!(
            "@{}",
            truncate_left(host_name(host), for_name.saturating_sub(1))
        ),
    };
    let head = format!("{name} ({n})");
    // THE BACKSTOP, for a width that cannot hold the count at all: below about twenty columns the
    // tail alone is wider than the line, and no shortening of the NAME can recover that. `MIN_W`
    // is 24 so no supported terminal reaches it, but the function's contract is "never wider than
    // `w`" and a render that overflows is clipped silently by ratatui.
    if text_cols(&head) + tail.as_deref().map_or(0, text_cols) > usize::from(w) {
        return Line::styled(
            truncate(
                &format!("{head}{}", tail.unwrap_or_default()),
                usize::from(w),
            ),
            group_style(group),
        );
    }
    let mut spans = vec![Span::styled(head, group_style(group))];
    if let Some(tail) = tail {
        spans.push(Span::styled(
            tail,
            Style::default()
                .fg(agent_manager::theme::soft())
                .add_modifier(Modifier::BOLD),
        ));
    }
    Line::from(spans)
}

/// This machine reads as the page's own text; another machine wears the brand hue its row chips do,
/// so a section and the rows under it are visibly the same fleet.
fn group_style(group: Option<&str>) -> Style {
    match group {
        None => Style::default()
            .fg(attention::text())
            .add_modifier(Modifier::BOLD),
        Some(_) => attention::pane_title(),
    }
}

/// The list's row order: THE MACHINE first, then most recently active, then display label and
/// stable id.
///
/// Machine first is what keeps `j`/`k` walking down the list the way it is drawn.
/// [`render_sessions`] groups independently — it is pure over whatever vec it is handed, so it
/// cannot draw a duplicate header for an unsorted list — which makes this the only thing tying
/// keyboard order to screen order. `the_sort_and_the_screen_agree_on_row_order` asserts they do.
///
/// WAITING ON A HUMAN COMES FIRST INSIDE ITS MACHINE, and that one key is the whole implementation
/// of "a row a human must act on is never one they must go looking for".
///
/// It is NOT a refinement I preferred: `ls.select` is the list's only scroll control, so ratatui
/// scrolls to the SELECTION and to nothing else. The old urgency sections made a needy row visible
/// by putting it at the top of the list — structure, not a guard — and grouping by machine deleted
/// that structure. Review caught me citing a "never scroll an attention row out of sight" guard
/// that has never existed in code: with twelve sessions and the needy one least recently active,
/// it sorted LAST in its section and left the screen with nothing naming it. Sorting it first is
/// the cheap structural answer; an offset nudge against the viewport would be a second scroll
/// authority fighting `ls.select`. See `docs/decisions.md`.
///
/// Then PAUSED LAST, then activity. The other keys fall out of the standard orderings, which is
/// why they are spelled this way:
/// `Option` puts `None` before `Some`, so a local row sorts above every remote one, and
/// `Reverse(Option<Epoch>)` puts the LARGEST timestamp first and `None` LAST — a row that has
/// never reported has no claim on the top of the list.
pub(crate) fn row_order(a: &ProjectView, b: &ProjectView) -> std::cmp::Ordering {
    a.host
        .cmp(&b.host)
        .then_with(|| row_wants_you(b).cmp(&row_wants_you(a)))
        // A PAUSED ROW SINKS BELOW THE LIVE ONES. Activity alone put a session paused a week ago
        // above a live one that last moved a month ago, which reads as a ranking of attention
        // while "paused" means nothing is going to move it again. Asked and answered by the human,
        // because it is a second deviation from "order by last active". THE TIERS DESCRIBE ROOTS:
        // `push_descendants` emits a root's children straight after it, so this places a row's root
        // and the subtree follows — a needy child of a paused parent is drawn LAST. Pinned, not
        // fixed; see `docs/decisions.md`. `row_wants_you` here would duplicate key 1, so pause
        // authority over a frozen question comes from THAT key's `enabled`, never from this one.
        .then_with(|| b.enabled.cmp(&a.enabled))
        .then_with(|| std::cmp::Reverse(a.last_activity).cmp(&std::cmp::Reverse(b.last_activity)))
        .then_with(|| a.label().cmp(b.label()))
        .then_with(|| a.id.cmp(&b.id))
}

fn status_style(v: &ProjectView) -> Style {
    if !v.enabled || row_offline(v) {
        return attention::text_dim();
    }
    match attention::level(v) {
        attention::Level::Hard => Style::default()
            .fg(agent_manager::theme::hard())
            .add_modifier(Modifier::BOLD),
        attention::Level::Soft => Style::default()
            .fg(agent_manager::theme::soft())
            .add_modifier(Modifier::BOLD),
        attention::Level::Live => attention::text_live(),
        attention::Level::Calm | attention::Level::Off => attention::text_dim(),
    }
}

fn tier_style(tier: Option<Tier>) -> Style {
    match tier {
        Some(Tier::Autopilot) => Style::default()
            .fg(agent_manager::theme::accent_alt())
            .add_modifier(Modifier::BOLD),
        Some(Tier::Standard) => attention::text_dim(),
        None => Style::default().fg(agent_manager::theme::soft()),
    }
}

/// The row's IDENTITY line: the status glyph and the display name, nothing else. `content_w` is
/// the LIST pane's inner width. Disabled-row dimming is applied by the caller (whole-row).
pub(crate) fn project_row_line(v: &ProjectView, content_w: u16, depth: usize) -> Line<'static> {
    let offline = row_offline(v);
    let (glyph, gcolor) = if offline {
        ("○", agent_manager::theme::hard())
    } else {
        status_glyph(v)
    };
    let loud = row_wants_you(v);
    // The tie goes before the glyph, so a child's whole row steps right of its parent's.
    let depth = depth.min(ROW_MAX_INDENT);
    let mut spans: Vec<Span<'static>> = Vec::with_capacity(8);
    if depth > 0 {
        let mut tie = " ".repeat((depth - 1) * ROW_INDENT_W);
        tie.push_str("\u{2514} ");
        spans.push(Span::styled(tie, attention::text_dim()));
    }
    spans.push(Span::styled(
        format!("{glyph} "),
        if loud {
            Style::default().fg(gcolor).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(gcolor)
        },
    ));
    // THE WHOLE LINE IS THE NAME, and it is never shortened: every other fact lives on the state
    // line. Sized in terminal CELLS — a CJK or emoji label padded by chars overran the pane.
    let id_field = pad_cols(
        v.label(),
        usize::from(content_w.saturating_sub(ROW_FIXED_W)).saturating_sub(depth * ROW_INDENT_W),
    );
    let id_color = attention::text();
    spans.push(Span::styled(
        id_field,
        if loud {
            Style::default().fg(id_color).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(id_color)
        },
    ));
    Line::from(spans)
}

/// Columns a chip needs before it can name anything: ` @`, the ellipsis, and FIVE of the name.
/// Below this it is EMPTY rather than a stub, because `@\u{2026}e8` claims a machine, names none, and
/// spends the columns the age had reserved. Five is what distinguishes two boxes in one fleet,
/// whose names differ only in a trailing hash (`\u{2026}dcce8`). Review found both halves of this: the
/// first cut had no floor at all, and a floor of three still drew `@\u{2026}e8` at 24 columns.
const HOST_CHIP_MIN: usize = 8;

/// The chip naming the machine a row lives on, in the WIDEST form that fits `w` columns: the host
/// label as configured, then the same without any `user@`, then its first dot-separated component,
/// and a TAIL-KEEPING truncation as the last rung. Empty when `w` cannot hold a name at all.
///
/// A LADDER rather than a drop, and that is the whole point. An unlabelled devbox target
/// (`me@dev-dsk-….us-west-2.amazon.com`) is over fifty columns, so the old `if left >= w` was
/// false in every sidebar and the chip vanished for EVERY remote row. A configured label is left
/// ALONE whenever it fits, so shortening never mangles a name a human chose.
///
/// The last rung keeps the TAIL ([`truncate_left`]): every box in a fleet shares its prefix
/// (`dev-dsk-me-…`) and differs in the final segment, so cutting the end names the one thing
/// they have in common. See `docs/decisions.md`.
pub(crate) fn host_chip(host: &str, w: usize) -> String {
    let without_user = host_without_user(host);
    let shortest = host_name(host);
    if shortest.is_empty() || w < HOST_CHIP_MIN {
        return String::new();
    }
    for form in [host, without_user, shortest] {
        let chip = format!(" @{form}");
        if text_cols(&chip) <= w {
            return chip;
        }
    }
    format!(" @{}", truncate_left(shortest, w.saturating_sub(2)))
}

/// `host` with any `user@` dropped.
fn host_without_user(host: &str) -> &str {
    host.rsplit_once('@').map_or(host, |(_, h)| h)
}

/// The SHORTEST form of `host` that still names the machine: no `user@`, and only the first
/// dot-separated component — except for an IPv4 literal, where `10.0.0.5` shortened to `10` would
/// name a different machine. Shared by [`host_chip`] and [`group_header`], so a chip and a header
/// cannot disagree about what a machine is called.
pub(crate) fn host_name(host: &str) -> &str {
    let without_user = host_without_user(host);
    let dotted_name = !without_user.is_empty()
        && !without_user
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
    if dotted_name {
        without_user
            .split_once('.')
            .map_or(without_user, |(c, _)| c)
    } else {
        without_user
    }
}

/// The row's SECOND line: the state word, the `[A]`/`[S]` tag, `user`, the cadence, the engine,
/// and the age flush RIGHT — dim, hanging under the name. NOT the machine: its section says that.
///
/// `v.enabled == false` dims the whole row at the caller, so this builds no dim-specific style.
pub(crate) fn project_row_detail(
    v: &ProjectView,
    content_w: u16,
    depth: usize,
    now: Epoch,
) -> Line<'static> {
    let offline = row_offline(v);
    let indent =
        ROW_DETAIL_INDENT + u16::try_from(depth.min(ROW_MAX_INDENT) * ROW_INDENT_W).unwrap_or(0);
    let mut spans: Vec<Span<'static>> = vec![Span::raw(" ".repeat(usize::from(indent)))];
    let mut left = content_w.saturating_sub(indent);

    // NEVER SHED: the only place a paused, offline or starting row says so. PAUSED and OFFLINE
    // outrank a stale routine posture — a stopped or missing process cannot be "working" even if
    // that is the last posture in its ledger. A staged spawn is disabled, but the broker is launching it.
    let word = if v.spawn_staged {
        "starting…"
    } else if v.job && !v.enabled {
        // A finished job is disabled too, and resume refuses a job, so "paused" invited a dead key.
        "finished"
    } else if !v.enabled {
        "paused"
    } else if offline {
        "offline"
    } else {
        primary_status_label(v)
    };
    let word = truncate(word, usize::from(left).max(1));
    left = left.saturating_sub(u16::try_from(text_cols(&word)).unwrap_or(0));
    spans.push(Span::styled(word, status_style(v)));

    // THE TIER TAG IS NEVER SHED EITHER, and it is a pinned invariant rather than a judgement: a
    // section is a MACHINE, so its header says nothing about what drives the rows under it and the
    // tag is the only place a row's own autonomy dial appears.
    let tag = format!(" [{}]", tier_tag(v.tier));
    left = left.saturating_sub(u16::try_from(text_cols(&tag)).unwrap_or(0));
    spans.push(Span::styled(tag, tier_style(v.tier)));

    // NO MACHINE ON THE ROW. Its SECTION is its machine, named once in the header above it, so a
    // chip here repeated a 27-column name on every one of ten rows and left nothing for the
    // cadence or the engine — seen on the real fleet, which is why it went. The host is named in
    // three places that do not overlap: the section header, the preview head of the selected row
    // (for when a long section is scrolled past its own header), and any overlay that acts on the
    // session. See `docs/decisions.md`.
    // From here everything is ADMITTED against the room left, in priority order. A live chat REPL
    // PARKS pmd's poll (`chat_lock::is_active`), so it is the reason nothing is advancing.
    if v.human_attached && left >= ROW_CHAT_W {
        left -= ROW_CHAT_W;
        spans.push(Span::styled(
            " user",
            Style::default()
                .fg(agent_manager::theme::accent())
                .add_modifier(Modifier::BOLD),
        ));
    }
    // ONLY FOR A ROW SOMETHING DRIVES, AND ONLY A LOCAL ONE: on Standard pmd never nudges, and a
    // remote listing carries no `cadence_s` — so the fallback below would print THIS machine's
    // default as that host's heartbeat. From the ledger first, the value `job_engine` consults.
    if v.host.is_none() && agent_manager::daemon::pmd_drives_row(v.mode, v.tier) {
        let cadence = format!(
            " \u{b7} every {}",
            job_engine::human_cadence(v.cadence_s.unwrap_or(job_engine::DEFAULT_CADENCE_S))
        );
        if left >= u16::try_from(text_cols(&cadence)).unwrap_or(u16::MAX) {
            left -= u16::try_from(text_cols(&cadence)).unwrap_or(0);
            spans.push(Span::styled(cadence, attention::text_dim()));
        }
    }
    // The ENGINE last of the left cluster: it changes least and matters least, so it is the one
    // that goes when the sidebar is narrow.
    if let Some(engine) = v.engine {
        let label = format!(" \u{b7} {}", engine.label());
        if left >= u16::try_from(text_cols(&label)).unwrap_or(u16::MAX) + ROW_AGE_COL_W {
            left -= u16::try_from(text_cols(&label)).unwrap_or(0);
            spans.push(Span::styled(label, attention::text_dim()));
        }
    }
    // RIGHT-ALIGNED TO THE PANE EDGE so the ages form a column that reads down and compares. Source
    // is `ProjectView::last_activity`: the NEWER of the terminal's own `#{session_activity}` and
    // the ledger's `updated_at`. This comment used to name a driver `observed_at` fallback that did
    // not exist, and the ledger alone left a session pmd never drove with no age at all.
    // → `docs/decisions.md`, "a row's age comes from the pane, and the ledger is the fallback".
    if left >= ROW_AGE_COL_W {
        spans.push(Span::raw(" ".repeat(usize::from(left - ROW_AGE_COL_W))));
        spans.push(Span::styled(
            format!(" {:>3}", age_label(v.last_activity, now)),
            attention::text_dim(),
        ));
    }
    Line::from(spans)
}

/// A fixed "now" for the row tests, far enough past the fixtures' `last_activity` that
/// the age column renders a stable value instead of tracking the wall clock.
#[cfg(test)]
pub(crate) const ROW_TEST_NOW: Epoch = 100;

/// Both of a row's lines joined by a newline, at a width wide enough for every optional field.
#[cfg(test)]
pub(crate) fn project_row_text(v: &ProjectView) -> String {
    format!(
        "{}\n{}",
        project_row_text_at(v, 200),
        flatten(&project_row_detail(v, 200, 0, ROW_TEST_NOW))
    )
}

/// The IDENTITY line only, at an explicit pane width and clock — the seam the age-column width
/// tier is tested through.
#[cfg(test)]
pub(crate) fn project_row_text_at(v: &ProjectView, content_w: u16) -> String {
    flatten(&project_row_line(v, content_w, 0))
}

/// The STATE line only, at an explicit pane width and lineage depth.
#[cfg(test)]
pub(crate) fn project_row_detail_text_at(
    v: &ProjectView,
    content_w: u16,
    depth: usize,
    now: Epoch,
) -> String {
    flatten(&project_row_detail(v, content_w, depth, now))
}

#[cfg(test)]
fn flatten(line: &Line<'static>) -> String {
    line.spans.iter().map(|s| s.content.as_ref()).collect()
}

/// Every list item the SESSIONS pane would draw, plus its two borders — what the stacked tier asks
/// for. MUST AGREE WITH [`render_sessions`] ITEM FOR ITEM: one header per non-empty group plus
/// THREE per project (identity line, state line, and the blank before the next session).
pub(crate) fn sessions_full_height(projects: &[ProjectView]) -> u16 {
    let groups = row_groups(projects).len();
    let items = projects.len().saturating_mul(3).saturating_add(groups);
    u16::try_from(items).unwrap_or(u16::MAX).saturating_add(2)
}

/// Rows the PREVIEW keeps in the stacked tier, however long the session list is.
///
/// SEVEN OF THESE ARE ITS FRAME AND ITS LABELS — two borders, the head, `current`, the `preview`
/// rule, the stops rule and one stop — so the floor of seven this used to be left the transcript
/// ZERO rows and drew a rule labelling an empty region. The list is greedy up to its full height
/// and only the leftovers reach the preview, so the floor IS what a long list gets you: measured
/// through `scripts/pmtui-dogfood.sh` on a twelve-session fleet, the preview got eight rows and no
/// transcript at 80x24 and the SAME eight rows and still no transcript at 80x40 — sixteen extra
/// terminal rows bought the pane nothing. Only at 80x60, tall enough for the whole list, did it
/// reach twenty rows and show the agent at all.
///
/// Four content rows is the smallest floor that shows the agent doing something, and it is paid for
/// out of the list — one session fewer in this width band. A JUDGEMENT, not a measurement: the
/// pane's own code calls the log "the point of the pane", and a list of eleven sessions beside no
/// evidence of what any of them is doing is the wrong half to spend the rows on.
const STACKED_PREVIEW_ROWS: u16 = 11;

/// Rows the LIST keeps whatever the preview wants: its two borders, one group header and the two
/// lines of one session. Below this the list shows half a session — no state line, no header — and
/// an independent review measured exactly that at terminal heights 13 to 16 when the reserve above
/// went up: the list fell to three rows where it used to hold four to seven. The preview's floor
/// yields here, because a list that cannot show one whole row is not a list.
const STACKED_LIST_MIN_ROWS: u16 = 5;

pub(crate) fn stacked_sessions_height(projects: &[ProjectView], body_h: u16) -> u16 {
    let want = sessions_full_height(projects);
    let cap = body_h
        .saturating_sub(STACKED_PREVIEW_ROWS)
        .max(STACKED_LIST_MIN_ROWS);
    want.clamp(3, cap).min(body_h)
}

/// The SESSIONS list width in the WIDE tier: ~35% of the terminal, clamped to a readable band and
/// never wider than the terminal, so a tiny term still lays out without panicking.
pub(crate) fn sessions_width(total: u16) -> u16 {
    let target = (u32::from(total) * 35 / 100) as u16;
    target.clamp(44, 52).min(total)
}

/// Left pane: the bordered ` SESSIONS ` list of styled project rows.
///
/// "Now" is read ONCE per frame, not per row, so every age on screen is from the same instant.
pub(crate) fn render_sessions(f: &mut Frame, app: &App, area: Rect) {
    // 8 = 2 borders + 4 inner padding (two columns each side) + 2 selection marker.
    let content_w = area.width.saturating_sub(8);
    let now = SystemClock.now();
    // ONE SECTION PER MACHINE (see [`row_group`]), newest-active first inside each. Grouped HERE over
    // whatever order `app.projects` is in rather than by trusting the vec to be sorted; `refresh` sorts
    // by the same key so keyboard order matches screen order. Headers are LIST ITEMS so they scroll with
    // the rows, and are never selectable — `sel_item` below maps `app.selected` to its item index.
    let groups = row_groups(&app.projects);
    let mut items: Vec<ListItem> = Vec::with_capacity(app.projects.len() + groups.len());
    // Parallel to `items`: which `projects` index each list item is, or `None` for a header. Used
    // AFTER the render to turn the list's scroll offset into a screen-row → project-index map for
    // click-to-select (see `app.row_hits`).
    let mut item_to_proj: Vec<Option<usize>> = Vec::with_capacity(items.capacity());
    let mut sel_item = None;
    for group in &groups {
        let members: Vec<usize> = (0..app.projects.len())
            .filter(|i| row_group(&app.projects[*i]) == group.as_deref())
            .collect();
        if members.is_empty() {
            continue;
        }
        // The one thing the section says beyond its name, and the replacement for the retired
        // `NEEDS YOU` section: how many of these want a human.
        let needy = members
            .iter()
            .filter(|&&i| row_wants_you(&app.projects[i]))
            .count();
        // NO SEPARATE SECTION BLANK: every row owns the blank under it (below), so the gap before a
        // header is the previous section's last row's own spacer — one blank, and every band is uniform.
        items.push(ListItem::new(group_header(
            group.as_deref(),
            members.len(),
            needy,
            content_w,
        )));
        item_to_proj.push(None); // a header is not selectable
        for &i in &members {
            let v = &app.projects[i];
            if i == app.selected {
                sel_item = Some(items.len());
            }
            // The `▸ ` gutter is drawn as part of the ROW content, not via the List's `highlight_symbol`
            // — that column is reserved for EVERY item, including the non-selectable headers, which
            // then sit a marker-width further in. `content_w` already reserves these 2 columns.
            let gutter = if i == app.selected {
                Span::styled(
                    attention::GUTTER,
                    Style::default().add_modifier(Modifier::BOLD),
                )
            } else {
                Span::raw("  ")
            };
            let mut spans = vec![gutter];
            // Its OWN group decides the indent: `row_depth` counts only ancestors inside `members`.
            spans.extend(
                project_row_line(v, content_w, row_depth(&app.projects, &members, i)).spans,
            );
            let mut item = ListItem::new(Line::from(spans));
            if !v.enabled {
                // Preserve the disabled-row dimming across the whole row.
                item = item.style(Style::default().add_modifier(Modifier::DIM));
            }
            items.push(item);
            item_to_proj.push(Some(i));
            // The row's second line ([`project_row_detail`]). `List` has no item spacing, so it is its
            // own `ListItem` — but the SAME ROW, so it maps to the same project and shares the band.
            let mut spacer = ListItem::new(project_row_detail(
                v,
                content_w + ROW_GUTTER_W,
                row_depth(&app.projects, &members, i),
                now,
            ));
            // THE BAND COVERS BOTH CONTENT LINES: over one line of a spaced list it reads as a stripe.
            if i == app.selected {
                let mut style = attention::selection();
                if !v.enabled {
                    // A dim row's band is dim too, or the fill reads brighter than the row on it.
                    style = style.add_modifier(Modifier::DIM);
                }
                spacer = spacer.style(style);
            }
            items.push(spacer);
            // The click surface is that band: both content lines map to the session, the blank to nothing.
            item_to_proj.push(Some(i));
            // AND A BLANK BETWEEN SESSIONS, deliberately OUTSIDE the selection band above — a fill that
            // carried into it would touch the next row. It is also the gap before the next header.
            items.push(ListItem::new(Line::raw("")));
            item_to_proj.push(None);
        }
    }
    if items.is_empty() {
        // First run: the list is where sessions will appear, so it names the key that makes one.
        // The top controls that also say so yield on a very narrow terminal; this line does not.
        let long = "press n to create a session";
        let hint = if text_cols(long) <= usize::from(content_w.saturating_add(2)) {
            long
        } else {
            "n: new session"
        };
        items.push(ListItem::new(Line::styled(hint, attention::text_dim())));
        item_to_proj.push(None);
    }
    let inner_h = usize::from(area.height.saturating_sub(2));
    let list = List::new(items)
        .block(
            Block::bordered()
                // The frame recedes so the rows carry the screen; no focus brightening, since `j`/`k`
                // always move this list.
                .border_style(attention::rule())
                .title(" SESSIONS ")
                .title_style(attention::pane_title())
                // Why `content_w` subtracts 8, not 4; no top padding, so the click map keeps the +1.
                .padding(Padding::horizontal(2)),
        )
        .highlight_style(attention::selection());
    let mut ls = ListState::default();
    // The ITEM index, not `app.selected`: the headers above the selected row shift it down.
    ls.select(sel_item);
    f.render_stateful_widget(list, area, &mut ls);

    // CLICK-to-select. `ls.offset()` is the first VISIBLE item after the render decided its scroll, so
    // visible row `k` shows item `offset + k` at screen row `area.y + 1 + k` — one item per row, +1 for
    // the top border (horizontal padding only, no top padding).
    let offset = ls.offset();
    let mut hits: Vec<(u16, usize)> = Vec::with_capacity(inner_h);
    for k in 0..inner_h {
        match item_to_proj.get(offset + k) {
            Some(Some(pi)) => hits.push((area.y + 1 + k as u16, *pi)),
            Some(None) => {} // a section header
            None => break,   // past the last item
        }
    }
    *app.row_hits.borrow_mut() = hits;
}
