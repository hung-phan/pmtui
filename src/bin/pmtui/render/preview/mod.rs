//! The detail pane for the selected row. `render_preview` composes it and owns the disk reads; the
//! three regions are a file each — `head` (status, metadata and the agent's marker report),
//! `stop_block` (the decisions RESERVED out of the log's height), and `log` (where the text comes
//! from and how much of its tail fits). The ORDER is the layout: the two fixed regions are built
//! first and the transcript gets what they leave.

mod autopilot;
mod checkpoint;
mod head;
mod log;
mod stop_block;

use agent_manager::remote::fleet::JobLog;

// The one decision-tone table, shared with the fleet decision lane (`render::decisions`).
pub(crate) use autopilot::autopilot_tone;
pub(crate) use checkpoint::*;
pub(crate) use head::*;
pub(crate) use log::*;
pub(crate) use stop_block::*;

use crate::*;

/// Minimum height for the detached agent pane. The actual fit grows above the preview viewport and
/// follows deep scrolling in chunks; this floor matches the launch default.
pub(crate) const AGENT_PANE_FIT_ROWS: u16 = 50;
const AGENT_PANE_FIT_LOOKAHEAD_ROWS: usize = 100;
const AGENT_PANE_FIT_CHUNK_ROWS: usize = 50;
const AGENT_PANE_FIT_MAX_ROWS: usize = 2_000;

pub(crate) fn preview_pane_fit_rows(viewport_rows: u16, back: usize) -> u16 {
    let wanted = usize::from(viewport_rows)
        .saturating_add(back)
        .saturating_add(AGENT_PANE_FIT_LOOKAHEAD_ROWS)
        .max(usize::from(AGENT_PANE_FIT_ROWS));
    let rounded = wanted.saturating_add(AGENT_PANE_FIT_CHUNK_ROWS - 1) / AGENT_PANE_FIT_CHUNK_ROWS
        * AGENT_PANE_FIT_CHUNK_ROWS;
    u16::try_from(rounded.min(AGENT_PANE_FIT_MAX_ROWS)).unwrap_or(u16::MAX)
}

// Compile-time guard: the fit height must stay comfortably TALLER than the ~12-row visible transcript
// window, or a full-screen TUI leaves nothing above the tail to scroll into (the "cannot scroll to the
// top" bug). Lowering this below the window is a compile error, not a runtime surprise.
const _: () = assert!(AGENT_PANE_FIT_ROWS >= 40);

/// How long a PREVIEW capture may be reused before the next draw re-forks `tmux capture-pane`.
/// Kept BELOW the refresh cadence so the transcript never lags it: under the idle 500ms poll every
/// draw re-captures, and only the extra ~8fps animation frames reuse the cache.
const PREVIEW_CAPTURE_TTL: std::time::Duration = std::time::Duration::from_millis(400);

/// A cached PREVIEW capture (held in [`App::preview_capture`]): the [`PreviewLog`] and the inputs it
/// was computed from, so `render_preview` can reuse it across the ~8fps rainbow-animation frames
/// instead of re-forking `tmux capture-pane` each one. Reused only while `id`/`depth`/`driven` match
/// the current draw and `at` is younger than [`PREVIEW_CAPTURE_TTL`].
pub(crate) struct PreviewCapture {
    /// WHICH MACHINE, because an id is unique within ONE registry and a remote row brings its
    /// own. Two rows sharing an id shared this entry, so a local pane's text could be served as a
    /// remote row's preview — and unlike the other collisions of this family, that one needs NO
    /// local registry entry at all. See `docs/decisions.md`.
    pub(crate) host: Option<String>,
    pub(crate) id: String,
    pub(crate) depth: usize,
    pub(crate) driven: bool,
    pub(crate) drive: log::Drive,
    /// Part of the key for the same reason `driven` is: it decides the Empty message. A remote
    /// row's pane can be declared gone between two frames, and a cached "loading…" would outlive
    /// the fact that produced it.
    pub(crate) gone: bool,
    pub(crate) too_large: bool,
    pub(crate) at: std::time::Instant,
    pub(crate) log: PreviewLog,
}

