# AGENTS.md - agent-manager

How to develop `agent-manager`, and what will bite you. This is not a decision log.

## Documentation

| File | Owns |
|---|---|
| `README.md` | install and getting started |
| `docs/GUIDE.md` | day-to-day usage |
| `docs/SPEC.md` | the product's guarantees — the canonical design, present tense |
| `docs/decisions.md` | every decision, its evidence, and the alternatives rejected (append-only) |
| `docs/progress.md` | a journal: one entry per landed change, newest first (append-only) |
| `docs/review-backlog.md` | findings a review confirmed and nobody has fixed yet; tick and delete |
| `AGENTS.md` | how to develop this project and what will bite you |

- Rationale goes in `docs/decisions.md`. Not here, and not in long code comments.
- When behaviour changes: update `docs/SPEC.md`, append the decision to `docs/decisions.md`, and
  append an entry to `docs/progress.md` — all in the same change.
- A code comment says the WHY a reader at that line needs, in a line or two, and links to
  `docs/decisions.md` for the full rationale. No measurement narratives in source.
- Before you remove a guard, or re-add one that was removed, read its `docs/decisions.md` entry:
  several rules below exist because the obvious alternative was measured wrong, so changing one
  needs new evidence of the kind that entry names, not fresh reasoning from the code.
- `docs/superpowers/specs/` holds dated per-feature write-ups. Link them; do not restate them.

## Comments

Comments are a liability: every one is something a future edit has to keep true, and
a stale comment is worse than none. Write only what the code cannot show.

- **Do** record a non-obvious constraint, a deadlock or lock-ordering hazard, why an
  order matters, or a deliberate shortcut as `shortcut: <limit>, <when to upgrade>`.
- **Don't** restate what the next line does, narrate mechanics, or comment a name
  that already says it (`// DefaultTimeout is the default timeout`).
- Prefer one line. If explaining needs a paragraph, the code probably wants
  restructuring instead.

Same rule for documentation: add a line when it saves the next agent real time, not
to be thorough.

The measurement that justifies a rule goes in `docs/decisions.md`, not above the code.
Link it from the comment when a reader needs the evidence.

## Product Model

`agent-manager` is a Rust supervisor with two binaries:

- `pmd`: an optional headless driver.
- `pmtui`: a ratatui dashboard and terminal controller.

Each project session owns exactly one persistent tmux terminal named `pm-<id>-<hash>`. A human
attaches to that terminal; pmd sends input to the same terminal only while the row is on Autopilot
and no human is attached. Changing between Standard and Autopilot never restarts the terminal.

Standard session intake may carry one optional initial Message. It is submitted only on the fresh
interactive launch; restart/resume never replay it. Pointer actions must route through the same
handlers as their keyboard bindings, and hit regions must be rebuilt from the current frame.

The `/` switcher selects existing sessions only; it does not create task or ticket state. The `s`
composer is inline and keeps dashboard-local drafts by `(host, id)`. Drafts never enter project state
and clear only after successful delivery or removal.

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

`tests/coverage_test.sh` runs the all-target suite serially, aggregates the real `enter_routing`
and confirmed-dashboard-takeover tmux profiles, and requires every production source file to reach
95% for regions, functions, and lines.

ITS ABSOLUTE NUMBERS ARE CI'S, not a laptop's. Without `rustup`, `cargo-llvm-cov` reads the
profiles with whatever LLVM is installed rather than the one rustc wrote them with, and the region
counts disagree enough to fail the per-file block on files CI passes. A local run is still worth
having — with ONE tool on both sides it compares two trees exactly, which is how a coverage
regression gets attributed — but never read it as a verdict against the 95% bar.

The ignored integration suite uses real tmux and is mandatory. A green unit suite cannot prove
terminal arguments, pane classification, process lifecycle, rendering, or input delivery.

For nudge or worker-procedure changes, also run the LLM nudge judge:

```bash
PM_NUDGE_JUDGE=1 cargo test --test integration nudge_judge -- --ignored --test-threads=1
```

For changes to the codex turn hook or conversation identity, run the real-codex gate. Codex's wire
contract cannot be verified against a fixture:

```bash
PM_CODEX_IDENTITY=1 cargo test --test integration codex_identity -- --ignored --nocapture
```

For decider, policy, or situation-projection changes, run the decider benchmark:

```bash
PM_DECIDER_BENCH=1 cargo test --test integration decider_bench -- --ignored --test-threads=1
```

## Live Tmux Testing

Use a unique private socket and scratch registry. Observe the actual panel, not only process exit
codes.

```bash
tmux -L am-check new-session -d -s host -x 140 -y 40 \
  "target/debug/pmtui --socket am-agent --registry /tmp/am-registry.json"
tmux -L am-check capture-pane -p -t '=host:' -S -200
tmux -L am-check send-keys -t '=host:' -l -- 'n'
tmux -L am-check send-keys -t '=host:' Enter
```

Capture the pane after each meaningful action. Use `send-keys -l --` for literal text and a separate
`send-keys ... Enter` to submit it. Tear down every scratch server and daemon when the test ends.

## Invariants

What will bite you, as RULES. Each is one or two sentences and, where the reasoning matters, a
pointer: `→ docs/decisions.md, "<entry>"`. The evidence — what was measured, what was tried and
reverted, which bug it came from — lives THERE and not here; several of these bullets had grown to
a dozen lines of narrative, which is the drift this note exists to stop. If a rule needs a
paragraph to state, the paragraph belongs in `docs/decisions.md` and the rule belongs here.

### Ownership and writes

- One project session, one tmux terminal. Never create separate human and pmd terminals for one
  session.
- pmd is the sole writer of `state.json`. The worker is the sole writer of `needs-you.json` and its
  optional bounded `checkpoint.json`. pmtui writes the human-owned files: `registry.json`,
  `config.json`, `control.json`, `answers.json`, `brief.md`, `directive.md`, and its own
  `pmtui.json` preferences.
- `control.json` carries human cadence and immediate-wake requests. pmd consumes those requests and
  updates its ledger.
