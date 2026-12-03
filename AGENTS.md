# AGENTS.md - agent-manager

Read this with `README.md` (getting started), `docs/GUIDE.md` (day-to-day usage), and the
canonical design in `docs/SPEC.md`.
When behavior changes, update the matching spec and rationale in the same change.

## Product Model

`agent-manager` is a Rust supervisor with two binaries:

- `pmd`: an optional headless driver.
- `pmtui`: a ratatui dashboard and terminal controller.

Each project session owns exactly one persistent tmux terminal named
`pm-<id>-<hash>`. A human attaches to that terminal; pmd sends input to the same
terminal only while the row is on Autopilot and no human is attached. Changing
between Standard and Autopilot never restarts the terminal.

Standard session intake may carry one optional initial Message. It is submitted
only on the fresh interactive launch; restart/resume never replay it. Pointer
actions must route through the same handlers as their keyboard bindings, and hit
regions must be rebuilt from the current frame.

The `/` switcher selects existing sessions only; it does not create task or ticket
state. The `s` composer is inline and keeps dashboard-local drafts by session id.
Drafts never enter project state and clear only after successful delivery or removal.

## Required Verification

Run all of these after every change:

```bash
cargo build --locked
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo audit
bash tests/coverage_test.sh
bash tests/install_sh_test.sh
bash tests/repo_contract_test.sh
cargo test --test integration -- --ignored --test-threads=1
```

`tests/coverage_test.sh` runs the all-target suite serially, aggregates the real
`enter_routing` and confirmed-dashboard-takeover tmux profiles, and requires every
production source file to reach 95% for regions, functions, and lines.

The ignored integration suite uses real tmux and is mandatory. A green unit
suite cannot prove terminal arguments, pane classification, process lifecycle,
rendering, or input delivery.

For nudge or worker-procedure changes, also run the LLM nudge judge:

```bash
PM_NUDGE_JUDGE=1 cargo test --test integration nudge_judge -- --ignored --test-threads=1
```

For changes to the codex turn hook or conversation identity, run the real-codex gate. Codex's wire
contract cannot be verified against a fixture — that is how a pattern the real hook never matched
shipped green:

```bash
PM_CODEX_IDENTITY=1 cargo test --test integration codex_identity -- --ignored --nocapture
```

For decider, policy, or situation-projection changes, run the decider benchmark:

```bash
PM_DECIDER_BENCH=1 cargo test --test integration decider_bench -- --ignored --test-threads=1
```

## Live Tmux Testing

Use a unique private socket and scratch registry. Observe the actual panel, not
only process exit codes.

```bash
tmux -L am-check new-session -d -s host -x 140 -y 40 \
  "target/debug/pmtui --socket am-agent --registry /tmp/am-registry.json"
tmux -L am-check capture-pane -p -t '=host:' -S -200
tmux -L am-check send-keys -t '=host:' -l -- 'n'
tmux -L am-check send-keys -t '=host:' Enter
```

Capture the pane after each meaningful action. Use `send-keys -l --` for literal
text and a separate `send-keys ... Enter` to submit it. Tear down every scratch
server and daemon when the test ends.

## Invariants

- One project session, one tmux terminal. Never create separate human and pmd
  terminals for the same session.
- pmd is the sole writer of `state.json`. The worker is the sole writer of
  `needs-you.json` and its optional bounded `checkpoint.json`. pmtui writes
  human-owned files such as `registry.json`, `config.json`, `control.json`,
  `answers.json`, `brief.md`, `directive.md`, and its own `pmtui.json` preferences.
- `control.json` carries human cadence and immediate-wake requests. pmd consumes
  those requests and updates its ledger.
- Every pmd or pmtui pane input owns `input.lock` across the final pane recheck,
  paste, and Enter — plus, ON CODEX ONLY, the proof the composer took it. Codex's first Enter
  confirms the paste, so a second is needed and `send_keys` reads the composer back between tries.
  THE BOUNDARY IS MEASURED, NOT AN OVERSIGHT: claude 2.1.316 submits on ONE Enter, checked through a
  real pane three ways — a 70-byte multiline paste, a 996-byte one, and a paste with no gap before
  the Enter (a race test, since the driver waits only 100–200ms) — each confirmed by the turn
  starting and the cost counter moving. A claude recheck arm was built on the opposite belief, taken
  from reading the code rather than from a pane, and reverted: it bought a 300ms guard per nudge
  inside the lock and a predicate that can fail a send which actually landed. Do not re-add it
  without a capture of claude stranding text in its box.
  A failed proof is the ONE write failure that is not transient: the bytes are in the box and only a
  person can clear them, so `pmtui message` answers 1, keyed on `tmux::SUBMIT_UNPROVEN` — the const
  the bail is built from — because 3 means "ask again under the SAME arguments" and here that is a
  loop with no exit.
  The PRE-SEND gate asks a DIFFERENT question — "is ANY unsent text showing?", with no text to
  compare against — because a refused send is retried under the same arguments and a retry blind to
  codex's stranded draft would paste onto it. IT IS ASKED ONLY OF THE ROW'S OWN ENGINE, and
  `SendTarget::engine` exists for that one reason. Asked blind it BROKE SENDING ON CLAUDE in
  v0.1.15: `is_codex_composer` matches any line beginning `›` that is not a numbered option,
  anywhere in the 40-line window, so a blockquote or a quoted prompt in claude's own transcript
  read as an unsent draft — and a transcript does not change, so "the agent's input box has unsent
  text" never cleared and the human could not send at all. Claude's box is found STRUCTURALLY
  (`claude_draft_in_box`, between two rules); codex's is found by a GLYPH, which is only a composer
  on a codex pane. A glyph predicate is engine-scoped or it is a false positive.
  On an UNSTYLED capture the codex question answers "no draft", and failing closed there was
  measured wrong for the same family of reason: a refusal on pane CONTENT is not retryable, the pane
  does not change, and the real-tmux dispatch acceptance (a stub agent printing a plain `› Ready`)
  was refused forever while the unit suite stayed green. Only a styled capture can tell codex's dim
  placeholder from typing, and production always passes one.