/// The PREVIEW pane (right in the wide tier, below the list in the stacked one), dominated by the
/// agent's OWN OUTPUT: a head line, the agent's latest marker report, the transcript tail, and —
/// when the session has open stops — a `Stops` tail RESERVED before the log.
///
/// READ-ONLY (a `has-session` probe plus a `capture-pane`, never a keystroke), and the capture runs
/// for the SELECTED row ONLY: `render` draws one preview per frame and the list rows never capture.
pub(crate) fn render_preview(f: &mut Frame, app: &App, area: Rect) {
    let dim = Style::default().add_modifier(Modifier::DIM);
    let Some(v) = app.selected_view() else {
        f.render_widget(
            Paragraph::new(Line::styled("no projects registered", dim)).block(
                Block::bordered()
                    .border_style(attention::rule())
                    .title(" PREVIEW ")
                    .title_style(attention::pane_title()),
            ),
            area,
        );
        return;
    };

    // ---- read-only facts on disk --------------------------------------------
    // Only an agent-loop row has an agent of its own. Its tmux session name comes from
    // `tmux::session_name`, never re-derived here, so pmtui and pmd cannot disagree about the pane.
    // THIS MACHINE'S ROWS ONLY. The lookup below matches on the id ALONE, and a remote row's id
    // comes from ITS registry — so a local session sharing that id answered for it: the frame read
    // the LOCAL `needs-you.json`, ledger and checkpoint, drew the LOCAL pane's transcript under a
    // head whose chip said `@devbox`, and `fit_agent_pane` RESIZED that local session's tmux window
    // (flipping it to `window-size manual`, which is the hazard `attach_argv` exists to undo).
    // Worse than the keyed prompts this sits beside: `j`/`k` or a click is enough, so no gate in an
    // action can catch it. Found live — `personal-wiki` exists on both machines. The remote arm
    // below (`None if v.host.is_some()`) is what should answer, and could not while this was `Some`.
    let loop_entry: Option<(ProjectPaths, String, String)> =
        if v.mode == Mode::AgentLoop && v.host.is_none() {
            Registry::load(&app.registry_path)
                .unwrap_or_default()
                .projects
                .iter()
                .find(|p| p.id == v.id)
                .map(|p| {
                    (
                        entry_state_paths(p),
                        session_name(&p.id, &p.root),
                        // The same name again: the Log falls back to this pane rather than reporting
                        // "not running".
                        session_name(&p.id, &p.root),
                    )
                })
        } else {
            None
        };
    // The agent's machine report is the MARKER file (`needs-you.json`) — one file per session,
    // overwritten atomically with a monotonic `seq` at every decision point.
    let report = loop_entry
        .as_ref()
        .and_then(|(p, ..)| job_engine::parse_report(&p.needs_you()).ok());
    // The ledger carries the authoritative conversation id and the last disposed
    // human-facing status; tolerate a missing/malformed ledger.
    let ledger = loop_entry
        .as_ref()
        .and_then(|(p, ..)| job::load(p).ok().flatten());
    // Supplemental agent-owned continuity state. It is preview-only: malformed, oversized, or
    // unsupported content disappears without affecting the ledger, marker, or scheduler.
    let checkpoint = loop_entry
        .as_ref()
        .and_then(|(p, ..)| state::read_checkpoint(&p.checkpoint()).ok().flatten());

    // Fit BEFORE capturing. Modern Claude uses tmux's alternate screen, which has no tmux
    // scrollback; capture-pane can return only the pane's current rows. A fixed 50-row pane gives a
    // tall preview a max scroll of zero. Keep stable lookahead above the viewport and grow in chunks
    // as the human scrolls, avoiding a resize on every wheel notch.
    if let Some((_, session, chat)) = loop_entry.as_ref() {
        app.fit_agent_pane(
            &v.id,
            session,
            chat,
            // THE TEXT width, not the inner width — the gutter is inserted in front of each row.
            preview_text_cols(area.width.saturating_sub(2)),
            preview_pane_fit_rows(area.height.saturating_sub(2), app.detail_scroll),
        );
    }

    // The Log's source, resolved BEFORE the block because the pane title names it. The capture depth
    // FOLLOWS THE SCROLL (see [`PREVIEW_SCROLLBACK`]) so `pane_window` can always reach the current
    // window, and a recent capture is reused rather than re-forked each draw (see
    // [`PREVIEW_CAPTURE_TTL`]). `driven` is the daemon's OWN predicate, and part of the cache key
    // because it decides the Empty message.
    let capture_depth =
        usize::from(area.height.saturating_sub(2)) + app.detail_scroll + PREVIEW_SCROLLBACK;
    let driven = agent_manager::daemon::pmd_drives_row(v.mode, v.tier);
    // ONE DOWN SAMPLE IS NOT DOWN: right after `m` or `r` the probe can read the lock before the new
    // pmd takes it, so this waits for the run the auto-disarm waits for. `Unknown` is never down.
    let drive = if !driven {
        log::Drive::Undriven
    } else if !v.enabled {
        log::Drive::Paused
    } else if app.daemon_live() == crate::daemonctl::DaemonLive::Down
        && app.daemon_down_streak.get() >= crate::daemonctl::DAEMON_DOWN_DISARM_SAMPLES
    {
        log::Drive::PmdDown
    } else {
        log::Drive::Starting
    };
    let gone = remote_pane_gone(app, v);
    let too_large = remote_pane(app, v)
        .is_some_and(|(host, session)| app.remote.preview_too_large(&host, &session));
    let fresh = {
        let c = app.preview_capture.borrow();
        c.as_ref()
            .filter(|pc| {
                pc.host == v.host
                    && pc.id == v.id
                    && pc.depth == capture_depth
                    && pc.driven == driven
                    && pc.drive == drive
                    && pc.gone == gone
                    && pc.too_large == too_large
                    && pc.at.elapsed() < PREVIEW_CAPTURE_TTL
            })
            .map(|pc| pc.log.clone())
    };
    let log_src = match fresh {
        Some(log) => log,
        None => {
            let log = match loop_entry.as_ref() {
                Some((paths, session, chat)) => preview_log_source(
                    app.agent_tmux.as_ref(),
                    session,
                    chat,
                    paths,
                    capture_depth,
                    drive,
                    v.job,
                ),
                // A REMOTE ROW HAS NO LOCAL ENTRY, so it landed on the message below and read
                // "agent-loop sessions only". The capture comes from that host's own tmux, fetched in
                // the BACKGROUND (ssh outlasts a frame), so the first look says "loading".
                // The scrutinee still runs when `gone`: it is what kicks the background fetch off,
                // so short-circuiting above the `match` would stop re-fetching a row whose pane
                // came back — until the next poll's set contradicted `gone`, which is the only
                // thing that would restart it.
                None if v.host.is_some() => match remote_pane_log(app, v) {
                    // A PANE THAT IS NOT THERE IS NOT LOADING. The background fetch keeps its
                    // last text on a failed capture (deliberately — a pane that could not be read
                    // has not gone blank), so a row whose terminal is gone had NOTHING to keep and
                    // sat on "loading" for as long as it was selected.
                    //
                    // The ANSWER COMES FROM THE CAPTURE, not from the listing's `live`: that flag
                    // is computed from `$TMUX` on the far side and arrives `false` for every row
                    // (see `RemoteFleet::pane_gone`), so reading it here told a running session it
                    // was not running.
                    //
                    // GONE OUTRANKS THE KEPT TEXT: the keeping is for a FAILED READ, and an
                    // absent pane is an answer. → `docs/decisions.md`, "an absent pane outranks
                    // the capture that was kept for a failed read".
                    // A FINISHED FAR JOB HAS A TRANSCRIPT, AND IT IS ON ITS OWN HOST. This used to
                    // say "its result is on its parent's receipt" and draw nothing — which sends a
                    // human to a file on another machine, and names a parent a SCHEDULED job does
                    // not have at all. Its host is asked for the same rendered transcript the local
                    // `Job` arm draws, once, and only because someone is looking at this row.
                    // → `docs/decisions.md`, "a far job's transcript is fetched when a human looks
                    // at it".
                    _ if gone && v.job => match remote_job_log(app, v) {
                        JobLog::Text(text) => PreviewLog::RemoteJob(text),
                        JobLog::Loading => {
                            PreviewLog::Empty("loading the job's transcript\u{2026}")
                        }
                        // THE HOST ANSWERED. Not "loading", which would sit there for ever on a job
                        // that really did report nothing, and not a receipt it has not got.
                        JobLog::Nothing => {
                            PreviewLog::Empty("the job is over and reported nothing")
                        }
                    },
                    _ if gone => PreviewLog::Empty(if v.enabled {
                        // ENABLED AND GONE: there is no key here that starts it. `Enter` on an
                        // enabled remote row attaches, and attaching to a session that is not
                        // there is not a way out — `r` is one of the three verbs that still
                        // refuse on a remote row.
                        "no agent running there — its host has not started it"
                    } else {
                        "no agent running there — press Enter to resume it"
                    }),
                    // Before the kept text: that text is from before the pane outgrew the bound,
                    // and drawing it reads as a live pane.
                    _ if too_large => {
                        PreviewLog::Empty("the pane is too large to read from its host")
                    }
                    Some(text) => PreviewLog::Pane(text),
                    None => PreviewLog::Empty("loading from the host…"),
                },
                None => PreviewLog::Empty("agent-loop sessions only"),
            };
            *app.preview_capture.borrow_mut() = Some(PreviewCapture {
                host: v.host.clone(),
                id: v.id.clone(),
                depth: capture_depth,
                driven,
                drive,
                gone,
                too_large,
                at: std::time::Instant::now(),
                log: log.clone(),
            });
            log
        }
    };
    // Every start refuses a staged spawn or a failed fork's leftover, so neither empty placeholder
    // may name `m`: each names why the row cannot start instead.
    let log_src = match log_src {
        PreviewLog::Empty(_) if v.spawn_staged => {
            PreviewLog::Empty("nothing to show yet — being created by a spawn request")
        }
        PreviewLog::Empty(_) if v.incomplete_fork => {
            PreviewLog::Empty("no conversation to show — delete this fork with d")
        }
        other => other,
    };

    // ---- the frame ----------------------------------------------------------
    // The title names the log's SOURCE, so "live pane" vs "Wake #N" tells the human
    // whether they are watching the running agent or an archived wake transcript.
    let title = match &log_src {
        PreviewLog::Pane(_) => format!(" {} · live ", v.label()),
        // Named, because "whose output am I reading" is the whole point of titling the source: the
        // chat is the human's own conversation, not the agent pmd drives.
        PreviewLog::Chat(_) => format!(" {} · chat ", v.label()),
        PreviewLog::Step(seq) => format!(" {} · Wake #{seq} ", v.label()),
        // THE SAME WORD AS A LOCAL JOB, because it is the same transcript read from the machine
        // that owns it — titling it differently would suggest a different thing is being shown.
        PreviewLog::Job | PreviewLog::RemoteJob(_) => format!(" {} · job ", v.label()),
        PreviewLog::Empty(_) => format!(" {} ", v.label()),
    };
    // HOW FAR BACK the transcript is held: a scrolled pane and a quiet agent look identical otherwise.
    let title = format!("{title}· open ");
    let title = match app.detail_scroll {
        0 => title,
        back => format!("{title}\u{2191}{back} "),
    };
    app.preview_attach_hit.set(Rect::new(
        area.x.saturating_add(1),
        area.y,
        u16::try_from(text_cols(&title))
            .unwrap_or(u16::MAX)
            .min(area.width.saturating_sub(2)),
        1,
    ));
    // No focus highlight — the pane is not "activated"; the title's `↑N` is what distinguishes a
    // scrolled transcript from a quiet one. And deliberately NO block-level padding, unlike the
    // text-dense SESSIONS/STATUS panes: padding shrank the full-width `preview` rule and truncated
    // the head's tail ("… you drive it" → "you drive"), so the regions carry their own indent.
    let block = Block::bordered()
        .border_style(attention::rule())
        .title(title)
        .title_style(attention::pane_title());
    let inner = block.inner(area);
    let inner_w = inner.width;
    f.render_widget(block, area);

    // ---- the three regions -------------------------------------------------
    // THE ATTENTION LEVEL, resolved once: the head badge and the `Stops` rule both wear
    // it, and two reads of it could disagree about the same row inside one frame.
    let lvl = attention::level(v);
    let head = preview_head(
        v,
        inner_w,
        inner.height,
        lvl,
        LoopPreviewState {
            entry: loop_entry.as_ref(),
            report: report.as_ref(),
            ledger: ledger.as_ref(),
            checkpoint: checkpoint.as_ref(),
        },
    );
    let stops = preview_stop_block(v, inner, lvl);

    // ---- split: head and stops are fixed; the transcript takes the rest --
    // `Min(0)` on the transcript means the fixed head/stops rows win when the pane is tiny.
    // ORDER top→bottom: head · transcript · stops (the action bar, last of all).
    let [head_a, log_a, stops_a] = Layout::vertical([
        Constraint::Length(u16::try_from(head.len()).unwrap_or(u16::MAX)),
        Constraint::Min(0),
        Constraint::Length(u16::try_from(stops.len()).unwrap_or(u16::MAX)),
    ])
    .areas(inner);

    // Head is line-based (no wrap): one logical line == one row, so a long metadata
    // tail clips at the right edge instead of shoving the transcript down.
    f.render_widget(Paragraph::new(Text::from(head)), head_a);

    // ---- log: the point of the pane ----------------------------------------
    // THE REGION'S ROWS, split between its rule and its content. A region of one row keeps the
    // CONTENT and drops the rule: a label with nothing under it says less than one line of the
    // agent's own output. See `preview_log_lines`.
    let rows = usize::from(log_a.height);
    let with_rule = rows > 1;
    let tail_h = if with_rule { rows - 1 } else { rows };
    let (log, detail_max) = preview_log_lines(
        &log_src,
        loop_entry.as_ref(),
        inner_w,
        tail_h,
        app.detail_scroll,
        // WRAP A WINDOW THIS DASHBOARD CANNOT RESIZE. A local pane is fitted above
        // (`fit_agent_pane`); another machine's belongs to that machine's dashboard, so its rows
        // arrive at ITS width and truncating them lost the right-hand side of every one.
        v.host.is_some(),
        with_rule,
    );
    // Recorded for `handle_key` to clamp against, the same arrangement `render_wake_view` uses.
    app.detail_max.set(detail_max);
    // Deliberately NO wrap: one transcript line == one screen row keeps the tail
    // budget above exact (same reason as the full-screen wake view).
    f.render_widget(Paragraph::new(Text::from(log)), log_a);

    if !stops.is_empty() {
        // NO WRAP. `stop_preview_lines` already fitted these rows, and `Wrap { trim: true }` both
        // stripped the two-space indent under each header (so the block read as a wall of text) and
        // re-broke rows, which made the block's RESERVED height inexact. Exactly one thing wraps.
        f.render_widget(Paragraph::new(Text::from(stops)), stops_a);
    }
}

