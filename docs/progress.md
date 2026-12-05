# Engineering Journal

This is a JOURNAL, not a specification. It records what happened and when.

- **Newest entry first.** Append at the top, under this charter.
- **Append-only.** Never rewrite or delete an existing entry. If an entry turned out to be
  wrong, say so in a new entry and link back to it.
- **One entry per work session or landed change.**
- A decision's durable form lives in `docs/decisions.md`; the behavior it governs lives in
  `docs/SPEC.md`; how to develop and what to watch out for lives in `AGENTS.md`. This file
  holds only the history: what was done, why it was done then, and what was measured.

## Entry format

```markdown
## YYYY-MM-DD — short title

**What changed** — the files and the behavior.

**Why** — the problem that forced it, in one or two sentences.

**Evidence** — the commands run and their results. Record what was NOT run, and why.

**Follow-ups** — what is still open. Write "none" if nothing is.
```

---

## 2026-12-04 — Remote control proven against the real host; preview, host status, add-host

**What changed**
- Built this branch ON devbox (cargo 1.98.1) and installed it over the `install.sh` layout
  (`~/.local/libexec/agent-manager/{pmd,pmtui}`, replaced by `mv` so pmd's inode-watch
  self-refresh fires), keeping a backup at `agent-manager-backup-v0.2.6`.
- Remote PREVIEW: `RemoteFleet::preview` caches a `capture-pane` per remote pane, fetched on a
  background thread with an in-flight guard (`PREVIEW_TTL` 4s, 200 lines).
- Remote host TROUBLE is now rendered in the status bar. `HostSnapshot::trouble` had been
  computed since the feature's first commit and displayed nowhere.
- Add-host: `Settings → Remote hosts` opens a one-line field; `RemoteFleet::add` starts one more
  poll thread so a new host works WITHOUT a restart.
- `cargo-audit` and `cargo-llvm-cov` installed (they were the two gates unrunnable all session).

**Why** — the remote write path was unverified end to end: the release binary is macOS arm64 and
the dev-dsk is Linux x86_64, so no matching build existed there. Building on the host removed the
blocker. The preview and the host-status line were the two things that made remote rows feel
second-class; add-host removes the hand-edit.

**Evidence** — delegated rename landed on the REAL registry
(`montage` → `montage-remote-test`, confirmed by reading the far file), the full UI path worked
(`/` switcher selected the remote row, `R` renamed it, the far registry changed), and the tier
round-tripped on the host (`on autopilot` → `was already on autopilot` → `on standard`). All 10
sessions survived the binary swap and pmd re-execed in place (same PID). montage restored to
`display_name: None`, `autonomy: standard`. The remote preview renders devbox's live claude
transcript on the Mac. An unreachable host now shows `· ghostbox Could not resolve hostname…`.
`cargo audit`: no vulnerabilities, 2 allowed warnings (unsound `xattr`, yanked
`pin-project-lite`). Suites at baseline throughout: lib 1221/2, bin 1156/4, clippy 22.

Two defects found by testing on the real host: a value flag swallowed the next flag
(`--rename --json` stored the literal name `"--json"` on a live registry — now a `--`-prefixed
value is a usage error, while an empty name stays expressible), and reusing the rename overlay
verbatim made the host prompt read "Rename · a remote host / current: ssh target…", so the
one-line overlay was extracted with its own words. Also noted: `^u` does not clear a one-line
`Field` — it inserted a literal `u`. Pre-existing, not fixed.

**Follow-ups** — `restart`, `remove`, `fork` and the decision view for remote rows. These need a
`Driver`/`Pmd` or the spawn broker and are deliberately NOT half-landed, since `remove` purges
state and writes a cancel receipt. The integration suite has not run since the orphan fix.

## 2026-12-04 — `pmtui session`: remote lifecycle actions actually work

**What changed** — a third CLI surface (`src/bin/pmtui/session_cli.rs`) with `--pause --resume
--rename --tier --cadence`, a shared core (`src/bin/pmtui/session_ops.rs`) called by both the
dashboard key and the CLI, and `remote::host::session_argv` so the dashboard delegates over ssh.
`p`, `m`, `R` and the cadence now work on a remote row; `Registry::update` gained a typed
`UpdateError` so an exit code derives from a variant rather than from prose.

**Why** — those actions write `registry.json`/`config.json`/`control.json` on the host that owns
the session, and one pmtui owns a registry. Reaching across ssh to write them would put two
dashboards on one file, so the owning host's own pmtui performs the write under its own lease.
Refusing was a placeholder, not the design.

**Evidence** — verbs exercised against a scratch registry: pause/resume/rename/tier/cadence all
exit 0, the idempotent repeat reports `was already …` and still exits 0, an unknown id exits 1,
two verbs or a bad `--tier` exit 2. Version skew proven LIVE against the real dev-dsk (which runs
0.2.6 and predates the surface): pressing `p` on a remote row shows "devbox needs a pmtui update
(Settings → Host updates)". `cargo test --lib` 1221/2 and `--bin pmtui` 1155/4, both at the
pre-existing macOS baselines; clippy 22 = baseline.

