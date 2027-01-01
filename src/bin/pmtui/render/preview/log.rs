//! The PREVIEW's `Log` section: WHICH of a session's transcripts it shows, and the tail of it that
//! fits. The source decision is the interesting half — showing the wrong one reads as "doing nothing".

use crate::*;

/// Scrollback rows captured BEYOND the current scroll position, as a LOOKAHEAD rather than a cap:
/// `render_preview` captures `region + detail_scroll + PREVIEW_SCROLLBACK`, so `detail_max` stays
/// this many rows ahead of the human and each page up reveals another until tmux's history runs
/// out. A fixed depth was a hard scroll floor — a depth equal to the pane's own height stopped
/// scrolling one screen back, since `pane_window` can only clamp against the lines it was GIVEN.
/// Cheap: a capture costs one `tmux` fork either way.
pub(crate) const PREVIEW_SCROLLBACK: usize = 600;

/// Where the PREVIEW's `Log` section got its text this frame. Resolved ONCE per render so the pane
/// title, the log body and the placeholder cannot disagree about what the human is looking at.
///
/// `Clone` so a capture can be cached across frames ([`App::preview_capture`]) — see its TTL.
#[derive(Clone)]
pub(crate) enum PreviewLog {
    /// The LIVE tmux pane of this session's ONE persistent interactive agent. For an agent-loop
    /// session this is the agent's ONLY transcript — nothing is written to `steps/<seq>.log`.
    Pane(String),
    /// The human's own `pmchat-…` REPL pane.
    ///
    /// Ranked BELOW [`PreviewLog::Pane`]: when both exist the `pmloop-` agent is the one the dashboard
    /// is about, and a live chat means pmd has parked it, so its pane is the last thing it did.
    Chat(String),
    /// The legacy per-wake stream-json transcript at `steps/<seq>.log`, written by the OLD ephemeral
    /// worker — still the truth for `Mode::Auto`/pre-persistent sessions.
    Step(u64),
    /// A JOB's own `job.log`, rendered rather than captured.
    ///
    /// The wrapper tees the job's stream-json to the file, so it is the same content the pane shows —
    /// and ranked ABOVE the live pane, because the pane is the raw-event copy of it.
    Job,
    /// A FAR job's transcript, rendered by the host that owns it.
    ///
    /// ITS OWN VARIANT RATHER THAN [`PreviewLog::Pane`]. The far side already ran
    /// `render_transcript_tail`, so this holds the same PLAIN text the [`PreviewLog::Job`] arm
    /// produces and must be drawn the same way; the `Pane` arm wraps and styles an ANSI capture,
    /// which this is not.
    ///
    /// Why it exists at all: a far job's `job.log` is on the far disk, and the pane capture that
    /// stands in for it is gone the moment the job ends — so a finished far job had nothing to show
    /// and said so by pointing at a receipt nobody fetches.
    /// → `docs/decisions.md`, "a far job's transcript is fetched when a human looks at it".
    RemoteJob(String),
    /// Nothing to show, plus the HONEST reason. Never says "no wakes yet" when the
    /// real situation is "the agent session isn't up".
    Empty(&'static str),
}

/// Pick the PREVIEW `Log` source for one agent-loop session, in priority order:
/// (a) the live pane of its persistent agent, (b) a legacy per-wake step log,
/// (c) an honest placeholder.
///
/// READ-ONLY by construction: the only tmux calls are `is_alive` and `capture_tail`, and every error
/// degrades to the NEXT source rather than propagating — so a wedged tmux can neither blank the
/// dashboard nor panic it.
///
/// `want` is the capture DEPTH in rows; tmux returns that much scrollback PLUS the visible pane, so
/// the caller still takes the window that actually fits (see [`pane_window`]).
/// What pmd will do for this row, as far as its empty preview has to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Drive {
    /// pmd does not drive it: Standard, or not an agent loop.
    Undriven,
    /// Driven and enabled, and pmd is up or not yet known to be down.
    Starting,
    /// Driven and enabled, and pmd has been down for `DAEMON_DOWN_DISARM_SAMPLES` probes.
    PmdDown,
    /// Driven but paused, which pmd skips.
    Paused,
}