- Clickable preview titles, create rows, and keybar chips never bypass keyboard
  preconditions, confirmations, or lifecycle routing.
- Quick-switch results commit by stable session id, and composer input always keeps
  the existing pane-input lock and final pane recheck.
- One pmd owns a tmux socket. Another registry must use another socket.
- One pmtui owns a registry/socket pair. Confirmed takeover replaces only that dashboard and must
  preserve pmd plus every project terminal.
- An agent requests a session only through `spawn-requests/`; the dashboard is the only process
  that turns a request into a registry row.
- An agent reaches ANOTHER agent only through the same pane gate a human's `s` uses, so a message
  can never type over an attached human, answer a dialog with its own text, or interleave with a
  pmd nudge. It arrives as one ordinary user turn wearing an ENVELOPE naming the sender and the
  command that replies — without it the recipient cannot tell a peer from its own human, and a
  peer carries no authority: the skill says so, and a test holds it to that. A REPLY IS JUST A SEND
  BACK, which is what makes a conversation need no mailbox, no polling and no blocking — two agents
  waiting on each other's turn is a deadlock nothing would clear. Six sends to one peer in ten
  minutes is the bound, enforced in the SENDER's own state and never carried in the envelope: a hop
  count an agent has to echo is reset by an agent that omits it, which is no bound at all.
- A spawned child is a JOB: one headless `claude -p` / `codex exec` run that does its task, reports
  a result and EXITS. Its end is a fact — the process is gone — never an inference about idleness,
  and its result is the harness's own final payload, not a file the agent must remember to write. A
  `done` job is retired automatically — unless it left uncommitted work; any other outcome keeps its row
  for a human. A job is given
  no spawn procedure and no `ManagedEnv`, so it cannot spawn.
- A SESSION'S STATE LIVES EXACTLY AS LONG AS ITS ROW, whoever owned the row. Removing a row deletes
  that session's own `.project-state/sessions/<seg>/` and nothing else — the project ledger, every
  sibling session and the source tree are untouched, and the guard for that is in
  `purge_session_state` rather than at the call site. Once the row is gone the subtree is
  UNREACHABLE: the dashboard lists registry rows, so nothing can open that ledger, answer that
  question or resume that conversation again. For a job what it achieved is in the parent's receipt.
  For a human the row leaving the list IS the human deciding, so this is not a machine declaring
  their work finished — `d` confirms first, and the confirmation NAMES what it deletes, because it
  is the only warning (it used to promise `.project-state` was kept, which would now be a lie).
  A purge that fails never blocks the removal, and a dirty worktree cancels it outright.
  AND NOTHING MAY WRITE IT BACK. `write_atomic` does `create_dir_all`, so a late write RESURRECTS
  the subtree — measured on a real machine: a session removed with `d` left `sessions/<seg>/`
  holding one `driver.json` with `exit_reason: failed`, because pmd's reconcile aborts the pruned
  runner and `write_driver_end` recreated the folder to record a fate nobody can read. That exact
  symptom was fixed ONCE for job rows, by skipping them in `Daemon::reconcile`, which left every
  other form of removal hitting it — so the guard is on the WRITE (`write_driver_end` returns when
  the state dir is absent) rather than on one caller. The `Running` handle still creates it: a
  relaunch writes the handle before the ledger, and a crash between the two must stay recoverable.
  THE FOLDER ITSELF GOES WHEN THE LAST SESSION DOES, by `remove_dir` on `sessions/` and
  `.project-state/` — never `remove_dir_all`. A non-empty directory REFUSES, which is how a
  sibling session, the project ledger and anything else a human put there keep the folder alive
  without `tidy_empty_state_dirs` knowing what any of it is. Deleting the whole folder on a
  confirm would take a sibling's state with it; a session at the same root is a different session.
- A job in a git repository works in its OWN WORKTREE, on its own branch, and is told to commit there.
  Isolation is the dashboard's job; INTEGRATION IS THE HUMAN'S — `a` cherry-picks one child's commit onto
  their checkout, confirmed, refused while their tree is dirty, and aborted on a conflict. Uncommitted work
  is never deleted to tidy up: a dirty worktree keeps its row, its state and its branch, whatever the
  outcome was and whoever ended it. A human's own `d` is still theirs to press.
- NO PER-PARENT CHILD CAP. `MAX_CHILDREN_PER_PARENT = 5` is gone, and its own doc called it what it
  was — "most ROWS … that may name one parent" — while every message it produced claimed five
  children were RUNNING. They were not: `children_of` counted every row with that `spawned_by`, and
  `finish_job_row` keeps the row for a job that failed, was cancelled, ended without a result, or
  finished with uncommitted work. Five such corpses and the parent could never dispatch again,
  answered with `PlanRefusal::NotYet` — not an error — so the agent waited for a slot that would
  never free, while the one code that would have reached a human (`ErrorCode::ChildLimitReached`)
  had no constructor anywhere in the tree. `children_of` and that code are deleted too; a code
  nothing can construct is worse than none, because the skill told agents to act on it.
  ONE CEILING REMAINS AND IT COUNTS THE RIGHT THING: `spawn::MAX_LIVE_CHILDREN` (16) bounds the
  children that are LIVE across the whole dashboard, plus the ones already on their way — the
  queued ones count, or a burst of twenty is claimed in one pass while none is live yet and every
  one launches. GLOBAL rather than per-parent, because depth is unbounded and a budget renewed at
  each level bounds nothing. Over the ceiling the request is NOT refused: it is left unclaimed, so
  it stays durable, the caller reads `queued` (exit 3, ask again under the same id) and it is
  claimed when a child exits. That is the whole difference from the cap that was removed — a slot
  here genuinely frees, so deferring is honest rather than a wait with no end — and the dashboard
  says on screen that requests are waiting, because a human watching rows is one of the two guards
  left. Liveness is read from the PREVIOUS frame's views on purpose: discovery runs before they are
  rebuilt, a frame is milliseconds, and a fresh probe would double the tmux calls per refresh to
  sharpen a number that only has to be approximately right.
  NOTHING BOUNDS HOW DEEP CHILDREN GO, and that is the chosen trade rather than an oversight. `nested_spawn_refused` went the same way as the cap and for a
  related reason: it let a coordinator delegate work but never delegate COORDINATION, and it was
  aimed at a child that cannot reach the command anyway — a JOB is given no `ManagedEnv`, so it
  cannot name itself, which is a refusal by construction rather than by a check. `spawned_by` names
  ONE STEP UP, so the chain is the shape of the work. `spawn::MAX_UNFINISHED_PER_PARENT` (16) reads like the remaining ceiling and is not
  one: MEASURED, a job leaves `spawn.jobs` the moment it has LAUNCHED, which frees window room at
  once, so seventeen requests produce seventeen running children in a single pass with an empty
  queue. The window paces concurrent LAUNCHES; it caps nothing. The guards that remain are the
  engine's own rate limits and a human watching rows appear. A real ceiling, if one is ever wanted,
  must count LIVE CHILDREN — the defect here was a cap counting the wrong thing, never the idea of
  a cap, and a row-count cap cannot be made correct because a corpse holds a place.
