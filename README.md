<div align="center">

<img src="docs/logo.png" alt="pmtui logo" width="320">

**pmtui keeps one AI coding agent per project at work on a goal. It asks you only when a decision needs a person.**

![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20%7C%20WSL-1a1b26?style=for-the-badge)
![Rust](https://img.shields.io/badge/Rust-edition%202024-1a1b26?style=for-the-badge&logo=rust)
![Runs on](https://img.shields.io/badge/runs%20on-tmux-1a1b26?style=for-the-badge&logo=tmux)
![Status](https://img.shields.io/badge/status-active-1a1b26?style=for-the-badge)

[Install](#install) · [Get started](#get-started) · [Guide](docs/GUIDE.md) · [Spec](docs/SPEC.md)

</div>

---

![A 25-second demo of pmtui. The Sessions view lists twelve sessions on one machine. Some run on Autopilot and two need a decision. The user answers one with s. Then the switcher, the Tasks board and one task's detail. Then the Scheduler, where six tasks run on a cron rule. A new scheduled task names the agent and the model it will run on. The help overlay closes the demo.](docs/demo.gif)

`pmtui` supervises long `claude` and `codex` sessions. A session is one agent, one conversation, one
project directory and one tmux terminal. The terminal stays when you close the dashboard.

pmtui has two programs:

- **`pmtui`** is the dashboard. It reads and writes files, so it works when `pmd` does not run.
- **`pmd`** is an optional driver. It nudges each Autopilot session when its agent is idle. It reads
  the decisions that the agent reports, and it tells you about the decisions that need you.

## Why pmtui

Three jobs, and pmtui is not the first tool at any one of them. It is the one that does all three in
the same window.

- **A dashboard over persistent agent sessions.** Every session, its state at a glance, and a real
  terminal behind each one.
- **Delegation to a crew of agents.** This is what [Firstmate](https://github.com/kunchenguid/firstmate)
  does well: one command center hands work to autonomous agents and reads their results. pmtui does
  it with child jobs and a coordinator skill.
- **Unattended work that still asks a person.** This is the part most tools leave out, and it is the
  reason the other two are worth having.

Two things make it a supervisor rather than a launcher.

**Autopilot asks a second agent before it asks you.** A session on Autopilot reports every wake in
one file. pmtui reads that report and routes each open question by what the answer would authorize.
A question about the work goes to an independent decider, which is read-only and runs on its own
engine and model. A question that needs your authority always reaches you: publishing, merging, and
calling the goal met are yours by definition. So a session keeps working at three in the morning,
and you answer only what nobody else can. Press `v` to read every decision that was made for you,
and who made it.

**Sessions reach each other as peers.** One agent messages another through the same pane gate your
own `s` key uses. So it can do nothing to a peer that you could not do by typing. The peer has its
own goal and its own human, and it can refuse. Six messages per peer per ten minutes is the ceiling.
Two agents left alone will talk for as long as you pay them. Work that needs no conversation goes to
a child job instead: one headless run that does the task, reports JSON and exits. Sixteen run at
once.

This also crosses machines. One dashboard lists the sessions on every host in your `pmtui.json`. To
change a far row, the dashboard runs that host's own `pmtui session` over ssh and writes nothing
locally. To collect a reply from an agent over there, it reads that machine's outbox.

**Sharing is an ssh target, not an account.** Two people work on the same fleet by naming each
other's hosts in `pmtui.json`. There is nothing to sign up for, nothing to invite anybody to, and no
server in the middle holding your sessions. If you can already ssh to the machine, you can already
see and steer what runs on it.

None of it hides the agent from you. Each session is a real tmux terminal. Press Enter and you are
typing in it. The terminal stays when you close the dashboard, and stopping `pmd` never kills it.

### What to expect, and what not to

Read this before you install. It is the list we would want.

- **Access is ssh's, and it is per machine.** Anybody who can reach a host can see and steer every
  session on it. There are no per-session permissions, no roles and no audit of who answered what
  from where. Share a host with somebody you would already give a shell to.
- **It needs tmux.** Linux, macOS and WSL. There is no GUI and no web page.
- **Two engines, and the subscription is yours.** `claude` and `codex`, and nothing else is wired.
  pmtui runs them as you, on your machines, and brings no quota of its own.
- **The decider is advice, not a safety net.** It is a second agent reading a question, and it can be
  wrong. It never reviews a question that needs your authority, and it cannot write to your project.
  Read `v` and judge for yourself.
- **Autopilot costs money while you sleep.** Every nudge is a turn you pay for. The cadence is
  yours to set (`c`), and Standard sessions are never nudged at all.
- **A far agent's reply needs your dashboard open.** The reply waits in that machine's outbox for one
  hour, and your dashboard is what collects it. Close the dashboard for the night and a late reply
  expires.
- **Each machine runs its own `pmd`.** Your dashboard shows far sessions and delegates writes to
  them, but it does not drive them. A host with no `pmd` has no Autopilot.
- **A far host's child job is visible, not integrable.** You can see a job another machine started.
  You cannot adopt it as a row of your own.

The open defects we know about are on the project's own board — `backlog task list -l
review-finding` — with what was measured and what is still a guess. Nothing there is hidden from
you.

## Install

Run the installer:

```bash
curl -fsSL https://raw.githubusercontent.com/hung-phan/pmtui/main/install.sh | bash
```

The installer puts `pmd` and `pmtui` in `~/.local/bin`:

- It downloads a prebuilt binary for your platform and checks its checksum.
- It runs each downloaded binary before it installs it.
- It builds from source with `cargo` if no prebuilt binary exists, or if the binary does not run.
- It tells you how to get tmux if tmux is not installed.
- It prints the line to add to your shell if `~/.local/bin` is not on your `PATH`.

The Linux binaries are statically linked, so they run on all distributions and libc versions.

pmtui needs tmux at runtime. The terminals that pmtui starts need tmux 3.0 or later. `pmd doctor` reports a tmux
that is too old.

The installed commands are wrappers. They check for an update in the background, at most one time
each day. At the same time, they start the real binary. For other installer flags (update, pin a
version, build from source, turn off updates), see [the FAQ](docs/GUIDE.md#faq).

### Skills

The installer also installs four skills for Claude Code and Codex: `pmtui-worker`, `pmtui-spawn`,
`pmtui-message`, `pmtui-schedule` and `pmtui-coordinator`. A release install takes the skills from the same release. A source install takes them from `main`. The
installer needs `npx` for this step. Without `npx`, it prints the command, and the install continues.

To install or update the skills yourself, run this command:

```bash
npx skills add hung-phan/pmtui -g -y -a claude-code -a codex
```

To install the skills into one project only, remove `-g` and run the command in that project.

That command takes the skills from `main`. To pin them to a release, add the tag:

```bash
npx skills add hung-phan/pmtui#v0.5.1 -g -y -a claude-code -a codex
```

The installer uses the pinned form, so your skills match the binary you run. You never type these
skills. The agent in a session picks one from the shape of its work.
[GUIDE §Work with jobs and peers](docs/GUIDE.md#work-with-jobs-and-peers) says what each one does
and which keys stay yours.

Each update installs the skills again. This includes the daily check that finds no new release. A
session without `pmtui-worker` still runs, with a shorter protocol in its nudge. `pmd doctor` warns
about a session whose engine cannot find a skill.

### Upgrade from pmtui 0.3.32 or earlier

pmtui 0.3.32 and earlier wrote skill folders into each project that it managed. Do these steps one
time in each of those projects:

1. Remove the `agent-manager-*` folders in the project's `.agents/skills` and `.claude/skills`.
   `pmd doctor` prints the exact command.
2. Run `npx skills add hung-phan/pmtui` in the project, or remove its `pmtui-spawn` and
   `pmtui-message` folders.

### Uninstall

1. Remove the binaries and the wrappers:

   ```bash
   curl -fsSL https://raw.githubusercontent.com/hung-phan/pmtui/main/install.sh | bash -s -- --uninstall
   ```

2. Remove the skills. `--uninstall` does not remove them:

   ```bash
   npx skills remove -g -y pmtui-worker pmtui-spawn pmtui-message pmtui-schedule pmtui-coordinator
   ```

`--uninstall` does not change your registry or your project state.

## Get started

```bash
pmtui          # open the dashboard
pmd            # start the driver (optional, it drives the Autopilot sessions)
pmd doctor     # examine the setup and the state, and change nothing
```

Both programs use the registry `~/.config/pmd/registry.json` and the private tmux socket `pmd`.
`--registry` and `--socket` change them. `--help` shows the other options.

In the dashboard:

1. Press **`n`** to make a session. Select a project directory in the **Directory** row.
2. Optional: type a first **Message**. The agent starts on it. Leave it empty to start at the agent
   prompt.
3. Press **`enter`** to attach to the terminal of the session. It is a usual `claude` or `codex`
   terminal.
4. Press **`ctrl+q`** to go back to the dashboard. The agent continues to run.
5. Press **`m`** to turn on Autopilot. Then press **`g`** to give the session a goal. A running
   `pmd` nudges the session toward that goal.
6. Press **`s`** to send one message without attaching, or to answer an open decision.
7. Press **`?`** to see all keys.

**`1`**, **`2`**, **`3`** and **`0`** select the Sessions, Tasks, Scheduler and Settings views. The mouse works where
the keyboard works.

## Learn more

- [docs/GUIDE.md](docs/GUIDE.md): daily use. The keys, Autopilot, goals, directives, other
  machines, the skills, and the FAQ.
- [docs/SPEC.md](docs/SPEC.md): the guarantees of the product.
- [docs/DESIGN.md](docs/DESIGN.md): the design rules and the source layout.
- [docs/INTERFACES.md](docs/INTERFACES.md): the `spawn`, `message` and `session` commands.
- [AGENTS.md](AGENTS.md): how to contribute, and the full test matrix.

## Contribute

You need a recent stable Rust (edition 2024). The coverage gate also needs `tmux`, `jq` and
`cargo-llvm-cov`. Run these checks before you send a change:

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

The last command uses real tmux. [AGENTS.md](AGENTS.md) has the other gates.

## License

[MIT](LICENSE) © 2026 Hung Phan. The software comes with no warranty.
