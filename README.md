<div align="center">

<img src="docs/logo.png" alt="pmtui logo" width="320">

**Keep one AI coding agent per project moving toward its goal — and only pull you in when a decision genuinely needs a human.**

![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20%7C%20WSL-1a1b26?style=for-the-badge)
![Rust](https://img.shields.io/badge/Rust-edition%202024-1a1b26?style=for-the-badge&logo=rust)
![Runs on](https://img.shields.io/badge/runs%20on-tmux-1a1b26?style=for-the-badge&logo=tmux)
![Status](https://img.shields.io/badge/status-beta-1a1b26?style=for-the-badge)

[What a session is](#what-a-session-is) · [Install](#install) · [Quick start](#quick-start) · [Keys](#keys-pmtui) · [Ways to use it](#ways-to-use-it) · [Remote hosts](#connecting-a-remote-host-over-ssh) · [Skills](#what-the-agent-can-do-for-itself-the-skills) · [Guide](docs/GUIDE.md) · [Spec](docs/SPEC.md)

</div>

---

`pmtui` is a native Rust supervisor for long-running `claude` / `codex` sessions. Each project
session owns **one persistent tmux terminal**. It gets nudged on a cadence so it keeps making
progress toward a goal you set, and reaches you **only when a decision genuinely needs a human**.

## What a session is

A **session** is one agent, one conversation, one project directory, and **one tmux terminal that
outlives your dashboard**. It is the unit everything else here is about, so it is worth being exact:

- **One terminal, shared.** `enter` attaches *you* to that same terminal; autopilot types into that
  same terminal when you are not there. There is never a second, hidden copy — which is why your
  scrollback is the agent's scrollback, and why nothing types over you while you are attached.
- **It survives everything.** Closing the dashboard, stopping `pmd`, or rebooting your editor does
  not touch it. The conversation is the agent's own (`claude --resume`, a codex thread), so a
  restart continues it rather than starting over.
- **It has a goal, not a task list.** `g` sets where it steers; every nudge steers by that.
- **It has one dial.** **Standard** means you drive it — nothing nudges it. **Autopilot** means a
  running `pmd` nudges it on its cadence and answers routine choices from the goal. Flipping the
  dial (`m`) never restarts the terminal.
- **It is on one machine.** A session belongs to the dashboard on the box where its terminal lives;
  other dashboards can see it and ask it to change, but never write its files
  ([below](#connecting-a-remote-host-over-ssh)).
- **Nothing but you ends it.** No machine decides a project is finished — an agent that believes
  the goal is met asks you to confirm. `d` is how a session ends.

State lives in files, not in the dashboard: a registry entry says a session exists, and the
session's own `.project-state/` directory holds its goal, its cadence, its decisions and its
transcript. That is why `pmtui` and `pmd` are independent, and why either can be restarted at any
time.

![The Sessions view: the session rail grouped by the machine each session runs on, with a coordinator's children indented beneath their parent, and the selected session's live transcript and open decision beside it](docs/Sessions.png)

**Sessions** — every session grouped by the machine it runs on, newest first, with the selected
session's live transcript beside it. The rail tells you where you are needed; the pane tells you
why. A session an agent asked for is indented under the one that asked, so a coordinator and its
fleet read as the tree they are, and each machine's header counts how many of its sessions want you.

![The Tasks view: every session as a card in the Needs You, Working, Autopilot, Pending and Paused columns](docs/Tasks.png)

**Tasks** — the same sessions as cards, in columns ordered most-wanted first: **Needs You**,
**Working**, **Autopilot**, **Pending**, **Paused**, so the board opens on whatever wants a human. A
terminal too narrow for all five shows a window of lanes that follows your selection. A card for a
session on another machine names that machine.

Two binaries:

- **`pmd`** — an optional headless driver. For each enabled project it runs the heartbeat: nudge
  the agent when it goes idle, read the decision marker it writes, detect stalls, and route
  escalations to the log and desktop notifications.
- **`pmtui`** — a ratatui dashboard over those projects. It is **file-based**: it reads each
  project's on-disk state to render and writes files to act, so it works whether or not the
  daemon is running.

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/hung-phan/pmtui/main/install.sh | bash
```

That puts `pmd` and `pmtui` in `~/.local/bin` — a prebuilt, checksum-verified binary for your
platform when one is published, otherwise a `cargo` build from source. The Linux binaries are
statically linked, so they do not care which distribution or libc version you run; and the
installer starts each downloaded binary before installing anything, falling back to a source build
if it will not run on your machine. **tmux** is required at
runtime and managed launches need **tmux 3.0 or newer**; the installer tells you how to get it, and
`pmd doctor` reports a tmux that is too old. If `~/.local/bin` is not on your `PATH`, the installer
prints the one line to add.

The installer also installs the skills your sessions use (`pmtui-worker`, `pmtui-spawn`,
`pmtui-message`, `pmtui-coordinator`) for Claude Code and Codex, pinned to the same release, when
`npx` is on your `PATH`. Without `npx` it prints the command instead, and the install still
succeeds. To install or refresh them yourself:

```bash
npx skills add hung-phan/pmtui -g -y -a claude-code -a codex \
  --skill pmtui-worker pmtui-spawn pmtui-message pmtui-coordinator
```

Drop `-g` to install them into one project instead of your home folder. `pmd doctor` warns about a
session whose engine cannot find one of them, or that still holds skill folders an older pmtui
wrote into the project (`agent-manager-*`; delete those). Upgrading from 0.3.32 or older: an older
pmtui also wrote `pmtui-spawn` and `pmtui-message` into each project it managed, so run
`npx skills add hung-phan/pmtui` once in those projects, or delete those two folders. A session without `pmtui-worker` still
runs, on a shorter inline protocol. Every update, including the daily check that finds pmtui
current, runs the skill install again. `--uninstall` leaves the skills; `npx skills remove -g -y
pmtui-worker pmtui-spawn pmtui-message pmtui-coordinator` removes them.

Installed commands are thin wrappers that check for updates in the background at most once a day
and run the real binary immediately, so opening is never blocked. You can also ask from inside the
dashboard, on the **Updates** row of Settings. Updating, uninstalling, pinning a version and
source-only builds are all flags on the same script — see
[the installer FAQ](docs/GUIDE.md#faq).

## Quick start

```bash
pmtui          # open the dashboard
pmd            # run the driver (optional; it is what drives autopilot rows)
pmd doctor     # inspect setup and state, changing nothing
```

Both read `~/.config/pmd/registry.json` and the private tmux socket `pmd` by default; `--registry`
and `--socket` override them, and `--help` lists the rest.

In the dashboard:

1. **`n`** creates a session. Point it at a project directory — the **Directory** row lists where
   you can go as whole paths (`↑`/`↓` to pick, `enter` to take) and completes as you type — and
   optionally type a first **Message**: the interactive Claude/Codex terminal starts on it right away. Leave it empty to
   start at the agent's prompt. The **Name** field is an optional human-readable label.
2. **`enter`** attaches you to that session's terminal. It is an ordinary `claude`/`codex` REPL:
   work in it, press **`ctrl+q`** to leave it, and the session keeps its conversation — the agent
   keeps running, and you are back on the dashboard.
3. **`m`** turns on **autopilot**. From then on a running `pmd` nudges that session on its
   cadence, auto-handles ordinary choices, and escalates the rest to you. Give an autopilot
   session a goal with **`g`** — it is the direction every nudge steers by.
4. **`1`**, **`2`** and **`0`** switch views: **Sessions**, the terminal-first list with the selected
   session's transcript beside it, **Tasks**, the same sessions as cards in Needs You, Working,
   Autopilot, Pending and Paused columns, and **Settings**, a table of preferences — the theme,
   from the 38 `opaline` ships, and **Updates**, which says which pmtui you are running and, in one
   keypress, installs a newer one and restarts onto it. The active view is the underlined tab in
   the header.
5. **`s`** sends one message without taking over the terminal, or answers an open decision.
   **`?`** lists every key.

The mouse works wherever the keyboard does: click a row or card to select it, the preview title to
attach, or any visible keybar chip to run it.

Next: [**docs/GUIDE.md**](docs/GUIDE.md) walks through autopilot, goals, directives and the
session list.

### Keys (`pmtui`)

| Key | Action | Key | Action |
|---|---|---|---|
| `j` / `k` | move selection | `/` | find and switch session |
| `1` / `2` / `0` | select the Session, Task or Settings view | `n` | new session |
| `enter` | attach (or **resume** a paused row) | `s` | message, or answer an open stop |
| `ctrl+q` | leave an attached session, back to the dashboard (the agent keeps running) | | |
| in the message, goal and directive fields: `^J` new line (`alt+enter` too), `alt+b`/`alt+f` word, `^w` kill word, `^x^e` $EDITOR | | | |
| `f` | fork conversation into a new Standard session | | |
| `R` | rename the selected session | | |
| `m` | mode — the autonomy tier (`standard` ⇄ `autopilot`) | `g` | edit the goal |
| `d` | delete session | `p` | pause |
| `c` | cadence | `r` | restart the agent |
| `i` | edit the standing directive (autopilot) | `e` | pick the decider **engine + model** (autopilot) |
| `q` | quit | `v` | turn and decision audit (autopilot) |
| `w` | set the **worker model** for the selected session (restart to apply) | `?` | key reference |

## Ways to use it

Five shapes, in the order people grow into them. They are the same product with different dials —
nothing to install or configure to move between them.

**1. One agent, and you watching.** The default after `n`: a Standard session. No daemon, no
cadence, nothing nudging it. `enter` attaches, `ctrl+q` leaves it running, and `s` says one thing
without taking the terminal over. Right for a long task you would rather steer than babysit.

**2. One agent, unattended.** `m` for autopilot, then `g` for the goal. A running `pmd` nudges it on
its cadence, the decider answers routine choices *from that goal*, and only what needs you reaches
you. Two levers, and they are not the same: the **goal** (`g`) is where it steers, the **directive**
(`i`) is your standing "never do X" that applies on every wake.

**3. Several projects at once.** The Sessions rail groups by machine and puts whatever wants you at
the top of its group, and Tasks (`2`) is the same sessions as columns that answer "what next". The
point is to stop polling: leave the dashboard open and let it tell you — the top bar counts the
whole fleet's waiting sessions at every width. `/` jumps straight to a session, `v` shows what
autopilot did while you were elsewhere.

**4. One agent that fans work out.** Give one session a goal whose parts are independent, and it
hands those parts to child jobs itself — that is the `pmtui-spawn` skill, and for a queue that
outlives one wake, `pmtui-coordinator` ([both below](#what-the-agent-can-do-for-itself-the-skills)).
You do not dispatch or merge anything; children work in their own worktrees and land their own commits.

**5. More than one machine.** A laptop and a devbox, one dashboard. Remote sessions join the same
rail under their own section header, and the keys you already know work on them — performed by the
pmtui over there, under its own lease. [How to connect one](#connecting-a-remote-host-over-ssh) is
below.

### Connecting a remote host over ssh

The far machine keeps owning its own sessions. You are not mounting its files or running its agents
from here — your keypress becomes one `pmtui session` call over ssh, and *that* pmtui does the write.

**On the far machine**, once:

```bash
curl -fsSL https://raw.githubusercontent.com/hung-phan/pmtui/main/install.sh | bash
pmd          # only if you want its autopilot rows driven; sessions work without it
```

**In your `~/.ssh/config`**, once — the target is handed to `ssh` as-is, so a port, an identity
file or a jump host belongs here rather than in pmtui:

```sshconfig
Host devbox
  HostName dev-box.internal.example.com
  User me
```

**In the dashboard:** `0` → **Remote hosts** → `a`, type `devbox`, Enter. Its sessions appear within
a few seconds; no restart.

```
┌ Remote hosts ────────────────────────────────────────────────┐
│  ▸ devbox      me@dev-box.internal.example.com   3 sessions  │
│    laptop      192.168.1.40                      connecting  │
└──────── a add · e target · r label · d remove · esc back ────┘
```

The third column is the last poll's answer — a session count, or why it could not be read. `r` sets
a short label for the section header, `e` edits a target, `d` removes a host (nothing of yours is
destroyed; the sessions are that machine's).

Then, on a remote row:

| Key | What happens |
|---|---|
| `enter` | `ssh -t` into that session's terminal, sized to *your* terminal. `ctrl+q` comes back. |
| `p` / `enter` | pause, and resume a paused one — written over there |
| `s` · `m` · `c` · `R` · `d` | message or answer, the dial, the cadence, rename, close — all delegated |
| `r` · `f` | restart and fork, delegated too. `r` asks you to confirm *here*; `f` goes straight over. |
| `v` | **refuses, and names the host.** The decision log is this machine's, and an empty one would look authoritative. A decision only the pane itself can settle refuses the same way — attach for those. |
| `g` · `i` · `e` · `w` | **refuse, naming the host** — the goal, the directive and the model pickers read this machine's registry. Attach, or run pmtui on that host. |

Three things worth knowing before you rely on it:

- **Connections are shared and you need not configure that.** pmtui puts `ControlMaster=auto` and
  `ControlPersist` on its ssh calls itself: measured **1.86 s cold, 0.10 s shared** on a real dev
  desktop. Every poll, preview and delegated keypress rides the shared socket. (The one exception is
  a target whose control-socket path would be too long for the OS; that host just pays the handshake
  each time.)
- **The first call is the one that may prompt.** Polls run under `BatchMode=yes` so they cannot ask
  for a passphrase or a security-key touch. Unlock your key before adding the host, or attach once
  with `enter`.
- **An unreachable host keeps its last rows**, and the top bar says why — `· devbox connecting`,
  `· devbox stale`, or the last line ssh printed. Dropping the rows would read as sessions that
  ended, which is worse than a stale row you were warned about.

`Settings → Host updates` runs the installer on every host in turn, in your terminal, and names any
that failed. Full detail, including the `pmtui.json` the host list lives in:
[docs/GUIDE.md](docs/GUIDE.md#sessions-on-another-machine).

### Getting more out of it

- **Cadence is your latency *and* your spend** (`c`). A session waiting on a slow build wants
  minutes; a tight edit loop wants a couple; an idle one wants half an hour. An agent can also
  propose its own from its report, so it is allowed to learn the work's real rhythm.
- **Put your effort into the goal, not into nudging.** Every nudge steers by it, so a vague goal
  costs you on every wake. A sharp one is the cheapest thing you can do.
- **The directive is for rules, not tasks.** "Never touch production data" belongs there; "fix the
  parser" belongs in the goal.
- **Don't attach just to find out what happened.** `v` is the turn and decision audit, and the
  preview already shows the live transcript.
- **Pay for the big model where it matters** (`w`, per session) and pick the decider's engine and
  model separately (`e`) — the thing answering routine choices need not be the thing writing code.
- **A child job cannot ask a question.** So when a session fans work out, the sharpness of your goal
  is what the children inherit — a vague one becomes several vaguely-specified jobs at once.

## What the agent can do for itself (the skills)

The three sections below are **not commands you type**. The installer installs these skills
([Install](#install)) and every managed terminal gets the environment they need, so the agent in
your session reaches for them on its own
when its work has that shape. You read them to know what your sessions are capable of — and which
keys stay yours.

### Handing work out: the `pmtui-spawn` skill

An agent can hand an independent piece of work to a **child job**: one headless run that does the
task, reports a result and exits. You ask for the outcome; it decides a child is the way to get there.

Sixteen children run at once across the whole dashboard and the next one waits its turn — durably,
so the caller reads `queued` and the dashboard says on screen that requests are waiting. In a git
repository each one works in its own worktree on its own branch and commits there, so children never
overwrite each other. When its work is finished and checked, the child lands its own commit on the
branch you had checked out, so you never merge it; work it cannot land safely stays on its branch, and
`a` on a listed row applies it. A finished `done` child retires itself unless it left uncommitted work.

Two consequences for you: **a job cannot ask a question**, so the quality of the spec your agent
writes is the whole limit on what comes back; and a child lands its own work, so check what landed. The
dashboard shows every child beside its parent, so `d` still removes one if you want it gone.

Under the hood it writes a request into its own state directory and waits for the dashboard to
answer with a receipt — no registry, no tmux, no `$HOME`, so it works inside Codex's sandbox and the
same request id never creates a second child. `pmtui spawn --help` and
[SPEC §4](docs/SPEC.md#4-features) have the contract if you want to drive it by hand.

### Talking to a peer: the `pmtui-message` skill

A child job cannot answer anybody. A **peer** can: an agent in one session can send one message to
another session's agent — to ask what it owns, hand over a finding, or answer something it was asked.

It arrives as **one ordinary user turn** in the other terminal, wearing an envelope that names the
sender, so a reply is just a message back: no mailbox, no polling, nothing blocking. It goes through
the same gate as your own `s`, which is the part that matters to you — **it will not type over you
while you are attached**, will not answer a dialog, and will not interleave with a nudge. A peer
carries no authority: the skill tells recipients to weigh an ask against their own goal and refuse
what conflicts with it. Six messages to one peer in ten minutes is the bound, because two agents
being polite to each other runs forever with nobody watching.

`pmtui message --list` is the one form worth running yourself — it prints
`id (name)  engine  folder  — state` and tells you which sessions can take a message right now.
Address a session by its **id**: two can share a display name and two can share a folder, so neither
identifies one.

### Running a queue: the `pmtui-coordinator` skill

When a goal is bigger than one session can do in sequence and its parts can proceed without you, a
session runs a **queue** instead of a single task. Nothing to turn on — the skill applies when the
work has that shape.

Each wake it harvests its children in one call, decides what each finished one means, prunes, fills
the free slots, and reports. The queue lives in that session's own continuity checkpoint, so it
survives compaction and restart.

Two things are worth knowing as the human:

- **Its cadence (`c`) is its latency.** Children are harvested when it wakes, so a coordinator with
  work in flight wants a short cadence and an idle one wants a long one. It can propose its own.
- **You are not the merge queue.** Each child commits on its own branch and lands that commit on
  yours; the coordinator reports one that could not land. Nothing is pushed, and no machine says the
  project is finished.

The skills divide the work and none repeats another: `pmtui-worker` is the heartbeat,
`pmtui-spawn` is one dispatch, `pmtui-message` is one peer, and `pmtui-coordinator` is the
loop around them.

## Learn more

- [**docs/GUIDE.md**](docs/GUIDE.md) — using it day to day: how the heartbeat works, what escalates
  and what does not, goals, directives, the session list, the registry, and the FAQ.
- [**docs/SPEC.md**](docs/SPEC.md) — the living specification: exact, normative behavior and
  guarantees.
- [**AGENTS.md**](AGENTS.md) — contributing: the invariants that bite and the full test matrix.
- [**docs/DESIGN.md**](docs/DESIGN.md) — the design rules and the source layout.
- [**docs/INTERFACES.md**](docs/INTERFACES.md) — the `spawn`, `message` and `session` command
  surfaces.

## Build & test (contributing)

Requires a recent stable Rust (edition 2024). The coverage gate also needs `tmux`, `jq`, and
`cargo-llvm-cov`. `skills/` is the published skill source (`npx skills add` reads it); the repo's
own contributor skill is canonical under `.agents/skills/`, and its `.claude/skills/` entry is a
symlink, so update only the `.agents` copy.

`scripts/link-release.sh` builds both binaries and links them into `~/.local/bin` so the commands
on your `PATH` are your working copy (`--no-build` refreshes only the symlinks), and
`scripts/pmtui-dogfood.sh` renders the dashboard against isolated scratch sessions.

```bash
cargo build                     # builds pmd and pmtui
cargo test                      # lib + bins + integration + doc-tests (the FULL non-ignored suite)
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check      # must be clean
cargo audit
bash tests/coverage_test.sh
bash tests/install_sh_test.sh
bash tests/repo_contract_test.sh
cargo test --test integration -- --ignored --test-threads=1
```

Some integration tests shell out to **real tmux** and are `#[ignore]`d so `cargo test` stays fast;
that real-tmux acceptance is the load-bearing end-to-end gate. [`AGENTS.md`](AGENTS.md) has the
full test and eval matrix (real-tmux acceptance, the LLM nudge judge, and the decider benchmark).
The decider benchmark runs **both** engines by default; set `PM_DECIDER_BENCH_ENGINE=claude` or
`=codex` to run just one. The original design write-up is
[`docs/superpowers/specs/2026-08-12-agent-manager-daemon-design.md`](docs/superpowers/specs/2026-08-12-agent-manager-daemon-design.md).

## Star history

If `pmtui` saves you time, a star helps other people find it.

<a href="https://star-history.com/#hung-phan/pmtui&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=hung-phan/pmtui&type=Date&theme=dark">
    <img alt="Star history for hung-phan/pmtui" src="https://api.star-history.com/svg?repos=hung-phan/pmtui&type=Date">
  </picture>
</a>

## License

[MIT](LICENSE) © 2026 Hung Phan.

Use it, change it, ship it, sell it — just keep the copyright notice and the license text with it. The
software comes with no warranty.