pub(crate) fn preview_log_source(
    driver: &dyn Driver,
    session: &str,
    chat_session: &str,
    paths: &ProjectPaths,
    want: usize,
    drive: Drive,
    job: bool,
) -> PreviewLog {
    // (a0) A JOB first: its pane holds the raw event stream, the tee'd `job.log` the same bytes rendered.
    if job {
        let raw = std::fs::read_to_string(paths.job_log()).unwrap_or_default();
        // Asked of ONE rendered line, not of `raw`: a log of nothing but `system` events renders
        // empty, and a bytes-only test would call that a transcript and draw a dash over the
        // honest placeholder below.
        if !agent_manager::stream_json::render_transcript_tail(&raw, 1).is_empty() {
            return PreviewLog::Job;
        }
    }
    // (a) the persistent agent's live pane, via `capture_tail_styled` (`capture-pane -e`) so the
    //     agent's OWN colours survive; the escape-free `capture_tail` is for the pane classifiers.
    let alive = driver.is_alive(session).unwrap_or(false);
    if alive {
        // `capture_tail_styled` already maps a non-zero tmux exit to an empty capture; an
        // `Err` means tmux itself could not be run. Both fall through.
        let text = driver
            .capture_tail_styled(session, want.max(1))
            .unwrap_or_default();
        // Judged on the PARSED text, never `text.trim()`: escape bytes are not whitespace, so a pane
        // holding only its colour state would read non-empty and hide the honest placeholder below.
        if agent_manager::ansi::has_visible_text(&text) {
            return PreviewLog::Pane(text);
        }
    }
    // (a2) THE CHAT'S OWN PANE: a Standard session has no `pmloop-` at all.
    let chat_alive = driver.is_alive(chat_session).unwrap_or(false);
    if chat_alive {
        let text = driver
            .capture_tail_styled(chat_session, want.max(1))
            .unwrap_or_default();
        if agent_manager::ansi::has_visible_text(&text) {
            return PreviewLog::Chat(text);
        }
    }
    // (b) a legacy per-wake transcript, so `Mode::Auto`/pre-persistent sessions
    //     (and any agent-loop session with older wakes on disk) keep rendering.
    if let Some(seq) = latest_step_seq(&paths.steps_dir()) {
        return PreviewLog::Step(seq);
    }
    // (c) honest and specific: "up but quiet" is a different situation from
    //     "nothing is running", and only the second one is the human's to fix.
    PreviewLog::Empty(if job && alive {
        // A job has no one to nudge and no autopilot dial, so neither of the messages below fits it.
        "job is running — nothing reported yet"
    } else if job {
        "the job is over — its result is on its parent's receipt"
    } else if alive {
        "agent is running — nothing on its pane yet"
    } else if chat_alive {
        // A blank chat pane is its own case: the REPL is up, so telling the human to press `m`
        // would point them at the wrong thing entirely.
        "chat is open — nothing on its pane yet"
    } else if drive == Drive::Paused {
        // pmd skips a paused row, and `r` refuses one; Enter resumes it and starts pmd.
        "paused — Enter resumes it"
    } else if drive == Drive::PmdDown {
        // Nothing will start it, and Enter on a row with a conversation opens a chat rather than
        // starting pmd; `r` is the key that brings pmd up for a driven row.
        "pmd is not running — r restarts it"
    } else if drive == Drive::Starting {
        // AUTOPILOT IS ALREADY ON and pmd is between launching and nudging — the window after `m`, `r`,
        // and Enter-on-a-paused-row. "Press m" would point at the dial they just turned.
        "pmd is starting the agent"
    } else {
        // Names the key that is actually BOUND; the anti-drift test over `BINDINGS` holds it — this
        // line has already shipped a lie twice as the autopilot dial moved between keys.
        "agent not running — m switches autopilot"
    })
}

const COLLAPSE_BLANK_RUN_AT: usize = 8;