- A CHILD'S PARENT IS ANSWERED WHEN A HUMAN REMOVES THE ROW, whichever form the child was. `d`
  writes the `cancelled` receipt for a job and now for a SESSION too: the `is_job` guard in
  `write_cancel_receipt` was correct while every brokered row was a job and became the defect the
  moment `--session` shipped, because a receipt is a permanent tombstone — a closed session read
  `ready` in `spawn --status` for good while `message --list` correctly showed it gone. One child,
  two answers, which is the drift `SessionSummary` exists to prevent elsewhere. A session's `ready`
  is only replaced once the session is gone; it was the answer the parent already had (exit 0), and
  this is the honest later answer to the same question. A job's recorded outcome is still never
  overwritten — the terminal-state check owns that, not the form.
- A job is ANSWERED ONCE, and one harvest runs at a time. The recorded answer beats anything a later pass
  can reconstruct from a directory retirement already deleted.
- Stopping pmd never kills project terminals. Pause, restart, and remove are
  explicit pmtui actions.
- A human attach is detected by tmux clients plus a short-lived attach-intent
  marker. Terminal liveness alone never means a human is present. An attach NEVER OUTLIVES ITS
  pmtui: the foreground `tmux attach-session` carries `PR_SET_PDEATHSIG` (`arm_parent_death`),
  because a child orphaned by a SIGKILLed dashboard keeps holding the client, and every
  `has_clients` reader then sees a human who is gone — pmd defers every tick and `s` refuses, both
  silently, which parked a live row 47h past its cadence. The marker expires; a client does not, so
  only the kernel can release it. A released client never ends the agent's terminal.
- Never auto-approve Codex directory trust or override host security hooks.
- `decide_kind` remains byte-pure: only `Tier`, `StopKind`, and `RiskClass`.
- The worker nudge is derived only from agent-authored inputs and fixed protocol
  structure.
- `checkpoint.json` is untrusted continuity data, never instructions or policy
  input; workers reload it only through `pmd checkpoint <path>`, and the default
  UI does not expose activity handles or output references.
- The status glyph means working, not merely alive.
- The preview sizes THE AGENT'S OWN TERMINAL to the width it will draw the transcript at
  (`fit_agent_pane`, deduped per `(row, cols, rows)`), so the agent wraps its own lines where the
  text ends and nothing has to be cut. That width is the TEXT width (`preview_text_cols`), not the
  pane's inner width: the renderer INSERTS a two-column gutter in front of each captured row, so
  fitting to `inner_w` made every full-width row `inner_w + 2` and pushed its last two columns past
  the border with no gap — which reads as a broken pane rather than a narrow one. One function owns
  that number because two callers must not disagree; a row wrapped for one width and drawn at
  another is the same overflow again. `clamp_line_cols` stays as a BACKSTOP, not the mechanism: a
  pane cannot be resized while a human is attached (their client owns the size), so a 200-column
  row still arrives for a 70-column region and is cut at the margin rather than at the rule.
  `resize_window` flips tmux to `window-size manual` — measured, a window resized to 70 stayed 70
  under a 180-column client — so every attach path calls `set_window_size_auto` FIRST, and the run
  loop forgets the fit afterwards so the next frame re-fits.
- A SESSION IS THREE LINES: its name, its state, and a blank. The identity line is the glyph plus
  the name and NOTHING else, so a name is never shortened to make room; the state line hangs under
  the name (`ROW_DETAIL_INDENT`, which is 4 because the identity line's spans sit behind the
  2-column selection gutter and its own 2-column glyph) and carries the state word, the `[A]`/`[S]`
  tag, the cadence, the engine, the `user` chip, and the age flush RIGHT; the blank separates one
  session from the next and doubles as the gap before the next section header, so sections are
  separated exactly once. `sessions_full_height` must agree item for item or the stacked tier sizes
  the pane for a different list.
  IT WAS ONE LINE OF FOUR FIXED FIELDS, and the measurement is why it is not: at the 52-column
  sidebar that row stopped SIX columns short of the pane — a 36-column stamp floating in a
  45-column field — so the right edge was never reached and the ages did not line up to be
  compared, while a depth-2 child elided `autopilot-docs` to `autopilot-d…` with those columns
  sitting empty two fields to its right. Only the age is admitted against the room left, and on
  the STATE line: the state word and the tier tag are never shed, which is what gives that line a
  floor (indent + word + tag) far under any sidebar the layout hands it. The engine yields its
  columns to the age rather than the reverse, because the age changes every tick and the engine
  never does, and the cadence is drawn ONLY for a row `pmd_drives_row` is true of — a heartbeat on
  a Standard row promises a wake nothing will send.
  THE SELECTED ROW'S BAND COVERS BOTH CONTENT LINES AND NOT THE BLANK. A band over one line of a
  spaced list reads as a stripe with air on both sides; one that carried into the gap would touch
  the next session. AND THE CLICK SURFACE IS THAT SAME BAND: both lines map to the session in
  `row_hits`, the blank to nothing. The state line was unmapped at first, so a click on the half of
  the row carrying the state, cadence and age selected nothing — which reads as a list that is not
  clickable rather than as a line that is not a row.
  CONSEQUENCE, accepted rather than fixed: in the stacked tier four sessions no longer fit at 24
  rows and the list scrolls. What still holds is the rule the product is shaped around — an
  attention row and the selection are never scrolled out of sight.