/// The last capture of a REMOTE session's pane, or `None` until the background fetch lands. The tmux
/// session name is COMPUTED from the id and root the listing carries (`session_name` is pure).
fn remote_pane_log(app: &crate::app::App, v: &agent_manager::view::ProjectView) -> Option<String> {
    let (host, session) = remote_pane(app, v)?;
    app.remote
        .preview(&host, &session)
        .filter(|text| !text.trim().is_empty())
}

/// One far JOB's transcript, asked of its own host in the background.
///
/// [`JobLog::Loading`] whenever the row cannot be addressed — an unresolvable label, a host that
/// has not published its registry path yet — because "we cannot ask yet" is not "there is nothing
/// there", and the second would be a claim about the job.
fn remote_job_log(app: &crate::app::App, v: &agent_manager::view::ProjectView) -> JobLog {
    let Some(host_label) = v.host.as_deref() else {
        return JobLog::Loading;
    };
    // ONE RESOLVER, AND IT IS THE SAFETY GATE: a label two hosts share answers None, exactly as in
    // `remote_pane` — otherwise this panel draws one machine's transcript under the other's title.
    let Some(host) = app.remote.host_by_label(host_label) else {
        return JobLog::Loading;
    };
    // THE FAR HOST'S OWN REGISTRY PATH. Without it the far CLI resolves the id in whatever fleet
    // its default registry names, which is a different session list.
    let Some(registry) = app.remote.snapshot(&host.ssh).registry else {
        return JobLog::Loading;
    };
    app.remote.job_log(host, &v.id, &registry)
}

/// Has the far tmux said this row's pane does not exist? `false` while nothing is known, so a
/// first look still says "loading" rather than declaring a session dead.
fn remote_pane_gone(app: &crate::app::App, v: &agent_manager::view::ProjectView) -> bool {
    remote_pane(app, v).is_some_and(|(host, session)| app.remote.pane_gone(&host, &session))
}

/// The configured host and the far tmux session name for a remote row.
fn remote_pane(
    app: &crate::app::App,
    v: &agent_manager::view::ProjectView,
) -> Option<(agent_manager::remote::RemoteHost, String)> {
    let host_label = v.host.as_deref()?;
    let host = app
        .remote
        // ONE RESOLVER: a label two hosts share answers None, so this panel goes blank rather
        // than drawing one machine's transcript under the other's title — and rather than letting
        // the first host's pane set declare the second host's row `gone`. It is the panel a human
        // reads before pressing `d`.
        .host_by_label(host_label)?
        .clone();
    let root = app
        .remote
        .snapshot(&host.ssh)
        .sessions
        .into_iter()
        .find(|s| s.id == v.id)?
        .root;
    let session = agent_manager::tmux::session_name(&v.id, std::path::Path::new(&root));
    Some((host, session))
}