- Every registry mutation goes through `Registry::update`, which holds the `lease::write_lock_path`
  write lease (keyed by the protected file's path alone). A contended lock (`Ok(None)`) REFUSES the
  action; an unlockable path (`Err`) proceeds unlocked. Budget 100 × 20ms. Never hand-roll
  load → mutate → save: that is a lost update.
- "ONE pmtui" IS A DASHBOARD, NOT A PROCESS. A delegated verb runs a second pmtui on the owning
  host, so `answers.json` has two writers and takes the same lease (`state::try_append_answer`, and
  contention is the 3 family). `config.json` and `control.json` deliberately do NOT — three of
  config's writes span a human prompt, and both files' lost updates are visible on the next frame.
  See `docs/decisions.md` before leasing either.
- One pmd owns a tmux socket. Another registry must use another socket.
- One pmtui owns a registry/socket pair. Confirmed takeover replaces only that dashboard and must
  preserve pmd plus every project terminal.
- Prefer atomic file replacement; `write_atomic` does `create_dir_all`, so a late write can
  resurrect a purged directory.

### Pane input

- Every pmd or pmtui pane input owns `input.lock` across the final pane recheck, the paste and the
  Enter.
- ON CODEX ONLY: send a second Enter and read the composer back to prove submission. A failed proof
  is exit 1 (keyed on `tmux::SUBMIT_UNPROVEN`), never 3 — the bytes are in the box and only a person
  can clear them.
- The pre-send "is any unsent text showing?" gate is asked only of the row's own engine
  (`SendTarget::engine`). Claude's box is found structurally (`claude_draft_in_box`); codex's by a
  glyph, which is a composer only on a codex pane. A glyph predicate is engine-scoped or it is a
  false positive.
- Do not add a claude recheck arm. It was tried and reverted; re-adding needs a pane capture of
  claude stranding text in its box.
- Clickable preview titles, create rows, and keybar chips never bypass keyboard preconditions,
  confirmations, or lifecycle routing.
- Quick-switch results commit by stable session id, and composer input always keeps the existing
  pane-input lock and final pane recheck.

### Children and messaging

- An agent requests a session only through `spawn-requests/`; the dashboard is the only process that
  turns a request into a registry row.
- An agent reaches ANOTHER agent only through the same pane gate a human's `s` uses. The message
  arrives as one ordinary user turn wearing an ENVELOPE naming the sender and the command that
  replies; a peer carries no authority. Six sends to one peer in ten minutes is the bound, enforced
  in the SENDER's own state and never carried in the envelope.
- WITHIN ONE FLEET A REPLY IS JUST A SEND BACK — no mailbox, no polling, no blocking. ACROSS HOSTS
  IT CANNOT BE, and that is a fact about networks rather than a design choice: the side that can
  open the connection does all the work, and a laptop that reaches a devbox is often not reachable
  FROM it (measured on this pair — inbound 22 blocked, a `/dev/tcp` probe from the devbox answers
  nothing). So a cross-host reply is PULLED: the far side writes it to an outbox on its OWN host,
  and the sender's dashboard collects it on the poll it already runs and types it through the same
  pane gate. The costs are real and must stay stated — a cross-host reply arrives only while a
  dashboard runs, and `message` otherwise needs none. A reply is never addressed by `--to` on the
  far side (an unreachable `--to` must still FAIL LOUDLY, or a typo becomes an outbox entry nobody
  collects); it uses the token the envelope handed it. See `docs/decisions.md`.
- A spawned child is a JOB: one headless `claude -p` / `codex exec` run that does its task, reports
  a result and EXITS. Its end is the process being gone, never an inference about idleness, and its
  result is the harness's own final payload. A `done` job is retired automatically unless it left
  uncommitted work; any other outcome keeps its row for a human. A job gets no spawn procedure and
  no `ManagedEnv`, so it cannot spawn.
- A job in a git repository works in its OWN WORKTREE, on its own branch, and is told to commit
  there. Isolation is the dashboard's job; integration is the human's — `a` cherry-picks one child's
  commit onto their checkout, confirmed, refused while their tree is dirty, aborted on a conflict.
  Uncommitted work is never deleted to tidy up: a dirty worktree keeps its row, its state and its
  branch, whatever the outcome and whoever ended it.
- `spawn::MAX_LIVE_CHILDREN` (16) is the ONLY ceiling: live children plus queued ones, globally,
  read from the previous frame's views. Over it a request is left UNCLAIMED — durable, caller reads
  `queued` (exit 3), claimed when a child exits — and the dashboard says on screen that requests are
  waiting. `spawn::MAX_UNFINISHED_PER_PARENT` (16) only paces concurrent launches; it caps nothing.
  Nothing bounds how deep children go. Any future ceiling must count LIVE children, never rows.
- A job is ANSWERED ONCE, and one harvest runs at a time. The recorded answer beats anything a later
  pass can reconstruct.
- `d` writes the `cancelled` receipt for a job AND for a session. A job's recorded terminal outcome
  is never overwritten — the terminal-state check owns that, not the form.

### Lifecycle

- Stopping pmd never kills project terminals. Pause, restart, and remove are explicit pmtui actions.
- Removing a row purges only that session's `.project-state/sessions/<seg>/`. The guard lives in
  `purge_session_state`, not at the call site. `write_driver_end` returns when the state dir is
  absent so nothing resurrects it (the `Running` handle may still create it). Empty `sessions/` and
  `.project-state/` go by `remove_dir`, never `remove_dir_all`. `d` confirms first and NAMES what it
  deletes; a failed purge never blocks the removal, and a dirty worktree cancels it.
- A human attach is detected by tmux clients plus a short-lived attach-intent marker. Terminal
  liveness alone never means a human is present.
- The foreground `tmux attach-session` carries `arm_parent_death` (`PR_SET_PDEATHSIG`, linux only).
  `has_clients` asks tmux for `#{client_pid}` and counts only clients whose spawner is alive
  (`src/tmux/orphan_client.rs`). A stale client is LEFT ALONE, never detached, and every unknown (an
  unreadable ppid) counts as a human.
- WHETHER A REMOTE PANE EXISTS COMES FROM THAT HOST'S OWN TMUX, in a SECOND plain invocation
  (`panes_argv`) — never appended to the listing, and ONLY A ZERO EXIT IS AN ANSWER. Four places
  refuse to read silence as "every pane is dead": the exit-code test, `refresh`'s `is_none_or`
  (not known means PRESENT), `remote_view` seeding `session_live: true` rather than copying the
  wire's `live`, and `refresh` DISCARDING a set that matches none of that host's sessions.
  Only the FIRST of those four feeds `RemoteFleet::pane_gone`; the other three feed `session_live`,
  which `pane_gone` never reads — so do not reason from "a guard exists" to "the preview is safe".
  `HostSnapshot::panes` is replaced on every successful poll — but IS KEPT across a FAILED one
  (this note claimed otherwise until 2026-12-07; the field's own doc is the authority), and even a
  FRESH set predates every pane started since it was taken. So A PANE SET ALONE NEVER DECLARES
  ABSENCE: the reader supplies the caution, as `refresh` does with `is_none_or` and
  `pane_gone` does by taking whichever of its two sources is NEWER (not whichever KIND — see the
  next rule). The listing's own `live` is no longer always false over ssh (`run_list` falls back to
  `DEFAULT_SOCKET`), but it is still never read: `remote_view` seeds `session_live: true` and that
  seed is the guard.
  → `docs/decisions.md`, "the poll asks the far tmux which panes exist, in a second plain
  invocation".
- A PANE'S STATE HAS TWO CLOCKS AND THEY ARE NOT INTERCHANGEABLE. `PreviewSlot::at` is the RETRY
  clock and advances on EVERY capture, a failed one included, or an unreachable host is re-asked
  every frame. `answered_at` is when that host's tmux last SAID something. `pane_gone` must read
  `answered_at`: reading `at` let an ssh outage present stale text as a fresh "present" and outrank
  a pane set that did answer, which redrew a dead pane's transcript for the whole outage. For the
  same reason `Capture::Unreachable` changes NO answer — not `gone`, not `text` — and both
  `answered_at` and `fetched` are stamped when the command was SENT, not when it returned, so a set
  taken before a pane existed cannot outrank a capture that already saw it. `apply_capture` is
  split out of the fetch thread to make exactly this testable without ssh.
  → `docs/decisions.md`, "an absent pane outranks the capture that was kept for a failed read".
- THE PAIRING IS NAME-BASED and therefore skew-sensitive: `refresh` computes `tmux::session_name`
  locally against names the far tmux printed. Any change to `session_names.rs` is a fleet-wide false
  `offline` against a host that has not upgraded. The skew-proof form is the far host reporting its
  own name through `SessionSummary`'s one constructor, absent meaning not known.
- A ROW'S ONLY ADDRESS IS `RowKey = (host, id)`. An id is unique within ONE registry, and
  `row_order` sorts local first, so `find(|v| v.id == id)` answers with THIS machine's row every
  time — which made `d` purge the local namesake's state. A lookup by id alone in anything
  reachable from a SELECTION, a CLICK, a KEYBAR CHIP, an OVERLAY or a CACHE KEY is that bug
  (`position/find` both). Sweep for the pattern rather than trusting any list of sites.
  `App::decisions_seen` is the CACHE KEY instance: `v`'s "new since you last looked" watermark was
  keyed by id, so once `v` reached a remote row a look at the local `alpha` stamped the watermark
  the far `alpha` read, in both directions. It is keyed on `RowKey` now.
- A DELEGATED VERB'S ANSWER IS THREE-VALUED (`Delegation`): `Local` = do it here, `Sent` = the far
  host DID it, `Refused` = a remote row and nothing done. `Sent` REQUIRES EXIT 0 — exit 3 means the
  far lease was contended and nothing was written. Collapsing `Sent` with `Refused` DESTROYS
  HUMAN-TYPED PROSE: `remove_project`'s delegated branch discards the row's unsent draft, which is
  right after a removal and wrong after a refusal. `deliver_remote` states the rule in source.
  → `docs/decisions.md`, "a row is named by `(host, id)`".
- ID-ONLY LOOKUPS SURVIVE and each must say why it is safe: `app/create.rs`, `app/forking.rs`,
  `app/board.rs`. `render/decisions.rs` and `render/turns.rs` left this list when `v` learned to
  open on a far row: both now read `render::AuditSource`, which resolves `(host, id)`. The safe ones are safe because the row
  is LOCAL BY CONSTRUCTION, and they say `view.host.is_none() && view.id == id` rather than resting
  on local rows sorting first. `host_of` is gone — its last callers `g` and `i` refuse a remote
  row, so it could only answer `None`. Sweep; this list is a starting point, not a guarantee.
  → `docs/decisions.md`, "a row is named by `(host, id)`, never by its id alone".
- A PROMPT OR CONFIRMATION SEPARATES THE KEY'S CAPTURE FROM THE KEYPRESS, and `refresh` clamps the
  selection onto a neighbour in between — the local namesake sorts immediately before the remote
  one. So the MODE carries the host (`Confirming`, `Renaming`, `EditingCadence`; `SendTarget`
  always did) and the submit delegates on what the prompt captured. The overlay reads the host from
  the mode, never by looking it up again. `submit_answer` still reads the selection, taking id,
  host, stop and mode from ONE read SO THEY CANNOT DISAGREE. `refresh` runs on EVERY IDLE TICK,
  which is what makes the race certain rather than theoretical.
  → `docs/decisions.md`, "a row is named by `(host, id)`, never by its id alone".
- A QUEUED ACTION CARRIES ITS ROW. `pending_attach_loop` is `(id, session)`, `pending_fork` is
  `(RowKey, bool)`, and `pending_create_chat` carries its own `label`, because the run is a FRAME
  after the queue and `refresh` clamps the selection in between. There is no production
  `fork_selected`: reading the selection in the action is the bug, and the one left is
  `#[cfg(test)]`. For the attach specifically:
  re-deriving the row from the selection made an attach take a DIFFERENT session's `input.lock`
  and write its attach-intent marker while handing the terminal to the queued pane — so the pane
  the human was typing in was left unlocked for pmd.
- A REMOTE ROW'S WRITES BELONG TO ITS HOST. `n` aimed at a host (the create form's Host row,
  `CreateForm::HOST`, appended at index 9 but drawn first; it defaults to the selected row's
  machine and that row's far folder) DELEGATES `session --create` and never completes or `mkdir`s
  a far path on this disk. `p`, `d`, `R`, `m`, `c`, `s` (message AND answer),
  `r`, `f` and `g` are DELEGATED to that host's own `pmtui session`, and `Enter` on a paused remote
  row resumes it. `r`'s confirmation is LOCAL, and `f`'s view-level refusal runs locally first for
  either machine. `g` sends `--goal` and `m` INTO autopilot sends the goal and then the dial, in
  that order, from one prompt — delegating the dial alone armed a far session with no direction and
  left no way to give it one. The far goal is NOT read, so that composer opens EMPTY and says so.
  `v` IS DELEGATED TOO, as a READ: `pmtui session --audit` is the one verb on that surface that
  writes nothing, and the owning host answers it with `view::SessionAudit` — the ledger is on that
  machine, so the key could otherwise only refuse. Fetched ON THE KEYPRESS, never on the poll, and
  stashed in `App::remote_audit` KEYED ON `(host, id)`: an unkeyed stash draws one machine's
  decisions under another's title. `render::AuditSource` is the ONE resolver both tabs read, which
  is also what removed the two id-only lookups in `render/decisions.rs` and `render/turns.rs`.
  THREE verbs refuse instead and the refusal names the host: `i`, `e`, `w` —
  each resolves out of the LOCAL registry, so a namesake got ITS files written. Their chips are
  `Applies::LocalAutopilot`/`LocalAgentLoop`, because a chip for a key
  that can only refuse is a lie AND IS CLICKABLE. `^X^E` inside a far goal WORKS: the editor's
  text goes back INTO the field (`BriefEditTarget::RemoteSession`) and the field's submit
  delegates, so it never writes this machine's `brief.md`. A decision only the PANE can take refuses too,
  on `Stop::needs_attach`. THE PREVIEW IS GATED (`v.host.is_none()` in `render_preview`): it needs
  no keypress, so no gate in an action can catch it. The gate is `ProjectView::host`, read in the
  ACTION and never in the key handler, because every verb is reachable by key, pointer and keybar
  chip — a missed gate lets `Enter` LAUNCH A LOCAL session under the remote row's id. Every gate
  site has a test in `src/bin/pmtui/tests/remote_gates.rs`; add one there with the site.
  → `docs/decisions.md`, "the four local prompts refuse a remote row, and name the host".
- A PROMPT IS LOCAL, the write is delegated. `begin_send`, `begin_cadence_edit`, `begin_rename`,
  `begin_answer`, `begin_goal_edit`/`begin_autopilot_goal` (which skip `selected_brief` entirely
  for a remote row — it resolves `brief.md` out of THIS registry),
  and both CONFIRMATIONS (`begin_delete`, `begin_restart`, through `App::confirm_target`)
  must build their state WITHOUT the local registry or ledger for a remote row — neither is on
  this machine, so the shared path answers "gone from the list" and the delegating submit below
  never runs. FOUR bugs of exactly that shape have shipped — the last one left `d` unable to close
  a remote session at all; see `docs/decisions.md`.
- EVERY LOCAL GATE SITS BELOW THE REMOTE ARM. `plan_send` asks THIS machine's driver, so a remote
  target must return before it — and before the chat lock, which reads a root that is not this
  machine's. The far `pmtui session` runs the same `send_decision` under the far `input.lock`.
- AN ATTACH HANDS THE SIZE BACK FIRST, remote as well as local: `attach_argv` sets
  `window-size latest` before `attach-session`, because the far pmtui's preview fit left that
  window on `window-size manual`. Measured at 100x150 against a 160x45 client.
- A REMOTE CAPTURE PASSES `-e`, like `capture_tail_styled`, or the transcript renders flat. Its
  EXIT CODE is also the only honest answer to "is that pane there" (`RemoteFleet::pane_gone`:
  255/signal is an unreachable host, any other non-zero is the far tmux refusing). STILL NEVER read
  the listing's `live` for it: `remote_view` seeds `session_live: true` and ignores the wire's
  value, and that is the guard. (The wire's `live` was `false` for EVERY row until 2026-12-07,
  because the driver came from `$TMUX`, which `batch()`'s ssh never has. `run_list` now falls back
  to `DEFAULT_SOCKET`, so it is usually right — which is a reason to keep ignoring it rather than
  to start trusting it.)
- A FAR ROW'S `working` COMES FROM THE FAR SIDE'S OWN PANE, because nothing else can see it. A
  Standard row has no turn-end signal file at all, so the file read answers `null` for ever, and a
  dashboard on another machine has no pane to classify — a remote row could never go green while
  its agent executed. `run_list` classifies its own panes, and ONLY `Busy` is evidence of work: one
  capture cannot confirm idle (the dashboard needs two byte-stable ones), so an idle-looking pane
  stays `null` rather than becoming `false`. A pane that is GONE is `false`, which one read does
  settle. `--list` carries no `--socket`: an un-upgraded host would answer exit 2, which FREEZES
  that host's rows as `stale` rather than losing them (`fetch_document` errors and the poll keeps
  `slot.sessions`), and only EMPTIES them on a cold start that never listed successfully. The
  skew-free way to pass it is an `env PMTUI_SOCKET=` prefix, which an older build ignores — until
  then a host whose pmd owns a non-default socket still reads `working: null`. → `docs/decisions.md`, "a far row's working comes from the far side's pane".