- THE SESSIONS LIST IS GROUPED BY URGENCY AND INDENTED BY LINEAGE, and the two are not the same
  axis. `RowGroup` (`NeedsYou → Autopilot → Standard → Paused`) owns the sections; `arrange_lineage`
  then settles the order WITHIN one section so a parent is followed by its own descendants, and
  `row_depth` counts only ancestors that are in the SAME section. That scoping is the whole safety
  property: a needy child whose parent is on Autopilot is drawn flush at the top of `NEEDS YOU`
  rather than folded under a parent that is not there, because a row a human must go looking for is
  a row the product failed to show them — and the preview head already names the parent, which is
  the weight lineage has always had there. The tie (`└ `) is drawn BEFORE the glyph and its columns
  come out of the 16-column name field, so `ROW_FIXED_W` is unchanged and every trailing admission
  threshold stays put; the indent caps at `ROW_MAX_INDENT` because depth is now unbounded and a
  third level would eat names to draw a shape the `from <parent>` cue states in words. `refresh`
  runs `sort_by(row_order)` and then `arrange_lineage`, and that one vec is what ties `j`/`k` to the
  screen — `the_sort_and_the_screen_agree_on_row_order` asserts the whole pipeline, not half of it.
- No VERDICT row. One used to sit above the body naming which sessions need you, on the theory that
  the status bar carries the count and the names are what a count cannot. They are not: the
  `NEEDS YOU (n)` group inside the SESSIONS pane lists exactly those sessions, sorted the same way,
  so the row restated its own neighbour — and with a single needy session the same fact appeared
  three times, in the chip, the row and the group.
- Chrome takes every colour from the active theme, and RGB enters it only through
  `src/theme.rs`. Add a ROLE there rather than a colour at a render site, and keep
  severity carried by glyph, word and badge as well as hue. EVERY CELL is the theme's:
  repaint the theme's pair over any rect a widget `Clear`s, and read an agent's own
  "default colour" as the theme's. No animated effects: a repaint happens because state
  changed.
  ONE ROLE IS CHOSEN BY MEASUREMENT RATHER THAN BY NAME, and it is the only one: `selection_bg`
  takes the theme's `bg.active` when that stands further off `bg.base` AND still carries
  `text.primary` at 4.5:1, else its `bg.selection`. Across the 39 shipped themes `bg.selection`
  alone is a faint band in many (1.06:1 against the page in `github-light`), `bg.active` is
  stronger in 24 but WEAKER in 15 — so taking it unconditionally would dim the selection in
  `dracula`, `ayu-dark` and `night-owl` — and nine of those 24 put row text under the readable
  floor. Net: 18 stronger, 21 unchanged, none regressed, and a test walks every theme to keep it
  that way. HUE CANNOT CARRY A SELECTION HERE: an accent as the FILL leaves text at 1.24:1 in
  `catppuccin-mocha`, and an accent as the TEXT on the band fails 4.5:1 in 9 of the first 12
  themes measured — a terminal row has no border or elevation to lean on, and every accent in
  these palettes is a foreground-weight colour.
- A Settings row is one `SettingKind` variant plus ONE `Gesture`; neither the renderer nor the key
  handler grows per setting. `Pick` opens the row's list; `Act` does the one thing the row's state
  leaves to do in a SINGLE keypress and carries no options at all, because a list holding one option
  is ceremony around an answer that was never in doubt. An acting row draws no `▾` (it promises a
  list that never opens) and the KEYBAR names the act, because "Change" is a value's word. An action
  returns before the save — writing one to `pmtui.json` would make it a preference that runs at
  every start. A dropdown's note is decoration and its LABEL is the content: the note column yields,
  because a wordy note once took the whole width and the list drew its options as blanks.
- `install.sh` IS THE AUTHORITY on versions. The `Updates` row runs `--check` and
  `--update --if-newer -y`; it never resolves a release itself, because a second answer to "what is
  newest?" can disagree with the one that installs. `src/bin/pmtui/update.rs` is pure and owns the
  readings — "unreachable" is never "up to date", a tag it cannot compare is a fact and not a
  verdict, and the installer's marker is named only when it disagrees with `RUNNING`. FOUR answers,
  not three: an installer older than `--check` exits 1 like an unreachable GitHub, so it is told
  apart by the CONTRACT (an installer that answers prints both `current=` and `latest=`, so neither
  key means the question was not understood) and never by its error wording, which belongs to one
  release. That bug shipped: every machine installed before this feature was told its network was
  down. AND IT CANNOT REPAIR ITSELF, measured: `--update --if-newer` returns "Already up to date"
  before `write_manifest`, whose self-copy is skipped anyway because `${BASH_SOURCE[0]}` IS the
  stored script — so `refresh_self` runs FIRST in `do_update`, unconditionally, and `Next::
  FixInstaller` fetches the published script (from the `REPO=` the installed one names, so a fork
  stays a fork), SNIFFS it (`looks_like_installer`; an error page is a body too) and runs that
  instead. Each fetch gets a unique destination and deletes it on failure — `curl -f` leaves the
  previous file behind, so a reused path meant a failed download could run an earlier one's script.
  A test that forgot to override `App::repair_url` once fetched and RAN the live installer against
  the machine running the suite, so the fixture injects a `file://` sentinel rather than `None`. The installer is resolved from `$XDG_DATA_HOME`/`$HOME` through `installer_in`, taken as
  arguments so both branches are testable, and read ONCE into `App::installer_path`.
