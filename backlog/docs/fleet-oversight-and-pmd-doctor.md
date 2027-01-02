---
id: doc-14
---
# Fleet oversight and pmd doctor

Two small, unrelated read-only surfaces. **Fleet oversight** answers the one question no existing
pmtui surface answers: across the fleet, what was decided *without* the human. **`pmd doctor`**
answers whether a local supervisor installation and its registered sessions are coherent, without
entering daemon control flow. They share only a discipline — both watch and neither acts — so each
gets its own section below.

Sources, oldest first:

| Spec | Date | Status as written |
|---|---|---|
| [`2026-08-30-pmd-doctor-design.md`](../../docs/superpowers/specs/2026-08-30-pmd-doctor-design.md) | 2026-08-30 | design |
| [`2026-11-10-fleet-oversight-design.md`](../../docs/superpowers/specs/2026-11-10-fleet-oversight-design.md) | 2026-11-10 | design, not implemented (stated in the spec) |

Both documents are proposals written before the work. Nothing below asserts that a surface exists in
the product.

---

# Part 1 — Fleet oversight

## What it is for

Oversee anything the fleet did, and check any of it on demand. The binding constraint is coherence:
oversight must fall out of mechanisms pmtui already has, one level up, rather than arrive as a second
paradigm beside them.

## The question no existing surface answers

| Surface | Answers |
|---|---|
| status bar tallies | how many rows are running, idle, needing you — **now** |
| `NEEDS YOU (n)` group | which sessions need you — **now** |
| decision lane (`v`) | one session's decider history, full screen, on demand |
| `pmtui.log` | a flat text tail of this dashboard's own statuses |

Every one is about the present, or about one session. None answers *"across my fleet, what was
decided without me?"*

**The complement is the whole design.** A surface that instead showed *what needs you* would re-create
the VERDICT row, which was deleted for restating the `NEEDS YOU` group it sat above — with one needy
session the same fact appeared three times. Oversight is not a fourth way to say "look here"; it is
the record of everything that did **not** stop to ask.

## Prior art: flightdeck's gate

`scasella/claude-flightdeck` is a Claude Code mod with the closest existing thing. Its `gate` panel is
one cell per permission check, coloured by **how it was decided**: green allowed without asking, blue
decided by the auto-mode classifier or by the human and then run, amber pending, red denied, dim when
the call was made inside a subagent. It carries totals, a drill-down per tool family, and masked
credentials.

Four disciplines carry over, three confirming existing rules and one new:

1. **The oversight layer only watches.** Stated there as a boundary: "Every hook passes its event on
   unchanged: it never denies, rewrites or delays a tool call, a prompt or a subagent." Already this
   repo's rule for hooks; now confirmed by something shipping.
2. **Every number names the event it came from.** Their docs carry a literal `From` column
   (`turn.step`, `agent.spawn`, `tool.check`): "Every number comes from a real session event."
3. **A capability manifest, not a sandbox.** `claude plugin validate .` prints exactly what the plugin
   hooks and calls. That is the answer to "can I trust this hook" once hooks exist, and `doctor` is
   where it belongs here.
4. **NEW — "What is inferred, not measured."** A whole documented section. They do not try to make
   inference better; they **mark** it. An estimated compaction count renders `⟲~1`, the log says
   `context compacted (estimated)`, inferred architect moments are labelled `(inferred)`, and each
   case gets a paragraph saying why it cannot be known.

## Mark what is inferred

Point 4 lands on this repo's worst recurring defect. The status glyph means *working*, not merely
*alive*, and that rule has been broken repeatedly by conflating liveness with activity.

The conflation is not a bug to out-engineer. The honest response is a **truthful glyph**, not a better
predicate:

- one mark when the agent told us — a turn signal fired, a marker was written, a receipt landed;
- a visibly different mark when the pane merely looks busy.

A confident glyph over an inference is a lie; a tilde is not.

This is not a new invariant. It is the existing one — the glyph means working — rendered honestly for
the case where it cannot be known. It is the smallest piece, independent of everything else here, and
it corrects something users already see.

### Rejected alternative: ask the agent for its state over OSC 7501

OSC 7501 would give a **reported** state from the agent itself, removing the inference entirely.
Measured: tmux 3.6a swallows it — a report emitted in a pane leaves nothing in `capture-pane -e`, no
format and no option. So pmtui has no way to read a reported state until it owns the pty, and marking
the inference is the only available honesty.

## The gate, in pmtui's own vocabulary

Nothing here is a new mechanism. Each piece is an existing one used one level up.

**The record is the counters that already exist.** Every session's state carries `DecisionCounters`,
whose six fields are `disposed`, `working`, `monitoring`, `auto_flow`, `escalated` and `stalled`. The
spec names them without restating what each counts, and does not add a field.

The gate sums them over the rows on screen, following the status bar's own rule: "the tallies are
counted here rather than cached on `App`, so the number on screen is always over the rows on screen."
No new state, no cache, no new writer, and single-writer stays intact.

