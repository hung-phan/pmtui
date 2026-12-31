//! What the dashboard is doing right now: the [`UiMode`] state machine every key
//! handler and the renderer switch on, plus the two small values its arms carry —
//! what a confirm is about, and a queued external-editor brief edit.

use crate::*;

/// WHICH per-session model the [`UiMode::ModelPicker`] is choosing — the two callers of the one
/// reusable list. The DECIDER (config.json's `decider_engine`/`decider_model`) walks Engine→Model;
/// the WORKER (registry.json's `worker_model`) picks Model only, because a worker's engine is fixed
/// at create time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PickTarget {
    Decider,
    Worker,
}

/// Which STAGE of the two-stage pick the list is showing. The decider starts at `Engine` and
/// advances to `Model`; the worker opens straight on `Model`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PickStage {
    Engine,
    Model,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AuditTab {
    Turns,
    Decisions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoardColumn {
    NeedsYou,
    Working,
    Autopilot,
    Pending,
    Paused,
}

impl BoardColumn {
    /// LEFT TO RIGHT IS MOST WANTED FIRST, the same priority the session rail reads by. The lanes
    /// used to start with `PAUSED`, so the first thing the eye met was the dormant sessions and the
    /// one asking for a human was second — seen on a real fleet of nine paused rows and one needy.
    /// `docs/SPEC.md` scoped "shows what needs attention first" to the SESSION view and said
    /// nothing about these, which is how the two came apart.
    ///
    /// WHAT THIS BUYS IS THE OPENING FRAME, NOT A GUARANTEE. `sticky_window_start` windows on the
    /// SELECTED lane, so a narrow board pages in BOTH directions and one `l` can scroll `NEEDS YOU`
    /// off screen — `board_viewport.rs`'s own tests pin that. The board OPENS on this order because
    /// the selection starts at index 0; do not write "the lanes that want a human survive a narrow
    /// terminal" anywhere, which the first draft of this did in four places.
    pub(crate) const ALL: [Self; 5] = [
        Self::NeedsYou,
        Self::Working,
        Self::Autopilot,
        Self::Pending,
        Self::Paused,
    ];

    pub(crate) fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|c| *c == self)
            .unwrap_or(Self::ALL.len())
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Paused => "PAUSED",
            Self::NeedsYou => "NEEDS YOU",
            Self::Pending => "PENDING",
            Self::Autopilot => "AUTOPILOT",
            Self::Working => "WORKING",
        }
    }
}

/// One immutable quick-switch result captured when `/` opens. The id is the stable
/// selection key; the root is display/search context only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SwitchItem {
    pub(crate) id: String,
    pub(crate) label: String,
    /// WHICH MACHINE. Part of the commit key with `id`, because an id is unique within ONE registry
    /// and a remote row brings its own — matching the id alone switched to the FIRST row of that
    /// name, which on a collision is the local one. See `docs/decisions.md`.
    pub(crate) host: Option<String>,
    pub(crate) root: String,
}

impl AuditTab {
    pub(crate) fn other(self) -> Self {
        match self {
            Self::Turns => Self::Decisions,
            Self::Decisions => Self::Turns,
        }
    }
}

/// WHICH host field is open. The index is into `Settings::hosts`, resolved again on submit
/// because the list can be edited while a field is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HostEdit {
    /// Add a host that is not there yet.
    New,
    /// Replace host `n`'s ssh target.
    Target(usize),
    /// Set host `n`'s label — what its section header shows instead of the target.
    Label(usize),
}