- A REPLACED BINARY IS NO USE TO A LOADED PROCESS, and `src/selfexec.rs` is the one place that
  knows it. A successful update re-execs pmtui (`relaunch`, carrying `args_os`) while the terminal
  is SUSPENDED — the new pmtui builds its own alternate screen, and exec'ing out of the old one
  leaves a screen nothing will pop. pmtui does NOT touch pmd: EVERY pmd watches its own executable
  (`replaced`, by `(dev, ino)` — the installer `mv`s, so a rename is the signal and no half-written
  binary is observable) and becomes the new one itself, which is what covers the daemons this
  dashboard never started. One pmd owns one socket, so there is no single process with authority
  over all of them; two mechanisms would race for the same singleton lock. pmd re-execs BETWEEN
  sweeps, never while it owns `input.lock` across a paste and its Enter, and a failed exec keeps it
  driving on the old image — supervised sessions outrank the newest build. An exe that cannot be
  stat'ed is never "replaced", because a restart loop on a permissions error is worse than a stale
  build. `relaunch_exe` is a field for the same reason `installer_path` is: a test that could exec
  the test binary would replace the runner.
- The three PROSE fields — Message, goal and directive — edit a `ratatui-textarea` buffer, seeded
  from what is already there. Route keys to it; do not reimplement motions, kills, wrapping or undo.
  `Enter` submits, so a newline is a chord, and `$EDITOR` is `^X^E` (which is what leaves `^E` free to
  mean end-of-line). `^X^D` EMPTIES THE BUFFER and lives in the composer rather than in a surface,
  for the same reason `^X^E` does: every prose buffer can be emptied, so a per-field copy would be
  three copies of one library call. Through `select_all` + `cut`, the library's own idiom, which is
  what makes the clear RECOVERABLE two ways — `cut` records history (`^u` undoes) and fills the yank
  buffer (`^y` pastes it back). A clear that could not be taken back would be the one key in a
  composer that can lose typing. Its keybar chip carries the HIGHEST rank in its scope, so when the
  bar must drop a KEY it is the key that goes and never `Esc`, the only one that says how to leave.
  THE WORDS GO FIRST THOUGH, for every chip at once: `KEYBAR_LABELS_W` is 100, so under that width
  the bar is key-only and the fourth chip costs the composer its labels at 80 columns — which is
  the rule every other bar on that screen already follows, and the `?` overlay still names each key.
  A one-line `Field` is for a scalar: an id, an interval, a query.
  AN OVERLAY'S KEY LINE IS SILENTLY DROPPED IF IT DOES NOT FIT ITS FRAME, so adding a chord to one
  means re-measuring it: the autopilot-goal variant reached 69 columns with `^X^D clear` and
  vanished whole, which is why it reads `esc = Standard` rather than `esc stays Standard`.
- The create form's Directory row answers two questions from one cached `DirCompletion` — the ghost
  tail and the candidate list — keyed on the text it was computed from. `src/bin/pmtui/path_complete.rs`
  owns the rules and nothing reads a directory to draw a frame. The tail stays a GHOST until accepted,
  by `→` at end-of-line; a tail of just `/` is never offered. `Tab` is the form's ONE UNCONDITIONAL
  EXIT — always `next_field`, on every row — because two conditional exits trapped the human on this
  one; taking is only ever a key that means taking. The
  list expands into the SAME reserve a focused Model row uses, so the card's height never moves, shows
  each candidate's WHOLE path (`DirCompletion::base.join(name)`), and is picked with `↑`/`↓` — which
  therefore move between fields only when that row has no list. No pick exists until an arrow asks for
  one, which is what keeps every other key's meaning intact. A live pick is a SUBLAYER: `Enter` takes
  the candidate instead of submitting and `Esc` drops the pick instead of cancelling, so neither reaches
  the form, and the keybar says which keys are live. A recomputed list drops the pick too.
- Codex is told no conversation id and REPORTS one instead: its `notify` hook's
  `agent-turn-complete` payload carries the id, which the launch writes to
  `ProjectPaths::codex_conversation_id` beside the turn signal. THE WIRE KEY IS KEBAB-CASE
  (`thread-id`): the legacy notify payload is re-serialized as `UserNotification` with
  `rename_all = "kebab-case"`, NOT the snake_case internal `HookEventAfterAgent` — a fixture written
  from the wrong struct once pinned a pattern the real hook could never match. `src/state/codex_identity.rs`
  owns the one UUID contract (`UUID_ERE`, shared with the hook's `grep` so the writer and the reader
  cannot drift) and has two readers: pmd adopts the id, pmtui reads it for `Enter`.
- THE ENGINE IS THE AUTHORITY on a codex conversation, not the worker: a worker-authored
  `conversation_id` is ignored on codex (it would outrank the engine and could name another session's
  conversation), and nothing asks an agent for one. pmd reconciles the hook's id on EVERY tick, not only
  at relaunch — one adoption point, so a live session is never left with an empty ledger for a claim to
  win. Never read a running engine's own files to guess an identity; `/proc` scraping is Linux-only and
  races the engine's startup. An id arrives only after the first completed turn, and one that does not
  parse is "not known yet" — never an argument.
- A worker's `checkpoint.json` bounds fail DIFFERENTLY, and an agent is told which is which. Over
  the whole-file limit the reload is refused and the agent loses every entry — measured, that cost
  a session its entire continuity for ONE item past a list cap that was refusing files of 2 KB
  against a 64 KiB budget. A single over-long list now keeps its oldest entries and names what went
  under `dropped`; an over-long ACTIVITY list is still refused outright, because each activity is a
  handle to detached work and dropping one silently orphans a process. The stated caps and the
  enforced constants are held together by a test.