- AND ONLY A PAUSED REMOTE ROW MAY BE TOLD TO PRESS Enter: on an enabled one Enter attaches.
- AN ABSENT PANE OUTRANKS THE KEPT CAPTURE. `render_preview`'s remote arm tests `gone` BEFORE the
  kept text, because the keeping is for a FAILED READ while an absent pane is an ANSWER — the other
  order drew a paused row's dead transcript under a `· live` title. It must stay an ARM
  (`_ if gone`), never a short-circuit above the `match`: the scrutinee is what starts the
  background fetch, so a row whose pane returns would stop re-fetching until a poll contradicted
  `gone`. `gone` is therefore
  load-bearing for what is DRAWN, so weakening any of the four "silence is not death" guards above
  now blanks LIVE previews. → `docs/decisions.md`, "an absent pane outranks the capture that was
  kept for a failed read".
- A DELEGATED PAUSE WRITES BOTH SWITCHES AND ENDS THE AGENT. `session_ops::pause` is the ONE
  implementation, shared by `p` and `--pause`; writing only `registry.enabled` reported "paused"
  over a far agent still running with autopilot armed. It is IDEMPOTENT, because `--pause` must be
  retry-safe: an already-disabled row still has its dial checked and its pane ended.
- AND A RESUME FLIPS THE SWITCH AND STARTS THE AGENT, for the mirror reason: `pause` KILLED it, so
  re-enabling alone leaves a session with nothing running, and on Standard nothing ever will.
  `session_ops::resume` is the ONE implementation, shared by `Enter` on a paused row and
  `--resume`, with `App::resume_session` FOLDED onto it. `ensure_daemon` SPAWNS a pmd, so it is
  gated on the row being DRIVEN — one started "for" a Standard row drives every other enabled
  project. `pmd_ready` comes from `DaemonEnsure::is_up()`, never the daemon lease, which answers
  "no pmd" about one just spawned. `Resumed::outcome` REFUSES when nothing will bring the agent
  back. IDEMPOTENT except that A LIVE AGENT IS LEFT ALONE: `start_undriven` cannot tell
  `AlreadyAlive` from a fresh start, so without that guard `seed_conversation_id` writes a minted
  uuid into `registry.json` for a conversation the agent never had. `Resumed::already_running` is
  that third state — `started: None` already means "pmd owns the launch".
  → `docs/decisions.md`, "resume flips the switch and starts the agent".