#[derive(Debug)]
pub(crate) enum UiMode {
    Normal,
    /// Derived fleet board over the same managed sessions. No board state is
    /// persisted; cards move when their real runtime projection changes.
    Board,
    /// The dashboard's own preferences — a VIEW, reached by `0`, not an overlay.
    ///
    /// Numbered `0` so the two views a human works in keep `1` and `2`.
    ///
    /// `cursor` indexes [`crate::settings::SettingKind::ALL`]; `open` is `Some(option index)` while
    /// that row's dropdown is down. Exactly one of the two moves at a time, so `j` is never ambiguous.
    Settings {
        cursor: usize,
        open: Option<usize>,
    },
    /// THE DECISION MOMENT: answer the selected session's open stop.
    ///
    /// The whole question and every option wrap in a scrolling body; a cursor moves with ↑↓ and
    /// Enter on an empty field sends the highlighted option. Typing overrides the highlighted option
    /// with free text, because "none of these — do X instead" must stay reachable.
    Answering {
        input: Field,
        /// Which option the cursor is on. Sent by Enter when `input` is empty. Clamped at
        /// use, never trusted: the stop can be replaced under the overlay by a refresh, and a
        /// stale index must not index past a shorter option list.
        choice: usize,
        /// First visible row of the scrolling middle region (question + options). `usize::MAX`
        /// temporarily requests cursor-follow after ↑/↓ option navigation; the renderer publishes
        /// the concrete top row before wheel/Page scrolling resumes. Header and input stay pinned.
        scroll: usize,
    },
    Creating(CreateForm),
    /// Edit human display metadata while retaining the stable runtime id.
    Renaming {
        /// WHICH MACHINE, captured when the prompt opens. `submit_rename` used to decide
        /// local-vs-remote from the LIVE selection, and `refresh` runs while the field is open and
        /// CLAMPS the selection onto a neighbour when the kept row leaves the listing — the local
        /// namesake sorts immediately before it. The write then landed on this machine. The same
        /// capture-then-act shape `Confirming` carries a host for. See `docs/decisions.md`.
        host: Option<String>,
        id: String,
        current: Option<String>,
        input: Field,
    },
    /// The configured remote hosts, as a list: add, change a target, set a label, remove.
    ///
    /// A LIST, not a form. The surface exists because a write-only field was not enough — there
    /// was no way to see what was configured, fix a typo or drop a host short of editing
    /// `pmtui.json` by hand. Each edit is still ONE one-line field, so no form had to be earned.
    Hosts {
        cursor: usize,
    },
    /// One host field: a new target, a replacement target, or a label. [`HostEdit`] says which,
    /// so one mode and one renderer serve all three.
    EditingHost {
        input: Field,
        edit: HostEdit,
    },
    /// The create form named a directory that does not exist, and this asks whether to CREATE it.
    /// `submit_create` rejects a missing path (canonicalize fails), which is what catches a typo —
    /// so the choice is offered rather than a hard no. Cancelling returns to the form intact.
    ConfirmCreateDir {
        /// The create form as it stood at submit — kept so cancelling loses nothing and confirm
        /// has every field it needs to finish.
        form: CreateForm,
        /// The (trimmed) directory the human typed that does not exist — shown in the prompt and
        /// `create_dir_all`'d on confirm.
        dir: String,
    },
    /// INLINE goal editing for the selected session (`g`): a [`Composer`] over the dashboard, for
    /// the edit that does not justify suspending the TUI for an external editor. `^X^E` still opens
    /// `$EDITOR`, escalating to exactly the same [`BriefEdit`] path, seeded with the buffer.
    ///
    /// Saving routes through [`apply_goal_edit`], the ONE `brief.md` write path (atomic
    /// — see its doc comment for why that is load-bearing), and an empty/whitespace-only
    /// save keeps the previous goal, like the editor path's empty buffer.
    EditingGoal {
        id: String,
        /// WHICH MACHINE'S SESSION, captured at open like every other prompt's host.
        ///
        /// `None` is this one. For a remote row `brief` below is meaningless — that file is on the
        /// far host — and the save DELEGATES `--goal` instead of writing. The host is carried in
        /// the MODE rather than re-read at submit for the reason every prompt carries it: `refresh`
        /// runs on every idle tick and clamps the selection onto a neighbour, and the local
        /// namesake sorts immediately before the remote row.
        host: Option<String>,
        /// The `brief.md` this edit lands on — resolved ONCE at open (via
        /// [`App::selected_brief`], the same resolution `g` uses), so a selection change
        /// or a registry rewrite while the overlay is up cannot re-target the write.
        ///
        /// MEANINGLESS WHEN `host` IS SET: that file is on the other machine, which resolves its
        /// own, so the remote path leaves this empty and never reads it.
        brief: PathBuf,
        /// The goal as it stood on disk when the overlay opened. Read ONCE here, never
        /// per frame: the render path deliberately does no file I/O (same rule as the
        /// cached daemon probe). It SEEDS `input`, and it is what "did this session already
        /// have a goal?" asks on the autopilot path.
        current: String,
        /// The goal being edited, SEEDED FROM `current` at open.
        input: Composer,
        /// Set when this field was opened BY `m` on its way into Autopilot, in which case
        /// saving also turns autopilot on and cancelling leaves it off.
        ///
        /// It ALWAYS asks, seeded from whatever is on disk — not a validation gate that fires only
        /// when the goal is missing.
        then_autopilot: bool,
    },
    /// INLINE directive editing for the selected session (`i`): a [`Composer`] over
    /// the dashboard, the RESTRICTIVE counterpart to [`UiMode::EditingGoal`]. Where the goal
    /// (`brief.md`) says what the session is FOR, the directive (`directive.md`) is a standing
    /// human rule the decider may ONLY ever forbid by — read fresh at each consult and fenced
    /// as trusted-but-restrictive (see `ProjectPaths::directive`).
    ///
    /// Mirrors the goal field's mechanism exactly — the same `ratatui-textarea` buffer, `^X^E`
    /// escalation to the SAME `$EDITOR` path (via [`DirectiveEditReq`]), Enter saves through
    /// the atomic [`apply_directive_edit`], and an empty/whitespace-only save KEEPS the current
    /// directive (the anti-wipe guard). The one addition is `^X^R` = RESCIND: rescinding must
    /// be a DELIBERATE, explicit action, so it is a distinct chord, never a side effect of saving
    /// an emptied buffer (which would make rescinding ambiguous with "I just cleared the text").
    EditingDirective {
        id: String,
        /// `Some` for a row on another machine: `directive` is then unused, and the save is
        /// delegated through `--directive`.
        host: Option<String>,
        /// The `directive.md` this edit lands on — resolved ONCE at open (via
        /// [`App::selected_directive`]), so a selection change or a registry rewrite while the
        /// overlay is up cannot re-target the write.
        directive: PathBuf,
        /// The directive being edited, SEEDED FROM `current` at open — multi-line and all, like
        /// the goal field.
        input: Composer,
    },
    /// EDIT THE CADENCE (`c`) — how often pmd nudges this session.
    ///
    /// A typed field rather than the create form's 60-second `←/→` stepper: 5 minutes to an hour
    /// is one keystroke here and 55 presses there.
    ///
    /// It accepts what a human would write — `600`, `10m`, `1h30m` — through
    /// [`parse_cadence`], and clamps to the SAME `job_engine::CADENCE_{MIN,MAX}_S` the
    /// agent's own proposals are clamped to, so the two routes to this dial cannot disagree
    /// about what is sane.
    EditingCadence {
        /// WHICH MACHINE — same reason as [`UiMode::Renaming`]. On the fall-through
        /// `apply_cadence_edit` also wrote `control.json` under an EMPTY root, materialising a
        /// stray `./.project-state/` in pmtui's working directory.
        host: Option<String>,
        id: String,
        /// The registry entry's root, resolved ONCE at open, so a selection change or a
        /// registry rewrite while the overlay is up cannot re-target the write.
        root: PathBuf,
        /// Set when this field was opened on the way INTO Autopilot, because the session had no
        /// cadence recorded. Saving then turns autopilot on; cancelling leaves it off.
        ///
        /// The prompts CHAIN: goal, then cadence, then the flip.
        then_autopilot: bool,
        /// The EFFECTIVE cadence when the overlay opened, in seconds — read from the
        /// ledger, falling back to the harness default, so the field shows what pmd is
        /// really doing rather than what the registry once asked for. Read ONCE here: the
        /// render path does no file I/O.
        current: u64,
        /// What has been typed. Empty save keeps the current value, like the goal field.
        input: Field,
    },
    /// The `3 Scheduler` view.
    Schedule,
    /// SEND ONE MESSAGE to the row's already-running agent (`s`), without taking over the terminal.
    /// Enter sends, Esc cancels.
    ///
    /// The typed text SURVIVES a refusal. `submit_send` leaves this mode only on a
    /// delivered send, because a message that evaporates with a one-line status is the
    /// same "it said nothing and nothing happened" failure as a dead key — and here the
    /// human may have composed kilobytes in an editor.
    Sending {
        /// Resolved ONCE when the field opens (registry lookup + session name), so a
        /// selection change while the overlay is up cannot re-target the send.
        target: SendTarget,
        /// A [`crate::Composer`], not a [`Field`]: a message is prose, so this one surface carries a
        /// real multi-line editor with the terminal's own bindings. See that module for why.
        input: Composer,
    },
    /// Search and select one of the existing managed sessions (`/`). The item list is
    /// a snapshot of the dashboard order at open time, while commit resolves the chosen
    /// id against the latest refreshed rows so a background reorder cannot select the
    /// wrong session.
    Switching {
        query: Field,
        cursor: usize,
        items: Vec<SwitchItem>,
    },
    /// Confirming an action that ENDS a live agent — removal (`d`) or restart (`r`).
    /// Idle rows are removed instantly, so this only ever gates a running agent.
    Confirming {
        /// WHICH MACHINE the confirmed row is on. `confirm_target` knew it and this dropped it, so
        /// the action re-derived it from the id ALONE and found the local namesake — see
        /// `docs/decisions.md`. `SendTarget` carries a host for exactly this reason.
        host: Option<String>,
        id: String,
        session: String,
        /// THE ROW INSTANCE THE CONFIRMATION WAS OPENED AGAINST — captured here, never re-read when
        /// the human answers, because the whole window this guards is the one between `d` and `y`.
        /// `None` for a row no migration has stamped, and for a far host that publishes none.
        /// → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
        instance: Option<String>,
        what: Confirmable,
    },
    /// Full-screen, readable, auto-following view of the SELECTED agent-loop row's
    /// live wake: re-reads `paths.step_log(latest_seq)` each render tick and renders it
    /// via `stream_json::render_transcript`. `scroll` = lines scrolled UP from the tail
    /// (0 = follow the bottom). Read-only; Esc/q returns to Normal.
    WakeView {
        id: String,
        paths: ProjectPaths,
        scroll: usize,
    },
    /// The `?` key reference: every binding in [`BINDINGS`], drawn as an overlay
    /// over the dashboard. It exists because the keybar is now ADAPTIVE — a narrow
    /// pane drops chips, and this is the safety net that keeps them discoverable.
    /// `scroll` = rows scrolled DOWN from the top (the table can outgrow a short
    /// pane). Reached from Normal mode only, so closing it always means Normal.
    Help {
        scroll: usize,
    },
    /// The per-session audit (`v`): a full-screen, read-only view with Turns and Decisions tabs.
    /// Decisions preserves the existing structured decider audit. Turns shows pmd-owned heartbeat
    /// inputs correlated to accepted worker reports plus meaningful held events. One session only;
    /// Esc/q returns. `scroll` belongs to the active tab and `other_scroll` preserves the inactive
    /// tab's position across Tab switches. `since` is the prior per-session review watermark.
    Decisions {
        tab: AuditTab,
        scroll: usize,
        other_scroll: usize,
        since: Option<Epoch>,
        id: String,
        /// The machine whose session this is, captured when the overlay OPENED. `None` is this
        /// one. The mode carries it for the same reason `Confirming` does: `refresh` runs on every
        /// idle tick and clamps the selection, and the local namesake sorts immediately before the
        /// remote row — so an overlay that looked the row up again could redraw another machine's
        /// audit under this title.
        host: Option<String>,
    },
    /// Pick engine and/or model for a session's DECIDER (config.json) or WORKER (registry.json).
    /// Reusable two-stage list: the decider walks Engine→Model; the worker picks Model only (its
    /// engine is create-time). Writes only the pmtui-owned file, never the ledger.
    ///
    /// Opened by [`App::begin_model_pick`] (the Decider path refuses on a non-autopilot row, naming
    /// `m`), stepped by [`App::advance_model_pick`]/[`App::back_or_cancel_model_pick`], and committed
    /// by [`App::commit_model_pick`]. The catalog for `engine` is filled into `App::model_catalog` at
    /// open, so the render path can read it without discovery I/O.
    ModelPicker {
        /// WHICH file this pick writes — DECIDER (config.json) or WORKER (registry.json).
        target: PickTarget,
        /// The session PINNED at open, so a background refresh cannot swap the target under the
        /// overlay. Used for the write and the title.
        id: String,
        /// Which stage the list is on — `Engine` (decider only) or `Model`.
        stage: PickStage,
        /// The engine whose model catalog the `Model` stage lists. On the decider's `Engine` stage
        /// it is the engine on disk (drawn `●`); once advanced it is the engine just chosen; for the
        /// worker it is the create-time engine, fixed.
        engine: Engine,
        /// Which row the cursor is on. On `Engine` it indexes [`Engine::ALL`]; on `Model` it indexes
        /// `[(default), catalog…]` (0 = the `(default)`/`None` row). Clamped at use.
        cursor: usize,
        /// The model VALUE on disk for this target (config.json's `decider_model` / registry.json's
        /// `worker_model`), captured at open and carried across the Engine→Model advance. The `Model`
        /// stage draws the `●` "current" marker against THIS — independent of the cursor — so moving
        /// `▸` never loses the "which model is set now" signal. `None` = `(default)` is current.
        stored_model: Option<String>,
    },
}