fn flush_blank_run<'a>(output: &mut Vec<Line<'a>>, blanks: &mut Vec<Line<'a>>) {
    if blanks.len() < COLLAPSE_BLANK_RUN_AT {
        output.append(blanks);
        return;
    }
    let mut run = std::mem::take(blanks).into_iter();
    if let Some(first) = run.next() {
        output.push(first);
        output.push(Line::styled(
            "...",
            Style::default().add_modifier(Modifier::DIM),
        ));
        if let Some(last) = run.last() {
            output.push(last);
        }
    }
}

fn compact_blank_runs<'a>(lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    let mut output = Vec::with_capacity(lines.len());
    let mut blanks = Vec::new();
    for line in lines {
        if agent_manager::ansi::line_is_blank(&line) {
            blanks.push(line);
        } else {
            flush_blank_run(&mut output, &mut blanks);
            output.push(line);
        }
    }
    flush_blank_run(&mut output, &mut blanks);
    output
}

/// An agent's "terminal default colour" becomes THE THEME's: `ansi::styled_lines` yields
/// `Color::Reset` for `SGR 0`/`39`/`49` and `None` for an unset span, both of which land as the
/// terminal's own pair — white transcript text on a light theme. Chosen colours are untouched.
fn theme_default_ink(lines: &mut [Line<'_>]) {
    for line in lines {
        for span in &mut line.spans {
            if span.style.fg.is_none_or(|fg| fg == Color::Reset) {
                span.style.fg = Some(attention::text());
            }
            if span.style.bg == Some(Color::Reset) {
                span.style.bg = None;
            }
        }
    }
}

/// A WINDOW onto a tmux pane capture, as STYLED lines: the `want` rows ending `back` lines above the
/// tail, plus how many remain above (the max scroll, for clamping). `back == 0` is the tail.
///
/// Trailing blanks are dropped and oversized interior blank runs are compacted to their boundary
/// rows plus a dim `...`: Claude's alternate screen anchors content top and chrome bottom, so a tall
/// pane can otherwise put hundreds of empty rows between the answer and the prompt.
pub(crate) fn pane_window(
    capture: &str,
    want: usize,
    back: usize,
    wrap: Option<usize>,
) -> (Vec<Line<'_>>, usize) {
    let mut lines = agent_manager::ansi::styled_lines(capture);
    theme_default_ink(&mut lines);
    // WRAP BEFORE THE WINDOW, or `want` would count source rows while the screen counts wrapped
    // ones and the tail would overflow its region. Only a pane this dashboard cannot resize asks
    // for it — see `reflow_line_cols`.
    if let Some(budget) = wrap.filter(|b| *b > 1) {
        lines = lines
            .into_iter()
            .flat_map(|l| reflow_line_cols(l, budget))
            .collect();
    }
    while lines.last().is_some_and(agent_manager::ansi::line_is_blank) {
        lines.pop();
    }
    let lines = compact_blank_runs(lines);
    let max = lines.len().saturating_sub(want);
    let start = max.saturating_sub(back.min(max));
    let end = (start + want).min(lines.len());
    (lines[start..end].to_vec(), max)
}

/// Columns the transcript keeps clear on EACH SIDE: the two-space gutter every log source prepends,
/// mirrored on the right — the agent is told the TEXT width, so both margins are real.
const PREVIEW_GUTTER: usize = 2;

/// The columns a transcript row has for TEXT, inside a preview pane of INNER width `inner_w`.
/// ONE function because two callers must not disagree: the rows are fitted to it, and the AGENT'S
/// OWN TERMINAL is resized to it.
pub(crate) fn preview_text_cols(inner_w: u16) -> u16 {
    inner_w.saturating_sub(u16::try_from(PREVIEW_GUTTER * 2).unwrap_or(u16::MAX))
}

/// `line` cut to at most `budget` columns, each span keeping its own style, with a dim `…` where
/// something was dropped.
///
/// A BACKSTOP: a detached pane is already sized to the budget, but a pane a human is attached to
/// cannot be resized (their client owns the size), so a 200-column row arrives for a 70-column
/// region. Span-aware so only the span straddling the budget is rebuilt; the rest still borrow.
fn clamp_line_cols(mut line: Line<'_>, budget: usize) -> Line<'_> {
    let mut used = 0usize;
    let mut keep = 0usize;
    let mut cut: Option<Span<'_>> = None;
    for span in &line.spans {
        let w = text_cols(&span.content);
        if used + w <= budget {
            used += w;
            keep += 1;
            continue;
        }
        let room = budget.saturating_sub(used);
        if room > 1 {
            cut = Some(Span::styled(truncate(&span.content, room), span.style));
        }
        break;
    }
    if keep == line.spans.len() {
        return line;
    }
    line.spans.truncate(keep);
    if let Some(span) = cut {
        line.spans.push(span);
    }
    line
}

/// The `Log` section's rows: its rule, then the last `tail_h` rows of whichever source
/// [`preview_log_source`] picked. `tail_h` is measured from the region the layout actually
/// granted, so the caller passes it in rather than this deciding how much room it has.
pub(crate) fn preview_log_lines<'a>(
    log_src: &'a PreviewLog,
    loop_entry: Option<&(ProjectPaths, String, String)>,
    inner_w: u16,
    tail_h: usize,
    back: usize,
    wrap: bool,
    with_rule: bool,
) -> (Vec<Line<'a>>, usize) {
    let dim = Style::default().add_modifier(Modifier::DIM);
    // How many transcript lines sit ABOVE the window — 0 for every source that is not a live pane,
    // because those are short and there is nothing to scroll past.
    let mut max = 0usize;
    // THE RULE IS DROPPED WHEN IT WOULD LABEL NOTHING. A one-row region spent its only row on the
    // word `preview` and left the transcript none, so the pane announced a section it could not
    // show — measured at 80x24 on a long list, and again at 80x14 with a tall head even after the
    // floor below was raised. No floor can promise content at EVERY height and head shape, so the
    // row goes to the content and the label is what yields.
    let mut log: Vec<Line> = if with_rule {
        vec![section_line("preview", inner_w)]
    } else {
        Vec::new()
    };
    match log_src {
        // ONE arm for both live panes: the rendering is identical and only the TITLE differs. A second
        // copy of this loop is where a future colour or gutter fix lands in one pane and not the other.
        PreviewLog::Pane(text) | PreviewLog::Chat(text) => {
            let text_w = usize::from(preview_text_cols(inner_w));
            let (tail, m) = pane_window(text, tail_h, back, wrap.then_some(text_w));
            max = m;
            if tail.is_empty() {
                log.push(Line::styled("  —", dim));
            } else {
                for l in tail {
                    // Clamp before the gutter goes on, so an unfittable row (a human is attached) lands
                    // inside the same two margins as one that could. The gutter is its OWN unstyled
                    // span, so the agent's spans are never restyled — they still borrow the capture.
                    let mut l = clamp_line_cols(l, text_w);
                    l.spans.insert(0, Span::raw("  "));
                    log.push(l);
                }
            }
        }
        // ONE arm for every event stream: only WHERE THE LINES COME FROM differs, and a missing log
        // is a dim dash however it was missing.
        PreviewLog::Step(_) | PreviewLog::Job | PreviewLog::RemoteJob(_) => {
            let rendered = match log_src {
                // ALREADY RENDERED, BY THE HOST THAT OWNS IT. The far `--job-log` ran this same
                // `render_transcript_tail`, so running it again here would parse rendered prose as
                // stream-json and draw nothing.
                PreviewLog::RemoteJob(text) => text.lines().map(str::to_string).collect(),
                _ => {
                    let raw = loop_entry
                        .map(|(p, ..)| {
                            let file = match log_src {
                                PreviewLog::Step(seq) => p.step_log(*seq),
                                _ => p.job_log(),
                            };
                            std::fs::read_to_string(file).unwrap_or_default()
                        })
                        .unwrap_or_default();
                    // `tail_h.max(1)`: nothing above the window is drawn (this arm ignores `back`
                    // and leaves `max` at 0), but a zero-row window must still tell an EMPTY log
                    // from a transcript it has no room for — only the first draws the dash.
                    agent_manager::stream_json::render_transcript_tail(&raw, tail_h.max(1))
                }
            };
            if rendered.is_empty() {
                log.push(Line::styled("  —", dim));
            } else {
                let start = rendered.len().saturating_sub(tail_h);
                let text_w = usize::from(preview_text_cols(inner_w));
                for l in &rendered[start..] {
                    log.push(Line::raw(format!("  {}", truncate(l, text_w))));
                }
            }
        }
        PreviewLog::Empty(why) => log.push(Line::styled(format!("  —  {why}"), dim)),
    }
    (log, max)
}

/// The highest wake `<seq>` under `steps_dir`, from `<n>.log` / `<n>.result.json`. `None` if the
/// directory is missing or holds no such file.
pub(crate) fn latest_step_seq(steps_dir: &Path) -> Option<u64> {
    let mut max: Option<u64> = None;
    for entry in std::fs::read_dir(steps_dir).ok()?.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let seq = name
            .strip_suffix(".log")
            .or_else(|| name.strip_suffix(".result.json"))
            .and_then(|stem| stem.parse::<u64>().ok());
        if let Some(n) = seq {
            max = Some(max.map_or(n, |m| m.max(n)));
        }
    }
    max
}