- THE VALUE GUARD TESTS `KNOWN_FLAGS`, never a leading dash. `--message`, `--rename`, `--answer`
  and `--goal` carry human prose, and a dash test refused anything a human began with one.
- A DELEGATED VERB CARRIES `--socket` as well as `--registry`. `session_argv` was the one form
  that dropped it, so a host on a non-default socket had `--message` probe the wrong tmux server
  and `--remove` terminate a pane there while purging the real session's state.
- EVERY ssh FORM SHARES ONE CONNECTION (`host::multiplex`: `ControlMaster=auto` +
  `ControlPersist`) — and the test that asserts it must loop over EVERY form, `update_argv`
  included: leaving one out let that claim pass its own test while being false. Measured 1.86s cold vs 0.10s over a held-open master, and every poll, preview
  fetch and delegated keypress pays it — which is why `POLL_INTERVAL` and `PREVIEW_TTL` are now
  about freshness rather than about what a handshake costs. An over-long `ControlPath` omits the
  options ENTIRELY rather than breaking the connection.
- A REMOTE PANE IS WRAPPED, NOT TRUNCATED (`reflow_line_cols`, chosen by `v.host.is_some()`). A
  local pane is fitted to `preview_text_cols`; another machine's window belongs to ITS dashboard,
  which re-fits it, so we cannot. Wrap BEFORE the window or `tail_h` counts source rows while the
  screen counts wrapped ones.
- AFTER A FOREGROUND CHILD, REPAINT AGAIN. `restore_tui` resets the modes pmtui does NOT own
  (`RESET_INHERITED_MODES`) and clears, but a child's last bytes can land on the fresh frame and
  ratatui rewrites only CHANGED cells, so the scribble would stay. `session::took_the_terminal`
  is armed by `with_terminal_handoff` itself — never by a caller, because a dozen sites hand the
  terminal over. `tests/integration/terminal_handoff.rs` fails on exactly this regression, with no
  remote host: run it before changing either the reset or the clear.
- `Stop::needs_attach` is DISPLAY-ONLY and the one field on that struct no file writer sets. It is
  filled from `OpenStop::requires_attach` — the ONE predicate for "only the pane can settle this",
  so the dashboard, the projection and the listing cannot drift into three answers.
- No machine declares a project done. The human closes the session.

### Trust boundaries

- Never auto-approve Codex directory trust or override host security hooks.
- `decide_kind` remains byte-pure: only `Tier`, `StopKind`, and `RiskClass`.
- The worker nudge is derived only from agent-authored inputs and fixed protocol structure.
- `checkpoint.json` is untrusted continuity data, never instructions or policy input. Workers reload
  it only through `pmd checkpoint <path>`, and the default UI does not expose activity handles or
  output references.
- `checkpoint.json` bounds fail DIFFERENTLY and the agent is told which: over the whole-file limit
  the reload is refused; a single over-long list keeps its oldest entries and names what went under
  `dropped`; an over-long ACTIVITY list is refused outright (dropping a handle orphans a process).
  A test holds the stated caps against the enforced constants.
- Escape agent-authored text where it enters an OSC sequence (`0x07`, `0x1b`, `;`), locally — not
  through `advise::sanitize_control_bytes`, which is for harness-quoted worker text.

### Codex identity

- Codex is told no conversation id and REPORTS one: the `notify` hook's `agent-turn-complete`
  payload carries it, and the launch writes it to `ProjectPaths::codex_conversation_id` beside the
  turn signal.
- THE WIRE KEY IS KEBAB-CASE (`thread-id`) — the payload is re-serialized as `UserNotification`
  with `rename_all = "kebab-case"`, NOT the snake_case internal `HookEventAfterAgent`.
- `src/state/codex_identity.rs` owns the one UUID contract (`UUID_ERE`, shared with the hook's
  `grep` so writer and reader cannot drift). pmd adopts the id; pmtui reads it for `Enter`.
- The ENGINE is the authority: a worker-authored `conversation_id` is ignored on codex, nothing asks
  an agent for one, and pmd reconciles the hook's id on EVERY tick, not only at relaunch. Never read
  a running engine's own files to guess an identity. An unparsable id is "not known yet".

### Rendering and keys

- The status glyph means working, not merely alive.
- Fit the agent's own pane to `preview_text_cols` (the TEXT width, NOT the pane's inner width — the
  renderer inserts a two-column gutter), deduped per `(row, cols, rows)`; one function owns that
  number. `clamp_line_cols` is a BACKSTOP only. Every attach path calls `set_window_size_auto`
  FIRST, because `resize_window` flips tmux to `window-size manual`; the run loop forgets the fit so
  the next frame re-fits.