Three defects found and fixed while building: `--tier` failed on a session with no `config.json`
(a fresh row — now created, while a corrupt one still refuses rather than resetting the dial);
a `--json` usage error was wrapped in `pmtui: … see --help` and so unparseable, which defeated
the whole point of the skew document; and an `invalidate()` added to force a re-poll made every
row from that host VANISH for five seconds, which breaks the keep-last-known rule — reverted.

**Follow-ups** — `restart`, `remove`, `fork` and the decision view need a `Driver`/`Pmd` or the
spawn broker and are staged, not half-moved. The remote preview is still unwired. The happy path
is UNVERIFIED end to end: the release binary is macOS arm64 and the dev-dsk is Linux x86_64, so
no matching build is installed there yet.

## 2026-12-04 — Routed the last four hand-rolled registry writes through the lease

**What changed** — `pause_session`, `resume_session`, `remove_project`
(`src/bin/pmtui/app/lifecycle.rs`) and `seed_registry_conversation_id`
(`src/bin/pmtui/app/enter.rs`) now mutate through `Registry::update` instead of
`Registry::load(..).unwrap_or_default()` + `reg.save(..)`.

**Why** — found while designing the `pmtui session` CLI surface: these four were the only
`unwrap_or_default` loads that also SAVED, so each was both a lost update (no write lease) and a
registry-blanking hazard (a corrupt file read as empty, then persisted — losing every OTHER
session rather than the one being acted on). `seed_registry_conversation_id`'s own doc claimed it
"reloads the registry from disk (so a concurrent edit isn't clobbered)", which the missing lease
made untrue. The remaining ~23 `unwrap_or_default` loads are read-only and were left alone.

Each keeps a decide-then-apply split: the refusals need the row's fields and must bail WITHOUT
writing, which `Registry::update`'s closure cannot do, so the decision reads unlocked and only
the mutation runs under the lease. `remove_project` drops the row inside the closure, so a row
another writer added meanwhile is not erased by a stale snapshot.

**Evidence** — `cargo test` 1219 pass / 2 fail and `cargo test --bin pmtui` 1137 pass / 4 fail,
both exactly the pre-existing macOS baselines. Pause's disable-before-kill ordering preserved.

**Follow-ups** — the `pmtui session` CLI verbs themselves are still unbuilt, so the six remote
lifecycle refusals still refuse.

## 2026-12-04 — Restructured the docs: AGENTS.md is development guidance again

**What changed** — `AGENTS.md` slimmed to how to develop this project plus the gotchas that bite
during development. The decision rationale it had accumulated — why a boundary is where it is, what
was measured, what was tried and reverted — moved to `docs/decisions.md`. This journal started.

**Why** — `AGENTS.md` is read before every change, so it has to be the shortest useful thing. It had
grown into a decision log: paragraphs of rationale for choices nobody was about to revisit, which
pushed the development instructions far down the file and made the whole thing expensive to read.
Three files, three jobs: `AGENTS.md` for developing, `docs/decisions.md` for why, this file for when.

**Evidence** — docs-only change. `cargo fmt --all -- --check` clean; no source touched, so no
behavior to test. The three-way split is itself the thing to check by reading, not by running.

**Follow-ups** — Keep the split honest: the next change that adds rationale to `AGENTS.md` should
land it in `docs/decisions.md` instead. Nothing enforces that mechanically.

---

## 2026-12-04 — Closed a lost-update race in `Registry::update`

**What changed** — `Registry::update` now holds a write lease
(`lease::registry_write_lock_path`) across its read-modify-write. A CONTENDED lock refuses the
update; an unlockable lock path proceeds unlocked.

**Why** — `update` read the registry, changed one row, and wrote the whole file back. Two
concurrent writers each wrote a file built from a snapshot taken before the other's write, so one
row's change was silently lost. With remote hosts and per-host polling there are now more writers,
not fewer.

**Evidence** — Measured before the fix: 12 concurrent row updates, 10 survived. After: 12 of 12.
Refusing on contention rather than proceeding is deliberate — proceeding unlocked is exactly the
data-loss path, and a refused update is retryable. Learned along the way that a non-blocking
`flock` with a fixed retry delay is UNFAIR: roughly one waiter won per round, so 12 writers blew a
200ms budget entirely. The retry schedule is now 100 attempts at 20ms.

**Follow-ups** — The unlockable-path fallback (proceed unlocked) is untested against a real
read-only directory; it is the "better than refusing to work at all" branch.

---

## 2026-12-04 — Settings → Host updates

**What changed** — One `Act` row in Settings that runs the published `install.sh --update
--if-newer -y` on each configured host over ssh, sequentially, on the real terminal.