**A cell is an action, coloured by who decided it.** Not by severity — by **authority**: the human, the
decider, a deterministic policy, or nothing yet. That axis is what makes the surface oversight rather
than a second status display.

**Drill-down already exists.** Opening a cell opens the decision lane (`v`) for that session, which
already expands the question, the deterministic policy, the result, the reason and the duration. No
new full-screen view is built.

**Colour is the theme's.** Every hue comes from a role in `src/theme.rs`, and severity is carried by
glyph, word and badge as well as hue, so the existing chrome invariants cover the gate for free.

## Where it lives

This is where the verdict row died, so placement is load-bearing.

| Option | Verdict |
|---|---|
| A new always-on row | **No.** That is the verdict row's grave. |
| A fourth body panel | **No.** The body already collapses three ways (list-only, stacked, two-column); a fourth region competes with SESSIONS and PREVIEW at every width. |
| A third view, reached as `Sessions` and `Tasks` are | **Yes.** A view is "check if necessary" by construction: you go to it, so it costs no always-on space, and it matches how `v` and the board already work. |
| One status-bar chip beside it | **Yes.** It carries a number the existing chips do not: decisions taken without you since you last looked. That is the "oversee anything" half — always visible, one number — and it is not the verdict-row mistake, because the listing is not in the same frame. |

## Grouping: the two views want opposite axes

SESSIONS already groups by one axis. `RowGroup` is `NeedsYou → Autopilot → Standard → Paused`, and
`row_group` is pure over the view so the sort and the render cannot disagree. That axis is **urgency**,
and its ordering is load-bearing: "human-owned work outranks operating mode and terminal availability";
"an explicit pause remains authoritative even if the frozen posture still needs attention."

The gate has no urgency axis **by construction**: everything in it is something that did not stop to
ask. Remove urgency and nothing organizes the list. So the gate groups by **lineage** — a root session
and everything whose `spawned_by` chain reaches it — which is also how the work was actually
structured. Grouping is not an addition to oversight; it is what oversight needs *instead of* urgency.
That is why the view and the grouping arrive together.

**Urgency stays primary in SESSIONS, and lineage must never become a container there.** A needy child
inside a collapsed parent group is less visible than a needy child at the top of the list, and the
product's one job is telling a human which agent needs them. Lineage is already a cue in that view —
`from <parent>` appears in the preview head and on the Task card — and a cue is the right weight for it.

**For fleet focus in SESSIONS, filter rather than regroup.** Scoping the list to one coordinator's
fleet keeps the urgency ordering intact inside the scope, where regrouping would fight it. The `/`
switcher is the existing vocabulary for choosing what the list is about.

**The orphan group is real, and is itself an oversight finding.** Removing a row deletes only that
session's own state subtree, so deleting a coordinator leaves its children running with `spawned_by`
pointing at a row that is gone — `spawned_by_label` already falls back to the raw id for exactly this
case. Those rows need a home in the lineage grouping, and "these ran for someone who is gone" is
something a human should be shown rather than left to infer from a label that stopped resolving.

## At fleet scale

Flightdeck changes representation rather than letting cards shrink: "cards side by side while they
fit… Beyond that, swimlanes on one time axis." The Task board has the same problem at five-plus
children and no answer. The gate takes the same approach — dense cells while they fit, a collapsed
per-session summary beyond that — and the board is worth revisiting with it.

## What this must not become

- **A second place to find what needs you.** The complement, or nothing.
- **An authority.** The gate watches. It never answers a question, approves an action, or retires a
  row. If oversight could act, a human reading it could not trust it as a record.
- **A new writer.** It reads session state and registry rows. `pmd` remains the sole writer of
  `state.json`, the worker of `needs-you.json`, and pmtui of the human-owned files.
- **A durable archive.** The counters live as long as the session's row, like everything else under
  `.project-state/sessions/<seg>/`. Removing a row takes its history with it, by the rule already
  written down.

## Dependency order, and why

This is ordering by dependency, not a delivery plan:

1. **Mark what is inferred** — smallest, independent of everything below, and it corrects a visible lie.
2. **`pmtui ls --json`** — the read spine. A manager agent needs it, a status line wants it, and the
   gate's fleet aggregation is the same projection rendered instead of printed.
3. **The gate view and its chip** — needs (2) for its aggregation and benefits from (1) for honesty.
4. **The capability manifest in `doctor`** — only once hooks exist; there is nothing to declare before
   that.

## Verification this needs

- An inferred glyph and a measured glyph must be distinguishable on a real pane, **captured**. A unit
  test asserting two different enum values proves nothing a human sees.
- The gate must be shown NOT to restate the `NEEDS YOU` group: a test with one needy session that
  asserts the fact appears **once**. That is the regression the verdict row was deleted for.
- Aggregation must be counted over rows on screen, with a test that a removed row's counts leave the
  total — the status bar's rule, held to.
- The real-tmux acceptance must drive the view at five-plus sessions, because legibility at scale is
  the whole question and no unit test answers it.

---

# Part 2 — `pmd doctor`

## What it is for