/// What the confirm overlay is about to do. Both arms end a running agent, which is why
/// they share one gate rather than each inventing a prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Confirmable {
    /// `d` — drop the session from the registry and kill its tmux.
    Remove,
    /// `r` — stop pmd, end the agent's pane, start pmd again.
    Restart,
    /// `a` — cherry-pick a finished job's commit onto this project's own checkout. Confirmed because it
    /// is the one action here that writes to the files a human is working in.
    Apply,
}

/// A request to compose a session brief in the user's external editor. Handled by
/// `run()` because — like the chat launchers — it must suspend the TUI (leave raw
/// mode / the alternate screen), hand the tty to a child process, then restore. Set
/// by the create form's Ctrl+E handler on the Goal field, by the same key on the Scheduler
/// form's Task row, or by `g` on a Normal-mode row (which edits that session's LIVE goal).
pub(crate) struct BriefEdit {
    /// The goal text used to seed the editor buffer — the create form's current goal,
    /// or the selected session's `brief.md` as it stands on disk.
    pub(crate) goal: String,
    /// Where the saved text lands.
    pub(crate) target: BriefEditTarget,
}

/// Where an [`BriefEdit`]'s saved text is applied.
pub(crate) enum BriefEditTarget {
    /// The create form's Goal field — nothing is written to disk (the session does
    /// not exist yet; `submit_create` seeds `brief.md`).
    CreateForm,
    /// The Scheduler form's Task row. Nothing is written either: the form stays open over the
    /// handoff, so `Enter` still saves through `submit_schedule` with the owner and the `--op-id`
    /// the form was opened with.
    ScheduleForm,
    /// A LIVE session's on-disk `brief.md`. `JobScheduler::nudge` re-reads that file
    /// on every heartbeat, so replacing it re-aims the agent from the next nudge on;
    /// nothing else is touched (emphatically NOT `state.json` — pmtui never writes
    /// the ledger).
    Session {
        id: String,
        brief: PathBuf,
        /// Carried from [`UiMode::EditingGoal::then_autopilot`]: this edit was `^E` out of the
        /// goal prompt `m` opens, so the drain turns autopilot on once the editor has saved.
        ///
        /// The flag has to travel with the request rather than staying in `UiMode`, because the
        /// editor takes over the terminal and the mode is back to `Normal` by the time it
        /// returns — without this, escalating to `$EDITOR` would quietly abandon the flip the
        /// human was in the middle of.
        then_autopilot: bool,
    },
    /// A session on ANOTHER machine. Nothing is written here: the drain puts the edited text back
    /// into the goal field and runs [`App::submit_goal_edit`], which delegates `--goal` (and the
    /// dial, after `m`) exactly as `Enter` would.
    RemoteSession {
        id: String,
        host: String,
        current: String,
        then_autopilot: bool,
    },
}