**Why** — Multi-host support means multiple installs of pmtui, which drift. Updating each by hand
over ssh is the toil the row removes.

**Evidence** — Runs on the real terminal rather than capturing output, so a host's ssh prompt
(passphrase, host-key confirmation) reaches the human instead of hanging invisibly. Sequential for
the same reason: interleaved prompts from parallel ssh are unanswerable. `install.sh` stays the
single version authority — the row resolves no release itself, consistent with how the local
`Updates` row already works.

**Follow-ups** — No per-host result summary; the human reads the installer's own output as it goes.

---

## 2026-12-04 — Fixed a `SessionSummary` round-trip bug (pre-existing)

**What changed** — `next_action` in `src/view/summary.rs` had `skip_serializing_if` with no
matching `serde(default)`. Added the default.

**Why** — Whenever a session's hint was empty the field was omitted from the JSON, and the same
type then refused to deserialize its own output: `pmtui message --list --json` printed a document
it could not itself parse. This broke ANY deserializing consumer, not only the remote feature that
found it.

**Evidence** — Caught while building the remote listing path, which deserializes `SessionSummary`
from a remote `message --list --json`. Round-trip now holds with the field absent. Pre-existing bug,
not introduced by this session's work.

**Follow-ups** — Every other `skip_serializing_if` on a published type deserves the same audit;
only this one was checked.

---

## 2026-12-04 — Remote multi-host support

**What changed** — New `src/remote/`: `host.rs` (command lines and quoting), `fleet.rs` (polling),
`view.rs` (a remote listing to a dashboard row). Remote sessions appear as ordinary rows, grouped
by urgency like local ones, carrying an `@host` chip. `Enter` ssh-attaches. Lifecycle actions refuse
and NAME the host rather than acting on the wrong machine.

**Why** — Work runs on more than one machine, and a dashboard that shows only the local fleet makes
the human keep a second mental list.

**Evidence** — Verified live against a real dev-dsk from a Mac: all 10 remote sessions rendered.
Grouping and the `@host` chip read correctly in the sessions pane. Lifecycle refusals are the
conservative half on purpose — remote attach is read-and-attach only, so no remote state is written
by this change.

**Follow-ups** — Remote lifecycle actions (pause, restart, remove) are refused, not implemented.
Polling cadence is fixed, not adaptive to a slow host.

---

## 2026-12-04 — Fixed the macOS orphan-tmux-client bug

**What changed** — New `src/tmux/orphan_client.rs`. Client counting now counts only clients whose
spawning process is still alive. The fix is in the READ, so all 8 `has_clients` callers are
corrected at once — no reaper process, no detach side effect.

**Why** — `arm_parent_death` (`src/tmux/real.rs`) uses `PR_SET_PDEATHSIG`, which is Linux-only. On
darwin a SIGKILLed pmtui left its `tmux attach` child holding a client forever. Every `has_clients`
reader then saw a human who was gone: pmd deferred every tick and `s` refused, both silently. The
measured symptom was a live row parked 47 hours past its cadence.

**Why in the read** — a reaper is a second process with authority over clients, and a detach is a
side effect that can land on a human who IS there. A count that ignores dead spawners is neither.

**Evidence** — Measured three levels deep with the pty held outside the dying parent, on both
platforms. An ssh DROP closes the tty and releases the orphan on both, so only a crash with the
terminal still alive strands a client. On macOS the client persisted and `ps -o ppid=` read 1.
Integration failure set identical to HEAD: 13 failures on both sides, diffed.

**Follow-ups** — `arm_parent_death` is left as-is on Linux; the read-side fix makes it belt and
braces rather than the mechanism.

---

## 2026-12-04 — Investigated multi-host support

**What changed** — Nothing in the tree. This was the investigation that shaped the remote work.

**Why** — Before building anything, establish what the reconnect and monitor story actually is, and
whether a dashboard can be driven across hosts at all.

**Evidence** — Established that pmtui's reconnect/monitor story is plain ssh; herdr's own docs
recommend the same, so there is no custom transport to build or maintain. Verified a dashboard
renders correctly over ssh inside an outer tmux. Measured that tmux NESTS across different sockets
with no `$TMUX` unsetting needed — the nesting guard that would otherwise be required does not
exist because the sockets differ.

**Follow-ups** — None; this fed directly into the remote entry above.

---

## Test and tooling caveats recorded 2026-12-04

These apply to every entry above and are the honest state of verification on this machine.

- `cargo audit` could NOT run: `cargo-audit` is not installed here.
- `tests/coverage_test.sh` could NOT run: `cargo-llvm-cov` is not installed here.
- 2 lib test failures and 4 dashboard test failures are PRE-EXISTING on macOS, not caused by this
  session's work: `setsid` is absent on darwin; one test uses an invalid-UTF-8 filename that APFS
  rejects; and a flaky takeover-lock test was measured failing 2 of 6 runs at HEAD.