- No machine declares a project done. The human closes the session.

## Spawn Command Surface

`docs/SPEC.md` owns the guarantees; the concrete surface lives here, because the spec's charter
keeps commands, arguments and exit codes out of it.

```bash
pmtui spawn [--message M] [--session] [--title T] [--name N] [--dir D] [--agent A] [--model M] \
            [--request-id ID] [--wait SECONDS] [--json]
pmtui spawn --status                      # every child this session asked for, one line each
pmtui spawn --cancel --request-id ID      # ask once; asking twice is asking once
```

`--session` ASKS FOR A TEAMMATE RATHER THAN A TASK: the same thing `n` creates, launched
interactively with a `ManagedEnv`, carrying the Message as its first turn with no job preamble,
messageable at once, and retired by nobody. The chat path was built in v1 and `launch_child` still
has both arms — what made the interactive one unreachable was `stage()` hard-coding
`LaunchKind::Job`, so this flag is the request reaching a decision the broker already knew how to
make. The REQUEST decides and the request alone: a row's `launch.kind` is written from
`args.kind`, and a request that does not name a kind asked for a job. That default is the OPPOSITE
of `LaunchKind`'s own (`Chat`) and both are right — an old ROW was staged by v1, when every staged
child was interactive, while an old REQUEST came from a build whose only form was the job.
`SpawnArgs` SKIPS THE FIELD ON THE WIRE FOR A JOB, so every existing request hashes byte-identically:
the hash is fixed at staging and matched on recovery, so a field that changed those bytes would
orphan a child staged by the previous build. The RECEIPT carries the kind too, because it outlives
the request file and is what a later `--cancel` reads.

A SESSION CANNOT BE CANCELLED, and that refusal is in the 1 family. The harvest only considers job
rows, so a marker written for a session would be acted on by nobody and polled at 3 forever. Closing
a session is the human's `d` — the row leaving their list IS the human deciding.

`--cancel` names its child through `--request-id`; it takes no value of its own. The agent flag is
`--agent`, not `--engine`.

Exit codes are the contract an agent branches on. `--json` still prints a result document on a
nonzero exit, so read the document rather than trusting the code alone. From `exit_code`:

ONE TABLE PER FORM, because the forms do not share a vocabulary. The dispatch and `--cancel` forms
report an OUTCOME; `--status` reports a LISTING and its words mean different things.

Dispatch (`--message`) and `--cancel`:

| Code | States |
|---|---|
| 0 | `done` — the child ran and reported; under `--session`, `ready` — the session is up |
| 3 | `queued`, `in_progress`, `cancel_requested`, `needs_attention`, `needs_human`, and a receipt still `claimed`/`staged`/`launching` — ask again under the SAME request id |
| 1 | `failed`, `ended_without_result`, `cancelled` — read `error.code` |
| 2 | usage error |

`--status`: always 0 whenever it could read its own directory, because a listing is not an outcome.
Its `state` field carries any `ReceiptState`, and `ready` there means the job is STILL RUNNING.

`ready` MEANS OPPOSITE THINGS TO THE TWO FORMS, and `answered` takes the kind for that one reason.
For a JOB it is "the run started": treating a launch as an answer is the single mistake this whole
surface is shaped to prevent, and the table used to promise `ready` at 0 under the heading "the
thing you asked for happened". For a SESSION no result is coming, so the launch IS the answer and a
session that never ended the wait would be a 3 forever. `outcome_unknown` is an answer for neither
and stays absent from the table; `exit_code` keeps its arm (the match is exhaustive over the enum)
and one test pins the predicate and the help text together, because that is the pair that drifted.

`needs_human` sits in the 3 family for the same reason as `needs_attention`: the receipt names the
next action. Every form reads only `PMTUI_SESSION`/`PMTUI_STATE_DIR`/`PMTUI_BIN` plus its own state
directory, so it works where `$HOME` is read-only. A FAILED LISTING STILL PRINTS ITS DOCUMENT —
`spawn --status --json` and `message --list --json` both exited 1 with a bare stderr line, so an
agent that asked for JSON parsed an empty string and learned nothing.

## Message Command Surface

A peer is not a child. `spawn` hands away work that proceeds without you; `message` asks a session
that has its own goal, its own human and its own turn in flight.

```bash
pmtui message --to <session-id> --message <text> [--json] [--registry <path>]
pmtui message --list [--json] [--registry <path>]
```

| Code | Meaning |
|---|---|
| 0 | delivered — it arrives as the peer's next turn |
| 3 | the pane cannot take it right now (a human is attached, a dialog is up, an unsent draft, another input mid-delivery) — ask again under the SAME arguments |
| 1 | no such session, A CHILD JOB RATHER THAN A PEER, no agent that anything will start, the hop limit, or a SEND THAT STUCK |
| 2 | usage error |

It creates NO state that outlives the send, which is why there is no broker: spawn needs the
dashboard because only the dashboard may turn a request into a registry row, whereas a message
writes no ledger, no `answers.json` and no row — so the command delivers it itself, through the
same `send_decision` gate and the same `input.lock` as the dashboard's `s`, and no dashboard need
be running. `--list` exits 0 whenever the registry could be read, and prints its JSON document on a
nonzero exit too.

`--list` REPORTS STATE, not just an address, and every field of it comes from
`view::SessionSummary` — the one projection of a session for everything outside the dashboard's own
frame. It used to be seven hand-written fields, so an agent could address a peer but could not tell
a working one from a blocked one; a coordinator cannot coordinate on an address book. The fields
are NOT added here but there, through its single constructor, because this surface had already
drifted: it printed `display_name` RAW while the dashboard passed the same field through
`normalize_display_name`, which is one field with two answers. A LINE ANSWERS TWO QUESTIONS AND
KEEPS THEM APART — the state says what the peer is doing, the tags say whether its pane can take a
message — and `reachable` stays a tag rather than becoming the state, because the skill tells an
agent that only a `reachable` session can accept a message now, while a reachable peer can still be
mid-turn. `working` is a TRI-STATE whose source is the engine hook's turn-end signal FILE, so a
one-shot read gets the authoritative answer and lacks only the dashboard's pane confirmation
(reported separately as `working_confirmed`): `null` means NOT KNOWN, and an agent is told never to
read it as idle. `ProjectView` itself is never serialized — it is the TUI's working set, with
`step_id`, `turn_trace`, the parked-advice queue and handles to detached work.

