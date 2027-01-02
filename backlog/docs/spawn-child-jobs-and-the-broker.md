---
id: doc-19
---
# Spawn, child jobs and the broker

An agent working inside a pmtui session sometimes wants to hand an independent piece of its work to
another agent. It cannot create a session itself: an Autopilot Codex worker runs with
`--sandbox workspace-write --ask-for-approval never`, so `$HOME` is read-only, it cannot ask for
approval, and `~/.config/pmd/registry.json` is out of reach. Only the session's own workspace and
`/tmp` are writable. Spawn closes that gap with a request file the sandbox can always write, a single
leaseholding broker that turns a request into a child, and a durable receipt the parent polls for the
answer. The child is a bounded headless job: it runs in tmux, reports a structured result and exits.

This document consolidates five specs: the v1 command design (2026-09-29), the v2 child-jobs delta
(2026-10-01), the broker host port (2026-12-21), the unreadable-receipt disposition (2026-12-22) and
forget (2026-12-22). Each was written before its work, so nothing here asserts that the product has
it. Where a later spec revised an earlier one, the current design is stated in the present tense and
the earlier one appears under [Superseded](#superseded).

## Contents

1. [Decisions](#decisions)
2. [Session identity](#session-identity)
3. [The command surface](#the-command-surface)
4. [Request and receipt files](#request-and-receipt-files)
5. [What the command prints](#what-the-command-prints)
6. [The broker](#the-broker)
7. [Launch outcomes and launch state](#launch-outcomes-and-launch-state)
8. [Staged rows](#staged-rows)
9. [Crash and takeover recovery](#crash-and-takeover-recovery)
10. [The child is a job](#the-child-is-a-job)
11. [The result](#the-result)
12. [Job lifecycle and retirement](#job-lifecycle-and-retirement)
13. [Cancel](#cancel)
14. [The launch endpoint](#the-launch-endpoint)
15. [The broker's host port](#the-brokers-host-port)
16. [Admission and the child budget](#admission-and-the-child-budget)
17. [Reading a receipt: disposition](#reading-a-receipt-disposition)
18. [Forget](#forget)
19. [The parent's contract and the skill](#the-parents-contract-and-the-skill)
20. [Writer ownership](#writer-ownership)
21. [What the human sees](#what-the-human-sees)
22. [Schema versioning](#schema-versioning)
23. [Acceptance properties](#acceptance-properties)
24. [Prior art](#prior-art)
25. [Superseded](#superseded)
26. [Not built](#not-built)
27. [Open questions](#open-questions)

## Decisions

| Decision | Choice | Source |
|---|---|---|
| Caller | An agent inside a pmtui-managed session, any engine or tier | v1, user |
| Mechanism | Request file, with a broker that reads it (option B) | v1, user; recommended by Claude and Codex |
| Nesting | Depth 1: a spawned session cannot spawn (a guardrail, not a security boundary) | v1, user |
| What a child is | A one-shot headless run that reports a result and exits, not an interactive session | v2, user |
| Where it runs | In tmux, not as a dashboard-owned process: tmux is the durability layer, and a 20-minute job must survive a dashboard restart or a confirmed takeover | v2 |
| Completion | The process exiting. The payload comes from the harness, not from an agent remembering a final step | v2 |
| Runtime bound | None in the broker. The parent cancels when it gives up; the human cancels with `d` | v2, user |
| Retirement | `done` and `cancelled` drop the row. Every other outcome keeps it, inert, until a human clears it | v2 |
| Delivery | The parent PULLS. The receipt is the durable record; there is no push and no nudge | v2 |
| Result schema | The spawn protocol's own, and small. The retired phase worker's `StopDraft`/`CompletionDigest` vocabulary is not resurrected | v2 |
| Registry writer | Only the broker, holding the registry-keyed spawn-broker lease. No cross-process registry lock | v1; the broker's host became an interface in the 2026-12-21 port |
| Placement | The exact folder. v1 had no Git, branch or worktree behaviour | v1; later specs treat a per-job worktree as established machinery |
| Entities | No new Task/Run/Dispatch entity. A child is an ordinary session row | v1 |

## Session identity

Every managed launch passes a typed `ManagedEnv` to `Driver::launch_interactive`, which applies it
with `tmux new-session -e KEY=VALUE`. Every pmtui and pmd start goes through that call. The driver
cannot infer these values: `TmuxDriver` knows only its tmux binary and socket, and `JobScheduler` has
no pmtui path, so callers supply them explicitly.

| Variable | Value |
|---|---|
| `PMTUI_SESSION` | the stable session id |
| `PMTUI_STATE_DIR` | the session's canonical state directory (`.project-state/sessions/<id>-<fnv8>`) |
| `PMTUI_BIN` | the canonical `pmtui` executable (pmd passes its sibling `pmtui`, or omits the variable when that file does not exist) |

The variables are routing, not authentication. A session started before this change gets them at its
next launch (Enter after pause, or `r`). Without `PMTUI_SESSION` and `PMTUI_STATE_DIR` the command
returns `not_in_a_session`.

`-e` needs tmux 3.0 or later. `pmd doctor` checks the installed version (`tmux.managed_env`) with its
existing `tmux -V` probe, and the README names the requirement.

## The command surface

```text
pmtui spawn --message <text>
            [--title <text>] [--name <display-name>]
            [--dir <existing-directory>] [--agent claude|codex] [--model <id>]
            [--request-id <uuid>] [--wait <seconds>] [--json]
pmtui spawn --request-id <uuid> --cancel [--json]
pmtui spawn --status [--json]
```

- `--message` is required. It is the child's one-time initial Message, passed in the fresh launch
  argv exactly as interactive New does. Restart and resume never replay it.
- `--title` becomes the row's `task_title`. When absent it is the Message's first non-empty line
  (`intent_title`). Either way it must be 120 characters or fewer after trimming (a longer derived
  title is cut to 120) and carry no control bytes.
- `--name` is optional display metadata, validated by `normalize_display_name`.
- `--dir` must already exist; there is no `--create-dir`. After canonicalizing, the broker accepts
  only a directory inside the parent's canonical root subtree, or one equal to the canonical root of
  an existing registry row. Anything else, `$HOME` included, is `dir_not_allowed`. The agent names
  the directory and the broker writes session state into it.
- `--request-id` names the operation. When absent the command generates one and prints it. Rerunning
  with the same id never creates a second child.
- `--wait` bounds how long the command waits for a final receipt: default 20, maximum 120, and `0`
  returns right after the request is written.
- `--cancel` writes `<request_id>.cancel` beside the request and prints the receipt.
- `--status` is a listing of this host's children and staged requests. It names requests that are
  staged but unlaunched, which is what makes a closed dashboard's backlog visible. It also carries an
  entry for an unreadable or unsupported receipt, and for a forgotten row with its work locator.

Defaults are resolved by the broker from the parent row: `--dir` from the parent's root, `--agent`
from the parent's engine, and `--model` from the parent's `worker_model`, but only when the agent is
the parent's engine.

The command itself only validates syntax, reads its environment, writes the request file and reads
the receipt. It never reads or writes the registry, never calls tmux and never takes the dashboard
singleton. Parsing happens before any terminal setup, through an action enum.

## Request and receipt files

Both files live in `<PMTUI_STATE_DIR>/spawn-requests/`, which the command creates with mode `0700`.

| File | Written by | Mutability |
|---|---|---|
| `<request_id>.request.json` | the command, agent side | published once without overwriting: write a temp file, `hard_link` it to the final name (which fails if the name exists), then remove the temp file. Never changed |
| `<request_id>.receipt.json` | the broker only | replaced atomically as the request advances |
| `<request_id>.cancel` | the command, agent side | a marker, not a message: its presence is the whole signal, published with the same no-clobber write, so a repeated cancel is idempotent |

### Request

```json
{
  "schema_version": 1,
  "request_id": "550e8400-e29b-41d4-a716-446655440000",
  "parent_session": "service",
  "created_at": "2026-09-29T05:40:00Z",
  "args": { "message": "…", "title": null, "name": null, "dir": null, "agent": null, "model": null }
}
```

Publication rules:

- Publishing first checks whether the final request file already exists, BEFORE staging the temp
  file, so a full disk cannot mask an existing request. If the name exists, the command reads that
  file and compares `(parent_session, request_id, args_hash)`. On a match it waits for the receipt
  again; otherwise it returns `request_conflict`, writes nothing, and prints the existing receipt, if
  any, in its JSON.
- `args_hash` is the hash of the normalized `args`.
- Before publishing, the command reads the receipt, which outlives its request. A receipt whose
  `args_hash` differs is `request_conflict` even when the request file was cleaned up. A final
  receipt whose request file is gone is returned as the answer, and nothing is published again.

The broker handles bad entries in two ways:

- It skips and logs any entry whose filename is not a lowercase UUID followed by `.request.json`.
  Such a name has no trustworthy id to write a receipt for.
- It writes an `invalid_request` receipt for a validly named entry that fails any of: a regular file
  and not a symlink; at most 64 KiB; a valid schema; `parent_session` equal to the id that owns the
  directory.

Discovery keeps its per-refresh cost bounded:

- At most 16 unfinished requests per parent directory are processed; the rest stay queued.
- Every `(requests_dir, id)` whose receipt was found final is remembered and skipped without opening
  anything. Such a listed request file is only removed once past retention.
- For any other entry, the receipt's finality is checked before the request is parsed.
- At most 64 entries per parent per refresh are opened, with one log line when capped.

### Receipt

`state` is one of `claimed`, `staged`, `launching`, `ready`, `needs_attention`, `failed`,
`outcome_unknown`, `done`, `needs_human`, `ended_without_result`, `cancelled`.

```json
{
  "schema_version": 2,
  "request_id": "550e8400-e29b-41d4-a716-446655440000",
  "state": "ready",
  "claimed_by": "pid:4242",
  "session": {
    "id": "service-2",
    "title": "Fix flaky fork test",
    "display_name": null,
    "root": "/workspace/service",
    "agent": "codex",
    "model": null,
    "spawned_by": "service",
    "tmux_session": "pm-service-2-1a2b3c4d",
    "state_dir": "/workspace/service/.project-state/sessions/service-2-1a2b3c4d"
  },
  "launch_state": "started",
  "result": null,
  "error": null,
  "next_action": null,
  "args_hash": "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
  "updated_at": "2026-09-29T05:40:04Z"
}
```

Field rules:

- `result` carries the job's own payload on a job-terminal state. See [The result](#the-result).
- `next_action` is `null` or `{ "kind": "wait | attach", "argv": [...] }`, with an exact executable
  and target. A non-`done` job-terminal receipt carries the command that resumes that exact
  conversation.
- `args_hash` is the hash of the arguments the request id was answered for, with a serde default of
  `null` for older receipts and for an `invalid_request`, whose content could not be read. A
  `request_conflict` found by the pre-check keeps the hash of the row the id already created.
- `claimed_by` is `pid:<pid>`, the broker process's id.
- The endpoint the launch used is carried on the row's `LaunchRecord`; the receipt's copy is
  migration evidence, not the authority. An `Endpoint::Unknown` reaches the receipt as an EMPTY
  field and stops every destructive step.
- The Message is never echoed.

Error codes:

| Side | Codes |
|---|---|
| command | `not_in_a_session`, `invalid_argument`, `request_conflict`, `request_unwritable` |
| broker | `parent_not_found`, `nested_spawn_refused`, `child_limit_reached`, `dir_not_found`, `dir_not_allowed`, `message_too_long`, `invalid_request`, `registry_unreadable`, `launch_failed`, `readiness_unknown` |
| forget | `tracking_ended` |

An unknown nested `error.code` must not obscure a known final state; show it generically.

### Retention

The broker removes only a request file whose receipt has been final for more than `RETENTION_SECS`
(7 days). Receipts are kept for good as small tombstones. A row alone cannot protect a replay,
because a human may delete the child's row; the tombstone still answers the id with its final
receipt and its `args_hash`. `job.log` and a retired child's reserved state are swept on the same
retention clock.

## What the command prints

The command prints the receipt, or a synthesized one when there is none yet. Its `state` is the
receipt state with two additions:

- `queued`: the request is durable but no broker has claimed it before the deadline;
- `usage_error`: argument errors.

A `claimed`, `staged` or `launching` receipt at the deadline is printed as `in_progress`.

| Exit | States |
|---|---|
| 0 | `ready`, `done` |
| 3 | `queued`, `in_progress`, `needs_attention` — not failures; the receipt says what to do |
| 1 | `failed`, `outcome_unknown`, `ended_without_result`, `cancelled`, `forgotten`, and a receipt the reader cannot interpret |
| 2 | `usage_error` |

With `--json`, every outcome is a JSON document on stdout. Without it, one line is rendered from the
same data, such as `spawned service-2 "Fix flaky fork test" (codex, from service): ready`.

`pmtui session --forget` follows the `session` table instead: 0 done, including an already-forgotten
row, 1 no such id, 2 usage.

## The broker

One broker per registry. The dashboard singleton is per `(registry, socket)`, so two dashboards on
one registry under different sockets would both hold one; the broker therefore also needs a lease
keyed by the registry alone. `take_broker_role` holds an exclusive flock on
`lease::spawn_broker_lock_path` (`<registry>.spawn-broker.lock`), taken through the `lease` module. A
host discovers and steps requests only while it holds both its singleton and that lease. It tries the
lease at startup and on every later frame until it succeeds, then holds it for its process's life.
Until then the broker stays idle, and the status log notes once that another host is brokering spawn
requests.

Discovery lists `spawn-requests/` for every registry row. A request from a session that was removed
from the registry is therefore never processed, and a staged child of such a session is finished by
recovery. Processing is a non-blocking state machine stepped from the host's frame, so no wait
freezes the UI, and all registry mutations stay on one thread.

The broker reuses interactive New's seed, command-building, `driver.lock` and launch primitives. It
does not use New's in-memory retry path.

For each request:

1. **Pre-check.** Look for a registry row whose `spawned_by` equals the request's `parent_session`
   and whose `launch` matches `(request_id, args_hash)`.
   - If its `launch.outcome` is final, rewrite the receipt from the row and stop. This keeps replay
     safe after the receipt was cleaned up.
   - If the row is unfinished, continue through the recovery table; never stop early.
   - A row with the same request id but a different hash is a `request_conflict`.
2. **Claim.** Write a `claimed` receipt before any side effect.
3. **Validate.** The parent row exists. The parent has no `spawned_by` (depth 1). The child budget
   admits one more child. The directory exists (`dir_not_found`) and, canonicalized, is inside the
   parent's canonical root or equals an existing row's canonical root (`dir_not_allowed`). Title and
   name are valid. The exact launch command fits `tmux::LAUNCH_COMMAND_MAX_BYTES`. On any failure,
   write a `failed` receipt.
4. **Stage.** Reserve the id and seed `config.json`, `control.json` and `brief.md`. Re-run the
   pre-check against the registry the append loads: if a row names the request by then, release the
   reservation and resume that row from the pre-check, so a stale job never stages a duplicate.
   Otherwise append the row with `enabled: false`, `spawned_by`, `task_title`, `initial_prompt`, and
   `launch = { request_id, args_hash, kind, state: pending }`. Write a `staged` receipt.
5. **Launch.** Set `launch.state = attempted` and write a `launching` receipt. The same registry
   update that commits the `Attempted` transition also records the launch ENDPOINT, and for Claude
   the minted `conversation_id`, so recovery and every ambiguous path keep the conversation the
   launch created and nothing seeds it later. Launch under the per-session `driver.lock`, as
   interactive New does, then map the typed outcome.
6. **Finish.**
   - `started`: set `enabled: true`, then check readiness across frames for up to 3 seconds. Once a
     first live observation is recorded the deadline becomes `max(deadline, first_ok_ms + 1000)`, so
     a stalled frame cannot report a false `outcome_unknown`.
   - Only promotion out of `attempted`, at launch or recovery, enables the row. Recording the final
     outcome never flips `enabled`, so a human's pause during readiness stands.
   - Proven `failed_before_start`: first persist `launch.state = failed_before_start`; revalidate the
     row id, request id, hash and state; remove the staged row and its exact reserved directory, as a
     failed fork does; write a `failed` receipt. Nothing ran, but a retry would fail the same way, so
     the agent tells the human.
   - Ambiguous: enable the row so a human can see it, keep `attempted`, and write `outcome_unknown`
     with an attach or inspect action. The Message is never sent again.

Every final receipt state is also recorded as `launch.outcome` on the row (`ready`,
`needs_attention` or `outcome_unknown`; a removed row needs none).

### Readiness

Readiness means the exact tmux session, at the attested endpoint, and a live not-dead pane in two
observations at least 100 ms apart, with no recognized dialog (`tmux::dialog`):

- no dialog: `ready`;
- a trust or setup dialog: `needs_attention` with the attach argv. It is never approved
  automatically;
- probe errors or the deadline: `outcome_unknown`.

A `dashboard spawned <child> from <parent>` status line reports each new child.

## Launch outcomes and launch state

`launch_interactive` returns a typed outcome rather than a string error.

| Outcome | Meaning | Launch state |
|---|---|---|
| `Started` | new session created with our argv | `started` |
| `NotOnPath` | engine binary missing; tmux never invoked. Behind an `env` prefix (`env -u NAME … NAME=VALUE … <bin>`) the payload binary is checked, not `env` | `failed_before_start` |
| `CommandTooLong` | quoted command over budget; tmux never invoked | `failed_before_start` |
| `AlreadyAlive` | a session with that name existed; our argv was not used | ambiguous (`attempted`) |
| `NewSessionFailed` | tmux exited non-zero | ambiguous (`attempted`): the session may have briefly existed |
| `ExitedAfterStart` | created, then died | ambiguous (`attempted`): the agent may have read the Message |

`ProjectEntry` gains two fields, both serde defaults:

- `spawned_by: Option<String>`;
- `launch: Option<LaunchRecord { request_id, args_hash, kind, state, outcome, socket }>`:
  - `args_hash` is fixed at staging, so later renames or model changes never break replay matching.
  - `kind` is `chat` for an interactive child and `job` for a headless one, defaulted on
    deserialization to `chat` so a row written by an older build keeps its meaning. Everything that
    must treat a job differently — the retirement sweep, the refusals, the `job from <parent>` label
    — reads that one field rather than inferring from `spawned_by`.
  - `outcome` is the final broker result (`ready`, `needs_attention` or `outcome_unknown`), or
    `None` while unfinished.
  - `socket` is the launch endpoint, written atomically with the `Attempted` transition.

Only the broker writes `launch`. Interactive New and its `initial_message_retries` map are unchanged.

## Staged rows

A row with `launch.state` of `pending` or `attempted` that is still disabled is staged. Enter, `r`,
`m`, `s`, `p` and fork refuse it with "still being created by a spawn request", generalizing
`refuse_incomplete_fork`. As for an incomplete fork, no keybar or Task board chip offers a refused
key: the chips derive from the same `start_refusal` arms through `ProjectView.spawn_staged`, so `d`
Delete and `R` Rename remain. The empty preview and the composer shelf name the spawn request
instead of `m` or Message.

A `job` row refuses resume, restart, Autopilot, Message and fork with
`<id> is a job — it reports its result and exits`, the same shape as the staged refusal. Attach is
allowed: watching is the point.

## Crash and takeover recovery

The lease guarantees one broker per registry at a time. Takeover waits for the old owner to release,
and the lease frees when the old process exits, so a `claimed`, `staged` or `launching` receipt found
when a host becomes the broker belongs to a dead or replaced broker. The new broker recovers it
before processing new requests, and recovers existing launches BEFORE admitting new ones, so an
uncertain child never reads as a free slot.

| Registry row for the request id | Action |
|---|---|
| none, receipt `claimed` with no session or launch state, or no receipt | nothing was staged; restart at Validate (a reserved empty directory may remain) |
| none, receipt past `claimed` or naming a session or launch state | the request staged a row that was removed; never re-claim it. `attempted` or `started`: `outcome_unknown`. `failed_before_start`, `pending` or none: `failed` ("its staged row was removed") |
| `pending` | not launched; continue at Launch |
| `failed_before_start` | proven nothing ran; revalidate, remove the row and its directory, write `failed` |
| `attempted`, terminal alive at the attested endpoint | promote to `started`, enable, check readiness |
| `attempted`, terminal absent at the attested endpoint | `outcome_unknown`; enable the row; never resend |
| `started` | finish readiness and the receipt |

On the same first step the broker also scans the registry for `is_staged_spawn()` rows that no job
resumed: their request file is gone, their parent is no longer in the registry, or their receipt is
already final. Without this they would be stuck, because every start path refuses a staged row.

| Staged row with no job | Action |
|---|---|
| `pending`, no request | discard the row and its directory; nothing launched it |
| `pending`, request still waiting to be read | leave it for discovery |
| `attempted`, terminal alive | promote to `started`, enable, check readiness |
| `attempted`, terminal absent | enable with `outcome_unknown`; never relaunch |
| `failed_before_start` | discard |

Receipts for these go to the parent's requests directory when the parent is still registered, and
nowhere otherwise.

## The child is a job

`worker::build_command` produces the one-shot argv for both engines, with its `--` separator trap
verified against both real CLIs.

```text
claude:  env -u CLAUDECODE claude -p --permission-mode acceptEdits
         --permission-prompts none --session-id <uuid>
         --output-format stream-json --verbose --forward-subagent-text
         --json-schema <result schema> [--add-dir …] -- <prompt>

codex:   codex exec -s workspace-write --skip-git-repo-check --json
         --output-schema <result schema> -o <job-result.json>
         [--add-dir …] -- <prompt>
```

- **`--permission-prompts none`** is why a job cannot hang on a prompt nobody will answer: the
  request is denied, Claude is told not to retry, and the run continues. Codex's `exec` is already
  non-interactive under `-s workspace-write`.
- **`--session-id <uuid>`** means a job that ends `needs_human` or `failed` can be CONTINUED rather
  than restarted. Codex has no caller-chosen id, so its id is captured from the `--json` stream the
  way the existing codex paths already do.
- **No `--bare`.** The child is doing project work and needs the project's `CLAUDE.md` and skills.
  Anthropic intends `--bare` to become the `-p` default, so the argv states what it wants rather
  than relying on today's default. The directory is already allowlisted by `dir_not_allowed`
  validation, which is what makes loading project content acceptable.
- **The spawn skill is NOT installed into a child.** Nested spawn stays refused by construction
  rather than by a check.

The child launches in its own tmux window, named as any managed terminal is, with its combined
output tee'd to `<child state>/job.log` — the pattern the decider consult already uses. The log
rotates at 1 MiB keeping one previous file, mirroring `pmtui.log`.

The prompt is the parent's Message plus a fixed harness preamble, written as imperative steps. The
preamble states the task boundary and the outcome vocabulary; it does NOT ask the child to write a
file.

In a git repository a job works in its own worktree, recorded on the row when it is prepared. A
retirement that is authorized by an attested answer prunes that checkout only when it is clean;
uncommitted work is never deleted to tidy up, and [forget](#forget) keeps the checkout whatever its
state.

## The result

Both CLIs can be made to produce a final payload conforming to a schema the broker supplies, so the
structured outcome is the HARNESS's output rather than a file an agent must remember to write:

```json
{
  "outcome": "done",
  "summary": "Fixed the flaky fork test by waiting on the lease instead of sleeping.",
  "detail": "optional, longer prose"
}
```

- `outcome` is `done`, `needs_human` or `failed`.
- codex writes it directly with `-o <path>` under `--output-schema`.
- claude's conforming payload arrives in the `result` event's `structured_output`; the broker reads
  it from the tee'd `job.log`, whose last line is that event.
- **Last valid payload wins.** A run that emitted an earlier result and then continued reports its
  final one.
- Anything malformed is REJECTED, not guessed at.
- `summary` is capped at 4096 bytes and `detail` at 16384 bytes, TRUNCATED with a marker rather than
  rejected: a child that did the work must not lose its report to a size rule.
- Absent, unreadable, over `MAX_REQUEST_BYTES`, or unparseable gives `ended_without_result`, which
  means the run crashed or was killed, not that an agent forgot a step. Read with the same hardened
  I/O as requests: no symlink following, no blocking on a FIFO.

The broker is the only writer of the receipt; it copies this payload in.

## Job lifecycle and retirement

The launch states are unchanged: `staged` to `attempted` to `started`, with `ready`,
`needs_attention`, `failed` and `outcome_unknown` as its outcomes. `ready` keeps its wire name and
now means "launched and running", so a v1 parent's branch still reads.

On each refresh the broker looks at every `job` row whose receipt is not yet final:

| Observation | Receipt state | Row |
|---|---|---|
| terminal alive | `ready` | stays; preview tails `job.log` |
| terminal gone, result `done` | `done` plus `result` | **retired** |
| terminal gone, result `needs_human` | `needs_human` plus `result` plus resume command | kept, inert |
| terminal gone, result `failed` | `failed` plus `result` plus resume command | kept, inert |
| terminal gone, no usable result | `ended_without_result` plus resume command | kept, inert |
| cancel requested, by parent or human | `cancelled` | window killed, **retired** |
| launch reached `needs_attention` | unchanged | stays: a human is wanted |

A kept row's process is gone. It refuses every lifecycle key except `d` and reads
`<outcome> · from <parent>`. It exists so an outcome nobody has seen cannot be swept away. `d` clears
it.

The candidate filter for the sweep takes `launch.state == Started` with an outcome of `Ready` or
`OutcomeUnknown`, and is deliberately NOT filtered on `enabled`, so disabling a row does not keep it
out of the sweep. `job_terminal_answer` is the guard that authorizes retiring a row and pruning its
worktree: it returns the DURABLE answer a job already has, which a later pass must not replace, and
only an answer that both exists and retires the row reaches `retire_row` and `drop_row`.

### Retirement

Retirement is the dashboard's own removal path minus the confirm gate: terminate the window (a no-op
when already dead), drop the registry row, delete the pmtui-owned `session.json`, clear attach
intent, and leave `.project-state/` and the source tree untouched. The status log records one line:
`retired <child> · done — <first line of summary>`.

Guards, each a refusal rather than a race:

- Only rows whose `launch.kind` is `job`. A human's row is never touched.
- **Never while a human is attached.** Attachment is tmux clients plus the attach-intent marker, as
  everywhere else; retirement defers to a later frame.
- Never a staged row; the start-path refusals already cover it.
- Never a `needs_attention` launch.
- Never on evidence from a receipt the reader could not interpret. See
  [disposition](#reading-a-receipt-disposition).

Retirement frees a slot against the child budget, which makes it a LIVE fan-out limit.

## Cancel

- **Parent:** `pmtui spawn --request-id <id> --cancel` writes `<id>.cancel` beside its request and
  prints the receipt. A cancel for an unknown or already-final request is reported, never invented.
- **Human:** `d` on a job row confirms, then kills and retires it.

Cancellation sends SIGTERM and then kills: `claude -p` exits 143 on SIGTERM after running its
`SessionEnd` hooks and terminating the process tree of any Bash command it started, so a polite
signal first is what reaps a child's own children.

The cancel state machine runs against the ATTESTED endpoint: probe there, TERM there, wait the grace,
kill there, finalize by the existing result-wins rule. There is no new response state, no clearing a
pending marker on failure, and no fabricated cancellation on timeout. Only a genuinely uninspectable
endpoint keeps intent with a NON-FINAL result and retries with backoff. Stop bookkeeping is keyed by
launch identity, not by session name: a namesake on this socket is not the job on that one.

There is no timeout. A runaway child burns tokens until the parent or the human stops it — the bound
belongs to the orchestrator, as `claude -p`'s own idle ceiling is a property of the orchestrator
rather than the child.

## The launch endpoint

A tmux server OUTLIVES the dashboard that started it, and the broker lease is handed over when its
holder exits. So the next holder would probe its OWN socket about a child running on the previous
one: `has-session` there exits non-zero and `is_alive` is `Ok(status.success())`, so a live child
reads as dead with no error to catch. Two real handovers reproduced lost results. In the first, the
dashboard was killed before readiness and the child STAYED LIVE: six seconds after the next dashboard
came up, A's pane was still running while the receipt already said `ended_without_result` naming B,
and releasing the child did not change that answer.

Recording the socket on the RECEIPT is not enough. `launch_child` commits the `Attempted` transition
to the registry first, writes the receipt best-effort second and launches third, and `precheck`
rebuilds a missing receipt FROM the row, so a dashboard dying in that gap leaves a row whose endpoint
is recorded nowhere. The endpoint belongs in `LaunchRecord`, written atomically with the `Attempted`
transition; the receipt's copy is migration evidence.

### Which endpoint wins

`Pending` is only a RESERVATION: the broker that actually launches chooses its endpoint when it
atomically transitions `Pending` to `Attempted`.

- **From `Attempted` onward a populated, MATCHING `LaunchRecord` wins** over a disagreeing receipt.
  Validate the request and row identity first, then repair the receipt and the attach argv from the
  row. Never relaunch on a disagreement.
- **With no row endpoint**, use a matching receipt that carries credible attempted-or-started
  evidence. A `Staged` or `Pending` receipt names the STAGING broker and is not launch evidence.
- **With no reliable evidence the endpoint is UNKNOWN**, which is not local proof of death. Never
  combine fields from mismatched attempts, and never issue a destructive operation against a guessed
  endpoint. Legacy rows, missing records and rowless receipts each need their behaviour written down,
  and genuine absence must be distinguishable from inaccessibility.

`is_alive` maps every non-zero exit to `Ok(false)` and discards stderr, so `unwrap_or(true)` guards
only a failure to execute tmux at all. An endpoint that cannot be INSPECTED is not an endpoint known
to be EMPTY, and the two must not share an answer.

Every reader of a terminal takes the endpoint: `recover_row`'s attempted probe, readiness capture,
`attach_action` (`settle_without_row` carries `previous.session` but would otherwise build
`-L self.socket`), the harvest's `is_alive` AND `has_clients`, the final receipt, removal
(`session_ops::remove` terminates with whatever driver it is handed, and `remove_project` hands it
the local one), and `answer_orphan_receipts`, which holds the receipt in hand yet would probe only
its own socket and so could falsely finalize a live rowless job after the grace.

The 2026-12-21 spec records this part as landed on `launch-endpoint-v2`: `LaunchRecord.socket`
carries the endpoint, one resolver answers for every reader and writer, `foreign_driver` is the only
place that builds a driver for another server, and `SpawnChild.endpoint` carries the answer to
readiness, which has no row in hand. Removal is included: a first pass deferred it on the argument
that it merely failed to kill, and a two-socket review showed it kills the NAMESAKE on the wrong
server and reports success. `session_ops::remove` refuses a row that names another server before
anything is killed or written; routing the kill to the right server is part of the port's row-lifecycle
move.

## The broker's host port

Only a pmtui dashboard turns a staged spawn request into a child, so a host whose dashboard is closed
stages requests that nothing launches. Closing that gap means pmd runs the broker when no dashboard
holds the lease. A COPY of the machine in pmd would drift, so the machine MOVES and its host becomes
an interface.

`SpawnBroker` is already a struct holding every piece of the machine's own state: `jobs`, `recovered`,
`now_ms`, `dirty`, `noted`, `settled`, `lease`, `asked_to_stop`, `harvesting` and the last sweep time.
Most of its `self.…` call sites are the machine's own and travel with it: `update_child`,
`wait_for_registry`, `prepare_worktree`, `record_worktree`, `land_target_of`, `attach_action` and
`observe_child` in `spawn_phases.rs`; `adopt_orphaned_rows`, `has_job`, `is_row`, `live_child_budget`
and `note_once` in `spawning.rs`. Only what is defined elsewhere is the port. Counting `self.` calls
has a blind spot a review found: it misses FREE functions, so `create::reserve_new_session`,
`create::fresh_standard_argv` and `create::fresh_launch_bytes` appear in no such count. Launch
preparation is part of the port whatever the grep said.

Five groups, named by what the host actually supplies:

1. **Reporting.** `shown_name` (12 sites, from `naming.rs`) and `self.status = …` (12 across
   `spawning.rs` and `spawn_phases.rs`), plus `record_status`, `log_line` and the machine's own
   `note_once`. A dashboard has a status bar; pmd has a log. One `Reporter` collapses them, but it
   must preserve FOUR behaviours rather than one severity axis: log-only, status-bar, persisted
   status, and once-per-process (`note_once`).
2. **Terminals, BY ENDPOINT.** `agent_tmux` and `managed_env`. The port hands out a driver FOR A
   NAMED ENDPOINT, never "the host's own", so no site can silently probe the wrong server.
   `Driver::socket()` and `DriverForSocket` are the first half of this.
3. **Row lifecycle, which is a MOVE and not a port.** `mod session_ops;` is private to the pmtui
   binary, so shared row operations and launch preparation have to go BELOW both binaries, leaving
   the UI effects in pmtui. What is genuinely here is `remove_project`, and it carries host state
   with it: it clears per-row drafts and initial-message retries. Three things an earlier draft put
   in this group are not in it — `retire` removes an expired REQUEST FILE via `spawn::remove_request`
   and not a row, `adopt_orphaned_rows` is internal recovery, and `disable_row` is already a registry
   mutation.
4. **Re-entrancy: TWO edges, and a boolean does not cover them.** `step_spawns` calls `refresh` after
   `dirty`; `finish_job_row` and `stop_cancelled_job` reach it through `remove_project` to
   `lifecycle.rs`. Only the second is recursive while the harvest is active, and the `harvesting` flag
   blocks a nested HARVEST — not nested discovery, not the orphan scan — while the outer `refresh`
   still renders from its pre-harvest registry snapshot. The rule is therefore ONE NON-REENTRANT
   BROKER TURN with no callbacks into the host's refresh, after which the host re-reads and renders
   the post-turn registry WITHOUT ticking the broker again. A deferred result has to carry the removed
   row keys, or the host must reconcile its caches from the new registry, because `remove_project`
   clears state the machine does not own.
5. **Admission**, which is the input a move does not move. See
   [the child budget](#admission-and-the-child-budget).

### Dependency order

The endpoint work and the extraction were deliberately taken together, because making the endpoint
explicit everywhere breaks the coupling the extraction has to break anyway.

1. `LaunchRecord` carries the launch endpoint, written with the `Attempted` transition, plus the
   precedence rule. A legacy row has none; the fallback is deliberate and documented.
2. Every terminal reader takes the endpoint: recovery, readiness, harvest, attach, removal and the
   orphan sweep.
3. The cancel state machine runs against the endpoint, with bookkeeping keyed by launch identity.
4. The `Reporter` group, mechanical once its four behaviours are named.
5. One non-reentrant broker turn, with the host re-reading afterwards.
6. pmd runs the machine when no dashboard holds the lease.

**Step 1 does not stand alone**, and an earlier draft claimed it did. Storage cannot stop a single
wrong probe; only step 2 does, and only if EVERY recovery, readiness and harvest path uses the
address. Step 2 fixes the first repro; step 3 fixes `Ready` plus cancel. There is no point between
them at which cancellation is independently safe.

### The lease is EXCLUSION, not preference and not eligibility

`take_broker_role` requires `dashboard_owner_nonce` and keeps the flock for the process's life. So if
pmd ever takes it headlessly, a later dashboard CANNOT reclaim it merely by appearing. Before pmd is
enabled as a host — not after — decide whether pmd stays incumbent, yields when a dashboard returns,
or runs only on opt-in, and define what authority it has to run staged work while no UI is open. The
rehearsal is `A exits → pmd acquires → dashboard B returns`, not only `A → B`.

## Admission and the child budget

`live_child_budget` is `MAX_LIVE_CHILDREN - (live + jobs.len())`, where `live` counts row VIEWS
filtered on `host.is_none() && spawned_by.is_some() && session_live`, rebuilt from the registry every
refresh. `MAX_LIVE_CHILDREN` is the only ceiling, and it bounds how many children RUN.

Two consequences:

- **It counts LIVE children, never rows.** The row is the CARRIER of the liveness fact, not the unit
  being counted. This is why forget MARKS a row rather than deleting it: a deleted row leaves nothing
  to carry `session_live`, so forgetting N live children would release N seats and let the dashboard
  start N more on top, a real concurrency of `MAX + N`, unbounded in N.
- **The input is the previous frame's `ProjectView` cache**, which is also the DRAWN list. pmd has no
  such cache, and after a handover even a new dashboard's view can miss live children on the old
  socket, so a full complement of `Ready` children there plus new work here can exceed the ceiling.
  The port needs an endpoint-aware, broker-owned census of live and reserved children, or a snapshot
  supplied to it, shared across hosts.

Because `self.projects` is both the budget's input and the drawn list, any filter that hides a row
from the human must not also release its seat.

## Reading a receipt: disposition

A receipt crosses VERSIONS: a child's dashboard writes it and a parent's CLI reads it, and the two
can be different builds. `ReceiptState`, `ErrorCode` and `NextActionKind` are closed serde enums, so a
value a reader has never heard of fails to deserialize THE WHOLE RECEIPT and `read_receipt` returns
`Err`. Collapsing that `Err` into "there is no receipt" turns an unparseable file into a SECOND child
doing work the first already did. No new wire format is needed to reach it: a truncated or partially
written file does it.

The call sites that collapsed it:

| Site | What it then did |
|---|---|
| `spawning.rs:476` | `Ok(None) \| Err(_) => false` — the request is not "unfinished", so discovery queues it as FRESH |
| `spawn_phases.rs:109` | `settle_without_row` sees no proof the request ever staged, and with `claim` calls `self.claim(job)` — it RE-STAGES |
| `spawn_cli.rs:455` | a replay under the same id finds no previous answer, so it is neither a conflict nor final |
| `spawn_cli.rs:483`, `:506`, `:646` | the CLI reports as though nothing had been recorded |
| `spawn_status.rs:151` | `.ok().flatten()?` inside a `filter_map` — the entry is INVISIBLE, from the one command whose job is to say what became of each child |
| `spawning.rs:1107`, `session_ops.rs:1172` | read a child's record and find none |
| `spawn_harvest.rs`, two sites | one of them `job_terminal_answer`, the guard that authorizes retiring a row and pruning its worktree |

The enumeration above was published with nine rows and is INCOMPLETE: there were eleven, and the two
it missed were the harvest's. An enumeration built from a grep of one function name is not a proof of
coverage.

### The shape

A READ-SIDE DISPOSITION, separate from the job lifecycle: `missing`, `understood`, `unsupported`,
`unreadable`. Only `Ok(None)` is absence.

- A present but unreadable receipt RESERVES its `(parent, request_id)`. Leave the bytes, the request,
  the row and the files intact. Do not enqueue, resume, claim, publish a failure over it, clear a
  pending cancel, or run terminal cleanup on that evidence.
- The disposition is never serialized back over the original receipt, and is never `is_final` or
  `is_job_terminal` evidence for the broker. Tomorrow's state might mean paused or recoverable.
- "Unknown is terminal" holds for an OLD CALLER'S automatic retry loop only: stop re-asking, exit 1,
  say the receipt cannot be interpreted. Never "the job is running".
- Keep the raw state spelling for diagnostics. A bare `#[serde(other)]` loses it, which is why the
  catch-all belongs in the disposition and not in `ReceiptState`.
- An unknown nested `error.code` must not obscure a known final state; show it generically. An
  unknown `next_action` is NOT executed. Reject an unknown schema only when the semantic contract
  cannot be understood.
- `--status` stays a listing and gains an unreadable or unsupported entry.

An unknown `next_action` cannot be executed because NOTHING executes one: pmtui writes its own and the
single production reader PRINTS it as `; next: <argv>`. An unknown `kind` fails the whole-receipt
parse, so the command refuses and the parent is offered no argv at all. The printing is the part a
person could act on, so that is what the test pins.

### The hold is re-read on the frame that ACTS

`step_spawns` runs discovery ONCE, behind `if !self.spawn.recovered`, then every frame does
`std::mem::take(&mut self.spawn.jobs)` and advances each phase directly. A hold evaluated at discovery
is therefore evaluated once, for items queued BEFORE the receipt changed, and the next frame acts on
them without reading the file again. A check inside `put_receipt` is too late: the row may already
have moved or the launch already be gone.

### Repair, and what must not be done

Support retrying the read, an upgrade, and restoring a verified backup. Do NOT quarantine by rename:
absence is exactly what re-enables dispatch. No destructive repair verb. If an operator later wants
replacement work, that is an explicit new request after reconciliation, never automatic and never
called safe merely because the old bytes are corrupt. Nor is the hold a permanent settled cache
entry: restoring the receipt or upgrading the reader must let normal processing resume.

### Limits

- A reader-first fix protects only readers that received it. An old installed binary, or a downgrade,
  remains a WRITER rollout boundary that this does not close.
- `src/spawn/files.rs:235` deliberately rejects a receipt carrying `unclaimed`, because putting that
  value in `ReceiptState` made it deserializable and a review measured the harm. Changing that
  `ensure!` is its own decision with its own test, not part of a disposition refactor.

## Forget

**Status: not buildable as written.** The goal is right and the defect is real; the document is what
keeps failing. Five gates, below, are open. Three revisions each refuted the last one's central claim.

### The defect

Two things are blocked on one missing verb.

1. **A row that nothing can clear.** `remove` refuses a row whose launch got past `pending` when no
   record names its server, so a row written by a build before `LaunchRecord.socket` existed can be
   cleared by no means at all — the harvest will not retire it either, for the same reason. The
   refusal is deliberate: the version that dropped the row anyway published `cancelled` naming the
   REMOVING server, pruned a running child's clean worktree and purged its output, measured over real
   tmux on 2026-12-21.
2. **An unsafe manual removal that cannot be refused.** `reach_for_removal` compares socket NAMES only
   and ignores `terminate`'s result, so it retired a job the harvest had deliberately retained while
   the original pane stayed alive. Refusing a removal the operator explicitly asked for is only
   defensible if there is something else they can do instead, and there is not.

So the product's answer to "I am done tracking this, leave the work alone" is either a refusal with no
alternative, or a deletion.

### What forget is, and is not

FORGET ENDS TRACKING. It does not end the child, and it does not touch what the child produced.

- MARKS the registry row and KEEPS it.
- KEEPS the worktree, the branch, the job log, the result and the runtime state directory.
- Does NOT kill, terminate or probe any terminal. A forgotten child may still be running, and the
  whole point is that nobody knows.
- Tells the parent something TRUE: tracking ended, the outcome is unknown, here is where the work is.
- Is EAGER and DURABLE: it writes the receipt BEFORE it marks the row, by the same write-order rule as
  the cancel path, because a marked row with no receipt leaves a parent polling for ever.
- NEVER quarantines by rename.
- Does NOT re-enable dispatch. With the row kept there is no absence, and a replay under a forgotten
  id is answered from the durable receipt.
- Is a HUMAN's verb. Nothing automatic may call it: the automatic harvest is where a machine deletes a
  checkout without anyone asking, and this verb exists precisely because that went wrong.

### The surface

```text
pmtui session --forget <id> [--host H] [--json]
```

- Refuses only when there is neither a row nor a receipt: nothing is tracking anything and nothing
  ever was. It refuses nothing on the grounds of KIND — a child job row is exactly the case this
  exists for.
- A remote row's write belongs to its host, so `--forget` on a remote row is delegated to that host's
  `pmtui session`, below the remote arm like every other write.
- Exit codes follow the `session` table: 0 done including already-forgotten, 1 no such id, 2 usage.
- It PRINTS AND PERSISTS the artifact locator — the worktree path, the branch and the state directory
  — because an operator who forgets a row and loses the path has lost the work in every way that
  matters. Persisted in the receipt's `work`, printed on the command's own line.

### Why a new state

The receipt contract has no state for "abandoned, whereabouts unknown" as distinct from "stopped".
`cancelled` asserts something stopped the child, and the measured defect above is exactly a
`cancelled` receipt naming the wrong server. `outcome_unknown` means readiness could not see the
terminal twice and the retirement sweep is about to replace it, so a parent reads it as "wait for the
sweep"; forget has no sweep coming. So: `ReceiptState::Forgotten`, with
`error.code: ErrorCode::TrackingEnded`.

### `Forgotten` is a DURABLE ANSWER, so it is job-terminal

| Reader | Required | Default | Compiler catches a mistake? | Default already right? |
|---|---|---|---|---|
| `ReceiptState::ALL` (`spawn/receipt.rs`) | present | absent | no — the length assertion that exists is `ErrorCode::ALL`'s, which cannot detect a variant missing FROM `ALL` | no |
| `is_final` | **true** | false | no | **no — false means a parent polls for ever** |
| `is_job_terminal` | **true** | false | no | **no — this is the one that deletes** |
| `answered` (`spawn_cli.rs`) | true | follows `is_job_terminal` | no | yes, once the row above is right |
| `answer_retires_the_row` (`spawning.rs`) | false | false | no | yes, and now actually REACHED |
| `proves_staged` (`spawning.rs`) | true | true (`!= Claimed`) | no | yes |
| `job_terminal_answer` (`spawn_harvest.rs`) | treat as durable | overwrite plus prune | no | **NO — the data-loss site** |
| `write_cancel_receipt` (`session_ops.rs`) | treat as durable | writes `cancelled` over it | no | no, fixed by `is_job_terminal` |
| `--cancel`'s early return (`spawn_cli.rs`) | return the receipt | writes an orphan cancel marker nothing clears | no | no, fixed by `is_job_terminal` |
| `settle_without_row` (`spawn_phases.rs`) | must not write | writes `outcome_unknown` over it | no | **NO — needs its own guard** |
| `put_receipt` / `record_outcome` (`spawn_phases.rs`) | must not write | writes `ready` over it | no | **NO — needs its own guard** |
| `answer_orphan_receipts` (`spawn_harvest.rs`) | skip | skips (`!= Ready`) | no | yes, the one site that already protects a rowless receipt |
| discovery's settled set and `retire` | settled | settled, then reaps the request file after `RETENTION_SECS` | no | yes, with a `--status` consequence |
| `receipt_attests_a_launch` (`spawning.rs`) | either | does not attest | no | yes |
| `status_word` (`spawn_status.rs`) | "tracking ended" | — | **yes**, exhaustive | — |
| `exit_code`, `state_name` (`spawn_cli.rs`) | 1 / `forgotten` | — | **yes**, exhaustive | — |
| `session_cli::exit_code` | 0 via `state: "done"` | catch-all `_ => 1` on a STRING | no | this is the exit code `--forget` returns, and there is no distinct 1 for "no such id" |
| `classify_unreadable`'s re-parse (`spawn/files.rs`) | — | an OLDER build holds | no | yes, and that hold is what this change depends on |
| `skills/pmtui-spawn/SKILL.md` | its own bullet | the "any other state" catch-all, which asserts a WRONG CAUSE for a same-build receipt | no | safe enough to ship late |

**The deleting site, proven.** `job_terminal_answer` ends in
`receipt.state.is_job_terminal().then_some(receipt.state)`. With `false`, a forgotten receipt answers
`None`, `finish_job_row` writes over it, and on `Done` plus attested calls `retire_row` to `drop_row`,
which prunes the worktree and purges the state dir. A probe using `OutcomeUnknown` — which has the
first version's exact predicate shape, so this site cannot tell it from `Forgotten` — produced: state
overwritten to `Done`, row dropped, worktree gone.

`answer_retires_the_row: false` does NOT guard this. It is consulted at one place, INSIDE
`if let Some(answered) = answered`. With `is_job_terminal: false` that branch is never entered. The
first version read the predicates as independent rows when one is gated behind the other.

So `is_job_terminal: true`, which puts `Forgotten` in the cell `needs_human`, `failed` and
`ended_without_result` already occupy: answered, durable, row kept, nothing pruned. `answered`,
`answer_retires_the_row`, `job_terminal_answer`, `write_cancel_receipt` and `--cancel` then need NO
edit. The tension worth stating: the predicate's doc says "True once a JOB's own work has ended", and
forget does not end the work — but its job at every call site is "does this hold a durable answer that
must not be replaced", and `Forgotten` answers yes. Rename or split the predicate if the name grates;
do not ship `false`.

**Two sites `is_job_terminal` does not reach.** `settle_without_row` and `put_receipt` /
`record_outcome` do not consult the predicate at all, so a job still in `SpawnPhase::Readiness` when
its request is forgotten gets `ready` written over `forgotten` and the parent resumes polling a child
nobody tracks. Forget must either REFUSE while a job is in flight for that request, or those two must
check the disposition before writing. Marking dissolves the `settle_without_row` half — a row always
names the request, so the path is not entered, and it stays unentered only because the mark leaves
`spawned_by` and `launch.request_id` untouched, the same requirement the budget needs. It does not
dissolve `put_receipt` / `record_outcome`, which also mutates the ROW, so a guard covering only
`put_receipt` is not enough.

### The five open gates

1. **Name where the mark is stored, and prove it.** `ProjectEntry` has no such field. `enabled = false`
   is re-enabled by `record_outcome`, and makes the row an `is_staged_spawn` adoption candidate whose
   `recover_row` writes a `Launching` receipt over `forgotten`. A NEW field is erased by any older
   pmtui or pmd that takes the write lease, because serde ignores unknown fields and `Registry::update`
   rewrites the whole file — a worse rollout boundary than the `ReceiptState` one.
2. **Specify the receipt's `session`**, and the endpoint consequence both ways. The guard chain runs
   through `receipt_proves_this_child`, which requires `receipt.session.is_some()`. With
   `session: None` the whole chain answers `Ok(None)`; a receipt that DOES carry it unlocks
   `endpoint_of`'s fallback, which is what makes the cancel arm reachable for rows the sweep used to
   skip.
3. **Guard or refuse the harvest's cancel arm.** The sweep's FIRST branch is
   `if self.cancel_asked(&row) { stop_cancelled_job(…); continue; }`. That path never consults
   `is_job_terminal`, issues `request_stop` then `terminate`, and on a clean worktree calls
   `retire_row` to `drop_row`, which prunes the checkout. A pending cancel plus a forget therefore
   kills the child and deletes the work while the receipt still says "here is where the work is".
4. **Decide what `job_terminal_answer` does when no parent is listed.** It returns `Ok(None)` when no
   parent requests directory is listed, which is true for a parentless orphan — defect 1, the row this
   verb exists for. No protection at all in its own motivating case.
5. **Say where the list filter lives.** `live_child_budget` counts `self.projects`, and
   `self.projects` IS the drawn list, so filtering in `refresh` releases the seat and destroys the
   reason for marking, while filtering at the render site leaves a hidden row holding a selection index
   that `j`/`k` can land on.

A forgotten row is also still a harvest CANDIDATE, because the candidate filter is not filtered on
`enabled`. The claim that the chosen predicates alone handle that was traced and refuted: the sweep
reaches `finish_job_row` only past the cancel arm, the parent gate and the `session` requirement. The
new work is therefore BOTH a guard and the mark itself. The sweep also runs `observe_server` before
`finish_job_row` every pass, so a forgotten row is probed once per refresh for ever and
`note_server_doubt` logs about a row the human asked to stop hearing about.

### Limits

- Forget does not fix defect 2 by itself. Refusing an unsafe removal is a separate change that becomes
  defensible once forget exists.
- `ReceiptState` gains a value, so an OLDER reader fails to parse a forgotten receipt entirely. A
  reader that received the [disposition](#reading-a-receipt-disposition) change HOLDS on it rather than
  re-dispatching, which is the behaviour forget depends on. Shipping forget before that reached users
  would have meant a forgotten receipt re-dispatching on an old parent.

## The parent's contract and the skill

`skills/pmtui-spawn/SKILL.md` is embedded like `agent-manager-worker`. A shared pre-launch installer
writes it to `<root>/.agents/skills/pmtui-spawn/SKILL.md` and the Claude link
`.claude/skills/pmtui-spawn`. The installer runs for every managed launch that sets `PMTUI_BIN`, from
pmtui (Standard, Enter, restart, fork) and from pmd. `doctor` checks the installed skill as it checks
the worker skill. The skill is NOT installed into a child.

The procedure, in imperative steps:

1. Spawn only independent work that can proceed without you. Do the rest yourself.
2. Write the Message as a self-contained spec: target, change, constraints, ownership (what the child
   may edit), and observable acceptance.
3. Generate one request id. Run
   `"$PMTUI_BIN" spawn --request-id <id> --title … --message … --json`.
4. Parse the JSON on stdout even when the exit code is nonzero, and read `state`.
5. A spawned session cannot spawn. At the ceiling, stop and ask the human.

| `state` | What the parent does |
|---|---|
| `ready` | the child is running. Poll again under the SAME request id |
| `queued` or `in_progress` | tell the human it is waiting for a broker. Rerun with the same `--request-id`; never make a new id |
| `needs_attention` | tell the human the child needs them at its terminal |
| `done` | report the summary to the human |
| `needs_human` | relay the child's question; do not re-dispatch. The receipt carries the command that resumes that exact conversation |
| `failed` | act on `error.code`, plus the result's summary |
| `ended_without_result` | the run crashed or was killed. Read `job.log`, then decide. The resume command continues the same conversation; a fresh attempt needs a NEW request id |
| `cancelled` | stopped deliberately. Never silently retry |
| `outcome_unknown` | stop and tell the human. Never spawn a replacement |
| unreadable | stop re-asking. Say the receipt cannot be interpreted. Never read it as "running" |

On `failed`, by code:

| Code | Action |
|---|---|
| `request_conflict` | rerun with the ORIGINAL arguments under the same id to check it; never create a new id for the same task |
| `request_unwritable` | rerun the same command later |
| `nested_spawn_refused`, `child_limit_reached`, `dir_not_allowed` | stop and ask the human |
| `invalid_argument`, `dir_not_found`, `message_too_long`, `invalid_request` | fix the argument, then retry with a NEW id; nothing ran |
| any other code | stop and tell the human |

Polling IS the mechanism. The receipt is a durable per-request record the parent reads at its own turn
boundary; there is no push and no pmd nudge.

## Writer ownership

| File | Sole writer |
|---|---|
| `spawn-requests/*.request.json`, `*.cancel` | the calling agent, through `pmtui spawn` |
| `spawn-requests/*.receipt.json` | the broker |
| registry, child `config.json`, `control.json`, `brief.md` | the broker |
| skill files | the launching process (pmtui or pmd) |

pmd ignores spawn files and remains the sole writer of `state.json`. The broker never writes
`state.json`, `needs-you.json`, `checkpoint.json`, `stops.json`, `answers.json`, `directive.md` or
provider transcripts.

The invariant: an agent requests a session only through `spawn-requests/`, and only the broker turns a
request into a registry row.

## What the human sees

- A running job is a row reading `job from <parent>`, with the tail of `job.log` in the preview. That
  visualization is what justifies running children as rows at all.
- On success the row disappears and the status log carries the outcome. On anything else the row stays
  until cleared, so the thing needing action is the thing still on screen.
- The Task card body prefers `task_title`. The card context line and the preview head carry a lineage
  fact: `forked from X` wins when a row has both links, otherwise `from X` for `spawned_by`, with X
  the parent's display label, or the raw id once the parent is gone. The Session row gets no lineage
  slot; its fixed-width head is unchanged.
- A staged row renders as `starting…` in the slot where a paused row shows `paused`. Column placement
  is unchanged, and a child launched with a Message is Working until its first turn ends.
- Lineage and limits: a fork copies `spawned_by` from its source, so forking a child cannot get around
  the depth rule; a fork of a parent is a new root; deleting a parent leaves its children, whose link
  then shows the raw id. Depth 1 is a product guardrail, not a security boundary — sibling sessions
  share one writable workspace, so a child could write into its parent's request directory, but the
  result is still a sibling under the same budget, never a grandchild.

## Schema versioning

- Receipt `SCHEMA_VERSION` went 1 to 2 for the job states and the `result` field. Version 1 receipts
  already on disk stay readable as tombstones, and a row with no `launch.kind` reads as `chat`.
- The request schema is unchanged.
- Adding a `ReceiptState` value is a WRITER rollout boundary: an older reader fails the whole-receipt
  parse. The read-side disposition makes such a reader HOLD rather than re-dispatch, which is what
  makes a new state shippable at all.
- A new `ProjectEntry` field is erased by any older pmtui or pmd that takes the write lease, because
  serde ignores unknown fields and `Registry::update` rewrites the whole file.

## Acceptance properties

These are the behavioural assertions the specs pin, rather than a test plan.

**Command.** Accepts the documented flags and rejects a missing `--message`, a bad UUID, an unknown
agent and an out-of-range `--wait`. Returns `not_in_a_session` without the env. An existing identical
request waits again; different args under the same id give `request_conflict`. Never touches the
registry. `--json` usage errors exit 2, and `queued` exits 3.

**Broker validation.** Refuses a missing parent, a parent with `spawned_by`, a child over the budget,
a symlinked or oversized request, a wrong `parent_session`, and a Message over budget, each with its
code and WITHOUT staging anything. Inherits dir, agent and model from the parent, stores the title,
and stages a disabled row before launching.

**Launch outcomes.** `NotOnPath` and `CommandTooLong` remove the staged row and its directory.
`AlreadyAlive`, `NewSessionFailed` and `ExitedAfterStart` keep an enabled row with `outcome_unknown`
and no second launch.

**Recovery and replay.** Each row of both recovery tables resumes as documented, and none resends the
Message. The same request id replayed, including after cleanup, gives one row and one launch.

**Rows and forks.** A staged row refuses Enter, `r`, `m`, `s`, `p` and fork. A fork of a child copies
`spawned_by` and is refused at the ceiling. A kept job row refuses every lifecycle key except `d`, and
a row with no `launch.kind` reads as `chat`.

**Result parsing.** Both engines: codex's `-o` file and claude's `result` event in `job.log`. Each
outcome. Last-valid-wins over an earlier payload. Malformed input rejected rather than guessed.
Truncation of over-long fields. Absent, garbage, oversized and symlinked cases give
`ended_without_result`.

**Retirement.** Every row of the lifecycle table, including a `needs_attention` launch that must NOT
retire. Guards: a human attached defers it, a staged row is skipped, and a `chat` row is never
touched. `job.log` rotation, and the retention sweep of a retired child's log.

**Cancel.** From both routes; `cancelled` is never retried; SIGTERM precedes the kill; the window's
process group is gone afterwards.

**Endpoints and handover.** A cross-socket handover AT CAPACITY, which is the admission hole. The
five-children case asserting one final answer EACH, and the resulting view and registry, and one
advancement per frame — not merely that recursion depth reached zero. And
`A exits → pmd acquires → dashboard B returns`.

**Disposition.** Each of these makes ZERO launches and ZERO receipt rewrites: a row gone with the
original request present and a receipt carrying a future state; the same with the request file
garbage-collected, then a same-id replay; malformed bytes; a future nested `error.code` and a future
`next_action`; a receipt whose `request_id` names a different request; and a future NON-TERMINAL state
— an implementation that finalizes everything unknown fails that one. The
**discovery-to-launch gap** is the sharp one: stage a VALID request, replace its receipt with a future
non-terminal state, step the SAME broker, and assert no launch, no phase or registry advance, and a
BYTE-IDENTICAL receipt; then restore the staged receipt and assert exactly ONE launch. The
byte-identical assertion is what catches a hold that refuses to launch and rewrites the file anyway.
Restoring a valid `Ready` or `Done` on the same actor resumes normal processing.

**Forget**, each keeping the worktree, the branch and the log:

1. Forget a row past `pending` with no recorded server. Assert the row is MARKED and still present,
   that it no longer appears in the session list, that the checkout is present, and that the receipt
   says `forgotten`.
2. Forget a row whose child is DEMONSTRABLY STILL RUNNING on a live tmux server. Assert no kill, no
   `terminate`, and the pane still alive afterwards.
3. A parent polling `--wait` on a forgotten request stops at once, exit 1, `tracking_ended`.
4. A dispatch replay under a forgotten id does NOT make a second child.
5. `spawn --status` lists it as `forgotten` with the locator.
6. Forget twice exits 0 both times. Not "writes the receipt once": `write_receipt` is an unconditional
   atomic replace with no read-before-write.
7. NOTHING MAY OVERWRITE A `forgotten` RECEIPT — one test per path, because four were found:
   `job_terminal_answer`, `write_cancel_receipt`, `settle_without_row` (assert the path is NOT
   ENTERED) and `put_receipt`.
8. One test per row of the reader table, which is STILL INCOMPLETE. A third review named nine to twelve
   further readers, every one a call-graph neighbour rather than a name match:
   `cancel_asked` / `stop_cancelled_job`; `parent_to_answer` / `parent_requests_dir`;
   `receipt_proves_this_child` / `receipt_is_about`; `record_outcome`'s row write; `recover_row` /
   `row_receipt` / `promote`; `adopt_orphaned_rows` / `is_staged_spawn`; the renderer plus the
   selection and hit-region index space; `message --list` and the remote fleet reader;
   `retire_finished_jobs`'s `observe_server` probe and `note_server_doubt`; `endpoint_of`'s receipt
   fallback; and pmd's own `enabled` sweep, which would keep driving a forgotten Autopilot row for
   ever.
9. Forget while a job is in flight for that request (`has_job` true), `--cancel` on a forgotten id, and
   `spawn --status` after the request file has been reaped.
10. A forgotten row still counts against the ceiling while its session LIVES. Forget a live child at
    the ceiling and assert the next dispatch is still refused for budget; assert the complement too,
    that once the session is gone `session_live` goes false and the seat is released WITHOUT the row
    being deleted.
11. A forgotten row is not DRAWN in the session list. Assert it by COUNTING rows on a seeded
    dashboard, not by searching for a name: a name search passes against a row that is drawn but
    truncated off-screen.

**Real tmux**, which a unit suite cannot replace: a stub agent inside a real `pm-` terminal, using only
its inherited env, spawns while a real dashboard is open, and exactly one child terminal starts in the
right folder with the Message; the same stub with no dashboard open returns `queued` (exit 3), and
starting a dashboard creates the child; the same stub under Codex's `workspace-write` profile, through
`codex sandbox … -- <command>`, can still write its request (skipped with a visible reason only when
Codex or its sandbox facility is missing — an installed but broken sandbox FAILS); a child that tries
to spawn gets `nested_spawn_refused`; killing the dashboard mid-request and starting a new one recovers
without a second terminal or Message; a child that completes has its row disappear and the parent's
poll return `done` with the summary parsed from the real CLI's output; a `needs_human` child leaves an
inert row and a resume command; a child killed mid-run gives `ended_without_result` with the row kept;
and a human attached to a finished child delays retirement until they detach.

## Prior art

Checked before v2 fixed the design, because every tool in this space has already hit "when is it done,
and who cleans up".

**agent-deck** (`asheshgoplani/agent-deck`, read from a local clone) is the closest analogue: a Go TUI
over tmux panes running unmodified vendor CLIs, with a conductor supervisor and `--parent` linkage.

1. **A hook is not a completion signal.** Its issue #1186: the conductor had no trustworthy "worker
   finished" signal because Claude's Stop hook fires at the end of every turn and maps to a generic
   "waiting" status. Completion is now asserted by the only party that knows, the worker, by ending
   its final turn with `===AGENTDECK_DONE=== status=<ok|fail> summary=<text>`. A tool with INTERACTIVE
   children was forced to invent a done-assertion, which is the strongest argument for a one-shot
   child: when the process exits, the task boundary IS the process boundary.
2. **Parse discipline worth copying.** `ParseDoneSentinel` rejects anything malformed "rather than
   guessed at", and `ScanDoneSentinel` takes the LAST valid line so a worker that retried reports its
   final outcome.
3. **PULL, not push.** Its issue #1225: a busy conductor has no idle window, so transitions go to the
   parent's durable outbox and the conductor drains it at its own turn boundary. They also carry two
   layers of de-duplication because they infer status by polling pane content; a job that writes one
   terminal state into a tombstoned receipt needs none of that.
4. **Archive, don't vanish.** Archiving is a timestamp plus a two-partition filter, `d` deletes with a
   30-second undo, and transcripts are preserved either way. Their worker "may NOT decide it's done".
   A job asserting its TASK finished is not a machine declaring the PROJECT done, so that invariant
   holds here. Notably agent-deck never runs a headless agent; the sentinel is the price of that
   choice.

**Claude Code's own multi-agent model.** A subagent runs in its own context window and returns
results; only its summary crosses back. Its transcript is kept per session and deleted after
`cleanupPeriodDays` (30 by default). The UI removes a successful subagent's row IMMEDIATELY and keeps a
failed or stopped one for 30 seconds. A subagent can be RESUMED with full history rather than re-run.
`claude -p` exits 0 on success and non-zero on failure; the last line of
`--output-format stream-json` is a `result` message carrying the final text, cost and session id, and
`--json-schema` makes that payload conform to a schema. For unattended runs it documents
`--permission-prompts none`. A `-p` run waiting on background work has a 10-minute idle ceiling
(`CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS`, `0` disables) — the bound lives in the ORCHESTRATOR.

**`codex exec`.** `--json` is a JSONL event stream (`thread.started`, `turn.started`, `item.*`,
`turn.completed`, `turn.failed`, `error`); the agent's text arrives as a completed `agent_message`
item and `turn.completed` terminates the turn. `-o/--output-last-message <path>` writes the final
message to a file, `--output-schema <FILE>` requests a schema-conforming final JSON "intended for
automated workflows that need stable fields", and `codex exec resume` continues a previous run.

**The ones that confirm the gap.** claude-squad documents no idle or done detection at all — you read
the preview or diff and press `D`. Conductor (conductor.build) ends at "when the work is ready …
archive the workspace", user-initiated. Both are human-driven, which is where v1 stood.

## Superseded

- **A separate request journal in `<registry>.spawn-requests/`, a pmd owner-record readiness protocol,
  and a CLI that wrote the registry itself** (the pre-v1 draft, `5a49b74`). Replaced by per-session
  request directories plus a broker, because the CLI's sandbox cannot reach the registry at all.
- **A child is an interactive Standard session a human then drives** (v1). Replaced by a one-shot
  headless job (v2), because v1 provisioned a child and stopped: the work's outcome had no route home,
  nothing retired the child, and only files were tidied, after a week. `launch.kind: chat` keeps v1
  rows readable.
- **`ready` as a terminal answer** (v1). It keeps its wire name and now means "launched and running",
  so a v1 parent's branch still reads.
- **The child writes `job-result.json` as its final action** (an early v2 draft). The HARNESS writes
  the result and the prompt asks for no final step, because both CLIs can emit a schema-conforming
  payload and agent-deck's sentinel exists only because interactive children cannot signal.
- **Every terminal state retires the row** (an early v2 draft). Only `done` and `cancelled` retire; a
  failure nobody saw is not cleanup.
- **`--no-session-persistence`** (an early v2 draft). Replaced by a pinned `--session-id` plus a resume
  command on a non-`done` receipt, because re-running a half-finished job from scratch is waste.
- **First valid result wins** (an early v2 draft). LAST valid wins, after `ScanDoneSentinel`.
- **A pmd nudge as a likely later phase** (an early v2 draft). Polling IS the design; the receipt is
  already the durable record a busy parent drains at its own turn boundary.
- **At most 5 existing ROWS per parent** (v1). The later specs describe admission as a global
  `MAX_LIVE_CHILDREN` budget computed by `live_child_budget`, counting LIVE children and never rows,
  with retirement freeing a seat.
- **The broker is the dashboard** (v1). The machine is a host-agnostic struct behind a port, so pmd can
  host it when no dashboard holds the lease; a copy in pmd would drift.
- **Recording the launch socket on the receipt** (an early 2026-12-21 draft). The endpoint belongs in
  `LaunchRecord`, written atomically with the `Attempted` transition, because the receipt is written
  best-effort after that transition and `precheck` rebuilds a missing receipt FROM the row.
- **Storing the endpoint is independently useful** (an early 2026-12-21 draft). Storage cannot stop a
  single wrong probe; only converting every reader does, and there is no point before the cancel work
  at which cancellation is independently safe.
- **24 `self.status` call sites, and four port methods** (an early 2026-12-21 draft). Twelve, after
  removing a double count; and four THEMES rather than four methods, with `Reporter` preserving four
  behaviours.
- **`retire`, `adopt_orphaned_rows` and `disable_row` are row-lifecycle port calls** (an early
  2026-12-21 draft). `retire` removes an expired request FILE, `adopt_orphaned_rows` is internal
  recovery, and `disable_row` is already a registry mutation; `remove_project` is what is genuinely in
  that group.
- **Nine call sites collapse an unreadable receipt into absence** (2026-12-22). There were ELEVEN, and
  the two missed were both in `spawn_harvest.rs`, one of them the guard that authorizes pruning a
  worktree.
- **Forget requires `is_job_terminal: false`** (forget v1). Proven with a probe to DELETE a git
  worktree, reintroducing the very defect the document was written to avoid. It also claimed
  `is_final && !is_job_terminal` was a shape only `Ready` had; it is shared by `Ready`,
  `NeedsAttention` and `OutcomeUnknown`.
- **Forget DELETES the registry row** (forget v2). Replaced by MARKING it, because a deleted row leaves
  nothing to carry `session_live` and would release the child's seat. That argument decided the
  mechanism rather than the other way round.
- **"Absence is what re-enables dispatch", applied to forget** (forget v1 and v2). With the row kept
  there is no absence, and a replay under a forgotten id is answered from the durable receipt.
- **The existing predicates alone make a marked row safe in the harvest sweep** (forget v3). Refuted:
  the sweep reaches `finish_job_row` only past the cancel arm, the parent gate and
  `receipt_proves_this_child`'s `session` requirement. A guard is needed.
- **`spawn --status` answering `children: []` for a host with no dashboard.** It now NAMES staged
  requests (v0.4.6), which made the gap visible without closing it.

## Not built

- **Forget, `ReceiptState::Forgotten`, `ErrorCode::TrackingEnded` and `pmtui session --forget`**
  (2026-12-22, "Forget a row without deleting its work"). NOT BUILDABLE AS WRITTEN; five gates open.
  The two defects it names — a row nothing can clear, and an unsafe removal that cannot be refused —
  are both still real.
- **Refusing an unsafe manual removal** (same spec). Deliberately deferred: refusing a removal an
  operator asked for is only defensible once forget exists.
- **The host port extraction** (2026-12-21): the `Reporter` group, the one non-reentrant broker turn
  with the host re-reading afterwards, the move of shared row operations and launch preparation below
  both binaries, the endpoint-aware shared census of live and reserved children, and pmd running the
  broker when no dashboard holds the lease. Proposed, not built. Only the launch-endpoint half is
  recorded as landed.
- **Autopilot children** (v1 deferred). Children are Standard-only in v1, and a job in v2.
- **A read-only `pmtui status --json` so a parent can check on its children** (v1 deferred). `spawn
  --status` later covered part of this.
- **Child-to-parent messages, completion reports, and Orca-style ask/reply** (v1 deferred).
- **Pushing anything to the parent** (v2). Polling is the whole mechanism.
- **`--create-dir`, and spawning from outside a pmtui session** (v1 deferred).
- **A cross-process registry lock** (v1 deferred). Needed only if a second registry writer appears.
- **Moving interactive New onto the persisted launch state** (v1 deferred).
- **Non-blocking fork identity wait** (v1 deferred, a follow-up from PR #39).
- **Nested spawn, or any depth beyond 1** (v1 and v2).
- **Interactive children as the child model** (v2's rejected approach B). A job that needs a
  conversation returns `needs_human` and leaves a resumable conversation behind.
- **Any queue beyond the child budget** (v2).
- **A history view of finished jobs** (v2). The receipts are the history; a reader for them would be a
  later delta.
- **Archive-as-a-field** (v2, rejected): agent-deck's `ArchivedAt` plus a visible/archived partition,
  which never deletes a row. Here the receipt already is the durable record, and `registry.json` is
  the human's session list, so accumulating retired job rows would make a human-owned file grow
  without bound.
- **A destructive repair verb for a corrupt receipt, or quarantine by rename** (2026-12-22
  disposition, explicitly refused). Absence is exactly what re-enables dispatch.
- **A timeout in the broker** (v2, refused by decision). The bound belongs to the parent.

## Open questions

- **Whether pmd should broker on a host where a dashboard is merely CLOSED rather than absent.**
- **Whether pmd stays incumbent, yields when a dashboard returns, or runs only on opt-in**, and what
  authority it has to run staged work while no UI is open. The lease is exclusion, not preference, and
  it is held for the process's life, so this must be decided BEFORE pmd is enabled as a host.
- **The lease is still keyed on the registry alone.** The endpoint work makes a handover SAFE rather
  than preventing it.
- **Where a forgotten row's mark is stored** and the four other forget gates.
- **Whether `is_job_terminal` should be renamed or split**, since its doc says "once a JOB's own work
  has ended" while its real question at every call site is "does this hold a durable answer that must
  not be replaced".

## Risks

- **A runaway child.** Accepted by decision; the parent's own bound and `d` are the controls. Prior art
  agrees the ceiling belongs to the orchestrator.
- **A child that stalls without exiting.** Narrowed by `--permission-prompts none`, which denies rather
  than waits, and by codex's `exec` being unable to prompt. What remains is a model loop, which the
  parent cancels.
- **Orphaned sidecars.** A child's MCP servers and background shells are the harness's to reap;
  SIGTERM-before-kill gives it the chance. agent-deck reports accumulating orphaned MCP processes as a
  real failure mode, which is why the acceptance list asserts the window's process group is gone after
  a cancel.
- **`stream-json` verbosity.** Bounded by log rotation, not by dropping output.
- **Writer rollout boundaries.** A new `ReceiptState` value and a new `ProjectEntry` field each break
  an older binary in a different way: the first fails a reader's parse, the second is silently ERASED
  by an older writer that takes the lease.