/// `line` WRAPPED to `budget` columns: as many whole lines as it takes, each span keeping its own
/// style, and nothing dropped.
///
/// For a pane this dashboard CANNOT RESIZE. A local pane is fitted to the budget, so its rows
/// already fit and [`clamp_line_cols`] is only a backstop; another machine's window belongs to
/// that machine's dashboard, which re-fits it to its OWN preview — so truncating was losing the
/// right-hand side of every row and cutting Claude's box-drawing mid-glyph, which is what a human
/// saw as weird characters. Measured against a real 184-column pane in a 95-column preview.
fn reflow_line_cols(line: Line<'_>, budget: usize) -> Vec<Line<'_>> {
    if text_cols_of(&line) <= budget {
        return vec![line];
    }
    let mut out: Vec<Line> = Vec::new();
    let mut row: Vec<Span> = Vec::new();
    let mut used = 0usize;
    for span in line.spans {
        let mut rest = span.content;
        loop {
            let room = budget - used;
            if text_cols(&rest) <= room {
                if !rest.is_empty() {
                    used += text_cols(&rest);
                    row.push(Span::styled(rest, span.style));
                }
                break;
            }
            // Split ON A GRAPHEME BOUNDARY at the column budget, so no character is ever halved.
            let head = truncate_cols(&rest, room);
            let taken = head.len();
            if taken == 0 {
                // A single grapheme wider than the room left: end this row and let the next one
                // take it, rather than looping forever on a zero-width split.
                out.push(Line::from(std::mem::take(&mut row)));
                used = 0;
                continue;
            }
            // The TAIL is owned rather than re-borrowed. Matching on the `Cow` to keep a borrowed
            // tail borrowed left an arm no caller could reach — `styled_lines` always borrows the
            // capture — and `truncate_cols` already allocates the head, so this adds no new class
            // of cost. Only the wrap path pays it, and only for a pane this dashboard cannot
            // resize.
            let tail = rest[taken..].to_string();
            row.push(Span::styled(head, span.style));
            rest = std::borrow::Cow::Owned(tail);
            out.push(Line::from(std::mem::take(&mut row)));
            used = 0;
        }
    }
    if !row.is_empty() {
        out.push(Line::from(row));
    }
    out
}

/// A line's printable width.
fn text_cols_of(line: &Line<'_>) -> usize {
    line.spans.iter().map(|s| text_cols(&s.content)).sum()
}

/// The longest prefix of `s` that fits `budget` columns, cut on a grapheme boundary. Returns the
/// prefix itself, so the caller can take the remainder by its byte length.
fn truncate_cols(s: &str, budget: usize) -> String {
    use unicode_segmentation::UnicodeSegmentation;

    let mut used = 0usize;
    let mut end = 0usize;
    for g in s.graphemes(true) {
        let w = text_cols(g);
        if used + w > budget {
            break;
        }
        used += w;
        end += g.len();
    }
    s[..end].to_string()
}
