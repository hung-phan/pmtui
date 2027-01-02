---
id: doc-15
---
# The dashboard, the board and pointer parity

The dashboard is the operator console for a person supervising several long-running Claude and Codex
sessions. It has to make three things cheap: scanning fleet state without reading every row,
answering one decision and leaving again, and starting new work without switching surfaces. This
document consolidates the design of the two top-level views over the same runtime (the Session
workbench and the Task view), the lane projection behind the board, work-led cards, direct dispatch
of an initial Message, full pointer parity over every drawn control, the inline composer, the `/`
quick switcher, conversation fork, and the `v` audit view with its turn trace. It is the design as
designed — these were proposals written before the work, so read a statement here as what the design
asks for, not as a claim about what exists.

Sources consolidated here, oldest first:
[`2026-08-30-unified-turn-trace-design.md`](../../docs/superpowers/specs/2026-08-30-unified-turn-trace-design.md),
[`2026-09-28-pmtui-workbench-ui-design.md`](../../docs/superpowers/specs/2026-09-28-pmtui-workbench-ui-design.md),
[`2026-09-28-session-board-design.md`](../../docs/superpowers/specs/2026-09-28-session-board-design.md),
[`2026-09-28-direct-dispatch-pointer-parity-design.md`](../../docs/superpowers/specs/2026-09-28-direct-dispatch-pointer-parity-design.md),
[`2026-09-28-conversation-fork-design.md`](../../docs/superpowers/specs/2026-09-28-conversation-fork-design.md),
[`2026-09-28-board-native-workspace-design.md`](../../docs/superpowers/specs/2026-09-28-board-native-workspace-design.md).

## Table of contents

