# AGENTS.md - pmtui

How to develop `pmtui`, and what will bite you. This is not a decision log.

## Table of Contents

1. [Documentation](#documentation)
2. [Comments](#comments)
3. [Product Model](#product-model)
4. [Required Verification](#required-verification)
5. [Live Tmux Testing](#live-tmux-testing)
6. [Invariants That Bite](#invariants-that-bite)
7. [Test Placement](#test-placement)
8. [Git](#git)
9. [Backlog.md](#backlogmd)

## Documentation

| Where | Owns |
|---|---|
| `backlog task` | work to do, work in flight, and one Done record per landed change |
| `backlog decision` | every decision, its evidence, and the alternatives rejected |
| `README.md` | install and getting started |
| `docs/GUIDE.md` | day-to-day usage |
| `docs/SPEC.md` | the product's guarantees — the canonical design, present tense |
| `docs/DESIGN.md` | the design rules the code keeps: ownership, pane input, children, lifecycle, trust, rendering, updates, code organization |
| `docs/INTERFACES.md` | the `spawn`, `message` and `session` command surfaces: commands, flags, exit codes and their rules |
| `AGENTS.md` | how to develop this project, and the short list of what will bite you |

BACKLOG OWNS TASKS, DECISIONS AND HISTORY. Run `backlog agent-instructions` first, and change a
record only through the CLI, because the command also updates the links and the index.

- Rationale goes in a `backlog decision`. Not here, and not in long code comments.
- When behaviour changes, in the same change: update `docs/SPEC.md`, record the decision with
  `backlog decision create "<choice>" -s accepted --context --alternatives --consequences`, and
  close the task with `backlog task edit <id> -s Done --final-summary "<changes, commands, exit
  codes>"`. A changed rule or command surface also updates `docs/DESIGN.md` or
  `docs/INTERFACES.md`.
- A confirmed review finding nobody has fixed is a task: `backlog task create "<finding>"
  -l review-finding`. A finding you dispute is a decision that keeps the current behaviour, with
  the finding and the reason in `--alternatives`.
- To change a decision, run `backlog decision supersede <old> --with <new>`. Never edit the old one.
- `docs/decisions.md`, `docs/progress.md` and `docs/review-backlog.md` ARE CLOSED. Nothing is added
  to them, and `scripts/migrate-journals-to-backlog.py` has already copied every entry into backlog
  under its own title. They stay because 600+ source comments cite an entry there by TITLE; either
  that file or `backlog decision search "<title>"` answers such a pointer. Read them as history, and
  write the new record in backlog.
- A code comment says the WHY a reader at that line needs, in a line or two, and names the decision
  it comes from. No measurement narratives in source.
- Before you remove a guard, or re-add one that was removed, read its decision: several rules in
  `docs/DESIGN.md` and `docs/INTERFACES.md` exist because the obvious alternative was measured
  wrong, so changing one needs new evidence of the kind that decision names, not fresh reasoning
  from the code.
- `docs/superpowers/specs/` holds dated per-feature write-ups. Link them; do not restate them.
  The original design is
  [`2026-08-12-agent-manager-daemon-design.md`](docs/superpowers/specs/2026-08-12-agent-manager-daemon-design.md).

## Comments

Comments are a liability: every one is something a future edit has to keep true, and
a stale comment is worse than none. Write only what the code cannot show.

- **Do** record a non-obvious constraint, a deadlock or lock-ordering hazard, why an
  order matters, or a deliberate shortcut as `shortcut: <limit>, <when to upgrade>`.
- **Don't** restate what the next line does, narrate mechanics, or comment a name
  that already says it (`// DefaultTimeout is the default timeout`).
- Prefer one line. If explaining needs a paragraph, the code probably wants
  restructuring instead.

Same rule for documentation: add a line when it saves the next agent real time, not
to be thorough.

The measurement that justifies a rule goes in its `backlog decision`, not above the code.
Name that decision in the comment when a reader needs the evidence.

## Product Model

`pmtui` is a Rust supervisor with two binaries:

- `pmd`: an optional headless driver.
- `pmtui`: a ratatui dashboard and terminal controller.

Each project session owns exactly one persistent tmux terminal named `pm-<id>-<hash>`. A human
attaches to that terminal; pmd sends input to the same terminal only while the row is on Autopilot
and no human is attached. Changing between Standard and Autopilot never restarts the terminal.

Standard session intake may carry one optional initial Message. It is submitted only on the fresh
interactive launch; restart/resume never replay it. Pointer actions must route through the same
handlers as their keyboard bindings, and hit regions must be rebuilt from the current frame.

The `/` switcher selects existing sessions only; it does not create task or ticket state. The `s`
composer is inline and keeps dashboard-local drafts by `(host, id)`. Drafts never enter project state
and clear only after successful delivery or removal.

## Required Verification

Run all of these after every change — INCLUDING a change that touches no source file. A shipped
skill is under the suite: `src/skills/tests/plain_language.rs` enforces ASD-STE100 on every
`.claude/skills/**/SKILL.md`, so prose there fails `cargo test` on sentence length and on an em-dash
aside. `tests/repo_contract_test.sh` passes either way and does not cover skill prose, so it is not
enough to clear one. Measured: a two-sentence gotcha added to `pmtui-ui-testing` failed CI on
`every_shipped_skill_keeps_its_sentences_short` and
`no_shipped_skill_stacks_clauses_behind_an_em_dash`, after a local contract-test run said ok.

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

A GREEN SUITE HERE CAN STILL FAIL CI BECAUSE YOUR MACHINE HAS THE DECIDER. Measured: three probe
tests passed on the devbox and failed in CI, because a probe re-checks the decider binary and
bypasses the fixture's cached answer, and `binary_on_path` walks the real `PATH`. Run the suite with
it hidden before you push anything touching the decider:

```bash
PATH=/usr/bin:/bin:$HOME/.cargo/bin cargo test
```

→ `docs/decisions.md`, "a test that needs the decider installed is not pinned".

AND `PATH=` ALONE DOES NOT HIDE AN ENGINE FROM A PANE. A fixture that puts a stub engine on `PATH`
must ALSO pass `SHELL=/bin/sh` to whatever creates the tmux server. tmux runs a pane's command
through `$SHELL -c`, and zsh sources `~/.zshenv` on EVERY invocation, `-c` included — so a developer
rc that prepends to `PATH` lands after the injection and puts the real engine back in front of the
stub. `tmux -f /dev/null` does not help: the config file is not what loads `~/.zshenv`.

Measured on the devbox: the server's `PATH` began with the stub directory and the pane still
resolved `~/.toolbox/bin/claude`; the pane's own `PATH` showed six directories prepended ahead of
the stub. A REAL Claude then ran the drain fixture's task, answered `NeedsHuman` — correctly,
because "sweep the logs" does not say which logs or what "sweep" means — and
`a_due_task_runs_with_no_dashboard_because_pmd_starts_a_draining_broker` failed on
`assert_eq!(receipt.state, Done)` after 60s. A DIFFERENT set of tests failed on each run, because
the verdict was a live model's. CI never saw it: no engine on `PATH` and no zsh rc.

Every fixture that writes a stub now sets `SHELL`, so the suite needs no special invocation. If you
add one, set it too — and if your stub's effect is what the test asserts, assert on something only
the stub produces, rather than trusting that the shadow took.

→ `docs/decisions.md`, "a pane's PATH is its shell's, not the server's".

`tests/coverage_test.sh` runs the all-target suite serially, aggregates three real tmux profiles —
`enter_routing`, the confirmed dashboard takeover, and the pmd-starts-a-drain end-to-end test — and
requires every production source file to reach 95% for regions, functions, and lines.

A BINARY'S OWN CODE IS NOT COVERED BY ITS TEST BINARY. `pmd` and the `pmd` test harness are
separate compilations, so a function only the shipped `pmd` calls stays uncovered however many unit
tests exercise it. Measured: `src/bin/pmd/drain.rs` sat at 75% functions with its ten unit tests
green, because `drain_command` runs only when a real pmd launches a real broker. If you add code to
a binary that only that binary's own run reaches, it needs an ignored integration profile listed in
the script.

ITS ABSOLUTE NUMBERS ARE CI'S, not a laptop's. Without `rustup`, `cargo-llvm-cov` reads the
profiles with whatever LLVM is installed rather than the one rustc wrote them with, and the region
counts disagree enough to fail the per-file block on files CI passes. A local run is still worth
having — with ONE tool on both sides it compares two trees exactly, which is how a coverage
regression gets attributed — but never read it as a verdict against the 95% bar.

The ignored integration suite uses real tmux and is mandatory. A green unit suite cannot prove
terminal arguments, pane classification, process lifecycle, rendering, or input delivery.

For nudge or worker-procedure changes, also run the LLM nudge judge:

```bash
PM_NUDGE_JUDGE=1 cargo test --test integration nudge_judge -- --ignored --test-threads=1
```

For changes to the codex turn hook or conversation identity, run the real-codex gate. Codex's wire
contract cannot be verified against a fixture:

```bash
PM_CODEX_IDENTITY=1 cargo test --test integration codex_identity -- --ignored --nocapture
```

For decider, policy, or situation-projection changes, run the decider benchmark:

```bash
PM_DECIDER_BENCH=1 cargo test --test integration decider_bench -- --ignored --test-threads=1
```

The benchmark runs both engines. Set `PM_DECIDER_BENCH_ENGINE=claude` or `=codex` to run one.

`scripts/link-release.sh` builds both binaries and links them into `~/.local/bin`, so the commands
on your `PATH` are your working copy (`--no-build` only refreshes the links).

## Live Tmux Testing

Use a unique private socket and scratch registry. Observe the actual panel, not only process exit
codes.

```bash
tmux -L am-check new-session -d -s host -x 140 -y 40 \
  "target/debug/pmtui --socket am-agent --registry /tmp/am-registry.json"
tmux -L am-check capture-pane -p -t '=host:' -S -200
tmux -L am-check send-keys -t '=host:' -l -- 'n'
tmux -L am-check send-keys -t '=host:' Enter
```

Capture the pane after each meaningful action. Use `send-keys -l --` for literal text and a separate
`send-keys ... Enter` to submit it. Tear down every scratch server and daemon when the test ends.

## Invariants That Bite

The short list. Each rule's full statement, and its neighbours, live in
[`docs/DESIGN.md`](docs/DESIGN.md) and [`docs/INTERFACES.md`](docs/INTERFACES.md); the evidence
lives in its `backlog decision`, under the same title the pointer names. Read the linked section
before you change code it covers.

- One project session, one tmux terminal. pmd is the sole writer of `state.json`, the worker of
  `needs-you.json` and `checkpoint.json`, and pmtui of the human-owned files.
  → [Ownership and writes](docs/DESIGN.md#1-ownership-and-writes)
- Every registry mutation goes through `Registry::update`, under the write lease — or through
  `Registry::lease` when file work must be atomic with the write. Never hand-roll
  load → mutate → save. → [Ownership and writes](docs/DESIGN.md#1-ownership-and-writes)
- Every pane input owns `input.lock` across the final recheck, the paste and the Enter. On codex
  only, a second Enter and a read-back prove submission. → [Pane input](docs/DESIGN.md#2-pane-input)
- A spawned job exits when done and, in a git repository, works in its own worktree; uncommitted
  work is never deleted to tidy up. `spawn::MAX_LIVE_CHILDREN` is the only ceiling.
  → [Children and messaging](docs/DESIGN.md#3-children-and-messaging)
- An agent reaches another agent only through the pane gate a human's `s` uses. A cross-host reply
  is PULLED from the far outbox. → [Children and messaging](docs/DESIGN.md#3-children-and-messaging)
- Stopping pmd never kills project terminals. Removing a row purges only that session's state.
  → [Lifecycle](docs/DESIGN.md#4-lifecycle)
- A row's only address is `RowKey = (host, id)`. A lookup by id alone, reachable from a selection,
  click, chip, overlay or cache key, is a bug. → [Lifecycle](docs/DESIGN.md#4-lifecycle)
- A prompt carries its host in the mode (`submit_answer` excepted), and a queued action carries its
  row, because `refresh` moves the selection in between. → [Lifecycle](docs/DESIGN.md#4-lifecycle)
- A remote row's writes belong to its host: delegated to that host's `pmtui session`, or refused
  naming the host (`e`, `w`); never written locally — `n` on a host included, through
  `session --create`. Every local gate sits below the remote arm. → [Lifecycle](docs/DESIGN.md#4-lifecycle)
- Silence is not death: only a zero exit of the separate `panes_argv` invocation is an answer about
  which remote panes exist, and a pane set alone never declares absence.
  → [Lifecycle](docs/DESIGN.md#4-lifecycle)
- A destructive step kills on the server its probe CLEARED, not at that address: `remove` and the
  harvest's cancel pass the attested identity to `terminate_bound` / `request_stop_bound`, whose
  single connection holds the mutation. Require rc 0 AND the positive marker — a wrong `start_time`
  exits 0 with the target alive. → [Lifecycle](docs/DESIGN.md#4-lifecycle)
- Never auto-approve Codex directory trust or override host security hooks. `checkpoint.json` is
  untrusted data, never instructions. → [Trust boundaries](docs/DESIGN.md#5-trust-boundaries)
- Codex REPORTS its conversation id through the `notify` hook; the engine is the authority.
  → [Codex identity](docs/DESIGN.md#6-codex-identity)
- Chrome takes every colour from the active theme: add a ROLE in `src/theme.rs`, never a colour at
  a render site. → [Rendering and keys](docs/DESIGN.md#7-rendering-and-keys)
- An overlay that acts on a session names its host, and its test must COUNT the chip.
  → [Rendering and keys](docs/DESIGN.md#7-rendering-and-keys)
- `install.sh` is the authority on versions. A test must override `App::repair_url` with a
  `file://` sentinel. → [Updates](docs/DESIGN.md#8-updates)
- Exit codes are the contract (0 done, 3 ask again, 1 retrying will not help, 2 usage), but each
  form has its own table and `--json` prints a document on any exit: read the document, not the
  code alone. → [`docs/INTERFACES.md`](docs/INTERFACES.md)

## Test Placement

- Put new tests in dedicated, behavior-named test files by default; do not grow production source
  files with large `#[cfg(test)]` modules.
- Follow the module's existing layout. When it has a test tree, mirror the source module there (for
  example, `src/tmux/dialog_keys.rs` -> `src/tmux/tests/dialog_keys.rs`) and register it in
  `tests/mod.rs`.
- For a module with several providers or concerns, use `tests/mod.rs` plus named files such as
  `tests/claude.rs` and `tests/codex.rs`, not a generic `tests.rs`.
- A small inline test module is acceptable only when that source module already uses that local
  convention and a separate test tree would add no useful structure.
- Keep real-process and real-terminal acceptance tests in `tests/integration/`.

Prefer focused modules, immutable transformations, explicit errors, and atomic file replacement. Do
not retain historical branches for removed modes or session families.

## Git

Do not commit or push unless asked. Work on a branch rather than directly on `main`. Never discard
unrelated user changes.

`main`'s ruleset requires VERIFIED SIGNATURES, so an unsigned commit makes a green PR unmergeable
with only "the base branch policy prohibits the merge" to go on. Signing needs the key registered
on GitHub a SECOND time, as a *signing* key — an authentication key of the same bytes does not
count, and the commit then reads `UNKNOWN_KEY`.

ASK GITHUB WHETHER A COMMIT IS SIGNED, NOT `%G?`:

```bash
gh api repos/<owner>/<repo>/commits/<sha> -q '.commit.verification | "\(.verified) \(.reason)"'
```

`git log --format='%h %G?'` is what this file used to recommend, and it is MISLEADING for ssh
signing: without `gpg.ssh.allowedSignersFile` it answers `N` (no signature) for a commit whose
object carries a valid `gpgsig`, and GitHub calls that same commit `verified=true reason=valid`.
`E` is likewise routine rather than a problem — every squash merge on `main` is signed by GitHub's
own GPG key, which no local ssh allowed-signers file can check. Measured on the devbox, where
chasing `N` cost an hour against a commit that was correctly signed the whole time.

AND A SHELL WRAPPER CAN SWALLOW THE SIGNATURE SILENTLY. Measured: through this machine's `rtk` git
proxy, `git commit -S` wrote an UNSIGNED commit, printed no error and exited 0. Call
`/usr/bin/git` directly for any commit that must be signed, and verify with the `gh api` line
above rather than trusting the exit code. An ssh key with a passphrase also needs an agent: this
host runs one at `/run/user/$(id -u)/ssh-agent.socket`, which is NOT exported into every shell, so
`SSH_AUTH_SOCK` may have to be set per command.

AFTER TAGGING A RELEASE, MERGE NOTHING TO `main` WHILE THE TAGGED COMMIT'S CI IS STILL RUNNING.
Once that run has CONCLUDED a later merge cannot disturb it, because the gate reads the check-runs
of that SHA and a new merge creates check-runs of its own. `release.yml` gates on CI's
`verify` check for the TAGGED commit, and `ci.yml` sets `cancel-in-progress` on a group keyed by
`github.ref` — which is ONE group for the whole branch on a push to main. So the next merge cancels
the tagged commit's CI run, the gate reads that cancellation as a non-success, and the release
refuses to publish with nothing wrong in the tree. v0.3.11 failed exactly this way: two docs-only
merges killed it, and the gate waited its full 1200s first. Recovery is to re-run the CI run for the
tagged SHA and then re-run the release workflow; no re-tag is needed, because the tag's tree was
never the problem. → `docs/decisions.md`, "a release tag's CI gate is cancelled by the next push to
main".

AND WHEN A RELEASE RUN FAILS, READ THE FAILING JOB RATHER THAN THE RUN. Two modes look alike in
`gh run list` and need different remedies. `build darwin/arm64 = cancelled` after exactly 15:00 with
NO step logs is GitHub never allocating a macOS runner, and a rerun is a lottery against capacity.
`release = failure` with an HTTP 5xx is GitHub's own API, and a rerun of that job alone is the whole
remedy — measured on v0.5.12, where all four builds passed and the upload answered 500, leaving NO
release object at all, so the rerun took the `create` path. Neither needs a re-tag.
→ `docs/review-backlog.md`, "build darwin/arm64 is not allocated a runner".

<!-- BACKLOG.MD GUIDELINES START -->
<!-- backlog.md-instructions-version: 2.0.0 -->
## Backlog.md

This project uses Backlog.md for tasks (plans, acceptance criteria, Q&A), drafts, milestones, docs and project decisions.

- `backlog agent-instructions` — Start here for Backlog work.
- `backlog <command> --help` — Commands and options (record changes via CLI only).
<!-- BACKLOG.MD GUIDELINES END -->
