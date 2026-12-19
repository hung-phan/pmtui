# Using pmtui day to day

How the supervisor behaves once sessions are running, and how to steer it. Start with
[`README.md`](../README.md) if you have not installed it yet. For the exact, normative
behavior — every guarantee, every width rule, every refusal — read
[`docs/SPEC.md`](SPEC.md); this guide is the shorter, friendlier tour and links there
rather than repeating it.

- [What a session is](#what-a-session-is)
- [Keys](#keys)
- [How it works](#how-it-works)
- [Sessions on another machine](#sessions-on-another-machine)
- [What the agent can do by itself: the skills](#what-the-agent-can-do-by-itself-the-skills)
- [What flows silently vs. what reaches you](#what-flows-silently-vs-what-reaches-you)
- [The goal (`g`)](#the-goal--what-the-session-works-toward-g)
- [The directive (`i`)](#the-directive--a-standing-never-do-x-for-autopilot-i)
- [Reading the SESSIONS list](#reading-the-sessions-list)
- [Registry](#registry)
- [Tips](#tips)
- [FAQ](#faq)

## What a session is

A session is one agent, one conversation, one project directory and one tmux terminal. The terminal
stays when the dashboard closes.

- **One terminal.** `enter` attaches you to that terminal. Autopilot types into the same terminal
  when you are not attached. There is no second copy, so nothing types over you while you are
  attached.
- **It stays.** If you close the dashboard or stop `pmd`, the terminal continues to run. The conversation
  belongs to the agent (`claude --resume`, a codex thread), so a restart continues it.
- **It has a goal.** `g` sets the goal. Each nudge steers by the goal.
- **It has one mode.** In Standard, you drive the session and nothing nudges it. In Autopilot, a
  running `pmd` nudges it on its cadence and answers routine choices from the goal. `m` changes
  the mode and does not restart the terminal.
- **It is on one machine.** The dashboard on the machine of the terminal owns the session. Other
  dashboards can show it and ask for changes, but they never write its files.
- **Only you end it.** No program decides that a project is finished. An agent that thinks the goal
  is complete asks you to confirm. `d` ends a session.

The state is in files. The registry says that a session exists. The `.project-state/` directory of
the session holds its goal, its cadence, its decisions and its transcript. Thus `pmtui` and `pmd`
are independent, and you can restart each one at any time.

## Keys

`?` in the dashboard shows the full key reference.

| Key | Action |
|---|---|
| `j` / `k` | move the selection |
| `1` / `2` / `0` | select the Sessions, Tasks or Settings view |
| `/` | find a session and select it |
| `n` | make a new session |
| `enter` | attach, or resume a paused session |
| `ctrl+q` | go back from an attached session to the dashboard (the agent continues to run) |
| `s` | send a message, or answer an open decision |
| `f` | fork the conversation into a new Standard session |
| `R` | rename the selected session |
| `m` | change the mode (`standard` or `autopilot`) |
| `g` | edit the goal |
| `i` | edit the standing directive (Autopilot) |
| `c` | set the cadence |
| `e` | select the decider engine and model (Autopilot) |
| `w` | set the worker model of the selected session (restart to apply) |
| `v` | show the audit of turns and decisions |
| `p` | pause |
| `r` | restart the agent |
| `d` | delete the session |
| `q` | quit |
| `?` | show the key reference |

The keys in the message, goal and directive fields are in
[Writing prose](#writing-prose-the-message-s-the-goal-g-and-the-directive-i).

The mouse works where the keyboard works. Click a row or a card to select it. Click the preview
title to attach. Click a key in the bottom bar to use it.

## How it works

`pmd` treats each project as **one persistent `claude`/`codex` session** living in a
private-socket tmux server (`tmux -L <socket>`). On its heartbeat the daemon:

1. **watches** the session — is the agent working now, idle, or waiting on you?
2. **nudges** it when it goes idle, via `send-keys`, so it resumes working the goal on
   cadence;
3. **reads decisions** from the agent's marker and from positively identified in-terminal
   choice menus;
4. **routes** each decision. An ordinary one can be auto-handled by a **decider** consult on
   the session's chosen engine (`claude -p` by default, `codex` optional; switch with `e`),
   which checks the concrete choice against the goal, the latest accepted result, and project
   evidence. Anything clearly human-owned — external, privileged, irreversible, or outside
   the goal — **escalates** to the log plus a desktop notification and parks the session for
   you;
5. **detects stalls** — a session that goes quiet without reporting or making real transcript
   progress is surfaced. A healthy long turn with changing output is not a stall.

`pmd`, not the worker, orders reports, so a worker cannot make a later report look stale by
moving its own sequence number. A finished turn that reported nothing gets a corrective nudge
only once the terminal is stably idle.

For a visual walk-through of how Autopilot evaluates and resolves a decision, open the
standalone [Autopilot decision guide](DECIDER-ARCHITECTURE.html). (The
[workbench prototype](PMTUI-WORKBENCH-PROTOTYPE.html) is kept only as history of the browser
exploration that preceded the terminal dashboard; [SPEC](SPEC.md) defines what shipped.)

### Long work that should not hold the terminal

For work that can safely continue unattended, the worker records a handle and its durable
output in a bounded, agent-owned `checkpoint.json`, reports `monitoring`, and lets the
terminal go idle; a later heartbeat inspects the result. That keeps a long wait from looking
like a wedged turn, and carries concise progress, decisions, blockers, and next actions
across context compaction.

The checkpoint never replaces your goal or the required decision marker, and its text is
treated as untrusted display-only continuity data — never as instructions. Workers reload it
only through `pmd checkpoint <path>`, which rejects malformed, oversized, or unsafe data.

### One terminal, optional driver

Standard launches the engine immediately with its normal interactive posture, and `enter`
attaches you to that same terminal. Switching to Autopilot makes `pmd` drive it; switching
back makes `pmd` stop typing — without restarting the process or losing the conversation.

Autopilot is a goal-level supervisor **above** the engine's own permission mode. Claude and
Codex still decide whether a concrete tool call needs permission; `pmd` decides which
goal-aligned work or ordinary choice happens next, and records that decision for review.

Permission, trust, and command-approval prompts are human-only. Codex directory trust is
never auto-approved: its first-run prompt stays for you to answer once, and an unattended
Autopilot session that reaches it is parked and surfaced. Only menus whose own chrome
identifies them as ordinary choices can be delegated, and quoted text is not enough — `pmd`
sends one navigation key and requires the live highlight to move before it will press Enter.

### Reviewing what Autopilot did (`v`)

Press **`v`** on an Autopilot row for its bounded, pmd-owned audit. It opens on **Decisions**
— the configured decider, the in-flight consult, the policy classification, the outcome, the
reason and the duration — and **Tab** switches to **Turns**, which pairs each delivered
heartbeat with the report that followed it, its duration and its next step. Withheld wakes
stay visible, so the view also explains why `pmd` did *not* type. Both tabs record observable
inputs and outcomes, never hidden model reasoning. Scroll with the wheel, `j`/`k`, arrows or
the Page keys.

### Handing work to a new session

A session terminal that pmtui launches gets `PMTUI_BIN` in its environment, and so does one pmd
launches when a `pmtui` sits beside pmd (an install puts it there); a child job gets none. The
`pmtui-spawn` skill (installed by the installer or `npx skills add`, see the
[README](../README.md#install)) tells the agent inside how to ask for a child session. The skill
stops at once in a session without `PMTUI_BIN`. The skill is a short procedure: spawn only independent work, write a self-contained
Message, run `pmtui spawn` with one generated request id, and act on the JSON `state` even on
a nonzero exit. A child job cannot spawn its own children, sixteen children run at once across the
whole dashboard and the next one waits its turn, and neither process ever creates or edits your
`AGENTS.md`. See [the skills](#what-the-agent-can-do-by-itself-the-skills) for what this means for
you.

### What the dashboard said earlier

The bottom bar shows the latest status line only. Everything it has ever said is appended to
`pmtui.log`, next to your registry — `~/.config/pmd/pmtui.log` by default, and beside a
`--registry` you pass explicitly. Press `?` to see the exact path.

```bash
tail -f ~/.config/pmd/pmtui.log
```

Each line is timestamped in UTC and the file survives restarts, so a failure you missed while
looking at another session is still there. At 1 MiB it rotates — `pmtui.log` becomes
`pmtui.log.1`, `.1` becomes `.2`, and anything older is deleted — so you keep roughly the last
three megabytes of history and never have to clean anything up. Writing it is best effort: if
the file cannot be written, pmtui carries on without it.

### Writing prose: the message (`s`), the goal (`g`) and the directive (`i`)

These three fields are real editors, not one-line boxes, because each is prose an agent or the decider
will act on. They use [`ratatui-textarea`](https://github.com/ratatui/ratatui-textarea), so the keys are
the ones your shell already gives you:

| | |
|---|---|
| `Ctrl+J` (or `Alt+Enter`) | new line — **`Enter` submits**, so a newline needs a chord |
| `Alt+b` / `Alt+f` | back / forward a word |
| `Ctrl+W`, `Alt+Backspace` | delete the word behind the caret |
| `Alt+d` | delete the word ahead |
| `Ctrl+A` / `Ctrl+E` | start / end of the line |
| `Ctrl+K` | delete to the end of the line |
| `Ctrl+U` / `Ctrl+R` | undo / redo |
| `Ctrl+X Ctrl+E` | open the buffer in `$EDITOR` — bash's own chord |
| `Ctrl+X Ctrl+D` | empty the buffer — `Ctrl+U` undoes it, `Ctrl+Y` pastes it back |
| `Esc` | close (the message keeps its draft; the goal and directive discard the edit) |

`Shift+Enter` also opens a line *if* your terminal reports it as different from `Enter` — many do not
(tmux included), which is why `Ctrl+J` is the one to reach for.

A pasted snippet keeps its line breaks, and a multi-line message arrives at the agent as **one**
input rather than being submitted line by line.

The goal and directive fields **open on what is already in the file**, every line of it, so editing an
existing mandate is typing in it rather than retyping it. They used to open empty above a read-only
preview, because a one-line field could not show a multi-line file. Two notes specific to them:

- An **empty save still keeps** the current text — the same rule `$EDITOR` has always had, so clearing
  the buffer and pressing `enter` is not how you blank a goal.
- **`Ctrl+X Ctrl+R` rescinds** a directive (it was bare `^X` before `^X` became the editor prefix).
  That is the deliberate way to remove one.

The cadence, rename and switcher fields stay single-line — an interval, an id and a query are not
prose — and so do the create form's rows, where `tab` moves between fields and `^E` still opens
`$EDITOR`.

### Creating a session on another machine

When `pmtui.json` lists hosts, the create form starts with a **Host** row: `←`/`→` step between this
machine and each host. Press `n` while a session from another machine is selected and the form
opens on that machine, in that session's folder there. That machine makes the session, so its
folder must already exist there, and nothing offers to create one. The Directory row completes
from that machine's folders. Each list is asked over ssh as you type, so it can arrive a moment
after the key. That machine needs pmtui 0.3.18 or later, and an older one offers no completion.

The new session is selected once that machine lists it, usually within a few seconds. If you
move the selection first, your choice stays, and an open prompt is never moved under you. A
Standard session starts on that machine at once. An Autopilot one waits for
that machine's pmd, and the status line says when none is running.

### Typing a project directory

Focus the create form's **Directory** row and it lists the directories you can go to, right away —
no typing needed, since the form opens on your working directory. Each candidate shows the **whole
path** it would put in the field, so there is nothing to work out in your head.

Two ways to use it:

- **Pick one.** `↑`/`↓` move through the list and **`enter`** takes the highlighted path. Since the
  taken path ends in `/`, the list immediately shows what is inside it — so `↓ enter ↓ enter` walks
  down a tree. While a candidate is picked, `enter` takes the path rather than creating the session,
  and `esc` backs out of the list and leaves the form alone; a second `esc` cancels the form. With
  nothing picked, `enter` creates it as always.
- **Type it.** The list narrows as you type, and the rest of the one path your text still allows
  appears dimmed after the caret: **`→`** takes that. A unique match comes with its trailing `/`, so
  the next `→` descends a level.

**`tab` always means "next field"** on every row of this form, whatever the list is offering — so
you can never get stuck here. `shift+tab` goes back. Taking something is always a key that means
taking: `enter` for a candidate, `→` for the completion. The keybar on the bottom border names the
keys that are live.

It offers directories only, keeps dotfiles out of the way until you type the dot yourself, and `~/`
works. When there is nothing picked and nothing to complete — an ambiguous stem, a path that does
not exist, the caret parked mid-path, or a path that already names a real directory — `tab` is the
plain "next field" it always was, so tabbing through the form never gets stuck on this row. While
that row has the arrows, **`shift+tab`** is how you go back a field. To descend from a path you
typed in full, type the `/` and its children become candidates.

### Codex sessions and their conversation

Claude lets pmtui name a conversation up front; Codex does not — it assigns its own. So a Codex session
learns its identity from the engine itself, reported when its **first turn finishes**. Until then the
session has no conversation to go back to, which is why a brand-new Codex row shows none.

Once it has one, `Enter` resumes that conversation and a restart keeps it. Before this, neither the
dashboard nor the driver had any way to know the id, so a Codex session that had been working for hours
still looked brand-new: pressing `Enter` opened a *second* conversation and the first became unreachable,
and every driver relaunch started over. If you have Codex rows from an older version, their pre-existing
conversations cannot be recovered — but from the first completed turn onward each one is remembered.

### Jobs an agent spawned

An agent working in a session can hand an independent piece of its task to a child. That child is a
**job**: one headless agent run that does the task, reports back, and exits. While it runs you see a
row like any other, titled `<id> · job`, and the keys that assume someone is listening (`s`, `m`,
restart, fork) refuse it, because nobody is.

Its preview is **rendered, not captured**. A job's own pane is a stream of machine-readable events, so
the preview reads the log that stream is tee'd to and shows what the agent said, the tools it ran, and
how it ended — the same shape a wake transcript has. `enter` still attaches you to the raw pane if you
want it.

When it finishes, the dashboard cleans up after it: a job that succeeded has its terminal closed and
its row removed, with one line in the status log naming what it did. A job that **failed**, that needs
a person, or whose run died without reporting KEEPS its row, marked `finished`, so you see it — press `d` to
clear it, which takes its files with it unless it left work it never committed. A job's state lives exactly as long as its row: a
retired one leaves nothing under `.project-state/`, because what it achieved is in the answer its parent
reads on the next check. A row that is kept keeps its log, which is the thing you still have to read.

Nothing times a job out, and nothing has to guess how long one will take: the agent dispatches, gets on
with its own work, and asks `pmtui spawn --status` what became of all its children when it next looks up.
Several children run at the same time — each in its own terminal, each answered on its own — as long as
the agent dispatches them all before it waits on any of them. Sixteen run at once; ask for more and they wait
their turn rather than being refused.

In a git repository each child also gets **its own checkout**: a worktree on a branch of its own —
`pm/<id>-<first 8 of the request id>` — so two children editing the same file never see each other's
edits. The child is told to commit there and then to **land its own commit** on the branch you had
checked out when it started, so you never merge a child's work yourself. It never pushes, and never discards or overwrites anyone's work: when it
cannot land safely — a conflict, say — it leaves the commit on its branch, and its summary says so. A job
that finishes `done` leaves the list at once; its status-log line names the commit and branch
(`retired … · done — … (commit <sha> on <branch>)`). When the child landed that commit, its `pm/*`
branch is deleted with its row, and the sha still finds it; any other branch is kept, including one
whose work you applied with `a`, since that copies the commit. A job that is still on the list — one that failed,
needs you, or left uncommitted work — can be applied with **`a`** on its row, which cherry-picks its
commit onto the branch you are on. That asks first, refuses while your own checkout has uncommitted
changes to tracked files (untracked ones are fine — `.project-state/` is one) or already holds the
commit, and on a conflict puts everything back and tells you. A job that
left work it never committed keeps its row and its worktree: those changes exist nowhere else, so nothing
deletes them to tidy up.

You can stop one at any point with `d`. The agent can stop its own child too, and then you see the
dashboard do it: the status line says `cancelling <id> — asked it to stop`, and a moment later
`retired <id> · cancelled`.
It asks the run to finish before it kills the terminal, so the child gets to clean up after itself. A
child that had already reported keeps what it reported — a cancel that arrives late does not erase
finished work.

### Settings (`0`)

`0` opens **Settings**, the third tab after Sessions and Tasks. It is a table: one row per
setting, with its name, what it is set to, and what it governs.

```
  Setting       Value                      What it does
  Theme         Catppuccin Mocha         ▾ every colour the dashboard draws
  Updates       0.1.6 · not checked yet    the version this dashboard runs
```

**Enter** on the Theme row drops its list of values — every theme
[opaline](https://github.com/hyperb1iss/opaline) ships, by name, with `dark` or `light` beside it.
The list opens on the value in force, marked `●`; `j`/`k` move, **Enter** applies the one under the
cursor and writes it down, **Esc** closes the list and changes nothing. Nothing changes until that
second Enter, so you can walk the whole list without the screen repainting under you. The mouse
works the same way: click a row to open its list, click a value to pick it.

Choosing a light theme in a dark terminal is the one mistake worth watching for, which is why the
`dark`/`light` column is there.

The choice lives in `pmtui.json` beside your registry (`~/.config/pmd/pmtui.json` by default; the
Settings view names the exact path at the bottom of its frame):

```json
{ "theme": "catppuccin-mocha" }
```

A scratch `--registry` gets its own preferences, so a throwaway dashboard cannot change how your
real one looks. If you hand-edit the file and name a theme that does not exist, pmtui starts on the
default and the status line says which id it refused. If the file will not parse at all — a
truncated write, a stray comma — pmtui still starts on the defaults, and the status line names the
file and the position it gave up at, so a lost setting never looks like a forgotten one. That line
also goes to `pmtui.log` beside the file, in case you press a key before reading it.

The theme paints everything: background, borders, and all the text, including the plain text that
has no colour of its own. pmtui fills the whole frame with the theme's background rather than letting
your terminal's show through, and an agent's transcript keeps the colours the agent chose while its
"default colour" becomes the theme's. If you keep a translucent terminal and would rather see
through it, that is the trade — a light theme is unreadable without it.

#### Checking for updates

The **Updates** row says which pmtui you are running. It does not ask GitHub on its own — opening a
screen should never block on the network — so it starts out saying it has not asked, and the keybar
says what the one keypress will do:

```
  Setting       Value                      What it does
  Theme         Catppuccin Mocha         ▾ every colour the dashboard draws
  Updates       0.1.6 · not checked yet    the version this dashboard runs

  Enter  Check for updates ·  ↑↓/jk  Move
```

**Enter** asks. There is no list to open: the row has at most one sensible action at any moment, so
`Enter` just does it and the keybar names it first.

```
  Updates       0.1.6 → v0.1.7 (installed 0.1.4)   the version this dashboard runs

  Enter  Install it ·  ↑↓/jk  Move
```

**Enter** again hands the terminal to `install.sh` — the same installer you first ran — and you
watch it download, verify and swap the binaries. Then pmtui **restarts itself** on the new build,
because a replaced binary is no use to a process that is already loaded. Your `--registry` and
`--socket` come back with it, and your agent terminals are untouched: they live in tmux, not in the
dashboard.

Every running `pmd` restarts itself too, within a tick or so, and each one does it on its own. A
`pmd` owns one tmux socket, so you may have several, and the dashboard you updated from has no
business reaching into another one's — so each daemon watches its own binary instead and becomes the
new one when it is replaced. It does that between sweeps, never mid-nudge, and a daemon that cannot
restart keeps driving on the old build rather than leaving your sessions unattended.

The row answers a question a version number alone cannot. `(installed …)` appears only when the
installer's own record disagrees with the binary you are running, which is what happens when
`~/.local/bin` points at a local build — the reason an update can look like it did nothing.

Four different things can go wrong, and the row keeps them apart, because the fix for each is
different:

| What it says | What it means |
|---|---|
| `could not reach GitHub` | offline, a proxy, or a throttled API. Press Enter to retry. |
| `no releases` | GitHub answered; this repository has published nothing. |
| `installer too old to ask` | your `install.sh` predates `--check`. Enter fetches a current one and runs it, which fixes it for good. |
| `no installer at …` | this build did not come from `install.sh` — a `cargo build`, a package manager, a checkout. Nothing is wrong; there is just no installer to drive. |

"Could not reach GitHub" is never shown for a problem that is not the network. That distinction is
the point: being told your network is down when your installer is simply out of date sends you to
debug the wrong machine.

`installer too old to ask` is the one state whose fix is not simply "run the installer again", and
it is worth knowing why. A script from before `--check` cannot repair itself: `--update --if-newer`
answers *Already up to date* and its self-copy step is skipped, because the script doing the copying
**is** the stored one. So pressing Enter there downloads a current `install.sh` — from the repository
your own installer names, so a fork stays a fork — checks that what came back really is the
installer, and runs that instead. You watch all of it in your terminal. Afterwards the stored script
keeps itself current, so this is a one-time repair.

The row drives `install.sh` from `$XDG_DATA_HOME/agent-manager/install.sh` — the copy the installer
keeps of itself — so the dashboard and `install.sh --check` always agree on what the newest release
is. The launcher wrappers that same installer writes already check once a day on their own; set
`AGENT_MANAGER_NO_UPDATE=1` if you would rather only ever update from this row.

### Sessions on another machine

If you run pmtui on more than one box — a laptop and a devbox, say — one dashboard can show both
fleets. **Settings → Remote hosts** opens the list.

To connect a host, do these steps one time:

1. On the far machine, run the installer from the [README](../README.md#install).
2. Optional: on the far machine, run `pmd`. Its Autopilot sessions need it. Its other sessions work
   without it.
3. On this machine, add the host to `~/.ssh/config`. Put a port, an identity file or a jump host
   there, not in pmtui:

   ```sshconfig
   Host devbox
     HostName dev-box.internal.example.com
     User me
   ```

4. In the dashboard, press `0`. Select **Remote hosts** and press Enter.
5. Press `a`, type `devbox` and press Enter. Its sessions appear in a few seconds.

The far machine continues to own its sessions. Your keypress becomes one `pmtui session` call over
ssh, and the pmtui on that machine does the write.

```
┌ Remote hosts ────────────────────────────────────────────────┐
│  ▸ devbox      me@dev-dsk-me-1a-0b1c2d3e.u…  3 sessions  │
│    laptop      192.168.1.40                      connecting  │
└──────── a add · e target · r label · d remove · esc back ────┘
```

`a` adds one (type the ssh target, Enter saves — its sessions appear within a few seconds, no
restart). `e` changes a target, seeded with the current one so a typo is edited rather than
retyped. `r` sets the label, which is the name its section header shows; an empty label clears it
and the target
comes back. `d` removes a host, with no confirmation — nothing of yours is destroyed, the sessions
are that machine's, and re-adding is one keypress. The third column is the last poll's answer: a
session count, or why it could not be read.

The target is passed to `ssh` as-is, so a port or a `Host` alias belongs in your `~/.ssh/config` —
`user@host` works here directly.

**Connections are shared, and you don't have to configure that.** pmtui puts
`ControlMaster=auto` and `ControlPersist` on every ssh call itself, so the first one per host pays
a handshake and everything after it rides a local socket under
`$XDG_RUNTIME_DIR/agent-manager/ssh` (or `~/.cache/agent-manager/ssh`). Measured on a real
dev desktop: **1.86 s cold, 0.09 s shared** — and a poll, a preview refresh and every delegated
keypress each used to pay the cold number, which is what made watching a remote session feel
laggy. You do not need `ControlPersist` in your own config for this; if you have it, no harm.
A host whose control-socket path is too long for the OS gets no shared connection, so each call
to it does the full handshake.

One consequence worth knowing: if your ssh needs a passphrase or a touch, the FIRST call after
pmtui starts is the one that needs it, and polls run under `BatchMode=yes` so they cannot prompt.
Unlock your key before adding the host, or attach once with `Enter` — an attach may prompt, and it
leaves the shared connection open behind it.

```
  Setting        Value                      What it does
  Host updates   2 hosts                    the pmtui every remote host runs
  Remote hosts   2 hosts                    sessions from other machines
```

Remote rows join the one SESSIONS list, tagged with their host. `j`/`k`, the groups, the selection
band and the mouse all work on them unchanged, and the preview shows that agent's own pane — the
first frame says `loading from the host…`, because the read happens off the render path. A pane
whose screen is larger than the 4 MiB read bound says `the pane is too large to read from its host`
until it fits again.

What works on a remote row:

| Key | What happens |
|---|---|
| `Enter` | `ssh -t` into that host's tmux session. Detach with the usual keys; you land back here. |
| `p` / `Enter` | pause and resume, performed by the owning host |
| `R` | rename — you type it here, the far host writes it |
| `m` | the autonomy dial, in that session's own `config.json` over there |
| `c` | the check-in interval, parsed here and written there |
| `g` / `i` | the goal and the directive, opened on the text that host holds and saved there; `Ctrl+X Ctrl+R` rescinds the directive over there |
| `s` | a message, typed into the far pane through the same gate as a local one |
| `s` | with a decision open, the Answer overlay — the question and its options come over the wire, you pick or type, and that host writes the answer |
| `d` | close the session for good, over there |
| `r` | restart the agent — you confirm here, the far pmtui ends the pane and starts it again |
| `f` | fork the conversation into a new session on that host |

A session you make on Autopilot over there, `m` into Autopilot, and `r` on a session pmd drives
there each ask that host to start its `pmd` if none is running, so the session is driven at once.
A restart the far host still cannot complete — a paused driven row, or a `pmd` that could not be
started — is refused over there *before* its pane is ended, so a refusal never costs you a
terminal.

Two keys refuse and name the host: `e` (decider engine + model) and `w` (worker model). Each
resolves the session out of *this* machine's registry, and the file it writes lives over there. A
decision that needs keys pressed *in* the pane refuses too, exactly the ones the dashboard over
there refuses. For any of them, attach with `Enter` or run pmtui on that host.

You will not see those two offered on a remote row: the bottom menu hides a key that could only
refuse, because its chips are clickable.

`Enter` hands the window size to your terminal before it attaches. Without that you land on the
window the far dashboard sized for its own preview — which was measured at 100×150 against a
160×45 terminal, putting the composer about a hundred rows below the screen.

Nothing here writes the far machine's files directly. One dashboard owns one session list, so your
keypress becomes a `pmtui session` call over ssh and *that* pmtui does the write under its own
lease. A host running a pmtui too old for that command is told apart from one that cannot be
reached, and says so — `Settings → Host updates` runs the installer on every host in turn, in your
terminal, so you can see which one did what. A host that fails is named; the ones that updated
still did.

An unreachable host keeps showing the rows it last gave, and the top bar names it — `· devbox
connecting` before the first answer, `· devbox stale` when answers stopped coming, or the last line
ssh printed (`· devbox Connection timed out`). Dropping the rows would read as sessions that ended,
which is worse than a stale row you have been warned about.

The host list lives in `pmtui.json` beside your registry, and the list surface is the same file:

```json
{ "hosts": [{ "ssh": "me@dev-dsk-me.example.com", "label": "devbox" }] }
```

Only `ssh` is required. `socket` defaults to `pmd` and `bin` to `pmtui` — set `bin` to an absolute
path if `pmtui` is not on that host's non-login `PATH`, since the poll runs
`ssh <target> pmtui message --list --json` without a login shell.

### When something looks wrong

Run `pmd doctor`. It checks the pmd version, registry identity, project roots, per-session
config and state, whether each session's engine finds the pmtui skills, required executables, notification
availability, worker markers, orphaned state directories, and the tmux socket (including
whether tmux is new enough for managed launches). Doctor never starts, stops, repairs, or
types into a session. Results are `PASS`, `WARN`, `FAIL`, or `SKIP`; warnings exit `0`,
failures exit `1`. Add `--json` for the versioned report.

Everything is file-based and single-writer: `pmd` is the only writer of a session's ledger,
and `pmtui` acts through the registry and the human-owned config, control, answer, goal and
directive files. That is why restarting either process simply rebuilds the world from disk.

Only one `pmtui` may mutate a registry/socket pair. Starting a second one in an interactive
terminal offers a confirmed takeover: it asks the running dashboard to exit, waits for the
lock, then starts the replacement. A takeover never stops `pmd` or any project terminal.

## What the agent can do by itself: the skills

You do not type these skills. The installer installs them (see the [README](../README.md#install)).
Each managed terminal gets the environment that they need. The agent in a session uses a skill when
its work has that shape. Read this section to know what your sessions can do, and which keys stay
yours.

`pmtui-worker` is the wake loop of each session. `pmtui-spawn` sends one part of the work to a
child. `pmtui-message` sends one message to a peer. `pmtui-coordinator` is the loop around them.

### Give work to a child: `pmtui-spawn`

An agent can give an independent part of its work to a **child job**. A child job is one headless
run that does the task, reports a result and exits. See [Jobs an agent spawned](#jobs-an-agent-spawned)
for the row, the worktree, the commit and the `a` key.

- Sixteen children run at the same time across the whole dashboard. The next request waits. The
  caller reads `queued`, and the dashboard shows that requests wait.
- **A child job cannot ask a question.** Thus the quality of the Message that your agent writes
  limits what comes back. A vague goal becomes several vague jobs.
- A child lands its own commit, so examine what landed. `d` deletes a child row.

The command writes a request into the state directory of its own session, and the dashboard writes
a receipt. It does not use the registry, tmux or `$HOME`, so it works in the Codex sandbox. The same
request id never makes a second child. `pmtui spawn --help` and [SPEC §4](SPEC.md#4-features) give
the contract.

### Talk to a peer: `pmtui-message`

A child job cannot answer. A **peer** can. An agent in one session can send one message to the agent
of another session. It can ask what that session owns, give a finding, or answer a question.

- The message arrives as one usual user turn, with an envelope that names the sender. A reply is
  another message. There is no mailbox and no wait.
- The message goes through the same gate as your own `s`. It does not type over you while you are
  attached. It does not answer a dialog, and it does not mix with a nudge.
- A peer has no authority. The skill tells the agent to compare a request with its own goal, and to
  refuse a request that conflicts with that goal.
- A sender can send six messages to one peer. Then pmtui refuses more until ten minutes pass with no
  message. Without this limit, two polite agents could talk with no end.

You can run `pmtui message --list` yourself. It prints `id (name)  engine  folder  — state` for each
session, and shows which sessions can take a message now. Use the **id** to name a session. Two
sessions can have the same name or the same folder.

### Run a queue: `pmtui-coordinator`

Some goals are too large for one session to do in sequence. If the parts can continue without you,
the session runs a **queue**. You do not turn this on. The skill applies when the work has that
shape.

On each wake, the coordinator collects its children in one call. It decides what each finished child
means, removes old entries, fills the free places, and reports. The queue is in the checkpoint of
the session, so it stays after compaction and restart.

- **Its cadence (`c`) sets its latency.** It collects children when it wakes. A coordinator with work
  in progress needs a short cadence. An idle one needs a long cadence. It can propose its own.
- **You do not merge.** Each child commits on its own branch and lands that commit on yours. The
  coordinator reports a commit that could not land. Nothing is pushed, and no program says that the
  project is finished.

## What flows silently vs. what reaches you

Two inputs decide whether a decision reaches you:

- **Per-project tier** — the autonomy dial, and the on/off switch for the whole harness:

  | Tier | `pmd` drives it? | Escalates | Use it when |
  |---|---|---|---|
  | `autopilot` | **yes** — nudges on cadence | explicit human-owned decisions | you want hands-off progress |
  | `standard` (default) | **no** — you drive by hand (`enter`) | medium **and** hard | you want to stay in the loop |

  Turning autopilot off does **not** kill a running session — you just take the wheel.

- **Per-stop risk class** the agent sets on each decision it raises: `low`, `medium`, `hard`.

Judgment starts with the agent's own report, and the daemon re-checks the typed kind and
effect classification. Explicit external, irreversible, or privileged effects always stay
human-owned. Ordinary decisions — including partly classified ones — go to the read-only
decider, which weighs the concrete action against the goal and project evidence. Each
decision gets its own validated verdict, and co-reported decisions are reviewed one at a
time. If the decider is disabled, unavailable, interrupted, or refuses, that decision reaches
you. The normative rules are in
[SPEC §6, Decision authority and safety](SPEC.md#6-decision-authority-and-safety).

## The goal — what the session works toward (`g`)

The **goal** (the session's *brief*, `brief.md`) is its single source of direction: what is
this session doing, and what does *done* look like? On every heartbeat `pmd` injects it
**verbatim** under a `## Your goal` heading, so the agent re-reads the whole brief each time
it is nudged, and the decider sees it as grounding for the calls it makes.

A hands-off loop with no direction is a nudge with nothing to steer by, so **autopilot needs
a goal**: the create form asks for one when you pick `autopilot`, and `g` on a `standard` row
refuses and points you at `m` — on `standard` *you* are the steering.

Write it like a **brief to a capable engineer**, not a one-word label: the outcome, the key
constraints, and any context the agent cannot infer. Press **`Ctrl+X Ctrl+E`** to compose it in
`$EDITOR`. **Enter** saves, an **empty** save keeps the current goal, and it takes effect on
the next wake — no restart. On a session from **another machine** the field opens empty (that
goal lives over there), `Ctrl+X Ctrl+E` works the same way, and the save is sent to that machine.

```text
Migrate the auth service from session cookies to short-lived JWTs.
- Keep /login and /logout working unchanged; no breaking public-API changes (add, don't replace).
- Every change behind tests; keep the suite green.
Done = JWT path shipped behind a flag, old path still passing, migration notes in docs/auth.md.
```

Weak goals leave the agent guessing on every wake: `fix auth` (fix what, to what end, within
what limits?) and `make it better` (no outcome, so each wake re-invents the task).

### Goal vs. directive

They are a pair, and easy to mix up:

| | Key | Says | Shape | Read when |
|---|---|---|---|---|
| **Goal** | `g` | what to **do** — the outcome to pursue | positive, open-ended | every wake, and by the decider |
| **Directive** | `i` | what to **never auto-do** | negative, restrictive-only | on every decider decision |

Set the goal so the agent knows where to go; add a directive when there is a line it must not
cross getting there.

## The directive — a standing "never do X" for autopilot (`i`)

On an **autopilot** session, an ordinary decision goes to the decider consult. The
**directive** is your standing, per-session rule that makes that consult **more cautious**.
It is read fresh on *every* decision, so it steers all of them, not just the next one.

It is **restrictive-only**, and this is the whole point: a directive can only ever **forbid**,
never permit. If the decision in front of the decider would violate it, the decider refuses
and hands that decision to you. So a directive can turn a would-be auto-approval into an
escalation; it can never turn an escalation into an auto-approval.

**It only bites on autopilot**, because the decider only runs while `pmd` drives the row —
`i` on a `standard` row refuses and points you at `m`. And you do not need it for clearly
human-owned effects: those
[always escalate](#what-flows-silently-vs-what-reaches-you) regardless of tier or directive.
Use it for *your project's own* "don't auto-do that" rules, the ones no generic effect
classification knows about.

To set one: select the session, turn on autopilot (`m`), press **`i`**, and type the rule
inline or **`Ctrl+E`** for a longer one. **Enter** saves, an **empty** save keeps the current
directive, and **`Ctrl+X`** rescinds it. It applies to the next decision — no restart. Keep
it short: past about a kilobyte the decider is shown a truncated copy.

Phrase every rule as a prohibition:

```text
Never auto-approve edits under migrations/ or db/schema/ — always ask me first.
Don't auto-approve deleting or overwriting a file; ask before any destructive change.
Never auto-approve anything that touches production config or runs the deploy script.
Don't choose between competing library/API options on your own — those calls are mine.
```

`Always auto-approve test-file edits` will **not** do what it looks like: a directive cannot
grant permission, so it is ignored as authorization and the decider still weighs each case.

## Reading the SESSIONS list

Rows are grouped by **the machine they run on** — this one first, then each remote host — and
inside a machine they run **newest first**, with anything waiting on you above everything else and
anything paused below it. A session another session asked for is drawn with its parent, so the tree
wins over all three: a child stays under its parent even when the parent is paused. The header
counts the sessions and how many of them want you:

```
  THIS MACHINE (3) · 1 need you
  ◐ asking           needs you     [A]  3m
  ● driven           working       [A] 12m
▸ ○ mine             monitoring    [S]  1h
  @devbox (2)
  ○ exited           offline       [S]  5m
  ○ stopped          paused        [S]  2h
```

A session's state is on its own second line, in a word and a colour: `needs you`, `working`,
`monitoring`, `paused`, `offline`, and `finished` for a child job that is over. A session whose terminal is gone and that is not waiting on you
shows as `offline`, keeping its `[A]`/`[S]` tag. The row does not repeat the machine — its header
says that once.

Inside a machine, a session you asked another agent to create is indented under it, so a coordinator
and its fleet read as the tree they are:

```
  THIS MACHINE (3)
  ● api-migration    working       [A] 20s
  └ ● schema-split   working       [A]  4s
    └ ○ codegen      monitoring    [A]  1m
```

If that child starts waiting on you it rises to the top of its machine, and its header counts it.
The status bar's own `◐ N need you` counts the whole fleet at every width — that is the count to
trust, because a long list scrolls to wherever your selection is, so a waiting session further up
can be off screen. The session's own panel names its parent.

Per row: a state glyph, the session id, what it is doing, the tier, and how long since it
last did anything. **The glyph means activity, not liveness:** `●` = the agent is working
*now*, `○` = idle or finished. A row that wants you is filled — **yellow** if the decision is
reversible, **red** if it is not.

## Reading the TASKS board (`2`)

The same sessions as cards, in five lanes. **Left to right is most wanted first** — the same
priority the SESSIONS rail reads by:

![The Tasks view: every session as a card in the Needs You, Working, Autopilot, Pending and Paused columns](Tasks.png)

```
┌ NEEDS YOU 2 ─────────────────────────┐ ┌ WORKING 5 ─────────────────────────┐
│┌ ▸ ◐ needs-security ────────────────┐│ │┌   ● active-build ────────────────┐│
││ Approve the dependency exception   ││ ││ Run the repository verification  ││
││                                    ││ ││ matrix                           ││
││ proj · claude · auto               ││ ││ proj · codex · auto              ││
││  ACTION REQUIRED   waiting 3m      ││ ││ IN PROGRESS                      ││
││ NEXT Accept the bounded exception  ││ ││ NEXT working                     ││
││ or replace the dependency?         ││ ││                                  ││
││ terminal offline                   ││ ││                                  ││
│└────────────────────────────────────┘│ │└──────────────────────────────────┘│
```

| Lane | What is in it |
|---|---|
| **NEEDS YOU** | a decision is open, or the session is stuck. Nothing moves until you act. |
| **WORKING** | the agent is mid-turn *right now* |
| **AUTOPILOT** | driven by `pmd`, between turns — it will wake itself |
| **PENDING** | enabled, but nothing is driving it: a Standard session waiting for you |
| **PAUSED** | switched off with `p`. Nothing nudges it; `p` resumes it (on the board `enter` opens the card). A session a spawn request has staged but not launched waits here too. |

A card carries the **task title** (what `--title` or the create form set), then its **machine**, the
project folder, the engine and the dial, then one state cue, then `NEXT`, and every card is the same
nine rows tall. It does **not** repeat the session name its own title bar already shows. An enabled
session whose terminal is gone leads with `OFFLINE`; a needy or paused one keeps its own cue, and
either way the last line says `terminal offline`, so a dead pane is never dressed up as work in
progress.

A lane is a *state*, not a place, so unlike a rail row — which inherits its machine from its section
header — a card names its host itself, as `@devbox`. On a narrow card the **dial** gives way to it,
and a long ssh target shortens itself rather than crowding the engine out:

```
┌   ○ nightly-sweep ───────┐
│ @devbox · claude         │     ← the dial went; the machine stayed
│ PAUSED                   │
│ NEXT you drive it        │
│                          │
│                          │
│                          │
└──────────────────────────┘
```

Nothing on this machine is tagged, the same as in the rail. Within a lane the cards are ordered the
way the rail orders rows — this machine first, then each host by name — so one lane never
interleaves two machines.

`h`/`l` move between lanes and skip empty ones; `j`/`k` move within one.

**A narrow terminal shows a window of lanes, and the window follows your selection.** So the board
*opens* on NEEDS YOU, but `l`-ing right far enough scrolls it off the left — the status bar's
`◐ N need you` is what always counts the fleet. 150 columns show all five lanes, 105 show three, 72
show two.

The bottom menu lists what the selected card accepts, so `f` (fork) is absent on a working agent.
It is not the full row keybar: `c`, `g`, `i`, `e`, `w` and `a` are Session-view keys and do nothing
here, and `m` needs the card detail open (`enter`). `p` pauses or resumes any card even where the
menu does not advertise it.

## Registry

`pmd` reads a registry JSON (default `~/.config/pmd/registry.json`; override with
`--registry`). It is reloaded each sweep, so pausing or adding a project takes effect live.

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

pmtui's `n` create form writes these entries for you. Per-project autonomy (the tier) and the
goal live in the project's own per-session state, not here.

## Tips

- **The cadence (`c`) sets your latency and your cost.** A session that waits on a slow build needs
  minutes. A tight edit loop needs one or two minutes. An idle session needs half an hour. An agent can also
  propose its own cadence in its report.
- **Write a clear goal.** Each nudge steers by the goal, so a vague goal costs you on each wake.
- **Put rules in the directive, and tasks in the goal.** "Never touch production data" is a
  directive. "Fix the parser" is a goal.
- **Use `v` to see what happened.** You do not need to attach. The preview also shows the live
  transcript.
- **Select the models separately.** `w` sets the model of the worker for each session. `e` sets the
  engine and the model of the decider. The decider does not need the same model as the worker.
- **Let the dashboard tell you.** Leave it open. The top bar counts the waiting sessions of all
  machines at every width. `/` selects a session directly.

## FAQ

<details>
<summary><b>Does it work without the daemon running?</b></summary>

`pmtui` does — it is file-based, so it always renders and can pause, remove, retier, or edit
a goal. But nothing gets *driven* unless `pmd` is running: `pmd` is what nudges autopilot
sessions and reads their markers.
</details>

<details>
<summary><b>What does "autopilot" actually change?</b></summary>

It is the on/off switch for the harness on that project. `autopilot` ⇒ `pmd` nudges the live
agent on its cadence and auto-handles low-stakes decisions. `standard` ⇒ `pmd` does not touch
it at all; you drive by hand. See
[What flows silently vs. what reaches you](#what-flows-silently-vs-what-reaches-you).
</details>

<details>
<summary><b>What engine and model does the decider use? (<code>e</code>)</b></summary>

**Claude** by default. On an **autopilot** row, press **`e`** to pick that session's decider
engine and model in two steps: the engine (`claude` or `codex`), then **Enter** for its model
list (`(default)` plus the models discovered for that engine). ↑↓ move, Enter selects, Esc
steps back or cancels. It writes only `config.json`, so it applies to the next decision with
no restart, and `(default)` falls back to the engine's own default. Whatever you pick, a
reply that is not a clean verdict escalates to you. (`e` on a `standard` row refuses and
points you at `m`.)
</details>

<details>
<summary><b>How do I set the model the agent (worker) runs on? (<code>w</code>)</b></summary>

Two ways. In the **create form**, the **Worker Model** field is a ←→ stepper over
`(default)` plus the engine's discovered models, with the catalog shown inline under the
field and the current value marked `●`. For an existing session, select its row and press
**`w`** to open the same picker. The worker model is baked into the agent's launch command,
so a change is saved to the registry and the dashboard asks you to press **`r`** to restart
the agent to apply it — it does not hot-swap a running REPL. `(default)` clears it. The
worker *engine* stays create-time only.
</details>

<details>
<summary><b>Where do the model lists come from?</b></summary>

Discovered from the installed CLIs, best-effort. **claude** uses `~/.claude/settings.json`
when it has an explicit `availableModels` allowlist, resolving entries through
`modelOverrides`; on a direct Anthropic setup with no allowlist the picker offers the stable
`sonnet`, `opus` and `haiku` aliases (Claude still enforces what your subscription may use).
Bedrock, Vertex, Foundry, Mantle, Anthropic AWS and custom-base-URL setups need an explicit
allowlist, because a bare alias may not select the provider model you meant. **Codex** models
come from `codex debug models`. The list is cached per engine for the dashboard's lifetime —
restart `pmtui` to refresh it.
</details>

<details>
<summary><b>Do I need Rust installed?</b></summary>

Only if there is no prebuilt binary for your platform yet — then the installer builds from
source and needs `cargo` (see [rustup.rs](https://rustup.rs)). Prebuilt installs need only
`curl`/`tar`, plus `tmux` at runtime.
</details>

<details>
<summary><b>How do I turn off auto-update?</b></summary>

Set `AGENT_MANAGER_NO_UPDATE=1` in your environment, or install with `--no-wrapper` to skip
the launcher wrappers entirely.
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

# ask what is published without changing anything (what the Settings Updates row runs)
... | bash -s -- --check

# which version is installed here
pmtui --version

# update now, or remove everything (your registry and project state are left alone)
... | bash -s -- --update
... | bash -s -- --uninstall

# --uninstall leaves the skills; remove them with
npx skills remove -g -y pmtui-worker pmtui-spawn pmtui-message pmtui-coordinator
```

Run `install.sh --help` for the full flag list.
</details>

<details>
<summary><b>How do I see UI changes without touching my real sessions?</b></summary>

```bash
scripts/pmtui-dogfood.sh                    # 80x24, 100x28 and 120x32
scripts/pmtui-dogfood.sh --size 100x28      # one exact viewport
```

It writes plain and color-preserving captures under `target/pmtui-ui/` and never uses the
live registry, the pmd socket, or real agent executables.
</details>