1. [The one workload](#1-the-one-workload)
2. [Two views over one runtime](#2-two-views-over-one-runtime)
3. [The derived lane projection](#3-the-derived-lane-projection)
4. [Work-led cards](#4-work-led-cards)
5. [Session display names](#5-session-display-names)
6. [The inspector and Task detail](#6-the-inspector-and-task-detail)
7. [Direct dispatch and intent-first create](#7-direct-dispatch-and-intent-first-create)
8. [Pointer parity](#8-pointer-parity)
9. [The inline composer](#9-the-inline-composer)
10. [The quick switcher](#10-the-quick-switcher)
11. [Conversation fork](#11-conversation-fork)
12. [The audit view and the turn trace](#12-the-audit-view-and-the-turn-trace)
13. [Responsive layout and colour](#13-responsive-layout-and-colour)
14. [Failure and authority rules](#14-failure-and-authority-rules)
15. [What a change here must prove](#15-what-a-change-here-must-prove)
16. [Superseded](#16-superseded)
17. [Not built](#17-not-built)

---

## 1. The one workload

There is exactly one workload: a managed session. A managed session already owns the user-visible
identity, project directory, conversation, terminal, goal, Autopilot state, decisions, and audit
history. A second work object above it would duplicate identity and force a user to decide whether an
action applies to the task or to its session, so pmtui does not add a Task, Issue, Run, or Ticket
entity above managed sessions.

A board card is therefore a projection of a managed session, keyed by its stable session id. A
Board-created task persists a human title on the managed-session registry entry; the linked managed
session remains the execution record. The task model is one task to one managed session. No separate
Issue/Run hierarchy, and no git branch or worktree manipulation, belongs to it.

The task title is human-owned registry metadata and never instructs the worker independently. The
initial Message (Standard) or the Goal (Autopilot) remains the execution instruction.

### What stays out of scope

Ticket lifecycle, queues, detached execution, worktrees, and multi-pane terminal management are
outside this subsystem. They require independent user problems and must not be inferred from the
desire to start, find, and interact with a normal session more easily. Nor does the design replace
the real agent terminal with a custom transcript protocol, or add decorative dashboards, analytics
charts, avatars, or illustrations.

## 2. Two views over one runtime

Two user interfaces sit over the same runtime:

| View | What it is for |
|---|---|
| **Session workbench** | the terminal-first UI: a session rail, the selected session's preview/transcript, and detailed control. Rows are sessions. |
| **Task view** | a task-first, full-width lane UI for creating, scanning, inspecting, and steering ad hoc work. Cards are the same managed sessions. |

`Tab` and `Shift+Tab` switch between the two top-level views. The Session workbench remains unchanged
for direct conversation, and the Task view writes no board state of its own: it is read from
`App.projects`.

The persistent top-right controls own the three global actions in **both** views:

- `/` Switch — the quick switcher;
- `Tab` — change projection;
- `n` — create.

The bottom menu contains selected-item actions only. The one exception: where a narrow terminal hides
those controls, the lane menu keeps `Esc` back to the Session view. A switcher opened from Task view
returns to Task view on selection or cancel.

### Workbench geometry

The workbench compresses fleet health plus selected-session state to at most three terminal rows.
Rail entries stay one row each and shed whole fields rather than truncating several. The audit view
stays full-screen, with a compact global-attention indicator in the chrome, rather than spending
terminal width on a permanent drawer.

The session rail groups rows by `Needs you`, `Autopilot`, `Standard`, and `Paused`, with a
one-column semantic state marker, the session id, a concise current status, the engine, and elapsed
time. The selected treatment stays visible without replacing the state colour, and click selection
goes through the same conceptual route as keyboard selection.

The selected workspace is visually dominant and unframed inside its column: session identity, project
path, engine/model and mode control; contextual attach/pause/restart actions; one compact status
band for goal, current result, next action, and elapsed time; an optional attention decision band
with a fully wrapped question and its choices; the live transcript as the largest region; and the
composer anchored above the global action bar. The transcript is the subject, not a preview card.
Empty, loading, disconnected, and waiting states state the truth directly.

Narrow terminals keep the established fallback: very narrow widths show the Sessions list only, and
medium widths stack Sessions above the selected detail panel.

## 3. The derived lane projection

Task columns are projections of runtime truth. Lane membership is a pure exhaustive projection over
`ProjectView`: every enabled session appears in exactly one lane, and no card exists without a
registry session.

Lanes, in order:

| # | Lane | Derivation |
|---|---|---|
| 1 | **Paused** | explicitly disabled |
| 2 | **Needs You** | human decisions, capability gaps, stuck work, and completion confirmation |
| 3 | **Pending** | an enabled Standard item that is idle or not started |
| 4 | **Autopilot** | an enabled Autopilot item between turns or waiting for its next heartbeat |
| 5 | **Working** | a live agent confirmed to be actively producing a turn |

Rules that hold over the projection:

- There is **no manually assigned status** and **no machine-owned Done column**. Only the human
  removes or closes a session. A confirm-done request is a Needs You card; a machine never creates a
  Done state.
- Cards move because the underlying session or Autopilot state changed, never because pmtui persisted
  a board status.
- Cards **cannot be dragged** between observational states. Drag-and-drop is intentionally absent:
  dropping a card onto Working or Needs You has no honest single state transition. Answer, Mode,
  Pause, Resume, and Close are the explicit operations that change runtime truth.
- Refresh and status changes preserve selection by stable session id.
- Keyboard and click card selection use one handler.

Needs You contains **every** human decision, `confirm_done` included.

## 4. Work-led cards

Each card leads with human intent. The title is the first of these that resolves:

1. the persisted task title, for work created from Task view;
2. otherwise the first non-empty line of `brief.md`;
3. otherwise the Standard session's initial Message;
4. otherwise the managed-session id, for pre-task sessions.

Secondary metadata stays visible below the title: session id, project-directory basename, engine, and
Standard/Autopilot mode. Runtime state and next action wrap below that. Fork lineage
(`fork of <parent>`) and terminal availability (an offline label when the terminal is unavailable)
remain visible. Waiting age shows when a decision is open.

Cards are individually bordered, compact, and stable-height: column and card dimensions are fixed for
the frame, so changing status text cannot shift navigation targets. Cards do not repeat explanatory
help text and do not expose raw state-file fields.

Missing or unreadable Goal/Message data falls back to the session id. It does not hide the card and
does not block lifecycle control.

## 5. Session display names

`R` edits an optional human display name for the selected managed session. The stable session id
remains immutable, because it owns tmux names, state paths, locks, and conversation identity. A blank
rename clears the display name and restores the stable id as the label.

The New Session and New Task forms expose the same optional Name field, while keeping Message/Goal as
their initial focus.

The display name is human-owned registry metadata. Session rows, Task cards, selected preview chrome,
attention names, and `/` switch results show and search it, while every click and action still
commits by stable session id. Existing registries without the field remain valid.

## 6. The inspector and Task detail

### Selection versus detail

Clicking a card selects it and reveals, in the bottom menu, its state-specific primary action plus
Restart, Delete, applicable Fork, and applicable Audit — without leaving the lanes. A lane chip
appears **only** where its key acts on that card. `Enter` replaces the lanes with a full-width Task
detail view.

Task detail reuses the ordinary selected-session preview, transcript, stop surface, and Message
shelf. It does not create a second detail implementation and does not duplicate the board's lifecycle
controls.

| Input | In lanes | In Task detail |
|---|---|---|
| click a card | select; update bottom-menu controls | — |
| `Enter` | open Task detail | attach through the ordinary terminal route |
| `Esc` | close the inspector, keep board and selection | return to lanes |
| `j`/`k`, `h`/`l` | move between cards; the inspector follows the stable selected session id | — |
| `s`, `m` | see the `s` routing rules below | reuse their existing handlers and preconditions |
| `p`, `r`, `d`, `f`, applicable `v` | route through the same keyboard handlers | same |

The inspector is a viewport, not persisted state. Leaving and reopening the board alters no managed
session.

### Where `s` goes

Message is intentionally composed in detail, because lane mode can show neither the target transcript
nor the delivery result. So lane `s` never opens the composer in place:

| Selected card | Lane `s` does |
|---|---|
| has an open stop | Answer — the Needs You card's primary action — from any lane |
| Needs You with no open stop (Blocked Standard, or Stuck) | follows the Session view's `s` route: opens Task detail with its composer, so the lane's main action is never dead |
| any other lane | neither advertised nor handled; `Enter` opens Task detail first |

In detail, an open stop changes the shelf action to Answer while retaining the simple Message title:
`s` or a shelf click uses the Answer entry rather than an ordinary Message composer. Existing
Autopilot deliverability checks remain authoritative throughout.

### Status history

The existing wrapped Status history sits below board content at the same adaptive height as the
Session view. It keeps action failures visible and scrollable without duplicating status state.
Entered Task detail omits the Status band and returns those rows to the transcript; the footer then
carries the latest status, so refusals stay visible.

Fork creates and selects the child card but remains in lane view. `Enter` alone opens Task detail.

## 7. Direct dispatch and intent-first create

### The initial Message

The Standard create form exposes and initially focuses an optional `Message`, using the existing
text/editor surface. Configuration remains visible but does not precede intent.

| Message | Launch behaviour |
|---|---|
| empty | launch the normal interactive terminal at its prompt; byte-compatible with the existing launch |
| non-empty | append the message as the fresh CLI's initial positional after `--` |

- Claude and Codex use their existing interactive create commands. No `-p`, no `exec`, and no
  detached helper is introduced.
- The registry records the original message for audit, but **only the create path submits it**.
- An immediate launch error may retain one in-memory first-launch retry. A successful launch clears
  it, and persisted provenance never makes a later fresh Codex terminal replay the message.
- Restart and resume continue the conversation **without** the message.
- Autopilot continues to use Goal and the protocol-framed first wake, so Message is hidden there.
  Autopilot never receives a Message argument.

#### The size bound, and why

An initial message travels inside the terminal's launch command, which tmux sends to its server as
one 16 KiB message. The whole shell-quoted launch command is therefore bounded at 12 KiB
(`LAUNCH_COMMAND_MAX_BYTES`), leaving room for the session name and working directory. Intake refuses
a longer Message **before any launch**. Control bytes continue through the existing field and paste
sanitization.

### Quick create from the Task view

`n` from the Task view opens the existing create flow over the board with task-specific defaults:

- persist the first non-empty request line as the task title;
- prefill the selected session's project directory;
- inherit its worker engine and model;
- start on Standard;
- focus Message first;
- show intent before runtime configuration.

Typing a Message and pressing `Enter` is enough to create and launch ordinary ad hoc work in the
current project. Advanced engine, model, directory, and Autonomy fields remain available in the same
form. Cancel returns to the board; success returns to the board, selects the new managed session, and
opens its inspector.

Generic `n` from the Session workbench keeps the current unprefilled, session-oriented behaviour and
creates no task metadata.

Quick create writes only the ordinary registry entry — task title included — and per-session
human-owned files, through the existing create path.

A fork is the context-preserving ad hoc path: it creates another Standard card in the same project
with lineage, which then moves independently as its session runs.

## 8. Pointer parity

The render pass publishes hit regions from the same layout objects it draws. Nine region classes
exist:

| # | Region | Click action |
|---|---|---|
| 1 | session-row regions | select the row |
| 2 | the selected preview title region | the existing `Enter`/attach route, in the Session view and in open Task detail. The transcript body stays inert |
| 3 | the dormant composer shelf | routes through the ordinary `s` handler: opens Message, or Answer when the selected session has an open stop |
| 4 | create-form summary rows | focus their field only |
| 5 | fitted keybar chip regions | carry a typed key action and call the existing key handler |
| 6 | the persistent top-right `/` Switch, `Tab` view, and `n` New controls | the same typed key actions in both views. Below 72 columns they appear as key-only badges, while they fit beside the whole daemon chip |
| 7 | quick-switcher result rows | commit through the same method as `Enter` |
| 8 | Task cards, keyed by stable session id | select their session without leaving the lanes |
| 9 | Task columns | wheel targets that move the card selection — **not** click targets |

**No pointer handler reimplements business behaviour.** Confirmations, disabled actions, paused
resume, Autopilot ownership, and input locking all remain in the keyboard-owned action methods.

### Wheel behaviour

The wheel acts on the pane under the pointer:

| Pointer over | Composer closed | Composer open |
|---|---|---|
| sessions list | moves the selection | does nothing, so the composer stays bound to its session |
| Status log, detail pane | scrolls | scrolls |
| a board column | moves that column's card selection; nothing over an empty column | same |
| an open inspector | scrolls the reused detail pane | same |

The lane and card windows scroll only when the selection leaves them, so the column under the pointer
stays put. The Answer overlay and the audit view keep their own wheel scrolling.

### Region safety rules

- Hit regions are cleared at the beginning of **every** frame and rebuilt only for rendered controls.
  A click commits by stable session id, never by a stale vector index.
- Hidden create fields and model-list detail rows publish no focus target.
- A click never cycles a toggle or selects a model; it first focuses the summary row.
- Composite hints such as `↑↓/jk`, separators, clipped chips, and status text are inert.
- Clicking an empty preview uses the normal honest `Enter` refusal.
- Clicking through an overlay cannot reach the dashboard behind it.
- Clicking the inspector's preview title and Message shelf routes through the same pointer handlers as
  the main workbench.

## 9. The inline composer

`s` activates the composer panel at the bottom of the selected detail pane, below the transcript,
while leaving the session list and transcript visible.

### Geometry

| Space available | Composer |
|---|---|
| roomy | eight rows, matching the Status log: two borders and six text rows |
| compact | shrinks, down to a floor of three rows, so the preview keeps six rows where it can |
| very narrow, list-only body | gives way to the composer, as `docs/SPEC.md` describes |
| full composer plus a sixteen-row preview fits | a dormant shelf for the selected session stays visible between sends, and routes a click through `s` |

It still targets the one existing project terminal and converges on the existing send planner and
delivery method.

### Draft lifecycle

- The open composer stays bound to the session it opened on. No key and no sessions-list wheel moves
  the selection while it is open, though the detail and Status panes still scroll under the wheel.
- Draft state is keyed by session id in pmtui memory.
- `Esc` parks the current field, including its caret; reopening restores it.
- A successful delivery removes the draft.
- Refusal and delivery errors keep the field open and unchanged.
- Cancelling or failing `$EDITOR` restores the seed as that session's draft.
- Removing a session removes its draft. Exiting pmtui neither persists nor replays drafts.

The composer is a dashboard interaction surface, not worker state. It writes no registry, ledger,
marker, brief, directive, or checkpoint data.

## 10. The quick switcher

`/` opens one search overlay over existing managed sessions — and nothing else. It selects existing
sessions only; it creates no task or ticket state and lists no actions.

- Filtering is case-insensitive over the session id, its human display name, and the registered
  project directory.
- Result ordering stays identical to the current attention-first dashboard order.
- The current session is highlighted when the query is empty.
- Typing narrows results; Up/Down and Page keys move the result cursor.
- `Enter` or a result click selects that same existing dashboard row and closes the overlay.
- `Esc` closes without changing selection.
- No match is an honest empty state, and `Enter` is then a no-op.
- The query is ephemeral and causes no filesystem or tmux mutation.
- A switch opened from Task view returns there after selection or cancel.

## 11. Conversation fork

A user often wants to explore a different direction without losing the current conversation. A blank
session throws away useful context; resuming the same conversation mutates the original history.
Both engines expose a real fork operation, so `f` uses it.

A fork is **another normal session in the same project**, not a task attached to a session.

### Product contract

- `f` forks the selected session. The keybar exposes the same action as a clickable `Fork` chip when
  an agent-loop row is selected. Keyboard and chip invoke the same `f` handler.
- The source must have a known conversation identity. A never-started session is not forkable, and
  the refusal tells the user to send its first message. That includes a Claude session whose minted
  id has no transcript on disk yet.
- If the source terminal is live, it must be **idle and unattached**. Idle means two `Idle` captures
  one dashboard tick apart with an unchanged transcript and, for a Claude source on Autopilot, no
  outstanding hook-reported turn — the same merge the dashboard row applies.
- The child receives a unique `<source>-fork` session name, with the normal numeric suffix if needed.
  It uses the same project directory, worker engine, worker model, goal, directive, and decider
  configuration.
- The child always starts on **Standard**. Fork creates context, not autonomous authority; the human
  may turn on Autopilot with the existing `m` action.
- The fork starts immediately in its own persistent `pm-...` terminal and becomes the selected row.
  `Enter`, `s`, pause, restart, remove, and Autopilot then work exactly as for every other session.
- The source registry entry, terminal, durable session content, and conversation history are **never
  modified**. Fork may create the ordinary empty `input.lock` artifact used by every pane-input
  critical section.
- Fork creates and switches no git branch or worktree. Both conversations see the same project
  directory, matching the engines' native fork behaviour.

#### The known gap in idle detection

The hook turn is counted from pmd's last nudge, so a **Standard** source relies on the two captures
alone. A silent Claude tool call that leaves the prompt unchanged across both captures is not detected
there. Fork never snapshots a response that changes between the captures and never races a human or
pmd input delivery.

### Engine mapping

Claude launches the equivalent of:

```text
claude --resume <source-id> --fork-session
```

An injected `SessionStart` hook atomically writes Claude's actual child session ID to the destination
session state. The row is not enabled until pmtui reads a valid UUID that **differs from the source**.

Codex launches the equivalent of:

```text
codex fork <source-id>
```

Codex chooses the child thread ID. pmtui reuses its exact live-process rollout probe to capture that
ID and seed the child registry entry. pmtui never guesses from the newest rollout or the project
directory alone. While `codex fork` starts, it holds the source rollout open to copy its history, so
a probe that still sees the source ID keeps polling until the bounded wait ends.

A live Codex source is identified with the same exact probe, under the source input lock:

| Probe result | Outcome |
|---|---|
| a live ID | that is what makes a Standard Codex session forkable — it records no ID when pmtui starts it |
| an ID that disagrees with the saved one | refuse, as restart does |
| proof of no conversation | fall back to the saved ID |

### Ordering and failure rules

1. Re-read the source registry entry and session-owned state.
2. Acquire the **source input lock**, then recheck that any live pane is unattached and idle.
3. Reserve the child session ID and append a **disabled** destination row, so pmd cannot drive it
   during setup.
4. Seed the child's human-owned files.
5. Acquire the **child driver lock** and launch the native fork command.
6. Capture and validate the actual child identity, allowing normal CLI startup latency within a
   bounded wait. A child whose session ends, or whose pane dies, stops the wait at once. The source
   input lock stays held until this step ends, because the child's identity is the earliest evidence
   that the engine has read the source history.
7. Atomically store the child identity and enable the row.
8. Select the child and report that it is ready.

Failure handling:

- A failure **after step 3** stops the child terminal, then removes the staged row and the state
  directory this fork reserved, so no half-created row looks like a paused session.
- If the terminal cannot be stopped, the disabled row is **kept**, so the live process stays visible.
- `Enter`/resume, restart, Autopilot, fork, and Message all refuse any fork row with no captured
  conversation and ask for it to be deleted — rather than starting a blank conversation under the
  fork label, or typing into an unverified child.
- **No failure path terminates, pauses, retimes, or writes into the source session.**

### Board integration

The board is a second view over these same sessions, not a parallel task database. Creating a card
creates a normal session; forking a card creates a normal forked session; opening a card selects that
session's ordinary workbench. That keeps the board useful for ad hoc work without forcing users to
understand a task-versus-session distinction.

## 12. The audit view and the turn trace

`v` answers why Autopilot acted, what the worker reported, and how the wake ended — without weakening
or duplicating the existing decider audit.

### Framing decisions

- `v` stays per-session and **read-only**.
- **Decisions** remains the default tab. `Tab` switches to **Turns**.
- Turns are recorded **only after successful terminal input**. Failed sends and ordinary polling never
  create phantom turns.
- A heartbeat is correlated to the next accepted marker using the **marker sequence baseline**.
- Held wakes stay in the existing coalesced event feed. They explain why pmd withheld input without
  changing the consume-no-state defer contract.
- Stored text is capped status and next-step text only: **no prompt bytes, no hidden reasoning, no
  unrestricted transcript data**.
- Scheduling and authority stay independent of trace state.

### Trace entry schema

The trace is pmd-owned and bounded to **64 entries** (a ring). Each entry carries:

| Field | Meaning |
|---|---|
| id | monotonic, pmd-owned |
| start time | when the wake began |
| marker baseline | the marker sequence at the start, used to correlate the heartbeat to the next accepted marker |
| heartbeat trigger flags | why this wake fired |
| outcome | one of the three below |

Outcomes:

1. **awaiting report**;
2. **reported**, with marker sequence, worker state, disposition, status, next step, and end time;
3. **no report**, with a bounded reason.

Both the container and individual entries load **leniently**, so audit corruption cannot prevent the
operational ledger from loading. Old ledgers default to an empty trace. A new heartbeat supersedes an
older unreported trace entry.

### Report dispositions

| Disposition | When |
|---|---|
| `Reviewing` | the initial state of a report awaiting decider review |
| `AutoFlow` | every queued decision from that report resolved without reaching the human |
| `Escalated` | any reviewed decision reached the human |
| `Interrupted` | a newer report, a human answer, or a terminal relaunch cancelled the consult |
| `Stalled` | recorded for a stalled worker |

The report timestamp remains the **worker response time**. Review latency stays in Decisions.

### Audit UI

- The audit view keeps **independent scroll positions** for Turns and Decisions.
- Turns render oldest to newest and follow the tail by default.
- Decisions retains the existing structured consult display and queue.
- Both tabs use the same per-session "new since last review" watermark.
- Legacy nudge/report events older than the first structured trace remain visible after upgrade.
  Mirrored events at or after the first trace are hidden, to avoid duplicate rows.

## 13. Responsive layout and colour

### Breakpoints

The Task view and New must both survive the main keybar's `100x28` fitting, so the feature is
discoverable without prior key knowledge. At `100x28` the main screen visibly offers Board and New.

| Terminal width | Lanes shown |
|---|---|
| `150+` columns | all five operational lanes |
| `105+` columns | three adjacent lanes |
| `72+` columns | two adjacent lanes |
| narrower | one lane |

Below 72 columns the top-right controls degrade to key-only badges while they fit beside the whole
daemon chip. The board footer exposes only clickable selected-item actions; lane range and detail
labels are not repeated in a separate row, and there is no `< n/m >` position indicator.

### Colour and motion

Lanes are framed with horizontal gutters and semantic terminal colours:

| Lane | Colour |
|---|---|
| Paused | dim |
| Needs You | yellow |
| Pending | blue |
| Autopilot | cyan |
| Working | green |

Cards inherit their lane/status colour and are individually bordered, with the work title visually
dominant and session/runtime identity secondary. The selected card adds a raised theme surface and a
bold border **without changing the card's dimensions**. Preview/detail titles and panel borders stay
on their semantic colours.

Enabled-Autopilot session-list and Task-card IDs use a bright repeating TachyonFX hue sweep. The
effect runs on the existing Autopilot redraw cadence and cached preview, so animation frames add no
tmux capture work.

The intended tone is calm, technical, precise, and active without looking noisy, for an engineer
repeatedly checking progress, answering one decision, and returning to other work. Neutral charcoal
surfaces with semantic emerald, amber, coral, cyan, and steel-blue; colour communicates state and is
not decoration. Density is information-rich rows and bands — no marketing hero, no oversized or
nested cards, no gradient decoration, no ornamental illustration.

### Accessibility

- State is never communicated by colour alone.
- Focus treatments remain visible, and every control is reachable by keyboard.
- Updating counters use tabular numerals and fixed dimensions, so nothing jitters.
- No control claims an action succeeded without visible feedback.

## 14. Failure and authority rules

- Quick Create writes only the ordinary registry entry — task title included — and per-session
  human-owned files, through the existing create path.
- Inspector actions never bypass confirmation, input locking, terminal liveness rechecks, or Autopilot
  authority gates.
- Missing or unreadable Goal/Message data falls back to the session id. It does not hide the card and
  does not block lifecycle control.
- The board remains usable when pmd or a project terminal is unavailable.
- The mode control changes Standard/Autopilot only after the existing goal/cadence requirements.
- Decision submission follows the existing answer path.
- Selecting a session never attaches to it and never alters its runtime.

## 15. What a change here must prove

Not a plan — the evidence a change to this subsystem owes. Grouped by area.

**Lane projection and cards**

- Lane membership is a pure exhaustive projection over `ProjectView`; every session appears once, and
  no card exists without a registry session.
- Refresh and status changes preserve selection by session id; keyboard and click selection use one
  handler.
- Cards lead with human-authored work intent and show project/runtime metadata second.
- Needs You contains every human decision, `confirm_done` included; no machine creates a Done state.

**Board interaction**

- Card click selects the card and exposes its bottom-menu actions without leaving the board; `Enter`
  opens Task detail; click targets commit by stable session id after a reorder.
- Inspector contextual Send/Answer, Mode, Pause, Restart, Fork, and Attach routes use existing
  handlers.
- Board New is Message-first, prefilled from the selected project, and returns to the board on both
  cancel and success.

**Dispatch and pointer parity**

- Claude and Codex Standard sessions receive a non-empty initial Message exactly once.
- Empty Standard creation is byte-compatible with the existing launch; Autopilot never receives a
  Message argument.
- Restart and resume never replay the initial Message.
- Row, preview, create-field, and keybar clicks match the corresponding keyboard outcomes.
- Composer drafts survive cancel, selection changes, and editor cancellation per session, then clear
  only after successful delivery or session removal.
- `/` filters by session id, display name, and project directory, selects by stable session id after
  refresh, and leaves the old selection unchanged on cancel or no match.
- Hidden, shed, stale, and overlay-covered hit regions are inert across narrow, wide, and resized
  layouts.
- Real tmux proves create-with-Message, selected preview, click-to-attach, detach, and continued send
  all use one persistent project terminal.

**Fork**

- Claude and Codex fork argv are exact and covered independently.
- Forking leaves the source entry, terminal, and durable content unchanged.
- The child is Standard, selected, running, and has copied goal/directive data.
- A busy, attached, missing-identity, corrupt-config, failed-launch, or failed-save path refuses
  without claiming success.
- A fresh Codex fork identity is captured from the exact child process and survives a pmtui restart
  through the registry.
- Real tmux acceptance proves both engine launch shapes with inert stubs and no real model calls,
  including a live idle source that stays running and unattached, a Standard Codex source with no
  saved ID, and a source still streaming when `f` is pressed — which the dashboard's own idle gate
  refuses.
- The under-lock recheck, which refuses a source that starts changing after the dashboard last saw it
  idle, is covered by **unit tests over scripted pane captures and hook state**, not by the real tmux
  suite.

**Turn trace**

- State round-trip, lenient loading, text caps, monotonic IDs, and ring bounds.
- No trace exists before a successful nudge.
- Working, Monitoring, Reviewing, AutoFlow, Escalated, Interrupted, and Stalled dispositions.
- View projection, tab switching, independent scrolling, tiny terminals, and existing decision
  rendering.
- Isolated real-tmux acceptance that opens `v`, switches tabs, and reads a correlated report.

**Rendering**

- `80x24`, `100x28`, `120x32`, and the responsive boundaries render with no hidden selected cards, no
  overlap, and no clipped indicators.
- A twelve-session gallery shows three board columns without empty-canvas domination or clipped
  selected cards.
- Dogfood captures at `80x24`, `100x28`, and `120x32` include dense board, inspector, quick-create,
  and board Answer states.
- Real tmux acceptance proves the board workflow without launching real model work.

## 16. Superseded

Earlier designs that a later spec replaced. None of these is live.

| Superseded design | From | Replaced by |
|---|---|---|
| **`b` toggles between the workbench and Board**, and `Esc`/`b` returns to the workbench with the same selected session | session-board | `Tab`/`Shift+Tab` switch between the top-level Session and Task views. The board is a view, not a toggle-in overlay. |
| **`Enter` on a card returns to the workbench detail** for that session, to avoid a surprising one-key terminal takeover from an overview | session-board | `Enter` opens Task **detail inside** the Task view; in detail, `Enter` attaches through the ordinary terminal route. The takeover concern is handled by the two-step select-then-enter instead. |
| **Four columns: Needs You, Working, Waiting, Paused** — `Waiting` covering monitoring countdowns, idle prompts, never-started rows, and unavailable terminals | session-board | Five lanes, ordered Paused, Needs You, Pending, Autopilot, Working. There is no Waiting column: idle Standard work is Pending, and Autopilot work between turns is Autopilot. A lane that mixed countdowns with never-started rows could not name one honest reason. |
| **Cards lead with a status glyph and the session id**, with a wrapped current/next summary | session-board | Cards lead with the human task title, goal, or initial Message, and show session id, project, engine, and mode as secondary metadata. Process identity stopped being the headline. |
| **Breakpoints at 140 / laptop / very narrow**, with a `< 2/4 >` position indicator at the narrowest width | session-board | `150+` for five lanes, `105+` for three, `72+` for two, one below that, and no position indicator. |
| **`Enter` or single click both select the card and leave for the workbench**; other actions (`s`, `m`, `p`, `r`, `a`, remove) stay workbench-only and "may be exposed in a context action row later" | session-board | A click selects in place and exposes that card's actions in the bottom menu; `Enter` opens Task detail; lane actions route through the ordinary handlers. The "later" became the inspector. |
| **Task New creates a plain session** with the existing optional initial Message | session-board | Task New also persists the request's first line as a human-owned task title, and returns to Task view with the new card selected. |
| **`/` opens one command palette** that searches sessions first and contextual actions second, entered from a fleet-bar search control | workbench prototype | `/` opens a quick switcher that filters and selects existing sessions only. It lists no actions and changes no registry or task state. |
| **A fleet bar with a command-palette entry** as one of the three global controls | workbench prototype | The persistent top-right controls are `/` Switch, `Tab` view, and `n` New. |
| **No Task concept of any kind** (listed as a non-goal alongside Ticket, Issue, queue, worktree and multi-pane) | workbench prototype and direct-dispatch | A Task **view** shipped as a second projection whose cards are the same managed sessions, each with a human-owned title. Ticket, Issue, queue, worktree, and multi-pane concepts remain out of scope. |

Two rules from the first board design are **not** superseded and still hold: lanes are derived from
runtime truth (no manual status, no Done column, no drag-and-drop between states), and there is no
separate Issue/Run hierarchy above managed sessions.

## 17. Not built

Designs that were proposed and, by the later specs' own account, abandoned or never carried into the
terminal product.

### From the workbench prototype

`2026-09-28-pmtui-workbench-ui-design.md` is a design note for a **browser prototype**
(`docs/PMTUI-WORKBENCH-PROTOTYPE.html`), explicitly not a pixel-for-cell port. These parts of it were
never part of the terminal design:

- **The right-side audit drawer.** The browser artifact opens audit as a drawer to test layered
  continuity. The terminal keeps a full-screen audit view with a compact global-attention indicator,
  rather than spending width on a permanent drawer.
- **The command palette.** Superseded above; it never existed as an action surface.
- **Fixed pixel layouts.** The three fixed horizontal bands, the 820px and 390px layouts, and the
  40px minimum hit areas are browser geometry. The terminal keeps its own responsive fallback:
  list-only at very narrow widths, Sessions stacked above the selected detail panel at medium widths.
- **Motion timings.** 120–180 ms selection, palette, and drawer transitions, disabled under a
  reduced-motion preference, are prototype-only. The only terminal animation in this design is the
  Autopilot hue sweep on the existing redraw cadence.
- **The browser-only Sessions/Workspace switch.** Stated in the spec as not part of the terminal
  product.
- **The `All / Attention / Autopilot` segmented rail filter and optional row pins.** Described for the
  rail in the prototype; the shipped contract describes grouping without a segmented filter or pins.
- **Prototype-only interactions**: simulated message send, contextual action feedback, and audit
  drawer toggling. The prototype performs no filesystem, process, tmux, registry, or network action.

### From the first session board

- **The Waiting column**, the four-column layout, and the `< 2/4 >` narrow-width position indicator —
  see Superseded.
- **The `b` key** as the board's entry and exit.
- **An Issue/Run hierarchy above managed sessions.** Considered because Multica has one, and rejected
  in every spec that mentions it: one pmtui session already carries both halves.

### Deferred by the direct-dispatch spec

Task/project entities as their own database, ticket lifecycle, detached execution, queues,
worktrees, and multi-pane terminal management. The later Task view is not an exception to this: its
cards are the same managed sessions.

### Influences that were deliberately not copied

| Influence | Taken | Not taken |
|---|---|---|
| **Orca** | status groups and direct contextual actions, through clickable keybar chips and the `/` switcher over the same session rows | its automation model — pmtui already has stronger automation status |
| **Herdr** | pointer parity over the existing session and preview surfaces, where a click focuses the real pane without changing its lifecycle | its general-purpose split-pane manager |
| **Multica** | the composer lesson, for both the optional initial Message and the non-modal selected-session composer, and creating ad hoc work directly from a board | its Issue/Run split, and any pretence of an issue tracker or Task-versus-Session terminology |
| **YoanWai agent-manager, Agent Deck** | forks as related normal sessions, which maps onto one-session/one-terminal | — |
