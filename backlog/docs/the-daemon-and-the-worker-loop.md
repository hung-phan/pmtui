---
id: doc-18
---
# The daemon and the worker loop

This subsystem is the engine that keeps an AI coding session working a goal without a human
sitting on it. A headless daemon (`pmd`) is the metronome and the observer; a coding agent
(`claude` or `codex`) is the worker; a dashboard (`pmtui`) is the human's window and the place
answers are typed. The daemon decides *when* the agent is poked, *whether* the agent is alive and
busy, and *what* reaches the human; the agent decides what work to do. Everything durable lives in
files under `.project-state/`, so the daemon holds no authoritative memory and the world is rebuilt
from disk after any crash.

Seven specs, dated 2026-08-12 to 2026-09-19, describe this subsystem. They revise each other
heavily: the execution transport changed twice, the freshness watermark once, and one whole
milestone was withdrawn. This document states the current design in the present tense and keeps the
displaced designs under [Superseded](#superseded) so a reader is never unsure which is live.

## Contents

- [The two processes and what each owns](#the-two-processes-and-what-each-owns)
- [The persistent session](#the-persistent-session)
- [Two decoupled clocks](#two-decoupled-clocks)
- [The nudge](#the-nudge)
- [Busy versus idle](#busy-versus-idle)
- [The decision marker](#the-decision-marker)
- [Report identity and activity progress](#report-identity-and-activity-progress)
- [The ledger](#the-ledger)
- [Autonomy, risk and stops](#autonomy-risk-and-stops)
- [Answers and unblocking](#answers-and-unblocking)
- [Human-attached coexistence](#human-attached-coexistence)
- [Crash recovery, budgets and stalls](#crash-recovery-budgets-and-stalls)
- [Integrity rules](#integrity-rules)
- [Resume by conversation id](#resume-by-conversation-id)
- [The phase machine (dormant)](#the-phase-machine-dormant)
- [Testing](#testing)
- [Alternatives considered and rejected](#alternatives-considered-and-rejected)
- [Superseded](#superseded)
- [Not built](#not-built)

## The two processes and what each owns

```
                     ┌────────────────────────────────────────┐
                     │              pmd (daemon)              │
   unix socket       │  registry · sweep · policy · escalation │
 ┌──────────┐  ◄────►│  tmux Driver (trait) · state I/O        │
 │  pmtui   │        └───────────────┬────────────────────────┘
 │ (view/   │                        │ nudges, observes
 │ control) │                        ▼
 └──────────┘             ┌──────────────────────────────┐
      │ attach            │ tmux session pmloop-<id>-<h8>│
      └──────────────────►│  interactive claude / codex  │  ← one long-lived agent
                          └──────────────┬───────────────┘
                                         │ reads/writes
                                         ▼
                          .project-state/sessions/<id>/
                            state.json · needs-you.json · brief.md · …
```

- **`pmd`** is long-lived. It owns the registry, the per-session cadence clock, tmux session
  lifecycle, busy/idle observation, stall detection and escalation routing. Its in-memory state is
  a cache; the authority is on disk.
- **`pmtui`** renders the dashboard, answers stops, attaches to the live session and edits the
  human-owned files. It connects to `pmd` over a local unix socket (event stream plus command
  RPCs). There is no networked or multi-user control plane.
- **The agent** is one persistent interactive CLI process inside a detached tmux session, born once
  at session create and living for the session's lifetime. It does all the domain work and owns all
  of its own comms — the harness implements no Slack and sends no messages on the agent's behalf.

The daemon stops *being* the agent's execution and becomes only its metronome and observer. That
split is the central idea: "one conversation = one live `claude`."

### Identity

- A session's address is its registry id. `pmd` keys its runner map by `id`, and two registry rows
  may share a `root` with different ids, so several sessions may live in one folder.
- `ProjectPaths::for_session(root, id)` re-bases all state under
  `<root>/.project-state/sessions/<sanitize(id)>`. Every path helper resolves under the per-session
  directory with no scheduler change, and the lease becomes per-session automatically, which closes
  the two-drivers-in-one-tree hole.
- The agent's cwd stays the real `root`, not the state directory.
- The tmux session name is the no-seq family `pmloop-<sanitize(id)>-<hash8(id\0root)>`, namespaced
  apart from ad-hoc `pmchat-` sessions. A persistent session is one stable name; the per-wake seq
  family (`pmj-<…>-<seq>`) is not used.
- All of `pmd`, a `pmtui` attach and the chat-marker liveness probe must share the same private
  tmux socket (`-L <socket>`, default `pmd`), or the fork hole reopens.

### Module map

| Module | Owns |
|---|---|
| `registry` | the rows `pmd` manages: id, root, mode, tier, enabled, `conversation_id`, `cadence_s` |
| `state` | typed read/write over `.project-state/`; the only module that knows the on-disk schema |
| `tmux` | the `Driver` trait — `launch_interactive`, `send_keys`, `is_alive`, `has_clients`, `capture_tail`, `attach_command`, `attach_command_readonly`, `terminate`, `session_created`, plus `sanitize_name`/`hash8` |
| `job` / `job_engine` | the per-session loop: `JobScheduler::tick`, `drive`, `nudge`, `observe_marker`, `on_blocked`, `restore_from_disk` |
| `policy` | the pure risk-by-tier gate |
| `escalation` | routes an escalation to its transports by severity |
| `chat_lock` | the human-is-typing interlock |
| `daemon` | the sweep, the per-session lease, escalation re-emit and notify-once dedup |
| `ipc` | the `pmd`↔`pmtui` socket protocol |
| `clock` | injectable time, so loop tests are deterministic |

`policy`, `escalation`, the ledger writes, `chat_lock`, the budgets, the crash-recovery shape, the
lease and the whole attach/detach machinery are transport-independent. Only the execution transport
and the completion signal changed when the design moved to a persistent session.

## The persistent session

One agent process, created once, for the life of the session.

- **Launch** goes through `TmuxDriver::launch_interactive(session, cwd, argv)`, which is
  idempotent by name, checks `binary_on_path` first and re-checks liveness afterwards so a
  crash-on-start surfaces rather than looking like a healthy launch. It also calls
  `ensure_detach_key()` so the human's detach binding exists.
- **argv is the interactive CLI** — no `-p`, no `exec`, no `--output-format stream-json`. The agent
  runs its full-screen alternate-screen UI on a pinned conversation id minted once at create.
- **Environment** is exported, not merely set, so the variables survive an exit-to-shell fallback.
  The launch exports the session's identity and `ECC_GATEGUARD=off`; without that the worker stalls
  on the host's GateGuard hook. The command is delivered as separate argv tokens (`bash -c <cmd>`)
  so tmux `execvp`s the agent directly as the pane leader instead of wrapping it in `$SHELL -c`.
- **Write ordering** preserves the single-writer invariant: record the live session handle in
  `driver.json` *before* flipping the ledger `run`, and if the ledger write fails, `terminate` the
  session just launched. No live process may exist that the ledger does not know about.
- **Nothing kills the agent on a cadence tick.** The heartbeat is a keystroke, never a
  kill-and-respawn. The only things that end a session are the human closing or deleting the row,
  and a crash.

### Enter is one action

With one shared session there is no second conversation origin to arbitrate, so the dashboard's
four-way Enter router collapses to: ensure the session exists (`launch_interactive` is idempotent),
then `attach_command`. `Ctrl+q` detaches and the agent keeps running. A separate key opens a
read-only view of the same session. What survives of the old router is the chat-marker defer and a
"has not been launched yet" first-time branch.

## Two decoupled clocks

| Clock | Period | Cost | Purpose |
|---|---|---|---|
| Liveness sweep | 500 ms | zero tokens | observe markers, session liveness, timers; acquire the lease; call `JobScheduler::tick` |
| Work cadence | `cadence_s`, default 300 s (5 min) | tokens | decide when the agent is nudged |

The sweep *is* the heartbeat driver, so no external OS timer (launchd, systemd, cron) is needed —
the thing other harnesses need a timer for, this one already has. Between nudges a session parks
`JobRun::Monitoring { until }` and a sweep acts only when `now >= until`. `cadence_s` is
per-session, set in the create form, and a `monitoring` agent may self-schedule a longer nap.

Per sweep, `reconcile_one` acquires the per-session `driver.lock` `flock` lease and calls
`JobScheduler::tick`. The arms of `tick`:

| `run` | Action |
|---|---|
| `Idle` | nudge (subject to the gates below) |
| `Monitoring { until }`, due | nudge |
| `Monitoring { until }`, not due | stat the marker; if its mtime advanced, drive early; otherwise return immediately |
| `Running` | observe liveness and idle, and the marker |
| `Blocked { stop_ids, since }` | wait for a fresh human answer past `since` |

### Order inside `drive`

1. `ensure_session` — `AlreadyUp` falls through; `JustLaunched` returns here, which preserves the
   cold-start grace so the harness never reads a marker a still-booting agent has not written.
2. The human-present gate returns early, so no keystroke is ever typed into an occupied pane.
3. **Step 2.5 — `observe_marker`.** Parking is a state write with no keystroke, so it is safe under
   human presence in principle; the gate at step 2 still means a `Blocked` marker parks one tick
   later, after the human detaches. That one-tick defer is accepted and documented.
4. `capture_tail` plus busy/idle classification.
5. `nudge`, or park.

The mtime fast path in the not-due arm is the one seam decision called out as highest risk: without
it, a mid-cadence `blocked` marker waits up to the full 300 s before the human is paged. It is
bounded to a single `metadata()` call per sweep, and when nothing changed the behaviour is
byte-identical to returning `Monitoring { until }`.

## The nudge

When the cadence is due, the harness types the wake text into the live REPL.

**Precondition, all four:** `cadence due AND !chat_lock::is_active AND !has_clients AND
idle-at-prompt`.

**Delivery sequence**, which is load-bearing:

1. `send-keys -l -- <text>` — literal. For large or multiline text, `load-buffer` then
   `paste-buffer`.
2. **Sleep 100 ms.** This is the bracketed-paste guard; without the gap the text and the Enter can
   merge.
3. A separate `send-keys Enter`.

Then park `run = Monitoring { until: now + cadence_s }`.

**Deferring consumes no state.** A defer sends no keystroke, mutates no `run`, consumes no answer
and spends no budget. A `Monitoring`-due defer additionally resets the wall-clock window
(`window_start = now`) so a long human chat cannot trip a spurious "stuck after N hours".

**The nudge text** is the harness's, not the agent's: a fixed template plus the session goal. It
keeps the instruction that the agent uses its own tools and that the harness sends no messages, so
the agent keeps owning Slack. Pending context and answer text are appended and then cleared after
delivery.

## Busy versus idle

A keystroke into a busy pane queues and can merge with output, so the harness must never nudge
mid-response.

**Pane scraping is the primary signal.** Capture the last ~15 lines and classify:

- **Busy** if the tail contains `esc to interrupt` or `ctrl+c to interrupt`, or a Braille or
  asterisk spinner.
- **Idle** if the last line is a bare `❯` or `>` prompt.

This needs no mutation of the user's CLI configuration and works against the shipped engines as
they are.

**Backstops.** A stale spinner glyph can mask a wedged session, so a bounded "busy for longer than
N minutes ⇒ treat as a stall" check is tied to the existing `max_wall_clock_s` and
`stuck_threshold` budgets. Auth-401 and model-unavailable banners are short-circuited to an error
state *before* the busy check, so an unusable session is not read as working.

**A completed-turn signal without a marker** must still pass a two-observation stable-idle gate
before a corrective nudge is sent. One observation of an idle prompt is not enough.

## The decision marker

A persistent REPL idling at a prompt never exits, so there is no process exit and no terminal
result file to read. The agent therefore reports its own state by overwriting one stable file.

### Path

`ProjectPaths::needs_you()` → `<state_dir>/needs-you.json`, a sibling of `state.json` and
`brief.md`, inside the per-session directory. Per-session namespacing already isolates two loop
sessions that share a project folder.

**The agent is the sole writer.** The harness only `read`s and `metadata`s this path. It must never
`write` it, or the single-writer-per-file discipline breaks. This is the inverse of the ledger,
which only the harness writes.

### Schema

The `WakeReport` schema is the invariant of this subsystem; the detection mechanism around it is
swappable.

| Field | Type | Meaning |
|---|---|---|
| `state` | `working` \| `monitoring` \| `blocked` | the agent's own assessment |
| `stops` | `StopDraft[]` | only for `blocked` |
| `next_check_s` | optional integer | for `monitoring`, seconds to nap |
| `status` | string | one-line human-facing status |
| `conversation_id` | optional string | the codex id-capture backstop |
| `seq` | integer, `#[serde(default)]` | the worker's own monotonic stamp; audit data only — see [Report identity](#report-identity-and-activity-progress) |

`StopDraft` carries `{ kind, question, options, context_ref, risk_class }`. `kind` is a `StopKind`
snake_case variant: `publish`, `merge`, `confirm_done`, `ambiguity`, `stuck`, `expert_needed`,
`worker_stuck`, `capability`. `risk_class` is `low`, `medium` or `hard`.

There is deliberately **no machine `done`**. `WakeState` has three variants and `JobRun` has no
`Done`. The agent never self-declares the project finished; only a human closing or deleting the
session ends it.

`#[serde(deny_unknown_fields)]` rejects *extra* keys, not *missing* ones, so
`#[serde(default)]` fields keep older markers loadable.

### The instruction the agent is given

The nudge prompt carries the marker's absolute path — unambiguous regardless of the agent's cwd —
and this section, inserted before the pending-context append:

```
## Signal a decision point (write your machine report)

Whenever you reach a decision point — you need a human decision, you're now waiting
on something, or you just made progress — OVERWRITE this file with ONE JSON object
(this is how the harness sees your state; it does not read your chat):

  {MARKER_PATH}

Schema (write at ANY decision point, not only when you're about to stop):
  {
    "seq": <integer, STRICTLY GREATER than every seq you wrote before — use the
            current Unix time in seconds>,
    "state": "working" | "monitoring" | "blocked",
    "status": "<one-line human-facing status>",
    "next_check_s": <optional; for "monitoring", seconds to nap>,
    "stops": [                        // only for "blocked"
      { "kind": "<publish|merge|confirm_done|ambiguity|stuck|expert_needed|worker_stuck|capability>",
        "risk_class": "<low|medium|hard>",
        "question": "<what you need decided>",
        "options": ["..."],
        "context_ref": "<optional pointer>" }
    ]
  }

Rules:
- Bump `seq` every write; the harness ignores any marker whose seq is not higher
  than the last it processed.
- "blocked" means you cannot proceed without a human decision. The harness routes
  each stop through its risk policy and pages the human — you STILL reach out via
  your OWN Slack MCP as well.
- Writing the marker never stops you. Keep working after you write it.
```

The agent is also told to write the file atomically (temp file plus rename) and, on codex, to
report its conversation id in the first marker.

### Disposing a marker

`observe_marker(now, ledger, config) -> Result<Option<JobTick>>` returns `Some(tick)` when a bump
was disposed into a decision for this tick, and `None` when the caller should fall through to the
normal classify-and-nudge path.

```
stat needs_you(); if absent OR mtime unchanged  -> return Ok(None)
record mtime seen (in memory)
report = parse:
    a new revision                -> dispose it
    the same revision as disposed -> return Ok(None)      // consume nothing
    unparseable                   -> lenient_working(...)
```

Branches, by `report.state`:

- **`working`** — progress. Persist the new watermark, `last_status`, `continuations = 0`,
  `updated_at`; save; return `None` so `drive` falls through to the cadence heartbeat. A marker bump
  is not a human touch, so `wakes` and `window_start` are **not** reset.
- **`monitoring`** — a self-scheduled nap. `until = now + next_check_s.unwrap_or(cadence_s)`;
  persist the watermark, `last_status`, `continuations = 0`, `run = Monitoring { until }`; return
  `Some(JobTick::Monitoring { until })`, which **skips the nudge** this tick.
- **`blocked`** — draft one `OpenStop` per `StopDraft` with id `stop-<project_id>-<i>-<now>`, then
  route each through `policy::decide_kind(config.autonomy, kind, risk_class)`:
  - **Any escalating stop** ⇒ `open_stops = escalating`, `run = Blocked { stop_ids, since: now }`,
    `continuations = 0`; return `Some(JobTick::Escalated(ids))`, and the daemon notifies once.
    Co-drafted auto-flow stops in the same report are dropped.
  - **All auto-flow** ⇒ set `pending_context` to an auto-approved note listing the auto-flowed
    ids, `continuations = 0`, `run = Monitoring { now + cadence }`; return `None`, and the next
    `nudge` delivers the pending context and clears it.
  - **`blocked` with an empty `stops` array** ⇒ nothing routable; park `Stuck` with
    "agent reported blocked without a stop".

`lenient_working(now, ledger)` handles an unparseable marker: the mtime has already been recorded
as seen, so the same bad file is not re-counted every 500 ms. Bump `continuations` once for this
revision; at `continuations >= config.stuck_threshold` (default 3) park `Stuck` with "agent's
decision marker is unparseable"; otherwise save and return a short recheck
`Monitoring { now + BUSY_RECHECK_S }` so the file is re-observed promptly. A missing or malformed
report is never a silent stop.

**The write/read race** — the agent may be mid-write when the harness reads, producing partial
JSON. Hardening: on a parse error whose mtime is very fresh, treat it as "not ready" and recheck at
`BUSY_RECHECK_S` **without** bumping `continuations`; count it as malformed only after it stays
unparseable across a recheck.

## Report identity and activity progress

A worker-authored timestamp is not a safe freshness watermark. One future `seq` makes every later
valid marker look stale, and nothing in the agent's own tooling can be made to guarantee
monotonicity. Separately, a healthy foreground turn can produce changing tool output for longer
than the busy timeout and still be escalated, because only a marker reset the inactivity window.

Report identity and activity progress are therefore **independent signals**.

- **`pmd` assigns a monotonic generation** to each newly observed atomic marker revision. Generation
  is the scheduling authority.
- **File metadata plus a stable SHA-256 semantic fingerprint** deduplicates that exact revision
  across daemon restarts, while still counting a deliberate identical rewrite as a new wake.
- **The worker's `seq` remains full-fidelity audit data with no scheduling or authority role.**
- **Nudge debt, turn correlation and decider correlation all use the `pmd` generation.**
- **Normalized pane transcript changes restart only the busy inactivity window.**

The pane fingerprint **excludes** the composer and footer and any recognized live spinner or
interrupt row. Elapsed seconds, token counters, rotating placeholders and footer clocks therefore
cannot simulate progress. New command output, tool results and response text remain observable.

**Safety boundary.** Pane progress does not clear report debt, resolve decisions, change cadence or
authorize input. It only postpones the inactivity escalation.

**Recovery.** An older ledger with no recorded revision treats its currently represented marker as
consumed. A different current marker is accepted regardless of worker timestamp direction. The
first accepted report seeds the `pmd` generation from the existing disposed-report counter, so a
poisoned session recovers once its human-owned stop is answered, with no hand-editing of the ledger.

## The ledger

One file per session, written only by the harness, through an atomic write (temp, fsync, rename,
directory fsync).

`AgentLoopState` at `sessions/<id>/…/state.json`:

| Field | Role |
|---|---|
| `created_at`, `updated_at` | timestamps |
| `engine` | `claude` or `codex` |
| `conversation_id` | the resume anchor; the id the live session lives on |
| `cadence_s` | the nudge interval |
| `run: JobRun` | the scheduling stance |
| `open_stops` | the stops currently awaiting a human |
| `last_status` | the agent's last one-line status |
| `pending_context` | text to deliver on the next nudge, then clear |
| `continuations` | consecutive nudges with no marker progress |
| `last_marker_seq` / disposed-revision record | the persisted anti-replay watermark |

The watermark is persisted because an in-memory-only mtime would re-dispose the last marker after a
daemon restart. The in-memory `last_marker_mtime: Option<SystemTime>` need not persist — losing it
costs one extra read and parse that the watermark then no-ops.

`JobRun`:

| Variant | Meaning |
|---|---|
| `Idle` | nothing scheduled |
| `Monitoring { until }` | next nudge is due at `until` |
| `Running { session, … }` | a session-scoped handle: the stable session name plus a nudge-in-flight marker. Liveness and the idle timeout replace a per-wake deadline. |
| `Blocked { stop_ids, since }` | waiting for an answer dated after `since` |

There is no `Done` variant, by design.

The in-flight handle lives in `driver.json`, keyed on "is the one tmux session alive?" rather than
on which numbered wake is running.

`config.json` carries `autonomy` (the tier), `stuck_threshold` (default 3), `coordinator_lease_s`
(must be at least `step_timeout_s + 60`), `max_wakes`, `max_wall_clock_s` and the cadence knobs.

## Autonomy, risk and stops

Two inputs decide whether something reaches the human.

**The tier** (`config.autonomy`) is a single dial with two levels:

- **Standard** (default) — collaborative. Auto-resolves routine work and surfaces every important
  decision.
- **Autopilot** — hands-off. Auto-resolves nearly everything and runs until the human intercepts.

Legacy `config.json` files carrying `autonomy: guardian` still load, through a serde alias to
Standard, which is behaviourally identical.

**The risk class** on each stop:

| Risk class | Examples | Behaviour |
|---|---|---|
| `hard` | publish, deploy, merge or land, credentials, payments, destructive or irreversible, `confirm_done` | **Always escalate, at every tier.** No tier can auto-flow these. |
| `medium` | a non-obvious design fork, a dependency choice, scope expansion | Escalate unless Autopilot. |
| `low` | naming, a defensible either-way detail, retrying a flaky worker once | Auto-flow. |

`effective_risk(stop)` is **Hard** if `kind ∈ ALWAYS_HARD_KINDS` — `publish`, `merge`, `land`,
`deploy`, `confirm_done`, credentials, payment, destructive, plus `stuck` and `capability` — and
otherwise the risk class the agent labelled. `stuck` and `capability` are hard precisely so
Autopilot can never auto-ship unverified work or proceed without a tool it needs.

`decide(tier, risk)`: Hard escalates at every tier including Autopilot; Autopilot auto-flows Medium
and Low; Standard escalates Medium and auto-flows Low.

The daemon re-derives the hard floor as a safety net even when the agent mislabels `risk_class`.
That is the safe-by-construction property: judgment lives in the agent, determinism lives in the
daemon.

**Stop to risk, as the agent is told to label them:** `publish`, `merge`, `confirm_done`, `stuck`
and `capability` are Hard; `ambiguity`, `worker_stuck` and `expert_needed` are Medium.

**Auto-flow** means the harness synthesizes an answer (`answered_by = "auto_flow"`), records a
source-attributed note in `decisions.md`, and the next nudge carries it as pending context.

A stop only sets `Blocked` after all independent runnable work is exhausted; independent work keeps
the session working.

**Loudness** scales with risk class and tier: the dashboard badge always; a desktop notification
for medium and above; an external channel for hard, through the agent's own comms rather than the
harness's.

`confirm_done`, `publish` and `merge` never infer acceptance from silence.

## Answers and unblocking

The human answers in `pmtui`, which writes `answers.json`:

```jsonc
[
  { "stop_id": "stop-2026-08-12-01", "answer": "B", "note": "use the queue-backed path",
    "answered_by": "user", "answered_at": 1786519100 }
]
```

`on_blocked` consumes an answer only when `answered_at >= since`, which is the stale-answer guard: a
stop parked now cannot be unblocked by an answer recorded before it. On a fresh answer the harness
clears `open_stops`, resets `wakes` and `window_start`, and nudges with the answer text appended to
the wake prompt, on the same conversation. It re-defers the resume nudge when a human is present.

A marker-fed `Blocked` unblocks identically to a harness-parked one, because both set `stop_ids` to
the `OpenStop` ids and `since = now`.

Escalation re-emit and notify-once dedup live in the daemon and are unchanged by any of this.

## Human-attached coexistence

The human and the heartbeat target the *same* tmux session, so the gates below are the whole
arbitration. The fork-guard apparatus that existed to arbitrate two racing sessions is unnecessary.

**The chat marker** at `sessions/<seg>/.daemon/chat.json` = `{ pid, since }`:

- `pmtui` writes it immediately before it launches or attaches, and clears it on exit, on every
  path.
- `chat_lock::is_active` is the primary gate, consulted at every defer site. It is re-keyed on tmux
  liveness so it survives a detach, and it fails **safe to defer**.
- **Self-healing:** a marker whose `pid` is no longer alive (`/proc/<pid>` gone), or whose `since`
  is older than a generous staleness cap, is treated as released and unlinked. A `pmtui` crash can
  never wedge the loop off forever.
- It never reaps an attached session.

**`has_clients`** is the second gate: if a client is attached right now, defer even when the chat
marker is somehow absent.

**TOCTOU.** `pmtui` writes the marker and then re-reads the ledger `run`; if a wake started in the
same sweep it aborts with "a wake just started — try again". The daemon checks the marker before it
sends keys. The residual sub-millisecond cross-process window is benign: a second resume makes the
engine report the session busy and the wake backs off. It does not corrupt state. A true lease
handshake is a noted follow-up.

**Closing mid-wake** kills the pane, like an interactive delete, and retains the per-session state.

## Crash recovery, budgets and stalls

- **One driver per session.** The per-session `driver.lock` `flock` lease is acquired before any
  drive. The in-memory runner map prevents `pmd` double-driving; the lease prevents a second
  process from doing it.
- **Daemon restart.** `restore_from_disk` rebuilds `Running` from the per-session `driver.json` and
  the ledger rather than relaunching, re-attaches to the live session, and resumes `Blocked`
  **without** re-notifying. No double-spawn.
- **Three bounded budgets** — `max_wakes`, `max_wall_clock_s`, and a per-wake timeout. All three
  **escalate** ("still running after N — close?"). None auto-terminates. Unbounded session lifetime
  is the price of human-only done, so the escalating budgets are what make it safe.
- **Failure backoff.** A failure path bumps a counter, backs off exponentially, and raises a bounded
  `Stuck` escalation at the ceiling rather than retrying in a tight loop.
- **No-progress stall detection** uses the pane inactivity window described above, not the marker
  alone.
- **A poisoned session** — one that repeatedly fails to start — is paused and surfaced, never
  silently retried. Recovery is through answering its human-owned stop, not by editing the ledger.

## Integrity rules

These hold across every revision of the design.

- **Atomic durable writes.** Temp file, fsync, rename, directory fsync, through one writer per
  control file.
- **Single writer per file.** The harness writes the ledger and the human-owned files; the agent
  writes the marker and artifacts. Neither writes the other's.
- **Worker proposes, harness disposes.** The agent never writes control state. An illegal control
  state is unrepresentable from the agent's side.
- **Schema strictness.** `deny_unknown_fields` plus a `validate()` that reproduces the if/then
  invariants, so a drifted schema fails loudly rather than wedging the loop.
- **Never blanket approval.** The denylist is enforced in the approval-granting code path, not only
  in the prompt text.
- **Control decisions read files, never pane text.** Pane capture is for the live view, for
  busy/idle classification and for attaching diagnostics to a stall — never for deciding what the
  agent meant.
- **Operations idempotency journal.** Every external mutation — branch, push, draft CR, publish,
  merge, post — happens at most once across crashes. It is keyed on a deterministic unique key
  (for example `draft-cr:<review-unit>:<slice_id>`, where the review unit is the sorted,
  percent-encoded package names joined with `+`), persists `pending` **before** the network call,
  reconciles before any retry, and moves monotonically from `pending` to `completed` or `failed`.
- **Lease identity.** The owner record carries `(run_id, session_id)` and is renewed before any
  dispatch, with `coordinator_lease_s >= timeout + 60` so a killed unit cannot hold a stale lease
  past the next attempt.

## Resume by conversation id

The harness never calls a model API and holds no API key. It shells out to the already
authenticated CLIs, and every re-entry into a session is a resume by explicit conversation id —
never `--continue`, never `--fork-session`.

**claude.** The id is caller-chosen, so it is known at create: mint a UUID and pin it on the first
launch with `--session-id <uuid>`. Resume with `--resume <uuid>`. **`--no-session-persistence` must
not be passed** — with it, nothing persists at all.

**codex.** There is no caller-chosen id. The id is assigned by the engine and must be captured — from
the `--json` stream on the first run, or from the first marker's `conversation_id` field. Until it
is captured, `conversation_id` is `None`. Resume with `codex exec resume <id>` (headless) or
`codex resume <id>` (interactive); `--last` is a fallback that is ambiguous in a shared folder.
Because of that ambiguity, codex was gated to one session per folder until id capture is proven,
while claude supports several per folder from day one.

`worker::build_command` takes `enum Resume { Fresh { session_id: Option<String> }, Continue(String) }`
and preserves the `--` separator with the prompt as the trailing positional argument.

### Spike evidence

- **2026-08-13, claude.** `claude -p --session-id <uuid> -- "…BANANA-4287…"` followed by
  `claude -p --resume <uuid> -- "what codeword?"` returned `BANANA-4287`. Resume by a chosen id
  round-trips the full context, headless, without `--no-session-persistence`.
- **2026-08-13, codex.** `codex exec resume [SESSION_ID] [PROMPT]` confirmed, by UUID or thread
  name, with `--last` as a fallback.
- **2026-08-14, interactive resume is first-class on both engines, not gated to `-p`/`exec`.**
  `claude -r/--resume [value]` is documented as "Resume a conversation by session ID";
  `codex resume [SESSION_ID]` as "Resume a previous **interactive** session". Proven end to end:
  a headless create turn, a headless resume turn, then `claude --resume <uuid>` interactive in a
  tmux pane launched a live REPL displaying **both** prior headless turns and sat at an interactive
  `❯` prompt. That is exactly "attach and chat on the conversation the loop drives".
- **2026-08-12, tmux 3.6a.** `new-session -d`, `send-keys`, `has-session`, `kill-session` and
  `capture-pane` are all available. `capture-pane` on a freshly detached session returns empty, and
  scraping a live TUI pane with its ANSI and redraws is unreliable — which is why control decisions
  read files.

## The phase machine (dormant)

A second run mode, `Mode::Auto`, drives a project through a fixed phase sequence rather than a
free-form goal. The 2026-08-13 addendum **displaced it from the create form** when the single
autonomy dial was adopted: the code is kept intact, dormant and revivable later as a separate
"Project" mode, but no create-form path seeds it. It is documented here because the loop borrows its
integrity rules and because reviving it is an open option.

Its shape: per sweep tick, the harness reads phase and posture, assembles the phase prompt,
dispatches one detached worker, verifies the result against repository evidence, and advances at
most one transition.

**Phase and posture are orthogonal.** `phase` is the *what* (intake…done); `run.posture` is the
*scheduling stance* (`Working`, `Monitoring`, `NeedsYou`, `Done`). Both carry a "done" token and
only `confirming → accept` flips both. Modelling them as one field is named as the single biggest
correctness risk.

`enum Phase { Intake, Research, Design, Plan, Implement, Review, Cr, Confirming, Done }` (serde
lowercase; `Cr → "cr"`). Transitions are an explicit allowlist `can_transition(from, to, &Guards)`.

| Phase | Advances when | To | Stop kinds |
|---|---|---|---|
| **Intake** | config validated, `brief.md` written, approvals recorded and echoed back; first start only | Research | ambiguity |
| **Research** | no topics outstanding (every unknown answered with sources) | Design | capability |
| **Design** | `design.md` landed and linked in `CURRENT.md`; gate auto-waived | Plan | ambiguity, publish, stuck |
| **Plan** | `plan.md` landed AND `task_cursors == []` (implement owns reservation); gate auto-waived | Implement | ambiguity, publish, stuck |
| **Implement** | slice complete (every task accepted and digested) → Review; recovery edge → Plan | Review, Plan | worker_stuck, ambiguity, capability |
| **Review** | verification PASS with evidence → Cr; at `attempts >= stuck_threshold` raise `stuck` **without leaving** Review | Cr | stuck, capability, worker_stuck |
| **Cr** | plan exhausted (`task_cursors` empty, no slice pending) AND all `crs[]` terminal → Confirming; else another slice → Implement | Implement, Confirming | publish, merge, ambiguity, worker_stuck, stuck |
| **Confirming** | `[A]` accept → Done; `[B]` new direction → Research; `[C]` or silence → stay; a false fire-condition on entry self-corrects back | Done, Research, Cr, Implement, Plan | confirm_done |
| **Done** | never self-advances; a fresh user ask reopens → Research | Research | — |

Guards are named predicates: `topics_remain`, `slice_boundary_reached`, `plan_exhausted`,
`all_crs_terminal`, `another_slice_remains`, `confirm_decision`, `attempts >= stuck_threshold`.
**Confirming recomputes its fire-condition on entry first**, which is the safety net against a
premature "done" with open reviews. `cr → done` is hard-rejected in code, not merely absent from the
allowlist.

**State model additions.** `phase: Phase` with `phase == Done ⇔ posture == Done`;
`run: Run { active, posture, owner, wake_condition, next_check, updated_at, session_id,
continuations, max_continuations }` with invariants `active ⇒ owner/wake/session set`,
`monitoring|needs_you ⇒ next_check`, `working ⇒ next_check == None`, `needs_you.owner` must be an
`open_stops[].id`, `posture Done ⇒ active == false` and all handles null;
`task_cursors: Vec<TaskId>` (unique — `[]` at the plan-to-implement handoff and at done, length 1 is
sequential, length 2 or more is one parallel group, and **completion is proven by a digest, never a
bool**);
`crs: Vec<Cr { id, slice_id, kind: {Monorepo, Github}, branch, base, status: {Draft, InReview,
ChangesRequested, Approved, Landed, Abandoned}, tasks, packages, last_polled, poll_cadence }>`
where "open" means status is neither `Landed` nor `Abandoned`;
`open_stops: Vec<OpenStop { id, kind, channel, context_ref, authorized_responders, message_id,
first_posted, last_polled, last_seen_reply_ts, status: {AwaitingReply, Held} }>`, removed rather
than flagged on resolution;
`review_state: Option<{ slice_id, signature, attempts, updated_at }>` — the **single**
verification-retry counter shared by Review and the Cr fix loops, keyed on `(slice_id, signature)`,
reset to 1 by a new slice or signature, firing `stuck` at `attempts >= stuck_threshold`;
`operations: Vec<Operation { id, key, status, started_at, … }>`, the idempotency journal.

**The worker contract.** Per phase unit the harness builds the prompt (playbook text compiled in
via `include_str!`, plus injected context, plus a required-output contract), resolves the route
(claude by default, codex for mechanical tasks; a `Package:` annotation sets the worker cwd; a
`Parallel-with` annotation makes the worker fan out internally), and spawns detached:

```
env -u CLAUDECODE claude -p --permission-mode <plan|acceptEdits> \
  --no-session-persistence --output-format stream-json --verbose \
  --forward-subagent-text [--add-dir …] -- <prompt>

codex -a never -s workspace-write exec --ephemeral [--add-dir …] -- <prompt>
```

The stream-json trace goes to `steps/<seq>.log`, the exit code is the done-signal, and the worker is
instructed to write `steps/<seq>.result.json` as its final action. The whole thing is bounded by GNU
`timeout` set below the renewed lease.

`WorkerResult { proposed_transition: Option<Phase>, stay: bool, stops: Vec<StopDraft>,
artifacts_written: Vec<Path>, operations: Vec<OpIntent>,
digest: Option<CompletionDigest { task_ids, commit_ref, tests, files }>, notes }`.

**Verification, not trust:**

- **Code phases** — repository evidence is the acceptance gate: git diff scope, changed files within
  the task, required tests added and passing, the commit exists. Exit 0 or a self-claim is never
  acceptance.
- **claude workers** — the stream-json trace must prove an ordered chain: a successful
  `superpowers:test-driven-development` Skill result in a strictly earlier assistant record than a
  successful Agent or Workflow result, matched by `tool_use_id`
  (`name == req || name.ends_with("__" + req)`). Read-only routes (permission mode `plan`) drop the
  Skill requirement. codex and async routes get repository evidence only, with no trace validator.

**Disposal.** Validate the proposed transition against `can_transition`, apply the operations
reconcile, then commit all control state. A missing or unparseable result, a failed proof, a timeout
(exit 124 or 137) or a repository contradiction ⇒ **keep the cursor and raise `worker_stuck`**. A
proposed illegal transition ⇒ an `ambiguity` or `stuck` stop — never silent obedience.

**Exit codes in this mode:**

| Code | Meaning |
|---|---|
| 0 | clean unit |
| non-zero | failed unit — re-run from the last durable state; after `N` consecutive failures (default 3) escalate `stuck` with the captured pane tail and log |
| 124, 137 | GNU `timeout` killed it — treated as `worker_stuck` |

**Phase gates are always auto-waived at every tier.** Design and plan approval is never a stop. Tier
gating governs only the soft stops.

**Top risks named for this mode:** conflating phase with posture; a `cr → done` leak or premature
confirming; trusting worker self-claims; an incomplete operations journal causing double external
actions after a crash; prompt or result-schema drift wedging the loop; a safety regression from
tiering, where Autopilot auto-flows an `ambiguity` and silently picks a default fork (bounded and
logged); and a synchronous worker freezing the single-threaded daemon — which is why it **must** use
the detached tmux substrate and never a literal blocking `claude -p`.

## Testing

- **Unit, over fakes.** A `FakeDriver` and a `FakeClock` make every loop transition deterministic.
  The pure pieces — `policy`'s exhaustive tier-by-risk table, the marker parse and round-trip, the
  argv builders, the operation-key derivation and reconcile, `can_transition` with every guard and
  the `cr → done` reject, the `validate()` invariants — are tested without a process or a terminal.
- **Marker cases** to cover: a fresh hard `blocked` marker escalates exactly once and a second tick
  re-emits without re-appending stops; a stale or equal revision is ignored and consumes nothing; a
  malformed marker bumps `continuations` once, rechecks at `BUSY_RECHECK_S`, and reaches `Stuck` at
  the threshold without double-counting the same file; `monitoring` with `next_check_s` parks and
  records **zero** nudges; `working` nudges once and keeps the cadence; an auto-flowed low-stakes
  stop sets `pending_context`, which the next nudge delivers and clears; an answer past `since`
  resumes a marker-parked `Blocked`; and with a human present a fresh `blocked` marker fires no
  keystroke and parks one tick later.
- **Integration, on real tmux.** Throwaway sessions on a private socket. A green unit suite cannot
  prove terminal arguments, pane classification, process lifecycle, rendering or input delivery.
  Assertions to make live: one `pmloop-` session survives a detach; a nudge lands only when the pane
  is idle and unattached; the chat marker defers.
- **Fault injection.** Kill the pane mid-turn, corrupt the ledger, stall a turn, restart the daemon.
  Assert the lease frees, the cursor is kept, the next sweep resumes from intact state, and there is
  no double-drive and no double external action.
- **Gated end-to-end.** A real run that self-skips when `claude`, `gh` or `tmux` is unavailable.

## Alternatives considered and rejected

| Area | Alternative | Why rejected |
|---|---|---|
| Wiring | An in-session cron or Stop-hook loop that drives the session from inside | There is no external process watching all projects, confirming each is doing the right thing, and routing attention by stakes. The supervisor must be outside. |
| Heartbeat | Starve the scheduler so the skill falls back to `/loop` | The fallback still *is* a self-drive mechanism, so it never cedes control. Fragile and dishonest. |
| Heartbeat | An external OS timer (launchd or systemd) running a heartbeat script | Unnecessary — the 500 ms sweep already is a long-running supervisor. |
| Execution | A degenerate single "work" phase on the phase machine | Fights `dispose`'s repository-evidence gates, which a free-form goal cannot satisfy. |
| Execution | A detached long-runner with no re-invocation | No re-invocation is not a heartbeat, and it loses the timeout safety net. (Later partly re-adopted, in the narrow form of a live session that is nudged rather than respawned.) |
| Execution | A literal synchronous `claude -p` call from the sweep | Freezes the single-threaded daemon. |
| Control channel | Reading pane text to make control decisions | `capture-pane` returns empty on a freshly detached session and scraping a live TUI with ANSI and redraws is unreliable. Pane text is diagnostic only. |
| Real coordinator | **A. Projection shim** — a wrapper that runs the installed skill for one pass and projects its `state.json` into the harness's contract files | Withdrawn wholesale. The owner redirected: the harness *is* the coordinator, with no runtime dependency on the skill. |
| Real coordinator | **B. Native-schema driver** — teach the harness to read the skill's `state.json` directly | Couples the harness to the full skill schema and re-implements its invariants on the reader side; a schema change in the skill breaks the harness. |
| Real coordinator | **C. Reimplement a single-step coordinator from scratch** | Throws away a mature phase machine, worker routing, comms and crash recovery, and re-earns all their bugs. (The native-harness design later did own the loop in Rust, but by borrowing the playbook prompts as text rather than starting blank.) |
| Blocked signal | A sentinel line in the transcript, `<<PM_STOP {json}>>`, scraped from the pane | Free-form output is lossy and racy, and the model may reword it. Use only if the marker file proves unreliable. |
| Blocked signal | An idle-at-prompt heuristic as the primary detector | It knows the session is stuck but not the stop's `kind` or `risk_class`, so it can only raise a generic stop that floors to Medium. That loses scope fidelity. Backstop only. |
| Freshness | Asking the model to write timestamps more carefully | Correctness cannot depend on prompt compliance. |
| Freshness | Raising the busy timeout | Delays detection without distinguishing work from a wedge. |
| Progress | Raw spinner or footer changes as a progress signal | Their clocks advance while the work is stuck. |
| Progress | Git changes or external monitoring as the progress signal | Neither describes terminal activity, and both add unrelated authority. |
| Marker polling | A short post-nudge "observe cadence" so a blocked marker is seen sooner | Risks nudge spam. |
| Marker polling | Accepting up-to-cadence latency | A blocked agent would wait ~300 s for the human to be paged. |
| Agent `seq` | Telling the agent in the prompt which stamp to use next | Couples the prompt to ledger state, and the agent may still not comply. |
| Mode migration | Add `Mode::AgentLoopLive` alongside the old path and A/B them | More code and dual maintenance, for a model the owner had already firmly chosen. Keep the enum name and replace the execution, which also avoids a config migration. |
| Create form | Keeping a separate raw "Terminal" kind alongside the collaborative loop | Retired in favour of one meaning for the word. |
| Create form | Keeping "kind" and "tier" as two controls | They are the same axis. The kind was only a preset for the tier's default and carried no other behaviour, so "Autonomous + Standard" was a contradiction. |
| Tiers | Keeping a third `Guardian` level | `policy::decide` treated Guardian and Standard identically — only Autopilot special-cases Medium risk — so it was dead weight. |
| Done | Any machine-writable "done" | Done is human-only: the human confirms, or closes or deletes the session. The agent never self-declares it. |
| Budgets | Auto-terminating at a budget ceiling | The budgets escalate instead, so an expensive session asks rather than vanishes. |

## Superseded

Each item names what replaced it and why. A reader looking at old code or an old journal entry will
find these; none of them is the live design.

- **The daemon-driven step loop** (2026-08-12 daemon design) — a coordinator that did one unit per
  invocation and exited, with the daemon spawning the next step into a fresh daemon-owned tmux pane
  on a ~5 s tick. Its state machine was
  `idle → spawning → running → evaluating → {spawning | waiting | escalated | done}`, keyed off
  `step.json.status` ∈ `{awaiting_next, monitoring, needs_you, done}`. *Replaced by* the native
  harness, which owns the phase machine in Rust; then by the persistent session, where the cadence
  is a keystroke into a living process rather than a spawn.
- **The `step.json` protocol** — `{ id, status, next_action, next_check, started_at, ended_at,
  exit_reason }`, where `id` was a monotonic step counter the daemon watched for advance and
  `exit_reason ∈ {clean, failed, timeout}` was written by the daemon on an abnormal exit.
  *Replaced by* `run.posture` in the phase machine, and then by `WakeReport` plus `JobRun`.
- **The reference coordinator** — a toy bash script advancing a three-step project
  (`awaiting_next → needs_you → done`) to prove the loop, retained afterwards as the integration
  fixture. *Replaced by* real engines behind `FakeDriver` unit tests and gated live tests.
- **`pm-lock.sh` as the coordinator lease.** *Replaced by* the per-session `driver.lock` `flock`
  lease, which `ProjectPaths::for_session` makes per-session automatically.
- **Milestone 5's projection shim — WITHDRAWN in full** (2026-08-12 real-coordinator design). It
  proposed `pm-coordinator-step.sh` as the project's `coordinator_cmd`, running the installed
  `project-manager` skill for one pass, projecting `run.posture → step.json.status`
  (`working→awaiting_next`, `monitoring→monitoring` plus `next_check`, `needs_you→needs_you`,
  `done→done`), mapping `open_stops[]` into a `stops.json` with a derived `risk_class`
  (`publish`/`confirm_done` → hard; `worker_stuck`/`stuck`/`expert_needed` → medium; `ambiguity` →
  medium by default), and draining `answers.json` into the skill's reply handling. It required a new
  `PM_EXTERNAL_DRIVER=1` seam *inside the installed skill* to suppress that skill's own heartbeat
  registration. *Withdrawn because* the owner redirected: the harness should be the coordinator,
  with no runtime skill dependency and no API key. It is kept only as decision history.
- **The ephemeral per-wake worker for the loop** — a fresh headless
  `claude -p --output-format stream-json` process per cadence tick, in a `pmj-<id>-<hash8>-<seq>`
  session, which exited after one step and wrote a terminal `steps/<seq>.result.json`. With it came
  the per-wake `seq` counter, per-wake `deadline` and `step_timeout_s`, a per-wake minted UUID, the
  resume-anchor adopt-and-de-poison block, per-wake exponential backoff on
  `Observation::Completed{exit_code}`, and the `steps/<seq>.{done,log,result.json}` artifacts.
  *Replaced by* the persistent session: between wakes there was nothing running and nothing to
  attach to, and the dashboard could only say "no wake running right now — runs every 300s", which
  the owner called unusable.
- **`--no-session-persistence` on the loop's worker argv.** *Dropped* — with it, nothing persists
  and resume by id cannot work.
- **`--continue` and a `has_prior_session` probe for attaching.** *Replaced by* resume by the stored
  `conversation_id`.
- **The "poll STAYS" ruling** (2026-08-14 addendum) — which itself superseded an earlier
  ledger-only pivot to a persistent session. It held that the ephemeral per-wake poll was correct
  and that the real gap was only a missing on-demand chat capability, on the clarification: *"i
  don't want to kill the poll. The poll make sense, i complain unusable because the app i can not
  use to chat like normal claude or codex when i need to."* *Reversed by* the 2026-08-15 persistent
  design, which re-adopted the previously offered "wake drives the live session in place via
  send-keys" model.
- **The four-way Enter router** (`Watch` / `Chat` / `CreateAndChat` / re-attach), the lease dance
  around launching a chat, the `reattach` and `run_is_running` guards, and the ledger-versus-registry
  `effective_id` reconciliation. *Replaced by* "ensure the session exists, then attach", because
  with one shared session the two racing conversation origins those guards arbitrated no longer
  exist.
- **`UiMode::WakeView` and the stream-json transcript parser, for the loop.** *Demoted, not
  deleted:* the interactive session emits an ANSI TUI rather than newline JSON, so the log source
  dries up for the loop. They remain usable for the phase machine, which still logs stream-json. The
  loop's read-only view becomes `attach-session -r`. A repainting alternate screen has no linear
  scrollback, so the append-only scroll model does not transfer either — the loop wants a live
  mirror, not a transcript.
- **The worker-authored `seq` as the durable freshness watermark** (superseded 2026-09-19 by the
  `pmd`-assigned generation plus the SHA-256 semantic fingerprint). One future worker timestamp made
  every later valid marker look stale. `seq` survives as audit data with no authority.
- **The marker as a reset for the inactivity window.** *Replaced by* normalized pane transcript
  change, so a healthy long foreground turn is no longer escalated merely for exceeding the busy
  timeout.
- **`Tier::Guardian`** (removed in S8). Legacy configs still load through a serde alias to Standard.
- **The create form's separate "kind" control** (removed in S7) — `ProjectKind` deleted and
  `submit_create` collapsed to one path seeding the loop at the form's tier.
- **The raw hand-driven `Mode::Interactive` create path** (attach and type) — retired from the
  create form; "Interactive" now means the collaborative loop.
- **`Mode::Auto` as the "Autonomous" offering** — displaced by the loop at Autopilot. The code stays
  intact and dormant; see [The phase machine](#the-phase-machine-dormant).

## Not built

A spec is a proposal written before the work. These parts of these specs read as never built,
abandoned, or deferred with no completion recorded. Each names its source.

- **Hook-driven busy status** (2026-08-15 persistent design, §4a option 2; Slice 3). Injecting a
  handler into the engine's `settings.json` for `UserPromptSubmit` (running) and `Stop` (waiting),
  which writes a status file the harness reads within a freshness window, falling back to pane
  scraping when stale. It is the authoritative turn-edge signal and is described as strictly better
  than scraping, but it mutates the user's own CLI configuration and the spec leaves acceptance as
  an open question for the human. Pane scraping is what the design proceeds with.
- **A `capture-pane -e` ANSI mirror** for the read-only view, which would need a new dependency such
  as `ansi-to-tui` (same spec, §3 and Slice 4). `attach-session -r` is the chosen v1.
- **The `pmloop-` versus `pmchat-` naming question** (same spec, §9 open question 4) is left open,
  with a recommendation to promote `pmchat-` to *be* the loop session for maximal simplicity.
- **Slice 2's disposer and seam** (2026-08-15 slice-2 design) are a task plan with acceptance
  criteria and no recorded completion: `observe_marker`, `lenient_working`, the in-memory
  `last_marker_mtime`, the un-discarded `config` threaded through `drive`, the step-2.5 call, the
  mtime fast path, and the nine listed tests.
- **De-poison self-heal** (same spec, open question 5) — explicitly deferred. A bad `--resume`
  launch never writes a marker, so the marker path cannot fix a poisoned adopted seed; the
  `seed_discarded` gate in `resolve_conversation_id` was dropped and not replaced.
- **S5 of the agent-loop plan** (2026-08-13) — the answer round-trip, human-close-as-done, the
  budgets and the hardening. The escalating budgets are specified but their slice carries no
  completion.
- **CHAT-C** (2026-08-14 addendum) — the "paused for chat" dashboard indicator and keybar copy,
  marked optional polish.
- **codex conversation-id capture** is best-effort throughout. The 2026-08-13 spec lists it as
  unverified; the slice-2 spec adds persisting `report.conversation_id` when the ledger's is `None`
  and telling codex to report it in the first marker, while noting that codex actually populating it
  stays best-effort. Multi-session-per-folder for codex is gated on it.
- **Whether the agent's Slack MCP loads in a headless run** (2026-08-13, S0 follow-up) is listed as
  still to verify.
- **A true lease handshake** for the chat interlock (2026-08-14 addendum) — named as a follow-up,
  not v1; the sub-millisecond TOCTOU window is accepted instead.
- **A git worktree per session** (2026-08-13 risks) — two sessions in one folder edit the same
  working tree concurrently. The spec leaves it as "may need a worktree per session, or make it the
  human's responsibility".
- **Desktop notification on this host** (2026-08-12 daemon design, open question) — the mechanism
  (for example `notify-send`) is to be detected, degrading to dashboard-only when absent.
- **From the native harness (2026-08-12), explicitly out of scope for v1 and carrying no later
  status:** Slack comms and expert outreach; async or detached codex workers, which are the only
  source of a `monitoring` posture in that mode; monorepo and multi-package review isolation (the
  `CrKind::Monorepo` enum variant exists for it); the full three-hash checkpoint seal over control,
  material and journal; and the N-lens adversarial-verify panel, of which v1 keeps only the
  repository-evidence gate plus a single refutation pass on risky surface.
- **Also from the native harness, with no completion recorded:** the intake interview in `pmtui`
  (the one non-code phase, a harness-owned interview borrowing the skill's prompt-to-field table and
  the never-blanket-approval question verbatim as UI text); the `cr` phase over `gh` with the
  operations journal; and its gated end-to-end integration test. The whole mode is dormant in any
  case.
- **Playbook drift tracking** against the upstream skill (same spec) — the prompts are copied in and
  drift-frozen with a header recording the source commit, but no mechanism for noticing upstream
  drift is designed.
- **A per-phase confirmation or a Low-escalating tier** (same spec) — deferred to whenever its slice
  starts, and moot since Guardian was removed.
