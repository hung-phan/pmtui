# Using pmtui day to day

This guide tells you how to use pmtui each day. To install it, read [`README.md`](../README.md).
The rules that the product keeps are in [`SPEC.md`](SPEC.md). The commands, flags and exit codes
are in [`INTERFACES.md`](INTERFACES.md).

- [What a session is](#what-a-session-is)
- [Keys](#keys)
- [Start a session](#start-a-session)
- [Watch your sessions](#watch-your-sessions)
- [The Scheduler view](#the-scheduler-view-3)
- [Answer a decision](#answer-a-decision)
- [Attach to a session](#attach-to-a-session)
- [Send a message](#send-a-message)
- [Steer an Autopilot session](#steer-an-autopilot-session)
- [Work with jobs and peers](#work-with-jobs-and-peers)
- [Sessions on another machine](#sessions-on-another-machine)
- [Settings](#settings)
- [Troubleshooting](#troubleshooting)
- [FAQ](#faq)

## What a session is

A session is one agent, one conversation, one project folder and one tmux terminal.

- **One terminal.** `enter` attaches you to the terminal. Autopilot types into the same terminal
  only when you are not attached. Nothing types over you.
- **It stays.** The terminal continues to run when you close the dashboard or stop `pmd`. The
  conversation belongs to the agent (`claude --resume`, a codex thread), so a restart continues it.
- **It has one mode.** In Standard, you drive the session, and nothing nudges it. In Autopilot, a
  running `pmd` nudges it on its cadence and answers routine choices from the goal. `m` changes the
  mode. The terminal does not restart.
- **It is on one machine.** The dashboard on that machine owns the session. Other dashboards can
  show it and ask for changes. They never write its files.
- **Only you end it.** No program decides that a project is finished. `d` ends a session.

The state is in files. The registry lists the sessions. The `.project-state/` folder of each
session holds its goal, cadence, decisions and transcript. Thus you can restart `pmtui` or `pmd` at
any time. [SPEC §5](SPEC.md#5-modes-and-operating-loop) tells how `pmd` drives a session.

## Keys

Press `?` in the dashboard to see the full key reference.

| Key | Action |
|---|---|
| `j` / `k`, `↑` / `↓` | move the selection (`PgUp`/`PgDn` a page, `Home`/`End` the ends) |
| `1` / `2` / `3` / `0` | show the Sessions, Tasks, Scheduler or Settings view |
| `/` | find a session and select it |
| `n` | make a new session |
| `enter` | attach, or resume a paused session |
| `ctrl+q` | detach from an attached session (the agent continues to run) |
| `s` | send a message, or answer an open decision |
| `f` | fork the conversation into a new Standard session |
| `R` | rename the session (an empty name restores the id) |
| `m` | change the mode (Standard or Autopilot) |
| `g` | edit the goal (Autopilot) |
| `i` | edit the standing directive (Autopilot) |
| `c` | set the cadence, from 60s to 24h (Autopilot) |
| `e` | select the decider engine and model (Autopilot) |
| `w` | select the worker model (restart to apply) |
| `v` | show the audit of turns and decisions (Autopilot) |
| `a` | apply the commit of a finished job to your checkout |
| `p` | pause the session |
| `r` | restart the agent |
| `d` | delete the session |
| `q` or `Esc` | quit (in the Tasks, Scheduler and Settings views, return to Sessions) |
| `?` | show the key reference |

`d`, `r` and `a` ask first. Press `y` to confirm. Any other key cancels.

The keybar at the bottom shows only the keys that work on the selected row. The mouse works where the
keyboard works. Click a row or a card to select it. Click the preview title to attach. Click a key
in the keybar to use it.

## Start a session

1. Press `n`. The create form opens.
2. On **Engine**, use `←` / `→` to select `claude` or `codex`.
3. Optional: on **Model**, use `←` / `→` to select the worker model. `(default)` uses the default of
   the engine.
4. Set the **Directory** row to the project folder (see [Select a folder](#select-a-folder)).
5. Optional: type a **Name** for the session.
6. Move the focus to **Autonomy**. Use `←` / `→` to select Standard or Autopilot.
7. For Standard, type an optional first **Message**. The agent receives it only when the session
   first starts.
8. For Autopilot, type the **Goal**. Autopilot needs a goal. Also set the **Cadence**, the
   **Decider** engine (`claude` by default) and the **Decider Model**.
9. Press `enter` to make the session.

`tab` always moves to the next field, and `shift+tab` moves back. `ctrl+e` opens the Message or Goal
in `$EDITOR`. If the folder does not exist, the form asks to make it. Press `y` or `enter` to make
it.

A Standard session starts at once. An Autopilot session starts when `pmd` runs. The status line
tells you when no `pmd` runs.

### Select a folder

The **Directory** row lists folders as soon as it has focus. Each candidate shows its full path.

- **Pick one.** Use `↑` / `↓` to highlight a path, then press `enter`. The path ends in `/`, so the
  list then shows its subfolders. While you highlight a candidate, `enter` takes the path. It does
  not make the session. `esc` closes the list. A second `esc` cancels the form.
- **Type it.** The list gets shorter as you type. The rest of the only possible path shows dimmed
  after the caret. Press `→` to take it. To list the subfolders of a path that you typed, type `/`.

The list shows folders only. It hides dot folders until you type the dot. `~/` works.

### Start a session on another machine

When `pmtui.json` lists hosts, the create form starts with a **Host** row. Use `←` / `→` to select
this machine or a host. If you press `n` while a remote session is selected, the form opens on that
host, in the folder of that session.

- The folder must already exist on that host. The form does not offer to make it.
- The Directory row lists the folders of that host over ssh. The list can arrive a moment after the
  key. The host needs pmtui 0.3.18 or later for this list.
- The dashboard selects the new session when that host lists it, usually in a few seconds. If you
  move the selection first, your selection stays.

## Watch your sessions

### The SESSIONS list (`1`)

The list groups rows by machine. This machine is first, then each remote host. In each machine, a
session that needs you is first, then the newest. Paused sessions are last. A child session shows
below its parent, also when the parent is paused.

```
  THIS MACHINE (3) · 1 need you
  ◐ asking           needs you     [A]  3m
  ● driven           working       [A] 12m
▸ ○ mine             monitoring    [S]  1h
  @devbox (2)
  ○ exited           offline       [S]  5m
  ○ stopped          paused        [S]  2h
```

Each row shows a glyph, the session name, the state, the mode (`[A]` Autopilot, `[S]` Standard)
and the time since the last activity.

- The glyph shows activity. `●` means that the agent works now. `○` means that it is idle or
  finished. A filled glyph means that the session needs you. Yellow means that the decision is
  reversible. Red means that it is not.
- The state word says what is happening to the session **right now**. It is not a grade and not a
  history. A session you have worked in all week reads `fresh` the moment nothing is in flight for
  it.

| State | What it means |
|---|---|
| `needs you` | A decision is open. Press `s` to answer it. |
| `stuck` | A decision is open AND the agent reported a dead end. Same key, worse news. |
| `running` | A turn is running now. |
| `working` | The agent is busy in the terminal, on a session pmd does not drive. |
| `reviewing` | The decider is reading a question for you. Autopilot only. |
| `review pending` | A question is queued for the decider. Autopilot only. |
| `monitoring` | The agent handed work to the background and asked to be woken later. On a Standard row this shows only while the agent's own report still says so. |
| `idle` | **Nothing is in flight.** No turn, no nap, no open decision. |
| `starting…` | The broker is launching a job you asked for. |
| `paused` | Nothing will move it until you resume it. |
| `offline` | The terminal is gone. The session does not wait on you. |
| `finished` | A child job that ended. Resume does not apply to a job. |

`idle` is the one people ask about. It means the harness has nothing in flight, NOT that the session
is asleep or unused. A **Standard** session reads `idle` whenever it is at rest, because pmd skips an
undriven session's whole tick and so never moves its ledger. Two things still reach such a row: a
marker that reports a blocked agent raises `needs you`, and a pane that is visibly busy shows
`working`. So a Standard session you are typing in reads `working` while it answers you, and `idle`
between your turns. On **Autopilot** the word comes from the ledger instead: `running`, then
`monitoring`, then back.

This word used to read `fresh`, which said "new" and meant no such thing. **`--json` still prints
`"state": "fresh"`**, and so does a remote listing, because another build parses that field and an
older dashboard must keep reading it. Branch on `needs_you`, never on the word.

**A Standard row's word comes from its terminal and its own report, never from the record.** pmd
stops touching a session the moment you take it off Autopilot, so whatever the record said then would
sit there for ever. The dashboard reads the terminal instead — the same thing its glyph reads, so the
two agree — and it reads the agent's last report to tell a live `monitoring` from a leftover one. A
report it cannot read leaves the word alone, because a half-written file is not news.

The list indents a session below the session that asked for it:

```
  THIS MACHINE (3)
  ● api-migration    working       [A] 20s
  └ ● schema-split   working       [A]  4s
    └ ○ codegen      monitoring    [A]  1m
```

The `◐ N need you` count in the top bar counts all machines. Use that count. A long list
scrolls, so a waiting session can be off the screen.

The preview shows the live terminal of the selected session.

### The TASKS board (`2`)

The board shows the same sessions as cards in five lanes. The most urgent lane is on the left.

![The Tasks view: every session as a card in the Needs You, Working, Autopilot, Pending and Paused columns](Tasks.png)

| Lane | Contents |
|---|---|
| **NEEDS YOU** | a decision is open, or the session is stuck |
| **WORKING** | the agent is in a turn now |
| **AUTOPILOT** | `pmd` drives it, and it is between turns |
| **PENDING** | a Standard session that waits for you |
| **PAUSED** | paused with `p`, or a spawned session that did not start yet |

A card shows the task title, the machine, the folder, the engine, the mode, one state cue and
`NEXT`. A card from another host shows `@host`. A card whose terminal is gone shows
`terminal offline`.

1. Use `h` / `l` to move between lanes. The selection skips empty lanes.
2. Use `j` / `k` to move in a lane.
3. Press `enter` to open the card detail.
4. Press `enter` again to attach.

On a paused card, `p` resumes the session. `m` works only in the card detail. `c`, `g`, `i`, `e`,
`w` and `a` work only in the Sessions view. A terminal of 150 columns shows all five lanes. A
terminal of 105 columns shows three, and 72 columns shows two. The lanes scroll with the selection.

### The audit (`v`)

Press `v` on an Autopilot row to see what Autopilot did.

1. The **Decisions** tab opens first. It shows each decision, the decider, the outcome, the reason
   and the duration.
2. Press `Tab` to see **Turns**. It shows each nudge, the report that followed, and the next step.
   It also shows each nudge that `pmd` held back, and why.
3. Scroll with the wheel, `j` / `k`, the arrows or the Page keys.
4. Press `Esc` or `q` to close it.

The audit records inputs and outcomes. It does not show the reasoning of a model.

### The status log

The keybar shows only the newest status line. pmtui writes all status lines to `pmtui.log`,
beside your registry (`~/.config/pmd/pmtui.log` by default). `?` shows the exact path.

```bash
tail -f ~/.config/pmd/pmtui.log
```

Each line has a UTC time. At 1 MiB the file rotates to `pmtui.log.1`, then `.2`, so pmtui keeps
about 3 MiB. If pmtui cannot write the file, it continues without it.

## The Scheduler view (`3`)

A scheduled task runs in a folder on a rule you set. It has a folder, a rule, and a task. You do not
need a session in the folder, and a run makes no session. It starts a child job, which does the task,
reports and exits.

The view lists your scheduled tasks, in the order their day runs.

**Write a time, or write a cron rule.** Type `09:00` and the task runs at nine every day. Type five
fields and it runs by those:

| Rule | Runs |
|---|---|
| `0 9 * * *` | 09:00 every day — the same as typing `09:00` |
| `*/15 * * * *` | every fifteen minutes |
| `0 9 * * mon-fri` | 09:00 on weekdays |
| `30 6,18 * * *` | 06:30 and 18:30 |
| `0 3 1 * *` | 03:00 on the first of the month |

The fields are minute, hour, day-of-month, month and day-of-week, and each takes `*`, a number, a
range `a-b`, a list `a,b`, a step `*/n`, or a three-letter name such as `mon` or `jan`. Day-of-month
and day-of-week are OR'd when you restrict both, which is how cron has always read them: `0 0 13 * fri`
is the 13th **and** every Friday. A field starting with `*` does not count as restricted even with a
step, so `0 0 */1 * mon` is every Monday.

**Choosing the engine.** The form's last two rows are **Agent** and **Model**, stepped with `←→`
like the Host row. Agent reads `(default)`, `claude` or `codex`; Model offers that engine's
catalog, and it cannot move while Agent reads `(default)` — a model belongs to an engine, so there
is nothing to list until you name one. `(default)` is a value, not a blank: it leaves the choice to
the spawn path, which for a scheduled task is `claude`.

The same two flags work from the command line: `pmtui schedule --create … --agent codex --model
<name>`, which is what `pmtui spawn` takes. `--edit` applies each only when you give it, so
retiming a task leaves its engine alone, and a task made before these flags keeps the default.
That also means a task on ANOTHER machine cannot be put back to `(default)` from the form — the
absent flag already means "leave it alone", so the save is refused and says so. Remove the task and
make it again to clear it.

**Rules are on YOUR clock.** A task records the clock you typed it on, and the machine that owns it
fires it at that moment — so a 09:00 task you make for a devbox kept on UTC fires at 02:00 there. The
**NEXT** column shows when each task next runs on your clock, with `+1` when that lands tomorrow where
you are. The **WHEN** column shows the rule exactly as its own machine stores it, because a rule has
no equivalent on another clock once its day of the week can shift — `0 9 * * mon` in Bangkok is
Sunday evening in UTC, which is not a Monday rule at all.

A `?` in NEXT means there is nothing to answer with: the task's clock is unknown (one written before
tasks recorded one, on a machine that does not say what its own clock is), or the rule is one this
build cannot read. The rule itself is still shown.

**A missed run is skipped, not stacked up.** A run always happens while the clock is still inside
the minute it names. After that minute, it happens only while its moment is still the nearer one:
within an hour, and never past the halfway point to its next run. So a laptop opened at 09:59 does
not fire an hourly task a minute before it fires anyway. Nothing is queued: twenty missed
quarter-hours are one run, not twenty.

Settings (`0`) → **Time zone** chooses between this machine's clock and UTC. For any other zone, put
the seconds east of UTC in `pmtui.json` as `tz_offset_secs` — `25200` for `+07:00`.

A fixed offset does not follow a daylight-saving change: in a zone that observes one, a task made
before the change fires an hour out until you save it again. A task on a machine kept on UTC is never
affected. In exchange, no rule can name a time your clock skips or repeats on a changeover day.

| Key | Does |
|---|---|
| `n` | new task: a folder, then a time as `HH:MM` or a cron rule, then the task |
| `e` | edit the selected task |
| `d` | delete it. Only `y` removes it, and any other key cancels |
| `Space` | switch it on or off |
| `j` `k`, the arrows, PgUp/PgDn, Home/End | move the selection |

In the form, `Tab` changes field, the arrows pick a folder the completer offers, `Enter` saves and
`Esc` cancels. A save needs a folder that exists.

A scheduled job runs only in the folder of a task that is on. If you switch a task off or delete it, a
request that already waits for that folder is refused, unless another task that is on names the folder.

**A scheduled task needs two processes: `pmd` and a broker.** `pmd` starts a headless broker when a
request waits, so a running `pmd` is all you need. With the dashboard open you have both,
and nothing else to do: saving a task starts `pmd`, and the dashboard is itself a broker. They do
NOT have to run at the same time. `pmd` can publish the request and exit, and a broker started later
still runs the job.

- `pmd` watches the time. When the task is due, it publishes a request for a child job. Saving a
  task starts `pmd` when any task is on, and opening the dashboard starts it too.
- The broker starts the child job. The broker is an open dashboard, or `pmtui broker`, which needs no
  dashboard and no terminal.

| What has run by the set time | What happens |
|---|---|
| `pmd`, and a broker at any time after | the job starts when the broker reads the request |
| `pmd` only | `pmd` starts a broker, and the job starts |
| a broker only | nothing is published, so there is nothing to run |
| neither | nothing happens |

When you close the dashboard, its broker stops, and the header says `pmd UP` or `pmd DOWN` so you
can see whether the other half is there. To run tasks with no dashboard, keep `pmd` running. You can
also run `pmtui broker` yourself. It runs in the
foreground and does not start `pmd`. Give both the same `--registry` and `--socket` as your
dashboard. One broker at a time holds the lock, and while a headless broker HOLDS it a dashboard
cannot delete a job row. A second broker that is only standing by takes nothing, so it blocks
nothing.

- `pmd` publishes at most once for each scheduled day. That is a limit on PUBLICATION, not on when
  the job runs and not on how many jobs run at once. After a broker outage, several days' requests
  can start together.
- If `pmd` sees the task more than one hour late, it skips that day.
- The one-hour limit applies only to `pmd`. A published request has no time limit. If no broker runs,
  the job can start hours later, when a broker next runs.
- `pmd` and `pmtui` read the time zone once, when they start. After a time zone or daylight saving
  change, restart both.

## Answer a decision

An agent can stop and ask a question. pmtui calls this a decision.

1. Select the row that shows `needs you`.
2. Press `s`. The Answer overlay shows the question and its options.
3. Select an option, or type an answer.
4. Press `enter` to send it. `Esc` closes the overlay and sends nothing.

Some decisions need keys in the terminal itself. For those, press `enter` to attach and answer there.

### What reaches you

The mode and the risk of each decision control what reaches you.

| Mode | `pmd` drives it | What reaches you |
|---|---|---|
| Autopilot | yes, it nudges on the cadence | decisions that a person must own |
| Standard (default) | no, you drive it | all medium and hard decisions |

- The agent gives each decision a risk class: `low`, `medium` or `hard`.
- On Autopilot, the decider examines each ordinary decision against the goal and the project.
  If the decider refuses, fails or is off, the decision reaches you.
- External, irreversible and privileged effects always reach you.
- When a decision reaches you, `pmd` writes it to its log and sends a desktop notification. Use
  `pmd --notify` to select the transports (`log`, `notify-send`, `cmux`, `osc`).
- Permission, trust and command-approval prompts always reach you. pmtui never approves Codex
  folder trust.
- When the mode changes, the terminal continues to run.

[SPEC §7](SPEC.md#7-who-decides-and-safety) gives the full rules. For a visual tour of how Autopilot
examines a decision, open the [Autopilot decision guide](DECIDER-ARCHITECTURE.html).

## Attach to a session

1. Select the session.
2. Press `enter`. You are now in the terminal of the agent.
3. Press `ctrl+q` to return to the dashboard. The agent continues to run.

While you are attached, Autopilot does not type into the terminal.

A Codex session gets its conversation id from Codex when its first turn ends. Before that, the row
shows no conversation, and `enter` starts a new one. After that, `enter` and restarts continue the
same conversation.

## Send a message

1. Select the session.
2. Press `s`. The message field opens.
3. Type the message.
4. Press `enter` to send it.

The message arrives in the terminal as one input, also when it has many lines. `Esc` closes the
field and keeps the draft. The draft stays on this dashboard until you send it or delete the session.

### Keys in the message, goal and directive fields

| Key | Action |
|---|---|
| `enter` | send or save |
| `ctrl+j` or `alt+enter` | new line |
| `alt+b` / `alt+f` | move one word back or forward |
| `ctrl+w`, `alt+backspace` | delete the word before the caret |
| `alt+d` | delete the word after the caret |
| `ctrl+a` / `ctrl+e` | move to the start or end of the line |
| `ctrl+k` | delete to the end of the line |
| `ctrl+u` / `ctrl+r` | undo / redo |
| `ctrl+x ctrl+e` | open the text in `$EDITOR` |
| `ctrl+x ctrl+d` | delete all text (`ctrl+u` undoes it, `ctrl+y` pastes it again) |
| `Esc` | close (the message keeps its draft, the goal and directive discard the edit) |

`shift+enter` also makes a new line if your terminal sends it as a different key. Many terminals do
not, tmux included. Use `ctrl+j`. Pasted text keeps its line breaks.

The cadence, rename and switcher fields have one line only.

## Steer an Autopilot session

### Turn on Autopilot (`m`)

1. Select the session.
2. Press `m`. The mode changes. The terminal does not restart.

`pmd` must run to drive the session. To return to Standard, press `m` again.

### Set the goal (`g`)

The goal (`brief.md`) tells the session what to do and what "done" means. `pmd` adds the full goal
to each nudge. The decider also reads it.

1. Select an Autopilot session.
2. Press `g`. The field opens on the current goal.
3. Edit the goal. Press `ctrl+x ctrl+e` to use `$EDITOR`.
4. Press `enter` to save. The next nudge uses it. No restart is necessary.

An empty save keeps the current goal. On a Standard row, `g` refuses, because you steer the
session yourself.

Write the goal as a brief to an engineer. Give the outcome, the limits, and the context that the
agent cannot find:

```text
Migrate the auth service from session cookies to short-lived JWTs.
- Keep /login and /logout working unchanged; no breaking public-API changes (add, don't replace).
- Every change behind tests; keep the suite green.
Done = JWT path shipped behind a flag, old path still passing, migration notes in docs/auth.md.
```

`fix auth` and `make it better` are weak goals. They give no outcome, so the agent guesses on each
nudge.

### Set the directive (`i`)

The directive is a standing rule that makes the decider more careful. A directive can only forbid.
It cannot permit. If a decision breaks the directive, the decider sends that decision to you.

| | Key | Says | Read |
|---|---|---|---|
| **Goal** | `g` | what to do | on each nudge, and by the decider |
| **Directive** | `i` | what never to do without you | on each decision of the decider |

1. Select an Autopilot session.
2. Press `i`. The field opens on the current directive.
3. Type the rule as a prohibition. Press `ctrl+x ctrl+e` to use `$EDITOR`.
4. Press `enter` to save. The next decision uses it.

An empty save keeps the current directive. Press `ctrl+x ctrl+r` to delete the directive. The
decider reads only the first 1 KiB of the directive. On a Standard row, `i` refuses.

```text
Never auto-approve edits under migrations/ or db/schema/ — always ask me first.
Don't auto-approve deleting or overwriting a file; ask before any destructive change.
Never auto-approve anything that touches production config or runs the deploy script.
Don't choose between competing library/API options on your own — those calls are mine.
```

`Always auto-approve test-file edits` does not work. A directive cannot give permission, so the
decider ignores it as a permission.

### Set the cadence (`c`)

The cadence is how often `pmd` nudges the session, from 60s to 24h. It sets your latency and your
cost.

1. Select an Autopilot session.
2. Press `c`.
3. Type the interval. A bare number is seconds. `90s`, `5m` and `1h30m` also work.
4. Press `enter` to save. An empty save keeps the current cadence.

pmtui moves a value below 60s or above 24h to the nearest limit, and the status line says so.

- A session that waits on a slow build needs some minutes.
- A fast edit loop needs one or two minutes.
- An idle session needs about half an hour.

An agent can also propose a cadence in its report.

### Select the models (`e`, `w`)

`e` selects the engine and the model of the decider. The engine is `claude` by default. `e` works
only on an Autopilot row.

1. Press `e`.
2. Select the engine (`claude` or `codex`) and press `enter`.
3. Select a model and press `enter`. `(default)` uses the default of the engine.

The next decision uses it. No restart is necessary. `Esc` moves back one step, or cancels.

`w` selects the model of the worker agent. It works on any mode.

1. Press `w`.
2. Select a model and press `enter`. `(default)` clears the model.
3. Press `r` to restart the agent. The new model applies only after a restart.

You select the worker engine only when you make the session. The decider does not need the same model
as the worker.

## Work with jobs and peers

You do not type these skills. The installer installs them, and the agent in a session uses them
when its work has that shape. This section tells you what the agent can do, and which keys stay
yours.

| Skill | What the agent does | It applies when |
|---|---|---|
| `pmtui-worker` | the wake loop of each Autopilot session | the session runs on Autopilot |
| `pmtui-spawn` | sends one independent part of its work to a child job | a part can finish without it |
| `pmtui-message` | sends one message to another session | another session owns what it needs |
| `pmtui-schedule` | puts a task on a clock | work must repeat on a time, not when you ask |
| `pmtui-coordinator` | runs a queue of child jobs | the goal has many parts that can run at once |

The agent picks a skill from the shape of the work. You do not name one. To make a coordinator,
give the session a goal with parts that can run at the same time, and raise the cadence so it
collects results often.

A session that pmtui starts gets `PMTUI_BIN` in its environment. A session that `pmd` starts gets it
only when `pmtui` is in the same folder as `pmd`. A child job does not get it. The spawn skill stops
at once in a session without `PMTUI_BIN`.

### Child jobs

A child job is one headless agent run. It does one task, reports a result and exits. While it runs,
its row shows `<id> · job`.

- A child job cannot ask a question. Thus the Message that your agent writes sets the quality of the
  result.
- A child job cannot make its own children.
- At most 16 children run at the same time across the dashboard. More requests wait. They are not
  refused.
- Neither pmtui nor a child makes or edits your `AGENTS.md`.
- `s`, `m`, `r` and `f` refuse a job row, because no agent listens.
- The preview shows what the job said, the tools it ran and how it ended. `enter` attaches to the
  raw pane.
- A job answers a short summary, and it may add longer evidence: the check it ran, what it saw, and
  the commit or file holding the result. To read that evidence, run the same `pmtui spawn` command
  again with the same request id and the same arguments, then read `.receipt.result.detail` in the
  JSON. A job that failed may add no evidence at all, and no evidence never means that it worked.
- No timer stops a job. The agent asks `pmtui spawn --status` for the result.

In a git repository, each child works in its own worktree on the branch
`pm/<id>-<first 8 characters of the request id>`. The child commits there. Then it lands its commit
on the branch that was current in your checkout when it started. It never pushes. If it cannot land the
commit, for example after a conflict, the commit stays on its branch, and its summary says so.

An open dashboard or `pmtui broker` starts and finishes child jobs. This section says "dashboard"
for both.

When a job ends:

- **Done.** The dashboard closes its terminal and deletes its row. The status log names the commit
  and the branch. If the child landed the commit, pmtui deletes its `pm/*` branch. The sha still finds
  the commit.
- **Failed, needs you, or ended with no report.** The row stays, marked `finished`, with its log.
- **Uncommitted work.** The row and the worktree stay. Nothing deletes work that exists nowhere else.

To apply the commit of a job that is still on the list:

1. Select the job row.
2. Press `a`.
3. Press `y` to confirm. pmtui cherry-picks the commit onto your current branch.

`a` refuses when your checkout has uncommitted changes to tracked files, or already has the commit.
Untracked files are OK. On a conflict, `a` restores everything and tells you.

To stop a job, press `d` on its row. `d` deletes its files unless it has uncommitted work. The agent
can also stop its own child. Then the status line shows `cancelling <id> — asked it to stop`, and
then `retired <id> · cancelled`. The child gets time to finish cleanly. A child that already
reported keeps its result.

The spawn command does not use the registry, tmux or `$HOME`, so it works in the Codex sandbox. The
same request id never makes a second child. [INTERFACES §1](INTERFACES.md#1-spawn-command-surface)
gives the flags and exit codes.

### Messages between sessions

A child job cannot answer, but another session (a peer) can. An agent can send one message to the
agent of another session.

- The message arrives as one user turn, with an envelope that names the sender. A reply is another
  message.
- The message goes through the same gate as your `s`. It does not type over you while you are
  attached.
- A peer has no authority. The agent compares a request with its own goal, and refuses a conflict.
- A sender can send six messages to one peer. Then pmtui refuses more until ten minutes pass with
  no message.

To see the sessions that can take a message, run `pmtui message --list`. Each line shows
`id (name)  engine  folder  — state`. Use the id to name a session, because two sessions can have
the same name. [INTERFACES §2](INTERFACES.md#2-message-command-surface) gives the flags.

### A coordinator

If a goal has many parts that can continue without you, the session can run a queue of child jobs.
You do not turn this on. The skill applies when the work has that shape.

- On each wake, the coordinator collects its children, starts new ones, and reports. The queue is in
  the checkpoint of the session, so it stays after a restart.
- The cadence (`c`) sets how fast it collects results. A busy coordinator needs a short cadence.
- You do not merge. Each child lands its own commit. The coordinator reports a commit that could not
  land.

**What its report tells you.** The status line names the blocker that holds the goal, and what can
go on without it. You read something like `Release waits on the signing decision; docs can
proceed`. It is not a list of every child. Press `v` for the audit when you want each child's state,
and read the checkpoint when you want the whole queue.

The coordinator must not invent an order. When nothing establishes which blocker comes first, the
report says so instead of ranking them.

**What it reads from a child.** A child answers a short summary and, when it has one, a longer piece
of evidence. The evidence holds the check the child ran, what it saw, and the commit or file that
holds the result. The coordinator reads that evidence only for a child whose answer changes a
decision, because reading every child costs a dispatch each.

A child wrote that evidence itself. The branch and commit of its work come from git instead, so
pmtui observed those. Trust the two differently when you read a report that rests on them.

## Sessions on another machine

One dashboard can show the sessions of more than one machine.

### Add a host

Do these steps one time for each host:

1. On the remote machine, run the installer from the [README](../README.md#install).
2. Optional: on the remote machine, run `pmd`. Autopilot sessions need it.
3. On this machine, add the host to `~/.ssh/config`. Put a port, a key or a jump host there:

   ```sshconfig
   Host devbox
     HostName dev-box.internal.example.com
     User me
   ```

4. In the dashboard, press `0`.
5. Select **Remote hosts** and press `enter`.
6. Press `a`.
7. Type `devbox` and press `enter`. Its sessions show in a few seconds.

```
┌ Remote hosts ────────────────────────────────────────────────┐
│  ▸ devbox      me@dev-dsk-me-1a-0b1c2d3e.u…  3 sessions  │
│    laptop      192.168.1.40                      connecting  │
└──────── a add · e target · r label · d remove · esc back ────┘
```

In the host list:

- `a` adds a host.
- `e` changes the ssh target.
- `r` sets the label. An empty label shows the target again.
- `d` deletes the host from the list at once, with no prompt. The sessions stay on that machine.
- The third column shows the last poll: a session count, or the error.

pmtui passes the target to `ssh` as you typed it. `user@host` works.

pmtui shares one ssh connection for each host. You do not need `ControlPersist` in your ssh config.
The polls run with `BatchMode=yes`, so they cannot ask for a passphrase. Unlock your key before you
add the host, or attach once with `enter`. An attach can ask for the passphrase, and it opens the
shared connection. The shared sockets are in `$XDG_RUNTIME_DIR/agent-manager/ssh`, else in
`~/.cache/agent-manager/ssh`. To clear a stale connection, delete the socket there. If the
control-socket path is too long for the OS, each call to that host makes a
new connection.

The host list is in `pmtui.json`, beside your registry:

```json
{ "hosts": [{ "ssh": "me@dev-dsk-me.example.com", "label": "devbox" }] }
```

Only `ssh` is necessary. `socket` is `pmd` by default, and `bin` is `pmtui`. The poll runs
`ssh <target> pmtui message --list --json` without a login shell. If `pmtui` is not on the
non-login `PATH` of that host, set `bin` to an absolute path.

### Use a remote session

Remote rows join the SESSIONS list below the name of their host. All movement keys and the mouse
work on them. The preview shows the pane of that agent. It says `loading from the host…` first. A
pane larger than 4 MiB says `the pane is too large to read from its host`.

The remote machine owns its sessions. Each key becomes one `pmtui session` call over ssh, and the
pmtui on that machine writes the change.

| Key | What happens |
|---|---|
| `enter` | attaches with `ssh -t` to the tmux session of that host |
| `p` | pauses the session |
| `enter` on a paused row | resumes the session |
| `R` | renames |
| `m` | changes the mode |
| `c` | sets the cadence |
| `g` / `i` | edits the goal or directive. The field opens on the text of that host |
| `s` | sends a message, or answers an open decision |
| `v` | shows the audit of that host |
| `d` | deletes the session |
| `r` | restarts the agent after you confirm |
| `f` | forks the conversation into a new session on that host |
| `n` | makes a new session on that host |

`e`, `w` and `a` do not work on a remote row, so the keybar does not show them. A decision that needs
keys in the pane also refuses. For these, attach with `enter`, or run pmtui on that host.

Some actions need `pmd` on that host: a new Autopilot session, `m` to Autopilot, and `r` on a row that `pmd` drives. If no
`pmd` runs there, the host starts one. If the host cannot complete a restart, it refuses. It refuses
before it ends the pane.

If a host does not answer, its rows stay, and the top bar names the host: `· devbox connecting`,
`· devbox stale`, or the last ssh error (`· devbox Connection timed out`). To update pmtui on all
hosts, use **Settings → Host updates**. A host with a pmtui that is too old says so.

## Settings

Press `0` to open **Settings**. Each row shows a setting, its value, and what it controls.

```
  Setting       Value                      What it does
  Theme         Catppuccin Mocha         ▾ every colour the dashboard draws
  Updates       0.1.6 · not checked yet    the version this dashboard runs
  Host updates  2 hosts                    the pmtui every remote host runs
  Remote hosts  2 hosts                    sessions from other machines
```

The settings are in `pmtui.json`, beside your registry (`~/.config/pmd/pmtui.json` by default).
The Settings view shows the exact path. A `--registry` in a different folder gets its own
`pmtui.json`.

### Change the theme

1. Select **Theme** and press `enter`. The list of themes opens on the current theme, marked `●`.
2. Use `j` / `k` to move. Each theme shows `dark` or `light`.
3. Press `enter` to apply and save the theme. `Esc` closes the list and changes nothing.

You can also click a row, then click a value. Do not select a light theme in a dark terminal. The
theme paints the full frame, also the background, so a translucent terminal does not show through.

You can also set the theme in `pmtui.json` by its id:

```json
{ "theme": "catppuccin-mocha" }
```

If `pmtui.json` names a theme that does not exist, pmtui uses the default theme. If the file does not
parse, pmtui uses all defaults. In both cases the status line and `pmtui.log` tell you the problem.

### Update pmtui

pmtui does not ask GitHub until you press `enter`.

1. Select **Updates**.
2. Press `enter` to ask GitHub. The row shows the newest release, for example `0.1.6 → v0.1.7`.
3. Press `enter` again to install it. `install.sh` runs in your terminal.

Then pmtui restarts on the new version, with the same `--registry` and `--socket`. Your agent
terminals continue to run, because they are in tmux. Each `pmd` restarts on the new version by
itself, between sweeps.

`(installed …)` shows when the version of the installer is different from the running binary. This
occurs when `~/.local/bin` points to a local build.

| The row says | Meaning |
|---|---|
| `could not reach GitHub` | the network, a proxy or the API failed. Press `enter` to try again |
| `no releases` | GitHub answered, and the repository has no releases |
| `installer too old to ask` | your `install.sh` has no `--check`. Press `enter` to get a new installer and run it |
| `no installer at …` | `install.sh` did not install this build. Nothing is wrong |

The row runs the copy of `install.sh` that the installer keeps at
`$XDG_DATA_HOME/pmtui/install.sh`. An install made before that directory was renamed keeps its copy
at `$XDG_DATA_HOME/agent-manager/install.sh`, and the row still reads it, so a machine part-way
through the move always finds its installer. The `pmd` and `pmtui` launchers also look for an update
once a day. To update only from this row, set `PMTUI_NO_UPDATE=1`.

## Troubleshooting

### Run the doctor

Run `pmd doctor`. It examines the registry, the session state, the skills, the necessary programs,
notifications and the tmux socket. It does not change anything. Each result is `PASS`, `WARN`,
`FAIL` or `SKIP`. Add `--json` for a JSON report. `pmd --help` gives the exit codes.

### A row `d` will not remove

A row says it was not changed, because nothing records which tmux server it ran on. Only a session
started by a build from before December 2026 can be in this state. `d` refuses it on purpose: the
terminal it would end, the files it would delete and the answer it would send to the parent all
belong to a child that may be running on a server nobody here can name.

Find that server yourself, then name it:

```bash
tmux -L <socket> ls                    # which server holds pm-<id>-<hash>
pmtui session --id <id> --remove --yes --socket <socket> --launched-on <socket>
```

The removal then runs against the server you named, like any other removal: it ends that terminal,
deletes this session's state, prunes its worktree if nothing is uncommitted, and answers its parent.
Name the right server. Nothing checks your answer for you.

### A second dashboard

Only one `pmtui` can change one registry and socket. If you start a second one in a terminal, it
offers to take control. It asks the first dashboard to exit, then starts. This never stops `pmd` or a
project terminal.

### The registry

`pmd` reads the registry at `~/.config/pmd/registry.json`. Use `--registry` to select a different
file. `pmd` reads it again on each sweep, so a change applies at once. The `n` form writes the
entries for you:

```json
{
  "projects": [
    {
      "id": "auth-rewrite",
      "root": "/path/to/your/project",
      "enabled": true,
      "engine": "claude"
    }
  ]
}
```

The mode and the goal are in the state of each session, not in the registry.

### Tips

- Write a clear goal. Each nudge steers by the goal, so a vague goal costs you on each wake.
- Put rules in the directive, and tasks in the goal. "Never touch production data" is a directive.
  "Fix the parser" is a goal.
- Use `v` and the preview to see what happened. You do not need to attach.
- Leave the dashboard open. The `◐ N need you` count in the top bar includes all machines.

## FAQ

<details>
<summary><b>Does it work when pmd does not run?</b></summary>

`pmtui` works. It can pause, delete and edit sessions, and change their mode. But only `pmd`
nudges Autopilot sessions and reads their reports. Without `pmd`, nothing is driven.
</details>

<details>
<summary><b>What does Autopilot change?</b></summary>

On Autopilot, `pmd` nudges the agent on its cadence and handles low-risk decisions. On Standard,
`pmd` does not touch the session. See [What reaches you](#what-reaches-you).
</details>

<details>
<summary><b>Where do the model lists come from?</b></summary>

pmtui reads them from the installed programs. For **claude**, it uses the `availableModels` list in
`~/.claude/settings.json`, with `modelOverrides`. With no list on a direct Anthropic setup, it offers
`sonnet`, `opus` and `haiku`. Bedrock, Vertex, Foundry, Mantle, Anthropic AWS and custom base URL
setups need an explicit `availableModels` list. For **codex**, it runs `codex debug models`. pmtui
keeps the list until it exits. Restart `pmtui` to read it again.
</details>

<details>
<summary><b>Do I need Rust?</b></summary>

Only if no prebuilt binary exists for your platform. Then the installer builds from source and
needs `cargo` (see [rustup.rs](https://rustup.rs)). A prebuilt install needs only `curl` and `tar`,
and `tmux` to run.
</details>

<details>
<summary><b>How do I turn off auto-update?</b></summary>

Set `PMTUI_NO_UPDATE=1` in your environment (`AGENT_MANAGER_NO_UPDATE=1` still works). Or install
with `--no-wrapper`, which installs the binaries with no launcher.
</details>

<details>
<summary><b>What else can the installer do?</b></summary>

```bash
# always build from source with cargo
curl -fsSL https://raw.githubusercontent.com/hung-phan/pmtui/main/install.sh | bash -s -- --from-source

# a custom bin dir, a specific release tag, or the raw binaries with no update wrapper
... | bash -s -- --dir /usr/local/bin
... | bash -s -- --version v0.1.0
... | bash -s -- --no-wrapper

# show what is published, and change nothing (the Updates row runs this)
... | bash -s -- --check

# show the installed version
pmtui --version

# update now, or uninstall everything (your registry and project state stay)
... | bash -s -- --update
... | bash -s -- --uninstall

# --uninstall leaves the skills. Uninstall them with
npx skills remove -g -y pmtui-worker pmtui-spawn pmtui-message pmtui-schedule pmtui-coordinator
```

Run `install.sh --help` for all flags.
</details>

<details>
<summary><b>How do I see UI changes without my real sessions?</b></summary>

```bash
scripts/pmtui-dogfood.sh                    # 80x24, 100x28 and 120x32
scripts/pmtui-dogfood.sh --size 100x28      # one exact viewport
```

It writes plain and color captures to `target/pmtui-ui/`. It does not use the live registry, the
pmd socket or real agents.
</details>
