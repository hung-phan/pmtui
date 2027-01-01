# pmtui - Command Interfaces

**Purpose:** the concrete command surfaces an agent or a far dashboard calls: `pmtui spawn`,
`pmtui message`, `pmtui session` and `pmtui schedule` — their commands, flags, exit-code tables and
rules.

| For this information | Read this document |
|---|---|
| The product's guarantees | [`SPEC.md`](SPEC.md) |
| The design rules these surfaces keep | [`DESIGN.md`](DESIGN.md) |
| Why a rule exists, and its evidence | [`decisions.md`](decisions.md) |

---

## Table of Contents

1. [Spawn command surface](#1-spawn-command-surface)
2. [Message command surface](#2-message-command-surface)
3. [Session command surface](#3-session-command-surface)
4. [Schedule command surface](#4-schedule-command-surface)

---

## 1. Spawn command surface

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

The dispatch and `--cancel` `--json` document is one object with SIX keys, every one always present:
`schema_version` (the envelope's, `1`; the nested receipt carries its own), `request_id`, `state`,
`receipt` (the broker's, verbatim, or `null`), `error` (or `null`), and `detail`. `detail` is the
same text the plain line prints after ` — ` for `queued` (no broker has claimed it yet, OR it is
waiting for a free child seat) and `in_progress`, each naming the request id to re-ask under; it is
`null` in every other state and whenever `error` is set. Both renderers take it from
`spawn_cli::pending_detail`, so the wordings cannot drift.

A RECEIPT THIS BUILD CANNOT INTERPRET IS NOT AN ABSENT ONE. `ReceiptState`, `ErrorCode` and
`NextActionKind` are closed enums and a receipt crosses versions, so a value from a newer writer
fails to deserialize the whole file. The dispatch replay, `--cancel` and `--wait` then REFUSE with
`error.code: receipt_unreadable` and exit 1, rather than acting as though nothing had been recorded:
the id is spoken for, and the child it speaks for may be running. Exit 1 and not 3 because asking
again reads the same bytes — the receipt has to become readable, through a newer pmtui or a restored
file. The one exception is a receipt carrying `unclaimed`, which is read as absence on purpose so a
forged one cannot burn a request id for ever. → `docs/decisions.md`, "a receipt a reader cannot
interpret is not an absent one".

`--status`: always 0 whenever it could read its own directory, because a listing is not an outcome.
Its `state` field carries any `ReceiptState`, plus `unreadable` for a receipt file that is there and
cannot be interpreted — a word only this listing says, never a value a receipt holds. A PRESENT
RECEIPT FILE YIELDS EXACTLY ONE ENTRY whichever it is, because the request behind it is already
excluded from the `unclaimed` arm on the strength of that file. An `unreadable` entry carries the
`request_id`, the reason in `summary`, and the file's modification time as `updated_at`; `id`,
`title`, `work` and `kind` are `null`, `kind` because the receipt is the only thing that knows it.
The `summary` quotes the raw `state` spelling ONLY when the file parsed as JSON and that `state` is
a word this build does not know; for malformed bytes, an I/O fault, or a receipt naming another
request, it is the reader's own error, which may name no state at all. `ready` means the job is STILL RUNNING. It
also lists a request WITH NO RECEIPT as `unclaimed`, the one state no receipt file ever holds: only
the broker (a running dashboard or `pmtui broker`) claims a request, so on a host with no broker
running requests wait and the listing
used to answer `children: []`. Such an entry carries the `request_id`, the `title` its parent asked
for, the `kind` from the request and its `created_at` as `updated_at`; `id`, `summary` and `work`
are `null`, because nothing has run, and `title` is `null` too for a request dispatched without
`--title` — nothing has staged a row to name it. One entry per request id either way — the request file survives
its receipt, and listing both would double-count every child. It
also carries the receipt's `kind` and a `work` block (`branch`, `commit`, `touched`,
`touched_total`, `uncommitted`) — the coordinator skill's one call is this listing and it is then
told to name the child's branch, which the summary-only projection could not answer. `work` is the
broker's OWN git observation, never the child's claim, and it is `null` for a session, outside a
repository, until a run ends, and on a `cancelled` receipt (job-terminal, so the harvest never
fills it in afterwards).
THE LISTING CARRIES `summary` AND NOT `result.detail`. A child's evidence is up to `DETAIL_MAX`
(16 KiB) and this listing is up to 256 entries an agent reads on every wake, so projecting it would
be megabytes of prose in one document. A parent reads evidence at `.receipt.result.detail` on the
dispatch answer instead, which carries the receipt verbatim; the envelope's own top-level `detail`
is the pending hint above and never a child's report. There is no id-only read: `--request-id`
without `--message` is `invalid_argument`, so a later read REPEATS the dispatch with the same
arguments, and the conflict and second-child rules of that verb apply to it.
`detail` is the child's ASSERTION, where `work` below is the broker's OBSERVATION. A reader
checks a consequential claim against the artifact the child names. Absent `detail` is ordinary: a
failed codex run and a fallback report both produce none, and it never implies success.

`work` is `spawn_status::StatusWork`, NOT the receipt's `ReceiptWork`: that type carries
`skip_serializing_if` on four of its five fields, so embedding it verbatim omitted `touched` on
exactly the clean case, against this document's own contract that a parent's parse never branches
on shape. Every inner field is always present. `touched` is cut to `STATUS_TOUCHED_MAX` (16) with
`touched_total` carrying the real count, because `fit_receipt` bounds ONE receipt as a file while
this listing is up to 256 of them in one document an agent reads on every wake. That cap is a COUNT,
which `src/spawn/files.rs` measured insufficient for this field in BYTES, so it bounds the realistic
case and not the pathological one. NOWHERE carries the whole list: the dispatch form nests the
receipt, whose `touched` is capped at `TOUCHED_MAX` (256) and then shed by halving until the
receipt fits `MAX_REQUEST_BYTES` — and that nested receipt OMITS an empty field, so it is the
branch-on-shape form. `touched_total` is the only honest answer to "how many were there".

`ready` means OPPOSITE things to the two forms, which is why `answered` takes the launch kind: exit 0
for a session (no result is coming, so the launch IS the answer), the 3 family for a job (a launch is
not an answer). A JOB `ready` receipt whose row is gone is answered `ended_without_result` by the broker's
orphan sweep (`App::answer_orphan_receipts`), once: only when no row names the child, no broker
job holds the request, the receipt has not changed for `ORPHAN_GRACE_SECS` (300), the process its
`claimed_by` names is not alive (unless it is this one), and its recorded `tmux_session` is not
alive on the broker's socket and has no client — a probe that fails counts as alive. It carries `error.code: job_failed`,
the harvest's own code for a terminal gone with no result, and is FINAL, so a re-ask under the same
request id exits 1 rather than reading `in_progress` for ever. The sweep runs at most every 30s, because it reads every receipt.
`outcome_unknown` answers neither and stays out of the tables, though `exit_code`
keeps its arm; one test pins that predicate and the help text together. `needs_human` sits in the 3
family for the same reason as `needs_attention`: the receipt names the next action. Every form reads
only `PMTUI_SESSION`/`PMTUI_STATE_DIR`/`PMTUI_BIN` plus its own state directory, so it works where
`$HOME` is read-only. A FAILED LISTING STILL PRINTS ITS DOCUMENT.

## 2. Message command surface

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
`--reply`, `--outbox` and `--ack` are the cross-host reply leg: see [`DESIGN.md`, "Children and
messaging"](DESIGN.md#3-children-and-messaging) for why a cross-host reply is PULLED, and
`docs/decisions.md` for the two defects that leg has already shipped.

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
  `spawn --status`. (A stuck send is also 1 — see
  [`DESIGN.md`, Pane input](DESIGN.md#2-pane-input).)
- `PMTUI_SESSION` is the sender, `PMTUI_STATE_DIR` houses the hop ledger, `$TMUX` names the socket,
  and `PMTUI_REGISTRY` names the session list its own dashboard owns. Both pmtui and pmd must put
  `PMTUI_REGISTRY` in every managed terminal (`Daemon::with_registry_path` →
  `JobScheduler::set_registry_path`), or a session resolves peers in the wrong fleet depending on
  who launched it last. Precedence: `--registry`, then the environment, then the default; a RELATIVE
  value in the environment is ignored. `Registry::load` reads a missing registry as empty, so an
  empty answer names the file it read.

## 3. Session command surface

A third surface beside `spawn` and `message`. It performs ONE lifecycle action on one session,
and it is how a dashboard changes a session on ANOTHER host: those actions write
`registry.json`/`config.json`/`control.json`, and one pmtui owns a registry, so the owning host's
own pmtui does the write under its own lease.

```bash
pmtui session --id <session-id> <one verb> [--json] [--registry <path>] [--socket <name>]
#   --pause | --resume | --rename <name> | --tier standard|autopilot | --cadence <secs|30m>
#   --goal <text> | --directive <text> | --rescind-directive | --message <text>
#   --answer <text> --stop <id> | --remove --yes [--launched-on <socket>] | --audit | --steering
#   --forget --yes
#   [--expect-instance <token>]   (with --remove, --forget or --message only)
pmtui session --create <CreateSpec JSON> [--json] [--registry <path>] [--socket <name>]
pmtui session --complete-dir <path> [--json]
pmtui session --jobs [--json] [--registry <path>]
pmtui session --job-log --id <job-id> [--lines N] [--json] [--registry <path>]
```

| Code | Meaning |
|---|---|
| 0 | done — INCLUDING already-in-that-state, so a retry is not an error |
| 3 | ask again under the SAME arguments (the registry write lease was contended; nothing was written) |
| 1 | will not work by retrying: no such id, a job row (a SESSION row for `--job-log`), a corrupt config |
| 2 | usage error |

- Exactly one verb per invocation; two is a usage error, not last-one-wins.
- `--audit` IS A READ VERB (`--complete-dir` is the other): it writes nothing, takes no lease, and carries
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
- `--forget --yes` DROPS THE ROW AND CLAIMS NOTHING ABOUT THE CHILD. It kills no terminal, writes no
  receipt, prunes no worktree and purges no state, so its document's `detail` NAMES what it kept —
  the state directory, and the worktree branch when the row had one. It exists for the row whose
  recorded tmux server has died, which `--remove` refuses for ever: `--launched-on` is read only for
  a row whose records name no socket, and a scheduled entry's socket is reoccupied by its next
  firing. Both of those refusals now name this verb.
  IT IS NOT A RELAXED `--remove`. Two fixes that read an empty address or an absent pid as proof of
  death were tried and reverted, because each let a removal destroy a live job's checkout and
  publish `cancelled` for it. A forget needs no proof about the server because a wrong guess has
  nothing to destroy. A job row is still dropped under the spawn-broker lease (exit 3 if another
  process holds it), and `--yes` is required, as for `--remove`.
  IT REFUSES WITH **exit 1** WHILE A TERMINAL OF THAT NAME IS PRESENT on the `--socket` it was
  given, naming `--remove` instead: a terminal with no row is ended by the next pmd start, so
  forgetting a live one would kill it later rather than never. The check is the sweep's own — by
  NAME on that socket — and not an attestation about whose terminal it is. A dead or silent server
  still passes. On success the `detail` NAMES the server it asked, because a row that records no
  socket cannot be checked on any other, and a forget run against the wrong one would not see its
  pane.
  THE REFUSAL NAMES A WAY OUT THAT IS NOT THE OTHER VERB'S REFUSAL. Where the row records another
  server, the terminal here is not its child and only a pmtui on that server can remove the row;
  where the row records none, `--remove --yes --launched-on <this socket>` is the vouch that closes
  it. A bare "use `--remove`" would send a person round a circle, because that verb refuses the same
  two rows and recommends this one.
  → `docs/decisions.md`, "a row is forgotten without a claim about its child".
- `--expect-instance <token>` is a MODIFIER, accepted only with `--remove`, `--forget` and
  `--message` (any
  other verb is exit 2 — a guard that is silently not there is worse than no guard). It is the
  row-instance token the asking confirmation or composer was opened against, published per row by
  `--list` and by the schedules/sessions listing a dashboard reads.
  GIVING IT IS ASKING FOR THE GUARD: without it both verbs behave exactly as they always have,
  because a direct CLI invocation has no confirmation window to go stale in. With it, the verb
  compares before any kill, receipt, prune or keystroke, and refuses with **exit 1** — retrying
  cannot help, since the answer to a stale confirmation is a new one. Four refusals, distinguished
  on purpose: the row is gone, the row carries no token (complete the migration), the caller carried
  none against a row that has one (reopen; no migration needed), the two differ (review the session
  now at that name). Every one of them says nothing was changed.
- `--launched-on <socket>` is a MODIFIER too, accepted only with `--remove` (any other verb is exit
  2). It is the tmux server a PERSON says the row ran on, and it is read ONLY for a launched row
  whose own records name none — the row `remove` otherwise refuses and nothing can clear, because
  the harvest will not retire it either. It NEVER overrules a record: a row that names its own
  server is placed by that name and takes the ordinary "runs on tmux server X, not Y" refusal. The
  named socket is then checked exactly as a recorded one is, identity included, so a replacement
  server answering that address is still refused. Give it with a matching `--socket`, because the
  removal runs against the named server — ending its terminal, pruning a clean worktree, purging the
  state and answering the parent `cancelled` there. It asserts nothing about whether the child is
  still running, so it is NOT a forget: a row whose child may still be working is cleared by the
  person taking responsibility for that, and the refusal names every loss before they do.
  THE DASHBOARD NEVER SENDS IT. `d` is a confirmation that the human wants the row gone, not a
  claim about where its child is, so `remove_project` passes none and the refusal names this
  command instead. → `docs/decisions.md`, "a person may name the server a record never did".
- `--start-pmd` is a MODIFIER, accepted only with `--create`, `--tier autopilot` and `--restart`
  (any other verb is exit 2). It starts this host's pmd — the sibling of the running pmtui,
  detached, logging to `pmd.log` beside the registry — through `daemonctl::ensure_pmd_with`, the
  check the dashboard's own `ensure_daemon` makes, so a running pmd or a socket another registry
  owns is respected. `--tier` starts it AFTER the dial is written; `--create` only for an Autopilot
  spec, and only AFTER the row exists, so a refused create leaves no daemon; `--restart` only for
  a row pmd drives (`session_ops::is_driven`). A start is named in `detail` on success and on a
  refusal alike, so a refusal never hides a pmd now running or the reason none could start. AN
  OLDER FAR PMTUI answers the flag with exit 2 and `usage_error`; the dashboard then sends the
  same verb once more without it (told by that contract, never the wording), and the status says
  the host could not start its pmd. The dashboard sends the flag on `r` only for a row it sees as
  driven, so a Standard restart never depends on it. WITHOUT
  the flag this surface only probes: a dashboard passes it on a human's keypress, and a script or
  an agent calling the CLI starts nothing by accident. `SessionDeps::start_pmd` is injected, so no
  test spawns a daemon.
- `--steering` IS A READ VERB too: it answers `session_ops::Steering`, the session's `brief.md` and
  `directive.md` (empty when absent), so a dashboard on another machine can open `g` and `i` on
  them. It refuses a job row like every verb. The READER bounds it (`parse_remote_steering`): 256
  KiB, and every control byte but a newline is dropped, because the text is another machine's and
  is drawn on this terminal. An older far build answers exit 2, and the field then opens empty.
- `--jobs` IS A READ VERB, and THE OPPOSITE OF EVERY OTHER VERB HERE IN ONE WAY: it LISTS the job
  rows that every other verb (and `--audit` deliberately) refuses. It takes no `--id`, writes
  nothing, and answers `jobs`: each job row as `SessionSummary`, the projection `message --list`
  uses. It is not a flag on `message --list`, whose job filter is load-bearing — `--to` a job must
  fail. A dashboard's poll reads it beside the listing; `message --to x@host` never does. The
  READER bounds it (`fleet::parse_jobs`): only a `done` document carrying `"command": "session"`
  counts, a row must say `job` and have an id that is one plain path component, at most
  `JOBS_MAX` (64) are kept and the NEWEST ones, and an id the listing already has is skipped. An
  older far build answers `usage_error`, which reads as no jobs, never an error. A read that could
  not be asked (ssh failure, overdue, too large, no `session` document) is SILENCE, not absence:
  the poll keeps the job rows it last saw (`fleet::known_jobs`).
  A done job retires when it reports, so this shows mostly running children.
  LIMIT, STATED: it carries no `job_branch` or `job_commit`, so a far child is VISIBLE but not
  INTEGRABLE from another machine — `a` on one refuses and names its host. Carrying them needs a
  reader bound of its own (a branch name from another machine is attacker-shaped) and an apply
  that runs on that host; neither exists yet.
- `--job-log` IS A READ VERB, and JOB ROWS ONLY — THE SECOND INVERSION ON THIS SURFACE, and a
  sharper one than `--jobs`. Every verb above refuses a job row; this verb refuses a SESSION row,
  with exit 1 naming that it is not a child job. Read the two gates together: `require_session` is
  what refuses a job everywhere else, and `session_ops::job_log` holds the inverse. It exists
  because a far job's transcript is otherwise unreachable — the dashboard captures the far tmux
  pane, and a job's pane is GONE once it ends, so the preview draws nothing for exactly the run a
  human wants to read.
  THE FAR SIDE RENDERS: the document's `job_log` is the output of
  `stream_json::render_transcript_tail`, never the raw stream-json, so the bytes that cross ssh are
  the bytes that get drawn and the reader parses no other machine's JSON.
  A JOB WITH NO LOG YET, OR AN EMPTY ONE, IS EXIT 0 AND AN EMPTY STRING: a job that has started and
  reported nothing is an ordinary state, and the caller draws its own placeholder. PRESENT-AND-EMPTY
  is therefore the answer, and an ABSENT `job_log` field means an older far build — do not confuse
  them. A log that is THERE and cannot be read is exit 1, because retrying reads the same bytes.
  `--lines` is a MODIFIER, accepted only with this verb (any other verb is exit 2, for
  `--expect-instance`'s reason — a depth silently ignored reads as a depth honoured). It defaults to
  `JOB_LOG_LINES` (600, the scrollback the LOCAL preview keeps past the visible window, so a far
  job's transcript scrolls back as far as a near one's) and is CLAMPED to `JOB_LOG_LINES_MAX`
  (4000) rather than refused; a value that is not a number is exit 2.
  LIMIT, STATED: it is a one-shot READ with no follow, so a RUNNING far job is shown as of the
  moment it was asked — a caller that wants it to move must ask again. There is no reader bound in
  this repo yet either: the verb exists, the far-side FETCH does not, so whoever adds the fetch owes
  a cap on the answer's size and a strip of control bytes, the way `parse_remote_steering` does —
  the text is another machine's and is drawn on this terminal.
- `--directive` refuses EMPTY text for `--goal`'s reason: over ssh an empty argument is more likely
  a shell that expanded to nothing. Clearing is `--rescind-directive`, which removes the file and
  is idempotent (`changed: false` when there was none).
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
  `mkdir`. A Standard row is started there by `launch::start_undriven`; an Autopilot row is given
  a pmd only with `--start-pmd`, and `detail` says whether one runs.
- `--complete-dir` IS a READ of the host's own disk, for the create form's Directory row when `n`
  aims at that host. It names no session, so it takes no `--id`, and it writes nothing. It answers
  `path_complete::DirCompletion` with the far host's own rules and its own `~`. The READER bounds
  it (`parse_far_completion`): options are capped, and a name holding `/` or a control byte is
  dropped, because the answer is another machine's. An older far build answers exit 2, and the
  form then offers nothing for that text. It still reads the registry like every verb, so a
  corrupt one answers exit 1. The base must be absolute, and a name that draws differently from
  what it holds (a bidi or zero-width character) is dropped too.
- `--fork` IS here too (`fork_core::fork`), and it belongs on THIS surface rather than on `spawn`:
  a spawn request is claimed by a broker, so a fork through it would need a dashboard or
  `pmtui broker` running on the far host. Its `ForkRefusal::retryable` is the 3-vs-1 split — a
  contended input lock, an
  attached human and a source mid-turn are ask-again. The outcome names the child.
- `--remove` is DESTRUCTIVE and needs `--yes`: over ssh there is nobody to ask. It reports
  `changed: false` when a dirty worktree kept the session's state — the row still went. A JOB row
  is removed only under the spawn-broker lock, so it is refused while another process holds it.
- `--answer` takes the stop id as `--stop`, which is not a verb of its own and may be given on
  either side of it. The TEXT arrives already resolved: only the caller knows whether the human
  meant what they typed or the option they highlighted, so `resolve_answer` runs there and this
  side only checks the stop is still open in the ledger.
- EVERY PANE-TOUCHING VERB (`--message`, `--remove`, `--pause`, `--restart`, `--resume`) takes
  its driver from
  `SessionDeps::driver`, built from `--socket`. Never construct a `TmuxDriver` in the arm: that
  makes the arm reachable only with a real tmux server, which the coverage gate cannot see.

## 4. Schedule command surface

A fourth surface, for the scheduled tasks one host holds. A scheduled task belongs to a FOLDER and
lives in `<registry>.schedules.json`, which one pmtui writes. The host of a task is simply where
that file lives, so this command is how a dashboard on another machine manages a task there. The
`3` tab is the only other way. → `docs/decisions.md`, "a scheduled task's host is its registry, not
a field on the task".

```bash
pmtui schedule --list [--json] [--registry <path>] [--socket <name>]
pmtui schedule --create --folder <path> (--at HH:MM | --cron <expr>) --task <text>
                        --op-id <id> [--tz-offset <secs>] [--start-pmd]
                        [--agent claude|codex] [--model <name>]
pmtui schedule --edit <entry-id> --expect <entry JSON> [--folder <path>]
                        [(--at HH:MM | --cron <expr>) [--tz-offset <secs>]] [--task <text>]
                        [--agent claude|codex] [--model <name>]
pmtui schedule --delete <entry-id> --expect <entry JSON>
pmtui schedule --enable <entry-id> | --disable <entry-id>
```

- `--agent` and `--model` CHOOSE THE ENGINE A SCHEDULED JOB RUNS ON, and they are the same two flags
  `pmtui spawn` takes, parsed by the same function (`spawn_cli::parse_agent`), so the two surfaces
  cannot drift. Omit either and the job takes the host default, which is what every task written
  before these flags does. An unknown engine name is exit 2, with `spawn`'s own wording.
  THE ENTRY STORES ONLY WHAT WAS CHOSEN: a task with no engine writes no `agent` key at all, so an
  older pmtui reading the file sees the shape it already knows. `--edit` applies each flag only when
  given, so retiming a task leaves its engine alone.
  THE FORM SETS BOTH TOO, on its Agent and Model rows — and because the absent flag means "leave it
  alone", a DELEGATED edit cannot clear either one: the dashboard refuses that save naming the
  limit, rather than sending a command that would report a change it did not make. A local edit
  clears them, because it writes the file itself.

| Code | Meaning |
|---|---|
| 0 | applied, INCLUDING already in that state, so a retry is not an error |
| 3 | ask again under the SAME arguments (the schedules-file write lease was contended; nothing was committed) |
| 1 | will not work by retrying: no such entry, a stale write, a folder this host does not have, a file this build cannot read |
| 2 | usage error |

- Exactly one verb per invocation. Two is a usage error, not last-one-wins.
- `--list` IS A READ VERB: it writes nothing and takes no lease. It carries `entries` and the
  `registry` this host RESOLVED, and it names that registry even when there are no tasks, because
  host selection must still offer a host with none. A file this build cannot read answers exit 1
  with NO `entries` key at all, so a reader tells "no tasks" from "I could not read them".
- `--cron <expr>` IS THE RULE, and `--at HH:MM` is sugar for the daily one. Five whitespace-separated
  fields — minute, hour, day-of-month, month, day-of-week — accepting `*`, a number, `a-b`, a list,
  a `*/n` or `a-b/n` step, and three-letter month and day names. `--at 09:00` writes `0 9 * * *`, so
  ONE field reaches disk either way and the two spellings cannot disagree. Giving both is exit 2.
  DAY-OF-MONTH AND DAY-OF-WEEK ARE OR'D when BOTH are restricted, and a full `1-31` is deliberately
  NOT the same as `*`: `0 0 13 * fri` is the 13th AND every Friday. A field BEGINNING with `*`
  abstains even when a step narrows it, which is how Vixie cron reads it, so `0 0 */1 * mon` is
  every Monday and not every day.
  A number with a step runs to the top of its field, also as Vixie reads it: `5/10` is `5-59/10`. The expression is stored AS
  TYPED, because canonicalising `*/15` into `0,15,30,45` would make every later `--expect` argue with
  the text the caller is looking at.
  WHITESPACE PICKS WHICH REFUSAL YOU GET, since a rule always has five fields with gaps and a time
  never has any — so `9am` hears "is not a time; write it as HH:MM" and `0 9 * *` hears which field
  is missing.
  → `docs/decisions.md`, "a scheduled occurrence is keyed by its instant, not by its day".
- `--tz-offset <secs>` SAYS WHOSE CLOCK THE RULE IS ON, in seconds east of UTC (`25200` for
  `+07:00`, `0` for UTC). A rule means nothing on its own once two machines are involved, so
  the entry records the zone it is a rule in and this host fires it at that moment: a
  dashboard passes the zone the PERSON typed in, which is why `--at 09:00 --tz-offset 25200` on a
  UTC host fires at 02:00 there. UNDER CRON IT DECIDES THE DATE FIELDS TOO, not just the hour: the
  zone is what says which day-of-week an instant falls on, so a wrong offset can move
  `0 0 * * mon` onto Sunday.
  OMITTING IT MEANS THIS HOST'S OWN CLOCK — a person running this command in a terminal here means
  here — and so does an entry written before the field existed, which is why such an entry keeps
  firing at the moment it already fired at. An offset outside a day is exit 2.
  It only qualifies a rule, so `--edit --tz-offset` without `--at` or `--cron` is exit 2: a zone with
  no rule to be a zone OF would either restamp a rule the caller never touched or let a caller
  believe they set a zone that nothing applied. `--list` publishes each entry's
  `tz_offset_secs` and, beside them, the host's OWN `tz_offset_secs`, which is the only way a reader
  can tell what a bare time on that machine means.
  → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
- `--create` IS IDEMPOTENT ON `--op-id`. The entry id is `sched-` plus the operation id, so the
  schedules file is itself the record of the operation. An ssh reply can be lost, and the retry
  then finds the entry its own first attempt wrote and answers 0 with `changed: false`. An
  operation id already naming a DIFFERENT folder, rule or task is exit 1, because answering
  "already in that state" for it would report somebody else's task as this caller's. `enabled` is
  not part of that comparison: a create makes a task on, and turning one off is another verb.
  The id takes up to 64 letters, digits, `-` and `_`, because it becomes a key in pmd's own state
  file.
- `--enable` and `--disable` are ABSOLUTE, never a toggle. A toggle is not safe to retry. On a
  lost reply, reconcile by listing; never blind-retry a create or a toggle.
- `--edit` and `--delete` NEED `--expect`, the entry as `--list` printed it. The write lands only
  while the entry on disk still equals it IN EVERY FIELD (`id`, `folder`, `cron`, `task`,
  `enabled`), and anything else is exit 1. That is the stated conflict policy: a caller over ssh
  cannot share this host's lock, so the comparison happens HERE, under it. The whole entry is
  compared rather than only the fields being written, because a partial comparison leaves the two
  cases the dashboard's own `opened_with` does not cover: two people changing the SAME field, and
  a delete of an entry somebody else is editing. An `--expect` whose `id` is not the entry being
  changed is a usage error.
- THIS HOST INTERPRETS THE TASK. The rule is read against THIS machine's clock unless
  `--tz-offset` says otherwise, and `--folder` is validated and completed here, with this host's own
  `~`. A caller cannot confirm a path that exists only on its own machine, and reading the rule
  there would fire at the wrong hour. A folder this host does not have is exit 1, not a usage
  error: the arguments are well formed and the host refuses them.
- EVERY WRITE GOES THROUGH THE SCHEDULES-FILE WRITE LEASE and an atomic replacement, through
  `app::schedule::update_schedules`, the dashboard's own writer. A lease that is held and a lock
  that cannot be opened both COMMIT NOTHING, so both are the 3 family. An unopenable lock FAILS
  CLOSED rather than writing unlocked: proceeding without the lock is the one outcome that loses
  another dashboard's edit silently.
- `changed` AND `pmd_ready` ARE DIFFERENT FACTS, and both are on every document a run produced.
  `changed` says the file holds what was asked. `pmd_ready` says a supervisor is running to fire
  it, read from the daemon lease for `(registry, socket)`. pmd is the only thing that fires a
  task, so a task saved on a host with no pmd never runs.
- `--start-pmd` is a MODIFIER, accepted only with a write verb (`--list` is exit 2). With it, a
  committed write that leaves a task ON starts this host's pmd, which mirrors the dashboard's own
  save (`App::write_schedules`). Without it this surface only PROBES, exactly as
  `session --start-pmd` does, so a script starts no daemon by accident. A start that failed is
  named in `detail` and NEVER fails a committed write: the task is saved either way. A refusal and
  a write that leaves every task off start nothing.
- LIMIT, STATED: the document reports the SUPERVISOR, not the broker. pmd publishes a scheduled
  run as a spawn request and a broker claims it. pmd starts a headless broker for a waiting request,
  so a host with a pmd and no runnable `pmtui` beside it still runs nothing. A caller reads broker
  presence elsewhere.
- `--list` ALSO carries `last_runs`: what each task's LAST run came to, keyed by entry id —
  `{state, summary?, occurrence}`. Read from the receipt that run left, found by NAME rather than by
  scanning (`scheduler::occurrence_id_for` derives the request id from the entry and the occurrence
  the scheduler state records). It is dated by the OCCURRENCE, not by when the receipt was last
  written.
  BESIDE THE ENTRIES, NEVER A FIELD ON ONE: an entry is compared VERBATIM by `--edit --expect`, so a
  field added to it would refuse every optimistic edit against an older host and would be written
  into the schedules file as well. A task with no run has NO KEY rather than a null, and an older
  host sends no map at all; both read as "nothing to report". The READER bounds it
  (`fleet::bound_last_runs`): a run whose entry the same answer did not carry is DROPPED, so the map
  cannot outgrow the list `bound_entries` has already capped, and each summary is clamped and
  stripped of control, bidi and zero-width characters, because it is another machine's agent text
  drawn in a column on this terminal.
  LIMIT, STATED: a job that SUCCEEDS is retired and its transcript deleted, so this outcome is all
  that survives a successful run — the transcript itself is only readable while the product keeps
  the job (`session --job-log`).
  → `docs/decisions.md`, "a scheduled task's last run is read from the receipt it left".
- `--registry` precedence is `--registry`, then an ABSOLUTE `PMTUI_REGISTRY`, then the default,
  the same as `session` and `message`.
- The document ALWAYS carries `"command": "schedule"`, on every exit including 2. That is the
  version-skew discriminator, for the reason `session`'s is: an older pmtui answers
  `unknown argument "schedule"` with exit 2 and a new build's own usage error does too, so never
  tell them apart by error wording.