`pmd doctor` answers whether the local supervisor installation and its registered sessions are
coherent, without entering daemon control flow. It is safe to run while pmd, pmtui, workers, deciders
and human tmux clients are active.

## Command surface

```text
pmd doctor [--registry <path>] [--socket <name>] [--json]
pmd --version
```

Text is the interactive default. JSON is a stable automation surface.

| Exit | Meaning |
|---|---|
| `0` | no failed checks; warnings are allowed |
| `1` | at least one failed check |
| `2` | invalid CLI usage |

## Check model

Every check has a stable identifier, one status, a summary, optional detail, and optional manual
remediation. **Remediation is guidance only; doctor never performs it.**

| Status | Meaning |
|---|---|
| `PASS` | expected state is present and valid |
| `WARN` | degraded, optional, stale, disabled, or not-yet-started state |
| `FAIL` | required state is corrupt, inconsistent, or unavailable |
| `SKIP` | a prerequisite failed, so no claim is made |

## The checks

- pmd version;
- registry readability, plus blank IDs, duplicate IDs, and non-absolute roots;
- enabled and disabled root availability;
- config, control, ledger and driver JSON, including config validation and registry/ledger engine
  agreement;
- required Autopilot goals and bounded human cadence;
- worker markers, optional checkpoints, and human answer inboxes, including special-file and size
  rejection for worker-facing runtime JSON;
- orphan session-state directories;
- canonical worker skill freshness;
- worker and configured decider executables, by executable `PATH` metadata only;
- `notify-send` availability, without sending a notification;
- tmux version, and a read-only session inventory on the selected socket;
- missing expected project terminals, unregistered `pm-*` terminals, active `pmsup-*` terminals
  correlated with durable consult ownership on enabled Autopilot rows, and stale or
  mode-inconsistent decider terminals.

### Status rules that are not obvious

| Condition | Status | Why |
|---|---|---|
| Missing ledger | valid | absent before first launch |
| Missing driver record | valid | absent before first launch |
| Missing config | `WARN` | the session cannot be driven yet |
| Missing **enabled** root | `FAIL` | a row that should be drivable has no tree |
| Missing **disabled** root | `WARN` | nothing is trying to drive it |

## Read-only boundary

Doctor is a dedicated CLI action and never calls daemon startup or sweep code.

It performs **only**:

- file metadata and byte reads;
- executable metadata lookup on `PATH`;
- `tmux -V`;
- `tmux -L <socket> list-sessions`;
- `tmux -L <socket> display-message` for the `pane_dead` state of an expected decider.

It **never**: acquires a daemon, socket, chat, input or coordinator lock; creates or removes a stop
file; rewrites JSON; refreshes a skill; starts or kills tmux; sends keys; emits a desktop
notification; or launches Claude or Codex.

## JSON contract

```json
{
  "schema_version": 2,
  "pmd_version": "0.1.0",
  "status": "warn",
  "registry": "/path/registry.json",
  "socket": "pmd",
  "checks": [
    {
      "id": "registry",
      "status": "warn",
      "summary": "registry does not exist",
      "detail": "/path/registry.json",
      "remediation": "create or import a session from pmtui"
    }
  ],
  "summary": {
    "pass": 4,
    "warn": 1,
    "fail": 0,
    "skip": 0
  }
}
```

Compatibility rule: **new checks may be added without changing `schema_version`.** Renaming fields or
status values, or changing their meaning, requires a schema version change.

## Acceptance

Unit fixtures cover healthy, absent, malformed, inconsistent, stale and unavailable inputs.

The real-tmux acceptance creates registered, unregistered and stale-supervisor sessions, then runs both
text and JSON doctor modes. Before-and-after snapshots require:

- identical file trees, bytes, inode, size, mode and modification time;
- identical pane PIDs, commands, dead/alive state, start commands, clients and captured content;
- all sessions still alive;
- no invocation of a fake `notify-send`.

## Superseded

- **JSON schema version 1.** Replaced by `schema_version: 2`, which adds the optional `remediation`
  field to each check. Version 1 carried no remediation guidance.

## Open point

The fleet-oversight spec assigns the capability manifest to **`pmtui doctor`**; the doctor spec defines
the command as **`pmd doctor`**. The two were written ten weeks apart and the binary is not reconciled
between them.

---

# Not built

Nothing in either document is asserted to exist. These items read as deliberately abandoned rather than
merely unstarted:

- **Reported agent state over OSC 7501** (`2026-11-10-fleet-oversight-design.md`). Measured and
  abandoned: tmux 3.6a swallows the sequence, so no format, option or `capture-pane -e` read returns
  it. pmtui must infer "working" from a pane until it owns the pty, and therefore marks the inference
  instead.
- **The VERDICT row** (referenced as prior history in `2026-11-10-fleet-oversight-design.md`). Deleted
  for restating the `NEEDS YOU` group it sat above; the fleet-oversight design exists in part to avoid
  re-creating it.
- **The capability manifest in `doctor`** (`2026-11-10-fleet-oversight-design.md`, item 4 of the
  dependency order). Explicitly deferred until pmtui has hooks: there is nothing to declare before
  that.