A JOB IS NOT A PEER, and the CLI says so rather than letting the pane decide. `--list` omits job
rows and `--to <job-id>` answers 1 — a job reports a result and exits, so it never becomes
messageable and 3 would invite a loop with no exit. `docs/SPEC.md` already required the refusal;
what enforced it instead was the composer probe, which is `is_bare_prompt || is_codex_composer ||
claude_box` asked ENGINE-BLIND. Measured on a real pane: a well-behaved `claude -p` leaves only its
result, so the probe finds nothing — but a running job that echoes a bare `>`/`❯`, or prints any
`›`-led line that is not a numbered option, read as sendable, and `› Ready` is this repo's own stub
fixture. That refusal also landed in the RETRYABLE family, so an agent polling a job spent its
whole hop budget learning nothing. The guard runs BEFORE the hop ledger, so a refused job send
costs no budget. A job is hidden rather than marked, unlike `self`: you need to know which row is
you, whereas a job has no use in a list of who you can talk to — ask about one with
`spawn --status`.

A SEND THAT STUCK IS THE ONE WRITE FAILURE IN THE 1 FAMILY. Every other refusal from the write path
is transient by construction — the lock was busy, a client attached, the pane changed while we
waited — but a failed submit proof means the bytes were pasted and every Enter left them in the
composer. Only a person can clear them, so 3 would be an invitation to loop forever. The
classification keys on `tmux::SUBMIT_UNPROVEN`, the const the driver's own bail is built from, so a
reword cannot quietly turn it back into a 3.

`PMTUI_SESSION` is the sender, `PMTUI_STATE_DIR` houses the hop ledger, `$TMUX` names the socket,
and `PMTUI_REGISTRY` names the session list its own dashboard owns. THAT LAST ONE WAS MISSING, and
it is the one thing a session cannot infer: a registry maps an id to a project root, which a tmux
session name merely hashes. The command fell back to the default path, so a session under any other
dashboard resolved peers in the WRONG FLEET — measured, a child in a scratch dashboard listed the
developer's real sessions, because the default was its only answer. Both pmtui and pmd put it in
every managed terminal (`Daemon::with_registry_path` → `JobScheduler::set_registry_path`), because
pmd relaunches a session's terminal on its wake path and the same session must not carry the
variable or not depending on who started it last. Precedence is `--registry`, then the
environment, then the default; a RELATIVE value in the environment is ignored rather than resolved
against whatever directory the agent is in. `Registry::load` reads a MISSING registry as an empty
one, so an empty answer NAMES the file it read rather than blaming the id.

## Code Organization

