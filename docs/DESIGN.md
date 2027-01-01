# pmtui - Design Rules

**Purpose:** the rules the implementation keeps: who writes what, how input reaches a pane, how
children and peers talk, the lifecycle, the trust boundaries, rendering, updates, and where code
lives. `AGENTS.md` keeps a short list of the rules that bite most often and links here.

| For this information | Read this document |
|---|---|
| The product's guarantees | [`SPEC.md`](SPEC.md) |
| Commands, flags and exit codes | [`INTERFACES.md`](INTERFACES.md) |
| Why a rule exists, and its evidence | [`decisions.md`](decisions.md) |
| How to develop and verify | [`AGENTS.md`](../AGENTS.md) |

Each rule is one or two sentences and, where the reasoning matters, a pointer:
`→ docs/decisions.md, "<entry>"`. The evidence — what was measured, what was tried and reverted,
which bug it came from — lives THERE and not here. If a rule needs a paragraph to state, the
paragraph belongs in `docs/decisions.md` and the rule belongs here.

---

## Table of Contents

1. [Ownership and writes](#1-ownership-and-writes)
2. [Pane input](#2-pane-input)
3. [Children and messaging](#3-children-and-messaging)
4. [Lifecycle](#4-lifecycle)
5. [Trust boundaries](#5-trust-boundaries)
6. [Codex identity](#6-codex-identity)
7. [Rendering and keys](#7-rendering-and-keys)
8. [Updates](#8-updates)
9. [Code organization](#9-code-organization)

---

## 1. Ownership and writes

- One project session, one tmux terminal. Never create separate human and pmd terminals for one
  session.
- pmd is the sole writer of `state.json`. The worker is the sole writer of `needs-you.json` and its
  optional bounded `checkpoint.json`. pmtui writes the human-owned files: `registry.json`,
  `config.json`, `control.json`, `answers.json`, `brief.md`, `directive.md`, and its own
  `pmtui.json` preferences.
- The scheduled tasks have one writer for each file. pmtui is the only writer of
  `<registry>.schedules.json`, the tasks. pmd is the only writer of `<registry>.scheduler-state.json`,
  the day each task last spent, and takes its write lease before it reads that file. Every scheduler
  path is a sibling of the registry, so a second registry is a second scheduler.
  → `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no session"
  (2026-12-29).
- `control.json` carries human cadence and immediate-wake requests. pmd consumes those requests and
  updates its ledger.
- Every registry mutation goes through `Registry::update`, which holds the `lease::write_lock_path`
  write lease (keyed by the protected file's path alone). A contended lock (`Ok(None)`) REFUSES the
  action; an unlockable path (`Err`) proceeds unlocked. Budget 100 × 20ms. Never hand-roll
  load → mutate → save: that is a lost update.
- Work that must be ATOMIC with a registry write takes `Registry::lease` and writes through the
  `WriteLease` it returns — the same single load → mutate → save, with the hold extended over the
  caller's own steps. `session_ops::drop_row` is the case: the files it deletes are addressed by
  `(root, id)` alone, so the launch it rechecks must stay true until the row is gone. There is no
  second lock to order against, and a nested `Registry::update` inside a leased scope reports
  `Contended` rather than hanging. → `docs/decisions.md`, "the files a row names are deleted under
  its lease".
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

## 2. Pane input

- Every pmd or pmtui pane input owns `input.lock` across the final pane recheck, the paste and the
  Enter.
- ON CODEX ONLY: send a second Enter and read the composer back to prove submission. A failed proof
  is exit 1 (keyed on `tmux::SUBMIT_UNPROVEN`), never 3 — the bytes are in the box and only a person
  can clear them.
- The pre-send "is any unsent text showing?" gate is asked only of the row's own engine
  (`SendTarget::engine`). Claude's box is found structurally (`claude_draft_in_box`); codex's by a
  glyph, which is a composer only on a codex pane. A glyph predicate is engine-scoped or it is a
  false positive.
- claude's turn signal counts `Stop`, `StopFailure` and (claude >= 2.1.335 only) `Interrupt` as
  ends, one byte each. Do not
  add start or `background_tasks` holds, and do not read `#{pane_title}` for busy (see
  `docs/decisions.md`, "claude's Interrupt and StopFailure are turn ends").
- Do not add a claude recheck arm. It was tried and reverted; re-adding needs a pane capture of
  claude stranding text in its box.
- Before pmd answers a terminal menu, it proves that the menu is live: it sends one navigation key
  and requires the highlight to move (`Driver::verify_dialog_interactive`). Quoted menu text in a
  transcript is not a menu. Only then does it press Enter.
- Clickable preview titles, create rows, and keybar chips never bypass keyboard preconditions,
  confirmations, or lifecycle routing.
- Quick-switch results commit by stable session id, and composer input always keeps the existing
  pane-input lock and final pane recheck.
- ONE FAR SESSION SERIALIZES ACROSS BOTH REGISTRIES. `sending_messages` and `sending_writes` are
  separate maps, and each gate consults the other: a message out for a far session refuses a verb on
  it, and a verb refuses a message. The resource is THE FAR SESSION, not one map — each check reads
  ONE map, because `Mutex` is not reentrant.
  → `docs/decisions.md`, "one far session serializes across both registries".
- A DELEGATED WRITE WHOSE ANSWER ONLY REPORTS IS DISPATCHED, NOT AWAITED, under
  `WriteKey { ssh, registry, kind, id }` in `App::sending_writes` — ONE registry and one drain for
  every kind, and every dispatch goes through the shared `--start-pmd` fallback. `Delegation::Dispatched` is not `Sent`: nothing may be decorated, dropped or chained on
  a verb that has not run. A second verb on a row already in flight is REFUSED. The drain does not
  re-read the board, because a session verb's change is on the far host and the fleet poll is what
  shows it. A verb that BRANCHES on its answer moves its decision INTO THE DRAIN rather than staying
  inline: a removal names the row on `WriteSlot::clear_draft_on_success`, and only an APPLIED answer
  retires that row's draft, and a CREATE holds its form read-only under a submission tag, keyed by a
  constant so one far registry takes one create at a time. EVERY far write dispatches: there is no inline twin
  left, which is what makes one gate per far session sufficient.
  → `docs/decisions.md`, "one registry for every delegated write, and a fourth state for \"not yet\"",
  and "a dispatched removal retires its draft in the drain, not at the call".
- A REMOTE `s` IS DISPATCHED, NOT AWAITED: it runs off the render thread keyed by
  `(ssh, registry, id)`, and the composer is closed only by the answer to the SUBMISSION TAG that
  composer minted — never by its row or its bytes, which cannot tell a reopened composer holding
  identical text from the one that submitted. A second send to a session already in flight is
  REFUSED, never queued: `session --message` types a turn into a live agent. A failure spends
  nothing. Only a command that never STARTED sent nothing (`fleet::Unreached::after_spawn`);
  everything past `spawn`, 255 included, is reported as UNKNOWN and points at the far pane. Every
  failure names the ROW, and each answer records itself, because one status line and one
  `record_status` per frame lose the first of two. Quitting cancels no send and says which are out.
  → `docs/decisions.md`, "a remote send is dispatched, and only its own answer spends it".

## 3. Children and messaging

- An agent requests a session only through `spawn-requests/`; only the broker turns a request into a
  registry row. The broker is a running dashboard or `pmtui broker`, and where this section says the
  dashboard brokers a child, it means the broker.
- The broker also claims from `<registry>.scheduler/`, a directory no row owns. pmd publishes a due
  scheduled task there, and while scheduled work is OUTSTANDING it starts `pmtui broker --drain`. It
  claims nothing itself. The parent of such a request is empty, its job row
  has `spawned_by: None`, and no parent id is invented.
- "Outstanding" is `spawn::debt`, and pmd and the drain ask it the same way: a request with no
  receipt, a receipt that is not final, and — for a job alone — one that says the child came up but
  has not reported. The presence of the request FILE is not the test, because a request outlives its
  answer by `spawn::RETENTION_SECS`. A failed read is debt, never absence.
- A `--drain` broker gives the lease up when a dashboard writes `<registry>.spawn-broker.yield`,
  AFTER the refresh that finishes the harvest — never mid-harvest and never between a claim and its
  launch. Only a dashboard writes one, and it expires. A broker a person started keeps its lease.
  → `docs/decisions.md`, "a drain yields the broker lease to a dashboard that wants it".
- EVERY SIBLING OF THE REGISTRY GOES THROUGH `lease::canonical_registry` — the broker lease and its
  waiters file, the registry write lock, the save itself, `<registry>.scheduler`,
  `<registry>.schedules.json`, `<registry>.scheduler-state.json`. An alias to one registry would
  otherwise give it two of each, and a SAVE through an alias would replace the link with a regular
  file and split the fleet in two. Resolve at the derivation, not at the argument: the product and
  its tests then compute the same path from the same function.
- A HASHED NAME — the dashboard and daemon singletons, the scheduled-job tmux socket — keeps the
  LITERAL spelling. Resolving it renames the lock, so a new build cannot see the singleton a running
  old pmd holds; a sibling path has no such cost, because both spellings of it name one inode under
  a symlinked directory. The price is that a FILE alias still gets one of each per spelling.
  → `docs/decisions.md`, "a derived path is only as unique as the spelling it came from".
- A scheduled request MUST NOT authorise its own folder, its own kind, or itself. The broker matches it
  against the ONE entry its id names in `<registry>.schedules.json`, which the human writes
  (`app/spawning.rs`, `schedule_refusal`), at staging AND again before launch. A union of folders let a
  request borrow the folder of a DIFFERENT enabled entry. The entry id comes from the directory that
  owns the request, never from the request body, so a forged id cannot borrow a session row. This is
  DEFENCE IN DEPTH and not a security boundary: a job runs as the same user and can write
  `schedules.json` itself. → `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one
  makes no session" (2026-12-29).
- A destination the broker cannot READ is not a destination it may treat as absent. It keeps the row and
  the result and retries, because retiring the row loses a finished job's answer for good.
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
  uncommitted work; any other outcome keeps its row for a human. A job gets no `ManagedEnv`, and its
  argv unsets the managed variables it would inherit from the tmux server, so `pmtui spawn` in a
  job exits 1 `not_in_a_session` even when a user-level install shows it the spawn skill.
- A job in a git repository works in its OWN WORKTREE, on its own branch, and is told to commit
  there, then to LAND that commit itself on the branch the project checkout was on at launch (recorded
  as `LaunchRecord::land_target`), never pushing and never
  discarding anyone's work. Isolation is the broker's job; integration is the child's. `a` is the
  human's fallback for work that did not land: it cherry-picks one listed child's commit, confirmed,
  refused while their tree is dirty or when the commit is already there, aborted on a conflict.
  Uncommitted work is never deleted to tidy up: a dirty worktree keeps its row, its state and its
  branch, whatever the outcome and whoever ended it. When a clean job row goes, its branch goes only
  through `git branch -d` — commits already on a branch-backed HEAD — and never on a detached HEAD.
- `spawn::MAX_LIVE_CHILDREN` (16) is the ONLY ceiling: live children plus queued ones, globally,
  read from the previous frame's views. Over it a request is left UNCLAIMED — durable, caller reads
  `queued` (exit 3), claimed when a child exits — and the broker says in its status log that requests
  are waiting. `spawn::MAX_UNFINISHED_PER_PARENT` (16) only paces concurrent launches; it caps nothing.
  Nothing bounds how deep children go. Any future ceiling must count LIVE children, never rows.
- A job is ANSWERED ONCE, and one harvest runs at a time. The recorded answer beats anything a later
  pass can reconstruct — INCLUDING an answer this build cannot read, which is held rather than
  replaced, on both the completion path and the cancel path.
  → `docs/decisions.md`, "a receipt a reader cannot interpret is not an absent one".
- `d` writes the `cancelled` receipt for a job AND for a session. A job's recorded terminal outcome
  is never overwritten — the terminal-state check owns that, not the form. A receipt this build
  cannot read is refused AHEAD of that check, and `d` reports it as a warning rather than being
  blocked by it: a person's removal must not wait on their parent's file.

## 4. Lifecycle

- Stopping pmd never kills project terminals. Pause, restart, and remove are explicit pmtui actions.
- Removing a row purges only that session's `.project-state/sessions/<seg>/`. The guard lives in
  `purge_session_state`, not at the call site. `write_driver_end` returns when the state dir is
  absent so nothing resurrects it (the `Running` handle may still create it). Empty `sessions/` and
  `.project-state/` go by `remove_dir`, never `remove_dir_all`. `d` confirms first and NAMES what it
  deletes; a failed purge never blocks the removal, and a dirty worktree cancels it.
- `session --forget --yes` DROPS A ROW AND CLAIMS NOTHING ABOUT ITS CHILD: no kill, no receipt, no
  prune, no purge. It is the only way out for a row whose recorded server has died, which `remove`
  refuses for ever, and it is NOT a relaxed `remove` — it needs no proof about the server because a
  wrong guess has nothing to destroy. It takes the spawn-broker lease for a job row like every other
  drop, accepts an UNLOCKED registry lease where `remove` refuses one (its whole scope is the row,
  so there are no files a racing writer could strand), and NAMES what it kept.
- AND IT REFUSES WHILE A SESSION OF THAT NAME IS PRESENT ON THIS DRIVER'S SOCKET, because
  `reap::sweep_orphan_loops` ends every `pm-*` session with no row — so forgetting a live one is a
  DELAYED KILL at the next pmd start, which an install triggers. THE CONDITION IS THE SWEEP'S OWN,
  not an attestation: the sweep kills BY NAME on the socket it runs against, so `observe_server` is
  asked and nothing about identity bears on it. Gating on `Reach::EndIt` instead left every
  unplaceable endpoint through — including the very row whose `--remove` refusal recommends this
  verb. A dead or silent server answers nothing and still passes. The instance guard compares the
  row's `instance_id`, through `a_row_that_is_not_the_one_confirmed`, like every other guarded verb.
  A chat row records no socket, so a forget run against the WRONG `--socket` cannot see its pane;
  the detail line names the server it asked, which is all the verb can honestly offer.
  → `docs/decisions.md`, "a row is forgotten without a claim about its child".
- A DESTRUCTIVE STEP KILLS ON THE SERVER ITS PROBE CLEARED, not at that server's ADDRESS.
  `observe_server` and a following `terminate` are two connections, and a socket path can be
  answered by a different process in between, which no `Killed` variant can see. So `remove` and the
  harvest's cancel carry the attested `<pid>:<start_time>` into `terminate_bound` /
  `request_stop_bound`: ONE `if-shell -F` connection whose true branch holds the mutation. The
  classification reads the MARKERS both branches print, never the exit code — measured on 3.6a, a
  wrong `start_time` exits **0** with the target alive — and never the stderr wording, which for a
  live-but-empty server names no session at all. It binds the server INCARNATION only: a same-named
  session recreated on that same server is not distinguished. A caller with no recorded identity (a
  chat child, by design) passes `None` and keeps the unbound path.
  → `docs/decisions.md`, "a kill reaches the server the probe cleared".
- A GUARDED VERB COMPARES A ROW INSTANCE, NOT A ROW ADDRESS. `ProjectEntry.instance_id` is minted by
  the three writes that REGISTER a row — create, fork, broker staging — and carried unchanged by
  rename, restart and every tier change. `d` and `s` capture it when the confirmation or composer
  OPENS, and `--expect-instance` carries it to the verb, which compares it before any kill, receipt,
  prune or keystroke. It closes what the attestation above cannot: a row recreated at the same id
  and root is byte-identical in every derivable field, because `tmux::session_name` is a pure
  function of `(id, root)` and ordinary create leaves `conversation_id` `None`.
  An EQUALITY PRECONDITION, not a credential — it guards a stale request, not a forger, and a
  deleted field fails CLOSED. Four refusals, asked in this order so two missing tokens never read as
  a replacement: the row is gone, the current row has no token, the confirmation captured none, the
  two differ. Each says nothing was changed, none routes to the rowless cleanup path, and NONE
  discards the human's draft — a missing or mismatched identity is no authority to throw away typed
  text. `Some` IS the request for the guard, so an unguarded CLI invocation keeps its old behaviour.
  Existing rows are stamped by an explicit idempotent migration under an actually-held lease, which
  a write-capable dashboard runs on its own registry before its first actionable frame; nothing
  mints in deserialize, in `--list`, or while evaluating the guard.
  → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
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
  (`AGENTS.md` claimed otherwise until 2026-12-07; the field's own doc is the authority), and even a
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
  THE ANSWER OVERLAY'S STOP IS ONE LOOKUP, `App::answering_stop`: the renderer, the option cursor
  and the submit all read it. Two copies of that lookup is how the overlay came to DISPLAY one stop
  and SUBMIT another, so a new reader goes through the helper rather than past it.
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
  machine and that row's far folder) DELEGATES `session --create`, never `mkdir`s a far path, and
  completes one only through that host's `session --complete-dir`. That is asked on a thread by
  `App::tend_far_dir_completion`, with ONE ask in flight for at most `FAR_ASK_MAX`. An answer
  for text since changed is dropped (`CreateForm::apply_far_completion`), because its tail would
  build a path nobody typed. `p`, `d`, `R`, `m`, `c`, `s` (message AND answer),
  `r`, `f` and `g` are DELEGATED to that host's own `pmtui session`, and `Enter` on a paused remote
  row resumes it. `r`'s confirmation is LOCAL, and `f`'s view-level refusal runs locally first for
  either machine. `g` sends `--goal` and `m` INTO autopilot sends the goal and then the dial, in
  that order, from one prompt — delegating the dial alone armed a far session with no direction and
  left no way to give it one. The far goal is NOT read, so that composer opens EMPTY and says so.
  `v` IS DELEGATED TOO, as a READ: `pmtui session --audit` writes nothing (the surface's other
  read is `--complete-dir`), and the owning host answers it with `view::SessionAudit` — the ledger is on that
  machine, so the key could otherwise only refuse. Fetched ON THE KEYPRESS, never on the poll, and
  stashed in `App::remote_audit` KEYED ON `(host, id)`: an unkeyed stash draws one machine's
  decisions under another's title. `render::AuditSource` is the ONE resolver both tabs read, which
  is also what removed the two id-only lookups in `render/decisions.rs` and `render/turns.rs`.
  `g` and `i` are delegated too, and open on the far text, read on the keypress through
  `session --steering`. TWO verbs refuse instead and the refusal names the host: `e`, `w` —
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

## 5. Trust boundaries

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

## 6. Codex identity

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
- THE ONE EXCEPTION, and it is to the engine's own report: codex names a session on a SEPARATE
  thread whose `agent-turn-complete` is shaped like a real one, so the hook drops that payload
  whole — no id, no turn byte. Only prose tells them apart, so the match is anchored to the start of
  the EXTRACTED first input message and required to reach the newline-delimited `\n\nUser prompt:\n`
  inside it. Tested against the whole payload instead, an assistant reply closes the match across the
  field boundary; tested with the bare words, one human message carrying both halves does. The two
  threads RACE, so order separates nothing and the title's id can overwrite a good one. → `docs/decisions.md`, "codex names a session on its own thread".

## 7. Rendering and keys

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
  "default colour" as the theme's. Quiet text on an overlay is `attention::overlay_dim()`, never
  `text_dim()`, whose token can equal the raised background. No animated effects. `selection_bg` is the one measured role:
  `bg.active` when it stands further off `bg.base` AND carries `text.primary` at 4.5:1, else
  `bg.selection`; a test walks every theme. Hue alone cannot carry a selection here.
- ONLY THE ORDINARY INK MEASURES AS TEXT. Across the 39 themes the worst case is `muted` 1.44:1,
  `soft` 1.14, `accent` 1.77, `brand` 1.45, `live` 1.42 — against `text.primary`'s 3.64 everywhere.
  So a cell that must be READ takes the ink, and separates itself by WEIGHT, GLYPH or word:
  `attention::column_head()` for a list header, `text_quiet()` for a column that recedes, and
  `state_label()` for a state that needs a shape. `text_dim()` is for text nobody has to read — it
  dims the quietest token, and a header or a live column drawn in it is not there at all.
  → `docs/decisions.md`, "a column a reader cannot find is not a column".
- A CHIP IS NOT TEXT, AND IS ASKED FOR PER THEME. `theme::chip_field(hue)` is the SECOND measured
  role: a field when the hue clears 3:1 against BOTH `bg.base` AND `selection_bg` — a chip is drawn
  under each, and a hue that clears the page can still vanish under the band — and `None` otherwise,
  where the caller falls back to the ink-and-weight label. `live` and `accent.secondary` field one on
  30 themes of 39, `brand` 29, `muted` 12, `dim` 3 (1.00:1 on `nord`), so `dim` and `muted` can never
  be chips. A chip's field HUGS its label with the column padded AROUND it, and the gap between two
  chips is its own unstyled span: padding inside the styled span stretches a short value's field to
  the widest one's. A SWEEP OVER THEMES MUST READ NOTHING THROUGH THE GLOBAL: `apply` is
  process-wide and the suite runs in parallel, so any sequence of reads can straddle another sweep's
  switch — `load` each theme and take its colours off the instance, assert per theme, and keep the
  totals in prose.
  → `docs/decisions.md`, "a theme sweep must read nothing through the global it is sweeping".
  → `docs/decisions.md`, "a chip is measured per theme, or it is not a chip".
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

## 8. Updates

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

## 9. Code organization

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
  attach and a delegated send. Every READ over ssh stops waiting at `fleet::READ_DEADLINE` and
  reads as "could not be asked". The late ssh is NOT killed, and the same argv is refused until it
  ends (`fleet::OVERDUE`): a kill does not end the far command, so retrying would pile up stuck far
  sessions. The ack is a write that takes the deadline too, because it is idempotent and its
  failure is silent. A delegated WRITE has no deadline (`run_delegated`), because a timeout does
  not undo the far write. One poll thread per host and a frame reads only the last answer —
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
- `skills/`: the published skill TEXT. Users install it with `npx skills add hung-phan/pmtui`
  (`install.sh` runs it, pinned to the release), and pmtui and pmd write NO skill files: pmd only
  checks whether the engine finds `pmtui-worker` to pick the nudge's lean or inline form, and
  `pmd doctor` warns about a missing skill and the folders older releases wrote into a project (`agent-manager-*`, named only where the folder resolves inside the project and outside the
  user's own skill folders, because doctor prints an `rm -rf` for it). `src/skills.rs` embeds the text for its tests and for
  the decider, which rides the consult prompt and is marked `internal: true` so the CLI hides it.
  `pmtui-worker` is the heartbeat, `pmtui-spawn` is one dispatch, `pmtui-schedule` puts a task on a
  clock, and `pmtui-coordinator` is the standing loop over many wakes. They compose and NONE repeats
  another — tests assert the coordinator does not restate the spawn skill's outcome vocabulary.
  Write every skill in Simplified Technical English (ASD-STE100): one instruction per sentence, 20
  words at most, no metaphor, no em-dash aside; keep a technical name (wake, nudge, marker, stop,
  job, peer) and DEFINE it on first use. `src/skills/tests/plain_language.rs` enforces sentence
  length and the em dash across all seven; when a rule's wording changes, change its test in the same
  commit.
- `.agents/skills/`: the repo's own contributor skill, `pmtui-ui-testing` (`internal: true`, so
  `npx skills` never installs it); `.claude/skills/` holds its symlink only. It lives only here, and `plain_language.rs` reaches it with `include_str!`.
- Tests live beside code; real terminal acceptance lives in `tests/integration/`.