/// A request to compose a session's DIRECTIVE in the user's external editor — the directive
/// twin of [`BriefEdit`], drained by `run()` because (exactly like a brief edit) it must
/// suspend the TUI, hand the tty to `$EDITOR`, then restore. Set by `Ctrl+E` inside the inline
/// directive field ([`App::escalate_directive_edit`]).
///
/// Simpler than [`BriefEdit`]: there is only ONE target — a live session's `directive.md` — so
/// no target enum, and no `then_autopilot` (setting a directive never flips the autonomy dial).
pub(crate) struct DirectiveEditReq {
    pub(crate) id: String,
    /// `Some` for a remote row: the edit returns to the field, whose submit delegates it.
    pub(crate) host: Option<String>,
    /// Where the saved text lands (resolved once at open, via [`App::selected_directive`]).
    pub(crate) directive: PathBuf,
    /// The seed the editor buffer opens on — the directive as it stands on disk, or what was
    /// typed into the inline field before `Ctrl+E`.
    pub(crate) current: String,
}

/// Which pane the MOUSE POINTER is over, for wheel hit-testing ([`crate::PaneRects::hit`]).
///
/// There is no focused pane: the keyboard moves the session selection, panes scroll by wheel only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pane {
    /// The SESSIONS list — a wheel notch there moves the selection by a row.
    Sessions,
    /// The session detail transcript — a wheel notch scrolls it.
    Detail,
}