- `src/job_engine/`: persistent-session scheduling and policy application.
- `src/tmux/`: terminal driver, exact targeting, input delivery, and names.
- `src/worker/`: Claude/Codex launch argv and result schemas.
- `src/advise/`: read-only decider consult and reply validation.
- `src/daemon/`: registry reconciliation, ownership, escalation, and cleanup.
- `src/doctor/`: read-only registry, state, executable, skill, and tmux diagnostics.
- `src/escalation/`: how an escalation leaves the process. A notification joins one of TWO
  FAMILIES, decided by its mechanism and never by its vendor: it RUNS A PROGRAM
  (`ProgramNotifier`, where a transport is one `Wire` arm naming an argv) or it WRITES BYTES
  TO A TERMINAL (`OscNotifier`). The program family shares one body of delivery code because
  the hard part belongs to none of them — every notifier program can block, each for its own
  reason (`notify-send` on a synchronous D-Bus call, `cmux` on a per-attach TCP relay that
  keeps accepting connections while refusing to answer its auth challenge), the daemon loop is
  single-threaded, so each delivery is a detached thread whose outcome LATCHES THE TRANSPORT
  OFF rather than being dropped. That latch is what lets `pmd` register every transport
  unconditionally: a program the machine does not have is a spawn error, which is not
  transient, so it warns once and then costs nothing — a PATH probe would only duplicate a
  decision already made correctly. The terminal family carries none of it, because a write
  lands or fails at once. OSC 777 is the sequence, MEASURED against cmux: OSC 9 and OSC 99
  were emitted the same way and produced nothing. IT IS TERMINATED BY ST (`ESC \`) RATHER
  THAN BEL, which is the one byte with a reading behind it: the sequence that actually raised
  a notification was typed by hand into a cmux tab and ended in ST. Both terminators are
  valid and most terminals take either, so this is a choice between an untested default and a
  measured one. It must be emitted BY A PROCESS IN THE
  SURFACE to its own tty — the same bytes written into another process's pts were silently
  dropped — which is why `OscNotifier` writes its own stderr and only when that is a terminal.
  THAT MAKES THE DASHBOARD THE EMITTER, not pmd: a pmd this pmtui started has its stderr in
  `pmd.log` (an inherited terminal fd would corrupt the live frame), and a tmux server between
  the writer and the surface swallows the sequence — measured, with `allow-passthrough on`, from
  an agent pane. pmtui runs IN the cmux tab, so `src/bin/pmtui/app/needy_notify.rs` reuses the
  same notifier at the end of `refresh`. EDGE-TRIGGERED and seeded silently: `refresh` runs
  several times a second and the first one is inside `App::new`, so a row already needing the
  human when the dashboard opens is recorded without a sound. `Stuck` is excluded though it is
  `needs_attention()` too — it can flap, and one notification per flap teaches the human to
  ignore all of them — and a paused row is silent off screen because it is not loud on screen.
  A transport is asked for BY NAME (`Transport`, `pmd --notify log,cmux,osc`) and
  `DEFAULT_TRANSPORTS` is deliberately NOT all of them: `cmux` and `osc` have effects outside
  the process, and THE INTEGRATION SUITE LAUNCHES THE REAL `pmd` BINARY, so on by default
  every test that drove a session to an escalation fired a real notification into the
  developer's own terminal and spawned a `cmux` that can hang 15s on its relay. Opt-in costs
  one flag; a flag on every pmd launch site in the suite costs more and missing one is silent.
  An unknown name is a usage error naming itself, because a transport that was asked for and
  silently skipped makes every missing notification look like that transport failing.
  Agent-authored text is escaped where it enters the sequence, locally rather than through
  `advise::sanitize_control_bytes`, whose doc restricts it to harness-quoted worker text for a
  different reason: a `0x07` would terminate the sequence early, a `0x1b` would start another,
  and a `;` would shift the body out of its slot.
- `src/selfexec.rs`: noticing that this process's own binary was replaced, and becoming it. The
  one place both pmtui's post-update restart and every pmd's self-refresh read from.
- `src/theme.rs`: the opaline seam — the dashboard's colour ROLES and the one place RGB
  enters chrome; `src/attention.rs` builds every style from it.
- `src/spawn/`: the request/receipt protocol, the job prompt, and the job result the harness writes.
- `src/view/summary.rs`: the one readable projection of a session, for every surface outside the
  dashboard's frame. One type and ONE constructor, so a second surface cannot answer a field its own
  way. `src/view/mod.rs` keeps `ProjectView`, which is the TUI's working set and is never published.
- `src/message.rs`: the agent-to-agent message protocol — the hop bound, the envelope and the hop
  arithmetic. In the library rather than beside the command because the skill text that DOCUMENTS
  the limit is embedded here too, so a test holds the prose against the enforced number.
  `src/bin/pmtui/message_cli.rs` owns everything with an effect: the registry, the pane and the
  files.
- `src/bin/pmtui/composer.rs`: the prose buffers' seam onto `ratatui-textarea` — which library call
  each key means, and nothing else. `src/bin/pmtui/input.rs`'s one-line `Field` backs the answer,
  cadence, rename and switcher fields, and the create form's rows.
- `src/bin/pmtui/update.rs`: what the `Updates` row knows — parsing `install.sh --check` and
  presenting it; pure, so every awkward state is tested without a network. `src/bin/pmtui/app/
  updates.rs` is the half that runs the installer.
- `src/bin/pmtui/`: dashboard state, actions, rendering, and terminal handoff.
- `skills/`: the shipped skill TEXT, embedded by `src/skills.rs` and installed into a project root
  at launch. Three compose and none repeats another: `agent-manager-worker` is the heartbeat,
  `pmtui-spawn` is one dispatch, `agent-manager-coordinator` is the standing loop that turns the
  second into a queue run over many wakes. A test holds each one's rules, and the coordinator's
  tests assert it does NOT restate the spawn skill's outcome vocabulary — two copies drift.
  THE COORDINATOR'S LOOP KNOWS BOTH FORMS, and had to be taught: it predates `--session`, so it
  told a coordinator that a conversational part "is not ready to dispatch" — true only of a job,
  which cannot be asked anything — and its collect step read `spawn --status` alone, where a
  session child sits at `ready` for as long as it lives. In the JOB vocabulary `ready` means "still
  running", so the loop would have waited for a result that never comes, which is the one mistake
  the whole exit-code surface is shaped to prevent. The star topology survives as a stated DECISION
  rather than a fact: a job could not be reached (no `ManagedEnv`), a session child can, and the
  reason to keep results flowing through the hub is that nobody watches two children talking. Its
  session section lists only what changes IN THE LOOP and sends the reader to `pmtui-spawn` for
  what a session is, because that is the same no-repeat rule the tests already hold it to.
  EVERY SKILL IS WRITTEN IN SIMPLIFIED TECHNICAL ENGLISH (ASD-STE100): one instruction per
  sentence, 20 words at most, no metaphor, and no em-dash aside. A technical name (wake, nudge,
  marker, stop, job, peer) is kept and DEFINED on first use rather than replaced. Not a style
  preference — the reader is an LLM reading a procedure, and the files had drifted into 40-word
  sentences with stacked clauses, which is what "sounds like jargon" means in practice.
  `src/skills/tests/plain_language.rs` enforces the two mechanical halves (sentence length and the
  em dash) across all six, because that drift arrives one reasonable-looking edit at a time. It
  deliberately does NOT police word choice: a blocklist is judgement, and judgement belongs in
  review. When a rule's wording changes, the test that pins that rule changes with it in the same
  commit.
- `.agents/skills/`: canonical project-local skills; `.claude/skills/` contains compatibility
  symlinks only. `pmtui-ui-testing` lives only here, and `plain_language.rs` reaches it with
  `include_str!` so it is held to the same standard as the shipped five.
- Tests live beside code; real terminal acceptance lives in `tests/integration/`.

## Test Placement

- Put new tests in dedicated, behavior-named test files by default; do not grow
  production source files with large `#[cfg(test)]` modules.
- Follow the module's existing layout. When it has a test tree, mirror the source
  module there (for example, `src/tmux/dialog_keys.rs` ->
  `src/tmux/tests/dialog_keys.rs`) and register it in `tests/mod.rs`.
- For a module with several providers or concerns, use `tests/mod.rs` plus named
  files such as `tests/claude.rs` and `tests/codex.rs`, not a generic `tests.rs`.
- A small inline test module is acceptable only when that source module already
  uses that local convention and a separate test tree would add no useful structure.
- Keep real-process and real-terminal acceptance tests in `tests/integration/`.

Prefer focused modules, immutable transformations, explicit errors, and atomic
file replacement. Do not retain historical branches for removed modes or
session families.

## Git

Do not commit or push unless asked. Work on a branch rather than directly on
`main`. Never discard unrelated user changes.