- A SESSION IS THREE LINES. Identity = glyph + name only, never shortened. The state line is
  indented `ROW_DETAIL_INDENT` (4) and carries the state word, `[A]`/`[S]`/`[?]` (the third is a
  dial nobody wrote, and is never guessed — see `docs/decisions.md`), the
  `user` chip, the cadence, the engine and the age flush RIGHT; the state word and tier tag are
  never shed, the rest are admitted
  against the room left, the engine yields its columns to the age, and the cadence is
  drawn only when `pmd_drives_row` (a remote row gets it from the listing's `cadence_s`, never from
  THIS machine's default — that printed our heartbeat as theirs). The blank line
  separates sessions and doubles as the section gap, and `sessions_full_height` must agree item for
  item. The selection band and `row_hits` cover both content lines, not the blank.
- THE HOST CHIP IS A LADDER (`render::host_chip`): a configured label is left alone while it fits,
  then without `user@`, then its first dot component — EXCEPT an IPv4 literal, never shortened by
  component (`10.0.0.5` would become `10`) — then a TAIL-KEEPING `truncate_left`. Each caller passes its OWN column budget,
  never the pane's width. Below `HOST_CHIP_MIN` (8) the chip is EMPTY, because a stub that names no
  machine still spends the age's reserved column. `RemoteHost::display` stays the MATCH KEY and is
  never shortened: two targets can share a short name, and a collision routes a delegated verb to
  the wrong machine.
  → `docs/decisions.md`, "a row's host chip is a ladder, and an overlay truncates the id before it".
- AN OVERLAY THAT ACTS ON A SESSION NAMES ITS HOST, truncating the ID FIRST and appending the chip
  after (`render::overlay_title`) — the other order mangles the host for an ordinary id and drops
  it for a long one. Covered: both confirmations, cadence, rename, goal, directive, the composer
  band and shelf, the answer title, BOTH AUDIT TABS (whose host comes from the MODE, because the
  row can leave the listing while the overlay is open), and each `/` switcher result (where the
  IDENTITY yields first and the root second — the chip is reserved before both, because reserving
  it out of the root's budget alone let a long label and id clip it off the end). NOT the model picker: `e`/`w` refuse a remote row before it opens. A test must COUNT the
  chip — a bare `contains` passes with the fix reverted.
  → `docs/decisions.md`, "a row's host chip is a ladder, and an overlay truncates the id before it".
- THE SORT TIERS DESCRIBE ROOTS ONLY. `push_descendants` emits a root's children straight after it
  with no tier test, so a key places a row's ROOT and the subtree follows: a needy child of a PAUSED
  parent is drawn LAST in its machine, and a paused child of a live parent is drawn above running
  rows. Pinned by `a_paused_parent_drags_its_needy_child_to_the_bottom`. SETTLED, not a bug:
  ranking a
  parent by its subtree's most urgent member was offered and declined — "a child belongs with its
  parent, and the status bar still counts the needy one". Changing it needs evidence of a human
  actually missing a session.
- GROUPED BY MACHINE, ORDERED BY LAST ACTIVE, INDENTED BY LINEAGE. `row_group` is
  `v.host.as_deref()` and `row_groups` lists the sections present (this machine first, then each
  host by name); `row_order` is host, then NEEDS-ATTENTION, then ENABLED (a paused row sinks below
  the live ones; pause authority over a frozen question comes from key 1's own `enabled` conjunct,
  NOT from this key — `row_wants_you` here would be a duplicate of key 1), then
  `Reverse(last_activity)`, then
  label, then id — the host and activity keys fall out of the standard orderings, so `None` sorts
  local-first and a never-reported row sorts LAST.
- "AN ATTENTION ROW IS NEVER SCROLLED OUT OF SIGHT" WAS NEVER IMPLEMENTED, and is not promised.
  `ls.select` is the list's ONLY scroll control and ratatui scrolls to the SELECTION alone; the old
  urgency sections put a needy row at the top of the LIST, which is not the screen. Measured: eight
  sessions in the 15-row stacked tier with the selection below the needy row scrolls that row AND
  its header away. What IS held: `row_order`'s attention key puts it first inside its machine, its
  header counts it, and the status bar counts the fleet's at every width. Do not re-add that claim
  without a scroll authority that can satisfy it — and note a short viewport cannot hold two rows
  far apart, so it is unachievable in general.
- `arrange_lineage` settles order WITHIN one section and
  `row_depth` counts only ancestors in the SAME section. The tie (`└ `) is drawn BEFORE the glyph
  out of the 16-column name field, so `ROW_FIXED_W` and every trailing admission threshold are
  unchanged, and the indent caps at `ROW_MAX_INDENT`. `refresh` runs `sort_by(row_order)` then
  `arrange_lineage`; that one vec is what ties `j`/`k` to the screen.
- A PAUSED ROW WANTS NOTHING. `render::row_wants_you` (`enabled && posture.needs_attention()`) is
  the ONE predicate behind the header's count, `row_order`'s attention key and the loud glyph, and
  it agrees with `display::status_category`, which has always kept a paused row out of the status
  bar's needy chip. A frozen `needs you` posture otherwise lifts a paused row to the top of its
  machine and makes the header claim a number nobody can act on.
- No VERDICT row. The needy COUNT lives on each machine's section header and is UNSHEDDABLE —
  `group_header` sizes the `\u{b7} N need you` tail FIRST and the machine name takes what is left.
  That count is what replaced the retired `NEEDS YOU` section, whose ordering `docs/decisions.md`
  records as load-bearing for discoverability, so a change that drops it removes the only
  accounting of needy sessions in the list.
- A STATUS LINE NAMES A SESSION BY WHAT THE SCREEN SHOWS: `App::shown_name(host, id)` (the
  label, else the id), read BEFORE anything removes the row, with the host the action CAPTURED.
  Wording built where only the id is known — `session_ops`, a far host's `detail`, `send.rs`'s
  receipt — is renamed at the dashboard's boundary by `naming::lead_with_name`, so the CLI and its
  JSON keep the id. A "gone from the list" line keeps the id. A test asserts the label AND the
  ABSENCE of the id: every fixture row has label == id, so `contains(label)` alone proves nothing.
- A ROW NEVER NAMES ITS MACHINE: its SECTION does. The host appears in exactly three
  non-overlapping places — the section header, the PREVIEW HEAD of the selected row (which is what
  answers "which machine" once a long section is scrolled past its header), and any overlay that
  acts on the session. A chip on the row is 27 columns of repetition that evicts the engine and the
  cadence; measured on a ten-session fleet.
- Chrome takes every colour from the active theme. Add a ROLE in `src/theme.rs` rather than a colour
  at a render site, and carry severity by glyph, word and badge as well as hue. EVERY CELL is the
  theme's: repaint the theme's pair over any rect a widget `Clear`s, and read an agent's own
  "default colour" as the theme's. No animated effects. `selection_bg` is the one measured role:
  `bg.active` when it stands further off `bg.base` AND carries `text.primary` at 4.5:1, else
  `bg.selection`; a test walks every theme. Hue alone cannot carry a selection here.
- A Settings row is one `SettingKind` variant plus ONE `Gesture`; neither the renderer nor the key
  handler grows per setting. `Pick` opens the row's list; `Act` does the one remaining thing in a
  single keypress and carries no options, draws no `▾`, and is named by the KEYBAR. An action
  returns before the save. A dropdown's LABEL is the content and the note column yields.
- The three PROSE fields (Message, goal, directive) edit a `ratatui-textarea` buffer seeded from
  what is there. Route keys to it; do not reimplement motions, kills, wrapping or undo. `Enter`
  submits (a newline is a chord), `$EDITOR` is `^X^E`, and `^X^D` empties the buffer via
  `select_all` + `cut` (so `^u` undoes, `^y` pastes back) and lives in the composer, not a surface.
  Its keybar chip ranks highest in scope, so a dropped KEY is never `Esc`. A one-line `Field` is for
  a scalar: an id, an interval, a query.
- GOTCHA: `KEYBAR_LABELS_W` is 100, so under that width the bar is key-only. GOTCHA: an overlay's
  key line is SILENTLY DROPPED if it does not fit its frame — re-measure after adding a chord.
- The create form's Directory row answers the ghost tail and the candidate list from one cached
  `DirCompletion`, KEYED ON THE TEXT IT WAS COMPUTED FROM; `src/bin/pmtui/path_complete.rs` owns
  the rules and nothing reads a directory to draw a frame. The tail stays a GHOST until `→` at
  end-of-line accepts it, and a tail of just `/` is NEVER offered. `Tab` is the form's ONE
  UNCONDITIONAL EXIT (always `next_field`). The list expands into the same reserve a focused Model
  row uses, shows each candidate's WHOLE path, and is picked with `↑`/`↓` — which move between
  fields only when the row has no list. A live pick is a SUBLAYER: `Enter` takes the candidate and
  `Esc` drops the pick, so neither reaches the form, and the keybar says which keys are live. A
  recomputed list drops the pick.

### Updates

- `install.sh` IS THE AUTHORITY on versions. The `Updates` row runs `--check` and
  `--update --if-newer -y`; never resolve a release in-process. `src/bin/pmtui/update.rs` stays pure,
  and "unreachable" is never "up to date".
- Tell a stale installer from an unreachable GitHub by the CONTRACT — an installer that answers
  prints both `current=` and `latest=` — never by its error wording.
- `refresh_self` runs FIRST in `do_update`: the installer cannot repair itself. `Next::FixInstaller`
  fetches from the installed script's own `REPO=`, sniffs it with `looks_like_installer`, and uses a
  unique destination per fetch that it deletes on failure. Resolve the installer through
  `installer_in` once into `App::installer_path`.
- A test MUST override `App::repair_url` with a `file://` sentinel, not `None`, or it fetches and
  runs the live installer against the machine running the suite.
- `src/selfexec.rs` is the one place that knows a binary was replaced. A successful update re-execs
  pmtui (`relaunch`, carrying `args_os`) with the terminal SUSPENDED. pmtui never touches pmd: each
  pmd detects replacement by `(dev, ino)` and re-execs BETWEEN sweeps, never while holding
  `input.lock`. A failed exec keeps it driving on the old image, an exe that cannot be stat'ed is
  never "replaced", and `relaunch_exe` is injectable so a test cannot exec the test runner.

## Spawn Command Surface

`docs/SPEC.md` owns the guarantees; the concrete surface lives here, because the spec's charter
keeps commands, arguments and exit codes out of it.

```bash
pmtui spawn [--message M] [--session] [--title T] [--name N] [--dir D] [--agent A] [--model M] \
            [--request-id ID] [--wait SECONDS] [--json]
pmtui spawn --status                      # every child this session asked for, one line each
pmtui spawn --cancel --request-id ID      # ask once; asking twice is asking once
```

- `--session` asks for a TEAMMATE rather than a task: launched interactively with a `ManagedEnv`,
  carrying the Message as its first turn with no job preamble, messageable at once, retired by
  nobody. A row's `launch.kind` comes from `args.kind`, and a request naming no kind asked for a JOB
  (deliberately the opposite of `LaunchKind`'s own default). `SpawnArgs` must keep SKIPPING the
  field on the wire for a job so existing requests hash byte-identically — the hash is fixed at
  staging and matched on recovery. The receipt carries the kind too; it outlives the request file
  and is what `--cancel` reads.
- A SESSION CANNOT BE CANCELLED, and that refusal is in the 1 family: the harvest only considers job
  rows, so a marker for a session would be acted on by nobody and polled at 3 forever. Closing a
  session is the human's `d`.
- `--cancel` names its child through `--request-id`; it takes no value of its own. The agent flag is
  `--agent`, not `--engine`.

Exit codes are the contract an agent branches on. `--json` still prints a result document on a
nonzero exit, so read the document rather than trusting the code alone. ONE TABLE PER FORM: dispatch
and `--cancel` report an OUTCOME, `--status` reports a LISTING, and the two do not share a
vocabulary.

Dispatch (`--message`) and `--cancel`:

| Code | States |
|---|---|
| 0 | `done` — the child ran and reported; under `--session`, `ready` — the session is up |
| 3 | `queued`, `in_progress`, `cancel_requested`, `needs_attention`, `needs_human`, and a receipt still `claimed`/`staged`/`launching` — ask again under the SAME request id |
| 1 | `failed`, `ended_without_result`, `cancelled` — read `error.code` |
| 2 | usage error |

`--status`: always 0 whenever it could read its own directory, because a listing is not an outcome.
Its `state` field carries any `ReceiptState`, and `ready` there means the job is STILL RUNNING.

`ready` means OPPOSITE things to the two forms, which is why `answered` takes the launch kind: exit 0
for a session (no result is coming, so the launch IS the answer), the 3 family for a job (a launch is
not an answer). `outcome_unknown` answers neither and stays out of the tables, though `exit_code`
keeps its arm; one test pins that predicate and the help text together. `needs_human` sits in the 3
family for the same reason as `needs_attention`: the receipt names the next action. Every form reads
only `PMTUI_SESSION`/`PMTUI_STATE_DIR`/`PMTUI_BIN` plus its own state directory, so it works where
`$HOME` is read-only. A FAILED LISTING STILL PRINTS ITS DOCUMENT.

## Message Command Surface

A peer is not a child. `spawn` hands away work that proceeds without you; `message` asks a session
that has its own goal, its own human and its own turn in flight.

```bash
pmtui message --to <session-id> --message <text> [--json] [--registry <path>]
pmtui message --reply <token> --message <text> [--json]
pmtui message --list [--json] [--registry <path>]
pmtui message --outbox [--json] [--registry <path>]      # replies waiting on THIS host
pmtui message --ack <token> [--json] [--registry <path>] # drop one collected reply
```

The five forms are EXCLUSIVE and each refusal names the argument to drop, not all five forms.
`--reply`, `--outbox` and `--ack` are the cross-host reply leg: see "Children and messaging" for
why a cross-host reply is PULLED, and `docs/decisions.md` for the two defects that leg has already
shipped.

- A REPLY TOKEN'S ID IS ONE PATH COMPONENT (`ReplyToken::parse`), and `--ack` COMPARES the token
  inside each file rather than joining the argument onto a path. Checking only the nonce left the
  id unconstrained, so `/tmp/x.<16 hex>` parsed and `Path::join` DISCARDED the outbox prefix — an
  arbitrary delete through `--ack` and, because `write_atomic` does `create_dir_all`, an arbitrary
  write through `--reply`. A test for this guard MUST carry an input only the id check can refuse
  (ending `.<16 hex>`); the first one was refused entirely by the nonce check and passed against
  the vulnerable build.
- AN OUTBOX IS ATTACKER-WRITABLE, so a write-time bound is not a control. The COLLECTOR bounds what
  it reads (`OUTBOX_FILE_MAX`, regular files only — a FIFO hangs `read_to_string` forever) and
  strips control bytes before any of it reaches a terminal. `OutboxReply::from` is self-declared.
- `--outbox` LISTS EVERY PARSEABLE FILE, forgeries included — the nonce is checked by the
  COLLECTOR, on the sender's machine (`src/bin/pmtui/collect.rs`), because that is where the
  invitation is. A reply is typed into a pane only against an OPEN invitation naming that token AND
  that host; anything else is ACKED WITHOUT DELIVERY so the far side stops offering it. The replier
  is named from the invitation's `peer`, never from the reply's self-declared `from`.
  → `docs/decisions.md`, "an outbox is attacker-writable".
- THE ACK COMES AFTER THE PANE. The far side re-offers until acked, so a refused gate or a failed
  send keeps the reply; acking first would lose it. The delivered-set is keyed on
  `(host, token, at, body)`, NEVER the token alone: the far outbox names its file after the token,
  so a second reply under one token overwrites the first and a token-keyed set would lose it.
  `App::deliver_remote_replies` runs once per refresh and does NO ssh — the poll thread collects
  and sends the queued acks, and both legs are switched off while no invitation is open.

| Code | Meaning |
|---|---|
| 0 | delivered — it arrives as the peer's next turn |
| 3 | the pane cannot take it right now (a human is attached, a dialog is up, an unsent draft, another input mid-delivery) — ask again under the SAME arguments |
| 1 | no such session, A CHILD JOB RATHER THAN A PEER, no agent that anything will start, the hop limit, or a SEND THAT STUCK |
| 2 | usage error |

- `message` creates no state that outlives the send, so there is NO broker: it delivers through the
  same `send_decision` gate and the same `input.lock` as the dashboard's `s`, with no dashboard
  running. `--list` exits 0 whenever the registry could be read, and prints its JSON document on a
  nonzero exit too.
- Add a `--list` field to `view::SessionSummary` through its ONE constructor, never to the CLI. A
  line answers two questions kept apart: the state says what the peer is doing, the tags say whether
  its pane can take a message. `working` is a TRI-STATE read from the engine hook's turn-end signal
  FILE — `null` means NOT KNOWN, never idle — with pane confirmation reported separately as
  `working_confirmed`. `ProjectView` is never serialized.
- A JOB IS NOT A PEER: `--list` omits job rows and `--to <job-id>` answers 1, never 3. That guard
  runs BEFORE the hop ledger, so a refused job send costs no budget. Ask about a job with
  `spawn --status`. (A stuck send is also 1 — see Pane input.)
- `PMTUI_SESSION` is the sender, `PMTUI_STATE_DIR` houses the hop ledger, `$TMUX` names the socket,
  and `PMTUI_REGISTRY` names the session list its own dashboard owns. Both pmtui and pmd must put
  `PMTUI_REGISTRY` in every managed terminal (`Daemon::with_registry_path` →
  `JobScheduler::set_registry_path`), or a session resolves peers in the wrong fleet depending on
  who launched it last. Precedence: `--registry`, then the environment, then the default; a RELATIVE
  value in the environment is ignored. `Registry::load` reads a missing registry as empty, so an
  empty answer names the file it read.

## Session Command Surface

A third surface beside `spawn` and `message`. It performs ONE lifecycle action on one session,
and it is how a dashboard changes a session on ANOTHER host: those actions write
`registry.json`/`config.json`/`control.json`, and one pmtui owns a registry, so the owning host's
own pmtui does the write under its own lease.

```bash
pmtui session --id <session-id> <one verb> [--json] [--registry <path>] [--socket <name>]
#   --pause | --resume | --rename <name> | --tier standard|autopilot | --cadence <secs|30m>
#   --goal <text> | --message <text> | --answer <text> --stop <id> | --remove --yes
#   --audit
pmtui session --create <CreateSpec JSON> [--json] [--registry <path>] [--socket <name>]
```

| Code | Meaning |
|---|---|
| 0 | done — INCLUDING already-in-that-state, so a retry is not an error |
| 3 | ask again under the SAME arguments (the registry write lease was contended; nothing was written) |
| 1 | will not work by retrying: no such id, a job row, a corrupt config |
| 2 | usage error |

- Exactly one verb per invocation; two is a usage error, not last-one-wins.
- `--audit` IS THE ONE READ VERB: it writes nothing, takes no lease, and carries
  `view::SessionAudit` in its document. It exists so a dashboard on another machine can draw `v`,
  which reads a ledger only the owning host has. It still goes through `session_ops`, so it
  REFUSES A JOB ROW like every write — reading the paths straight off the registry answered 0 with
  a document for a job id, against this surface's own exit table.
  The projection carries the newest `view::AUDIT_MAX` of each list plus `AuditTotals`, the real
  per-list lengths. THAT CEILING IS ABOVE EVERY LEDGER CAP (50/8/64/100), so the WRITER never cuts
  in practice; the copy that matters is the READER's in `parse_remote_audit`, because the answer
  comes from another machine's `pmtui` and a write-time bound is not a control. A cut is reported BY THE TAB THAT
  DRAWS IT — per list for the turns and the queue, and as a note on the Decisions tab, which
  merges runs with decision events and so cannot print a ratio of one list's total. A single
  document-wide flag made the Turns tab say "0 (newest only)" when only the decisions were over.
  THE READER'S BOUND KEEPS THE NEWEST END (`keep_newest`, not `truncate`): these lists are
  oldest-first and the overlay tail-follows, so keeping the head hid the rows `v` was pressed for
  under a title saying the opposite. The audit field is BOXED in `Output`, or
  `result_large_err` refuses the verb.
- `--registry` precedence is `--registry`, then an ABSOLUTE `PMTUI_REGISTRY`, then the default —
  the same as `message`, so a session under another dashboard is not resolved in the wrong fleet.
- The document ALWAYS carries `"command": "session"`, on every exit including 2. That is the
  version-skew discriminator: an older pmtui answers `unknown argument "session"` with exit 2 and
  a new build's own usage error does too, so never tell them apart by error wording. See
  `docs/decisions.md`.
- `src/bin/pmtui/session_ops.rs` is the shared core and owns the WORDING, so a status line and a
  JSON `detail` cannot drift. Add a verb there, not in both surfaces.
- `--restart` IS here (`session_ops::restart`): a driven row's pane is ended and pmd is WOKEN
  through `control.json`, because that launch is pmd's; any other row is launched by
  `launch::start_undriven`, on the conversation `launch::effective_conversation_id` resolves. On
  codex it REFUSES rather than restart a conversation it cannot identify. It also refuses BEFORE
  ending the pane when nothing would bring the agent back — a driven row that is paused, or whose
  host has no pmd holding the daemon lease. `App::restart_agent` is folded onto it: the dashboard
  keeps only the pmd cycle (it may START one; a CLI on somebody else's machine may not, so
  `pmd_ready` is the CALLER's answer) and the status line.
- A RESTART'S FAMILY COMES FROM `Restarted::outcome`, never from "the call returned": the pane is
  ended first, so a failed relaunch is a failure that arrives half-way. A contended per-session
  `driver.lock` is the 3 family; a dead pane with nothing started is 1.
- `--create` IS here too (`create_core::create`, shared with `n`), and it is the one verb with NO
  `--id`: the row does not exist yet, so the document's `id` is the NEW row's. Its argument is ONE
  `CreateSpec` JSON (`deny_unknown_fields`), because `--goal`, `--message` and `--tier` are
  already verbs. The directory must ALREADY EXIST on that host — over ssh nobody can confirm a
  `mkdir`. A Standard row is started there by `launch::start_undriven`; an Autopilot row is NOT
  given a pmd (a CLI may probe for one, never start one), and `detail` says whether one runs.
- `--fork` IS here too (`fork_core::fork`), and it belongs on THIS surface rather than on `spawn`:
  a spawn request is claimed by a dashboard's broker, so a fork through it would need a dashboard
  on the far host. Its `ForkRefusal::retryable` is the 3-vs-1 split — a contended input lock, an
  attached human and a source mid-turn are ask-again. The outcome names the child.
- `--remove` is DESTRUCTIVE and needs `--yes`: over ssh there is nobody to ask. It reports
  `changed: false` when a dirty worktree kept the session's state — the row still went.
- `--answer` takes the stop id as `--stop`, which is not a verb of its own and may be given on
  either side of it. The TEXT arrives already resolved: only the caller knows whether the human
  meant what they typed or the option they highlighted, so `resolve_answer` runs there and this
  side only checks the stop is still open in the ledger.
- EVERY PANE-TOUCHING VERB (`--message`, `--remove`, `--pause`, `--restart`, `--resume`) takes
  its driver from
  `SessionDeps::driver`, built from `--socket`. Never construct a `TmuxDriver` in the arm: that
  makes the arm reachable only with a real tmux server, which the coverage gate cannot see.

## Code Organization

- `src/job_engine/`: persistent-session scheduling and policy application.
- `src/tmux/`: terminal driver, exact targeting, input delivery, and names.
- `src/worker/`: Claude/Codex launch argv and result schemas.
- `src/advise/`: read-only decider consult and reply validation.
- `src/daemon/`: registry reconciliation, ownership, escalation, and cleanup.
- `src/doctor/`: read-only registry, state, executable, skill, and tmux diagnostics.
- `src/escalation/`: how an escalation leaves the process — two families by mechanism, never by
  vendor. A PROGRAM transport (`ProgramNotifier`, one `Wire` arm per argv) delivers on a detached
  thread whose failure LATCHES that transport off, so pmd registers all of them unconditionally.
  OSC 777, ST-terminated (`OscNotifier`), is written to the process's own stderr and only when that
  is a terminal, so the DASHBOARD emits it (`src/bin/pmtui/app/needy_notify.rs`, end of `refresh`):
  edge-triggered, seeded silently in `App::new`, excluding `Stuck` and paused rows. Transports are
  opt-in by name (`pmd --notify log,cmux,osc`) and an unknown name is a usage error.
- THE PUSH CHANNEL HAS A CLIENT (`fleet::serve_channel`, rules in `consume_serve_lines`): it holds
  `serve --stdio` open per host WHILE AN INVITATION IS OPEN and MERGES pushed replies into the map
  the poll REPLACES. That asymmetry cannot lose a reply, because the far outbox is durable until
  acked. It ENDS the channel on an unreadable frame, an unknown protocol, an over-long or truncated
  frame (`MAX_SERVE_LINE` — `read_line` is unbounded and the writer is another machine), or a
  `Reply` before the greeting. The poll is the fallback, so ending one costs latency and never a
  reply; acks travel on the poll, so the far side re-announces for up to one interval.
- STDIN MUST BE PIPED AND HELD, or the channel is a duplicate poll. `Stdio::null()` makes ssh
  forward EOF at once, so the far `serve` greets, scans ONCE and exits — which is what the first
  cut shipped, and an over-ssh check that holds stdin open from a shell CANNOT see it.
- AND THE POLL THREAD ENDS THE CHANNEL (`end_serve_channel`), because the client cannot:
  `consume_serve_lines` tests `collect` only after a line arrives, and a far side with an empty
  outbox writes nothing after its greeting. A `Cursor` test always has a line ready, so it proves
  that guard EXISTS and never the silent case — prove that one on real machines.
- `src/remote/`: ANOTHER dashboard's fleet, over ssh. `host.rs` owns every command line and the
  quoting; `fleet.rs` polls; `view.rs` turns a listing into a row. Reads only, plus one real `ssh -t`
  attach and a delegated send. One poll thread per host and a frame reads only the last answer —
  never put ssh on the render path, and an unreachable host KEEPS its last rows. Never build an
  ssh-prefixed `TmuxDriver`. `hosts` in `pmtui.json` is hand-edited; the target belongs in
  `~/.ssh/config`.
- `src/selfexec.rs`: noticing that this process's own binary was replaced, and becoming it. The one
  place both pmtui's post-update restart and every pmd's self-refresh read from.
- `src/theme.rs`: the dashboard's colour ROLES and the one place RGB enters chrome;
  `src/attention.rs` builds every style from it.
- `src/spawn/`: the request/receipt protocol, the job prompt, and the job result the harness writes.
- `src/view/summary.rs`: the one readable projection of a session, for every surface outside the
  dashboard's frame — one type, ONE constructor. `src/view/audit.rs` is the SECOND published type,
  for the decision audit alone, with the same one-constructor rule: it is what `v` draws for a row
  on another machine, and it is bounded because it crosses one ssh. `src/view/mod.rs` keeps `ProjectView`, the TUI's
  working set, which is never published.
- `src/message.rs`: the agent-to-agent protocol — the hop bound, the envelope and the hop
  arithmetic, plus the skill text that documents the limit (a test holds the prose against the
  enforced number). `src/bin/pmtui/message_cli.rs` owns everything with an effect: the registry, the
  pane and the files.
- `src/bin/pmtui/fork_core.rs`: branching one conversation into a new session — the source checks,
  the live-pane read under the source's `input.lock`, the staged child, the wait for the CHILD's
  own identity, the promotion and the cleanup. Shared by `f` and `pmtui session --fork`; nothing
  about it may be duplicated, because a fork that published the source's id would put two rows on
  one conversation.
- `src/bin/pmtui/launch.rs`: starting the interactive agent of a row NOTHING WILL DRIVE — the one
  place outside pmd that starts a session, shared by `n`, `Enter`, `r` and `pmtui session
  --restart`. A second copy would mint a conversation where the other resumes.
- `src/bin/pmtui/composer.rs`: the prose buffers' seam onto `ratatui-textarea` — which library call
  each key means, and nothing else. `src/bin/pmtui/input.rs`'s one-line `Field` backs the answer,
  cadence, rename and switcher fields, and the create form's rows.
- `src/bin/pmtui/update.rs`: parsing `install.sh --check` and presenting it; pure, so every awkward
  state is tested without a network. `src/bin/pmtui/app/updates.rs` runs the installer.
- `src/bin/pmtui/`: dashboard state, actions, rendering, and terminal handoff.
- `skills/`: the shipped skill TEXT, embedded by `src/skills.rs` and installed into a project root at
  launch. `agent-manager-worker` is the heartbeat, `pmtui-spawn` is one dispatch,
  `agent-manager-coordinator` is the standing loop over many wakes. They compose and NONE repeats
  another — tests assert the coordinator does not restate the spawn skill's outcome vocabulary.
  Write every skill in Simplified Technical English (ASD-STE100): one instruction per sentence, 20
  words at most, no metaphor, no em-dash aside; keep a technical name (wake, nudge, marker, stop,
  job, peer) and DEFINE it on first use. `src/skills/tests/plain_language.rs` enforces sentence
  length and the em dash across all six; when a rule's wording changes, change its test in the same
  commit.
- `.agents/skills/`: canonical project-local skills; `.claude/skills/` holds compatibility symlinks
  only. `pmtui-ui-testing` lives only here, and `plain_language.rs` reaches it with `include_str!`.
- Tests live beside code; real terminal acceptance lives in `tests/integration/`.

## Test Placement

- Put new tests in dedicated, behavior-named test files by default; do not grow production source
  files with large `#[cfg(test)]` modules.
- Follow the module's existing layout. When it has a test tree, mirror the source module there (for
  example, `src/tmux/dialog_keys.rs` -> `src/tmux/tests/dialog_keys.rs`) and register it in
  `tests/mod.rs`.
- For a module with several providers or concerns, use `tests/mod.rs` plus named files such as
  `tests/claude.rs` and `tests/codex.rs`, not a generic `tests.rs`.
- A small inline test module is acceptable only when that source module already uses that local
  convention and a separate test tree would add no useful structure.
- Keep real-process and real-terminal acceptance tests in `tests/integration/`.

Prefer focused modules, immutable transformations, explicit errors, and atomic file replacement. Do
not retain historical branches for removed modes or session families.

## Git

Do not commit or push unless asked. Work on a branch rather than directly on `main`. Never discard
unrelated user changes.

`main`'s ruleset requires VERIFIED SIGNATURES, so an unsigned commit makes a green PR unmergeable
with only "the base branch policy prohibits the merge" to go on. Signing needs the key registered
on GitHub a SECOND time, as a *signing* key — an authentication key of the same bytes does not
count, and the commit then reads `UNKNOWN_KEY`.

ASK GITHUB WHETHER A COMMIT IS SIGNED, NOT `%G?`:

```bash
gh api repos/<owner>/<repo>/commits/<sha> -q '.commit.verification | "\(.verified) \(.reason)"'
```

`git log --format='%h %G?'` is what this file used to recommend, and it is MISLEADING for ssh
signing: without `gpg.ssh.allowedSignersFile` it answers `N` (no signature) for a commit whose
object carries a valid `gpgsig`, and GitHub calls that same commit `verified=true reason=valid`.
`E` is likewise routine rather than a problem — every squash merge on `main` is signed by GitHub's
own GPG key, which no local ssh allowed-signers file can check. Measured on the devbox, where
chasing `N` cost an hour against a commit that was correctly signed the whole time.

AND A SHELL WRAPPER CAN SWALLOW THE SIGNATURE SILENTLY. Measured: through this machine's `rtk` git
proxy, `git commit -S` wrote an UNSIGNED commit, printed no error and exited 0. Call
`/usr/bin/git` directly for any commit that must be signed, and verify with the `gh api` line
above rather than trusting the exit code. An ssh key with a passphrase also needs an agent: this
host runs one at `/run/user/$(id -u)/ssh-agent.socket`, which is NOT exported into every shell, so
`SSH_AUTH_SOCK` may have to be set per command.

AFTER TAGGING A RELEASE, MERGE NOTHING TO `main` WHILE THE TAGGED COMMIT'S CI IS STILL RUNNING.
Once that run has CONCLUDED a later merge cannot disturb it, because the gate reads the check-runs
of that SHA and a new merge creates check-runs of its own. `release.yml` gates on CI's
`verify` check for the TAGGED commit, and `ci.yml` sets `cancel-in-progress` on a group keyed by
`github.ref` — which is ONE group for the whole branch on a push to main. So the next merge cancels
the tagged commit's CI run, the gate reads that cancellation as a non-success, and the release
refuses to publish with nothing wrong in the tree. v0.3.11 failed exactly this way: two docs-only
merges killed it, and the gate waited its full 1200s first. Recovery is to re-run the CI run for the
tagged SHA and then re-run the release workflow; no re-tag is needed, because the tag's tree was
never the problem. → `docs/decisions.md`, "a release tag's CI gate is cancelled by the next push to
main".
