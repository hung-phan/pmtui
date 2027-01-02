# Engineering Journal

This is a JOURNAL, not a specification. It records what happened and when.

- **Newest entry first.** Append at the top, under this charter.
- **Append-only.** Never rewrite or delete an existing entry. If an entry turned out to be
  wrong, say so in a new entry and link back to it.
- **One entry per work session or landed change.**
- A decision's durable form lives in `docs/decisions.md`; the behavior it governs lives in
  `docs/SPEC.md`; how to develop and what to watch out for lives in `AGENTS.md`. This file
  holds only the history: what was done, why it was done then, and what was measured.

## 2027-01-02 — v0.6.0 drops the legacy asset name

The human asked why a release carries both `agent-manager_*` and `pmtui_*` tarballs. The answer was
the rename's compatibility window, and the data said the window had closed: the legacy name's
download count sat at a flat 4 — one per platform, the shape of a crawler — on the eight releases
from v0.5.5 to v0.5.12, while every variable download was on the new name.

`release.yml` no longer copies the build tree to the old name. `install.sh` STILL asks for both,
because that is the other direction: a current script installing an OLD tag needs the only name that
tag carries, and `test_a_release_before_the_rename_is_found_under_the_old_asset_name` keeps it
honest.

A release now publishes five assets instead of nine.
→ `docs/decisions.md`, "the legacy asset name stops being published".

## 2027-01-02 — a host no longer exports `fresh` for a session that is working

Reported from the human's laptop and located by their own second observation: *"when i run pmtui
remotely it shows correct. when i view from mac, it display idle"*. Both machines were on v0.5.12, so
the stale binary I first blamed was not it.

This repository's own session, mid-turn, exported `state: "fresh"` beside `working: true`. A
receiving dashboard draws its glyph from one field and its word from the other, so the row reported a
turn and no turn at once.

The cause was mine and recent: widening the dashboard's correction to cover `Fresh` was the right
change, and reverting `message_cli.rs` wholesale to clear a separate regression took the widening
with it. The listing's gate now fires on `Fresh` too, and keeps its own `Some(true)` pane test —
`None` means the opposite on that surface.

Two tests, both mutation-checked: one fails when the gate narrows again, the other when it adopts
the dashboard's reading, which is the regression `pmtui-codex` measured.
→ `docs/decisions.md`, "a host exports one answer about a session, not two".

## 2027-01-02 — v0.5.12, and a release that failed on GitHub's API

Published with nine assets after ONE rerun of the `release` job. Carries #330: an undriven row's
state word now reads the pane its glyph reads, and a supervisor park no longer outlives the drive
that made it.

THE FAILURE WAS NOT THE ALLOCATOR THIS TIME. All four builds succeeded, `darwin/arm64` included, and
`release` failed on `HTTP 500` from the assets upload. The release object was GONE afterwards — 404
by its own id — so the rerun took the `create` path and published cleanly. No re-tag and no CI
re-run were needed, because the gate had already passed.

Recorded in `docs/review-backlog.md` beside the allocator row, with the signature that tells the two
apart: `build darwin/arm64 = cancelled, steps=0` is the allocator, `release = failure` with an HTTP
5xx is the API.

## 2027-01-02 — the state word reads the pane its glyph reads

Two reports from the human on v0.5.11: a session taken off Autopilot still read `monitoring`, and a
working session read `idle` beside a CORRECT glyph. One cause — `status_category` buckets an undriven
row on the pane and the word came from the frozen ledger.

`refresh`'s override now uses the same reading the glyph does, where `None` means "live, not yet
confirmed idle". `view::agent_loop` reconciles a ledger park against the agent's marker: absent means
stale, `monitoring` survives, `working` does not, and an UNREADABLE marker keeps the posture.

A FIRST ATTEMPT WAS REVERTED, not patched. `pmtui-codex` measured three regressions in it against
private-tmux probes: it shared one pane predicate with the session listing, where `None` means the
opposite and a quiet row with an open Publish stop crossed as `working, needs_you: false`; it read
`!session_live` as death, which `AGENTS.md` forbids; and it demoted on any `parse_report` error,
including malformed JSON. Three copies of a rule turned out not to be one rule.

A FOURTH error came back in the fix for the third: `Path::exists()` is `false` for any metadata
error, so a self-referential marker read as absent. Absence now needs `symlink_metadata` and
`NotFound`. The same mistake twice in one change, once for a read and once for a stat.

Ten tests, every half mutation-checked. Verified on the real fleet: the two rows with no marker moved
to `idle`, and the two whose markers say monitoring kept it.

`pmtui-codex` also filed a standalone report, now in `docs/review-backlog.md`: a live permission
dialog hides an open Publish stop from the header and the Task board. It predates this change and
survives it, so it is not folded in.
→ `docs/decisions.md`, "the word follows the pane the glyph follows".

## 2027-01-02 — v0.5.11

Published with nine assets, and `darwin/arm64` allocated on its FIRST attempt in about five minutes —
no rerun, unlike v0.5.10 the day before. Five releases now, four of them first-try.

Carries the working-session fix (#327), `idle` on screen with `fresh` on the wire (#326), the README's
why-and-limits and the Scheduler in the demo GIF (#325), and the Scheduler form's Agent and Model
rows (#322).

## 2027-01-02 — a working Standard session no longer reads idle

The human, straight after choosing the word: *"i feel fresh is currently show the working session
too"*. Right, and a spec violation rather than a gap — `docs/SPEC.md` already said a working terminal
sets the state the dashboard shows on a row the supervisor does not drive.

`refresh`'s override fired only when the recorded posture NEEDED ATTENTION, so it fixed a stale
`needs you` and missed a stale `fresh`. On an undriven row nothing advances the ledger, so the two
are equally frozen. The condition is now the pure `live_work_outranks_the_record` and includes
`Fresh`.

Measured against a control on a real dashboard, with one Standard row and a pane printing every
100ms: the old gate drew `idle` with an `○` glyph, the new one draws `working` with `●`. The glyph
was wrong too — `status_category` reads the posture — so a working session sorted as idle.

Four tests on the predicate, one mutation-checked.
→ `docs/decisions.md`, "a frozen Fresh is as stale as a frozen needs you".

## 2027-01-02 — the quiet state reads idle instead of fresh

The human asked what `fresh` meant, said the session it was on was not fresh, and then chose: *"idle
make sense btw, i don't know what fresh mean"*.

The drawn word is now `idle`, through a new `display::posture_word` in front of the one render-path
caller of `Posture::label`. The wire word is still `fresh`: `SessionSummary::state` is untouched, so
`--json`, a remote listing and `Posture::from_label` keep the spelling every shipped build parses. An
older dashboard reading a newer host would otherwise fall back to `UNKNOWN_POSTURE`, which is
`Running`, and draw a quiet far row as busy.

The session listing's human line goes through the same mapper, so the two human surfaces cannot
drift. Four tests, two of them mutation-checked; removing the mapper's arm kills both of the
dashboard's and the listing's.

`docs/SPEC.md` now states the two spellings in MUST form, `docs/GUIDE.md` explains which surface uses
which, and the `pmtui-message` skill tells an agent that `idle` and `fresh` are one state and to
branch on `needs_you`.
→ `docs/decisions.md`, "fresh draws as idle, and travels as fresh".

## 2027-01-02 — the README shows the Scheduler, says why pmtui, and says what it is not

Asked for by the human: the demo GIF predated the Scheduler, and the README never said how pmtui
differs from anything else.

**The animation** is eight real frames from the UI gallery, which gained a Scheduler visit and two
frames of its own (the list, and the create form with the Agent row stepped off `(default)`). The
gallery now seeds six scheduled tasks, two of them naming an engine and one off.
`scripts/demo-gif.py` joins the frames with Pillow: 1200x699, 25 s, 476 KB, against 748 KB for the
hand-made one it replaces. The next agent can re-make it in two commands.

**Why pmtui** names the three jobs it combines — a session dashboard, delegation to a crew of agents
(what Firstmate does) and unattended work that still asks a person — then spends its length on the
two that are ours: Autopilot asking a decider before it asks you, and sessions reaching each other as
peers through the same pane gate `s` uses.

**What to expect, and what not to** is the honest half, and the human asked for it by name: access
that is ssh's and per machine, tmux only, two engines on your own subscription, a decider that is
advice rather than a safety net, Autopilot costing money while you sleep, a far reply that expires in
an hour unless your dashboard is open, one `pmd` per machine, and a far host's child job that is
visible but not integrable. It links the review backlog rather than summarising it.

THE HUMAN CORRECTED TWO OF THESE ON REVIEW, and both were my framing rather than a fact about the
product. It is NOT beta, so the claim went and the status badge with it — a badge saying beta beside
a text that does not is worse than either. And "no teams, no accounts, no shared state" read as a gap
when it is the mechanism: two people share a fleet by naming each other's hosts in `pmtui.json`,
which is less work than any account system, so it moved up into the why. What stayed in the limits is
the real edge of it — access is ssh's and per machine, with no per-session permission and no record
of who answered what from where.

**`docs/GUIDE.md` now explains the state words**, all twelve of them, because it listed six and the
human hit the gap: they read `fresh` on a session that was not new. `fresh` means the harness has
nothing in flight — no turn, no nap, no open decision — and a Standard session reads it for as long
as you own it, because pmd skips an undriven row's whole tick.
→ `docs/decisions.md`, "the README animation is built from the gallery's own frames".

## 2027-01-01 — v0.5.10, and a release the allocator cancelled

Published with nine assets. Carries the Scheduler form's Agent and Model rows (#322), the age column
reading the terminal rather than only the ledger (#321), the `schedule --agent/--model` flags (#319)
and the three skill instructions a security audit corrected (#318).

The first release run concluded FAILURE on `build darwin/arm64`, which ran exactly 15:00 and was
cancelled with no step logs — the already-documented allocator class, not the tree, and not the
cancel-by-ref hazard either: every gate on the tagged commit had passed. One rerun of the failed
jobs allocated a runner and built in under two minutes. No re-tag was needed.
→ `docs/review-backlog.md`, "build darwin/arm64 is not allocated a runner", where the 15:00 /
`steps=0` signature and the owner's "leave it as it is" both already live.

## 2027-01-01 — the Scheduler form gets its Agent and Model rows

Two stepped rows under Task, and the four documents that said the view had no field for either now
say what it does. `(default)` is a value rather than a blank, because a request with no engine takes
the spawn path's fallback; the Model row cannot move until an engine is named, since a catalog is
per-engine.

A delegated edit refuses to put either back to `(default)`, naming the limit: `--edit` reads an
absent flag as "leave it alone", so there is no command that clears one, and sending nothing would
report a save that did not happen.

Ten unit tests, three of which die when the create arm writes `None` again, plus a real dashboard
on a scratch socket: the rows drew from the live model catalog and the saved file carried both keys.
→ `docs/decisions.md`, "the Scheduler form names the engine and the model".

## 2027-01-01 — the age column had no answer for a session pmd never drove

Reported from the human's own dashboard. The column was right wherever it had data — every
week-value matched the real `updated_at` — and drew `—` for six rows, each of which had a session
directory and no `state.json`. Two of the six were enabled with live terminals. The age came from
the ledger alone, and only pmd writes that.

It is now the newer of the terminal's own `#{session_activity}` and the ledger, asked once per
refresh rather than per row. The comment above the cell had described this design all along and
named an `observed_at` fallback that never existed.
→ `docs/decisions.md`, "a row's age comes from the pane, and the ledger is the fallback".

## 2027-01-01 — a scheduled task can name its engine and model

Asked for by the human. The gap was two lines wide: `SpawnArgs` has always carried `agent` and
`model`, and `pmtui spawn` has always exposed the flags, but `scheduler::fire` built its request
with neither. `schedule --create` and `--edit` now take `--agent` and `--model`, parsed by spawn's
own function so the two surfaces cannot drift.

The serde attributes had to go on `Wire`, not on `ScheduleEntry`: the struct routes through
`#[serde(from/into)]`, so a field attribute on it is inert, and the naive version would have written
`"agent": null` into every schedules file. A subagent implementing this found that and said so.
The Scheduler view still has no field for either, and four documents say so.
→ `docs/decisions.md`, "a scheduled task names its engine, through the flags a spawned job already
has".

## 2027-01-01 — a skills audit found three wrong instructions

`pmtui-coordinator` and `pmtui-worker` read CRITICAL on skills.sh, from one rule the audit itself
scores at medium. We dispute it on both, and the coordinator half is backwards: the instruction it
calls concealment exists because a reason would be invented, measured in December. The worker now
says whose choice Autopilot is, which is what its text was actually missing.

Reviewing the skills against the code found three instructions wrong on their own terms: the
coordinator classified a stop by who asked rather than by what the answer would authorize, it said a
queued request is absent from `--status` when the product emits `unclaimed`, and `pmtui-spawn` told a
worker to conclude from two polls that no dashboard is running.
→ `docs/decisions.md`, "a security audit found three wrong instructions, and one finding we dispute".

## 2027-01-01 — forget reported a drop it had not made

Found by `pmtui-codex` reading the MERGED code, a review round that usually does not happen. The
`retain` that drops the row returns `()`, so `forget` answered `Ok` whatever it did, and a guarded
forget whose row changed identity between the guard and the write reported "forgotten" about a row
still listed. It now counts inside the closure and refuses as `Stale`. `--expect-instance` also
needs a HELD lock now: an unguarded forget accepts an unlocked lease on purpose, but a guard cannot
promise a row held still while another writer is unrestrained.
→ `docs/decisions.md`, "a row is forgotten without a claim about its child".

## 2027-01-01 — the multi-choice dialog flake was the fixture's one-second cadence

The oldest real-tmux flake now has a mechanism. Several copies of the test at once reproduce it, and
a trace showed pmd reading the answered dialog again one second later, half redrawn. Load and macOS
were both suspects because both make the redraw slower. The fix is the test's cadence.

A first version changed the product, and its own unit test showed that the product does not read the
pane that soon. One other failure is NOT explained: once, under load,
`supervisor_answers_from_the_goal_over_real_tmux` found only the shortened form of the decider's
reason in what the worker received. It then passed 24 of 24.
→ `docs/decisions.md`, "the dialog test runs at a cadence the product sets".
## 2027-01-01 — a row whose server died can now be dropped, and it claims nothing

A user hit this on their own fleet on 2026-12-31: a row recorded a tmux server that had died, its
socket was answered by a later process, and every removal route refused for ever. `session --forget
--yes` drops the row and the registry entry while making no claim about the child — no kill, no
receipt, no prune, no purge — and names what it kept. All three dead-end refusals now point at it,
since a capability nobody is told about closes nothing.

Deliberately NOT a relaxed `--remove`: widening `--launched-on` to a silent socket would make the
destructive path reachable on the strength of silence, which is what two reverted fixes already did
wrong. Its own test caught a parse arm that did not advance the argument index.

The Mac session's review then found that it was a DELAYED KILL: `sweep_orphan_loops` ends every
`pm-*` session with no row, so a forgotten live pane died at the next pmd start — measured with real
panes, against a control. It now refuses while a session of THAT NAME is present on the socket the
sweep would run against — the sweep's own condition, reached only after a first gate on
`reach_for_removal` let every unplaceable endpoint through, including the very row whose `--remove`
refusal recommends this verb. A dead or silent server still passes. The same review found the
instance guard comparing the launch's request id instead of the row's `instance_id`, and three
messages that had lost their line continuations.
→ `docs/decisions.md`, "a row is forgotten without a claim about its child".
## 2027-01-01 — the decider never started on a Mac without coreutils

Found while collecting the macOS runs that a backlog row asked for. Two real-tmux supervisor tests
failed every time, because that PATH had no `timeout`, and the consult named it as its program. A
stock Mac has none either. The consult now uses `timeout` where it exists and starts the engine
directly where it does not.
→ `docs/decisions.md`, "a consult starts on a machine with no `timeout`".

## 2027-01-01 — an alias to the registry was a second broker, and a second request directory

A confirmed review-backlog row, and the Mac session's review of the fix found two more things than
the row did. `Registry::load` follows a file symlink and every registry-derived path is a suffix or
a hash of the registry's path, so two processes naming one registry through different spellings took
different broker leases and both brokered, each watching its own `<registry>.scheduler`. Worse, a
SAVE through an alias replaced the link with a regular file, splitting one fleet into two registries
that then diverged in silence — on every build before this one.

`lease::canonical_registry` now resolves inside the derivation, for the sibling paths, the write
lock and the save. The HASHED names keep the literal spelling on purpose: resolving one renames it,
so a new build would not see the singleton a running old pmd holds, measured on macOS and true on
this devbox too. Two doc comments that claimed this already held are corrected, and one paragraph of
the decision entry that claimed there was no upgrade window is corrected with the measurement that
refuted it. Every new test fails with its own fix neutralised.
→ `docs/decisions.md`, "a derived path is only as unique as the spelling it came from".
## 2026-12-31 — two Scheduler tests failed on macOS because of the machine, not the product
## 2027-01-01 — a drain test asked for something the product never promised

`a_drain_keeps_running_until_the_request_it_found_is_answered` asserted that `draining: ` was on the
status at a fixed twelfth frame. A completed launch writes its own line between refreshes and the
newest true statement wins, which is correct, so on macOS the test found the launch line instead —
2 of 3 runs, never on this devbox. It now writes that macOS line into the status directly and
asserts a later refresh replaces it, with the frame count read off `REFRESH_MS` and
`READINESS_GAP_MS` rather than guessed. Deleting the status write makes it fail, which is the half
the backlog row existed to protect. The Mac session closed the hunt at 0 failures in 10 full runs.
→ `docs/decisions.md`, "a drain does not own the status slot".

## 2027-01-01 — pmd logs a standing scheduler fault once, not twice a second

Found while running a real 0.5.2 pmd on a schedules file that holds a non-daily rule. It could not
read the list, fired nothing, and repeated the same line on every 500ms sweep. `7f9bc4b` did the same
on a malformed file: 39 lines in 20 seconds. pmd now skips a problem that the previous sweep already
reported, and reports it again if it clears and returns.
→ `docs/decisions.md`, "a standing scheduler fault is logged once".
## 2027-01-01 — two Scheduler tests failed on macOS because of the machine, not the product

Run on macOS against `7f9bc4b`. Of the three tests the backlog row names, two pass. The ghost test
still failed: it read 60 characters of the Folder row, and a macOS temp folder needs 62. The frame
shows `/alpha/` drawn in full. It now reads to the cell's border.

`a_distant_occurrence_keeps_the_next_column_inside_its_budget` failed too. It expected UTC `00:00`
where the frame draws the viewer's zone, and it wanted the temp folder drawn whole at 80 columns.
It now sets the zone and uses `/far/work`. Both pass under Los Angeles, UTC and Kolkata time.

Also seen working on macOS for the first time: a real pmd fired a cron rule with date fields, and the
LAST column read `done`.

## 2027-01-01 — the LAST column's own test read the whole screen, like the one I had just fixed

Found while merging main into the macOS branch. #304's
`the_last_column_says_what_each_task_last_did_and_nothing_for_one_that_never_ran` asserted on
`screen.lines().find(...)` — and `screen_text` joins every cell with NO newline, so `lines()` yields
the whole screen and the em-dash check was satisfied by an em dash belonging to any other cell. The
same mistake I had diagnosed in the ghost test hours earlier, shipped in the very next PR.

It now reads the buffer row by row and adds the assertion that actually distinguishes: the
never-run row must not contain the other task's outcome. Stated honestly — the mutation I ran
(blank the cell) fails the OLD version too, so the strengthening is by construction rather than
demonstrated by a mutation only the new one catches.

The union driver earned itself on the same merge: both journals merged silently and only the real
code conflict in `schedule.rs` needed a human.
→ `docs/decisions.md`, "a completion nobody can see is not a completion".

## 2027-01-01 — the dial test trusted a sort order it does not set

`row_order`'s tiebreak below host, needs-you and enabled is `Reverse(last_activity)` — newest active
first — and the label only breaks a tie below that. So the dial test's comment, which claimed
`a-loop` "sorts FIRST at every posture rank", was false, and the one CI failure where `m` landed on
`z-ctl` (2s) instead of `a-loop` (19s) was the product behaving correctly.

`pmtui_fixture::select_row` now puts the selection on a named row by walking from the top and
reading the PREVIEW TITLE — the only on-screen statement of the selection that does not depend on
where the `▸` is drawn. Verified both ways on real tmux: passes at 73.9s with `"a-loop"`, and fails
with "`m` should turn autopilot ON for a-loop" when the same call is pointed at `"z-ctl"`. A passing
run alone would not have shown the helper was load-bearing.

## 2027-01-01 — the journals now merge by union, because four hand resolutions was three too many

Both journals are newest-first, so every PR that adds an entry collides with every other one that
did: four resolutions in one day, all mechanically identical, and one of them emptied both files.
Both charters forbid rewriting a landed entry, so the only thing either side can have done is
insert — which is what git's `union` driver is for.

Proved in a scratch repository reproducing the real collision: union keeps both entries in order
where the default driver conflicts. It does drop the blank line before an incoming heading, so one
seam needs tidying after such a merge; that is the whole cost.
→ `docs/decisions.md`, "an append-only journal has no merge conflict to settle".

## 2027-01-01 — a macOS test row that was half a product defect

The row said two Scheduler tests fail on every macOS run and called both test bugs. One was:
`resolve_folder` canonicalizes every folder it stores, so comparing against a bare `dir.path()` is
wrong on a platform whose temp root is a symlink. Fixed by canonicalizing the expectation.

The other was the only thing reporting a real defect. Reproduced on Linux by nesting the folder
under the macOS shape: the Folder row ends `…/al…` and the completion ghost is absent entirely,
because `caret_view` fills whatever width it is given and the ghost was offered only what was left.
On any deep path that is nothing.

Both prescribed fixes are refuted. "Widen the frame" cannot work — the overlay is a fixed 72
columns. And my own first fix passed locally only because a short Linux temp path leaves room.

Worse, my first version of the TEST passed with the fix reverted, because `screen_text` joins every
cell with no newline: the whole screen is one line, so the candidate list satisfied an assertion
meant for the Folder row. It now reads the buffer row by row. That is also why the original test
used a 60-character window — without newlines it is the only way to bound a row.

I also emptied both journals during this change, with `open(p,'w')` inside a comprehension reading
the same path: the write truncates before the read. Caught by `wc -l`, reset to the commit before
it rather than patched on top, and redone as read-then-write. Nothing was pushed.
→ `docs/decisions.md`, "a completion nobody can see is not a completion".

## 2027-01-01 — a LAST column, so the tab can say whether a task has ever worked

Answers the limit the entry below states. That change reads a finished far job's transcript, and a
job that SUCCEEDS retires — deleting its row and its `job.log` — so for a nightly task that works
there was nothing to read on any machine. The tab could say when a task runs NEXT and never whether
it had ever run.

The receipt outlives the row. `scheduler::last_run` finds it BY NAME: `occurrence_id_for` derives
the request id from `(entry id, occurrence)`, the same derivation the supervisor publishes under,
and `fired_at` records the occurrence each entry last spent. One file read per task. Scanning and
matching `session.spawned_by` was the alternative and is rejected — `session` is `None` until a
child launches, so it cannot attribute a run that failed BEFORE launching, which is the one a human
most wants to see.

It travels in a parallel `last_runs` map on `schedule --list`, never as a field on `ScheduleEntry`:
that struct is the on-disk shape and `--edit --expect` compares it verbatim, so an added field
would refuse every optimistic edit against an older host. The remote half came free, because the
dashboard already pulls each far host's listing — no new verb and no new round trip.

A far summary is another machine's agent text in a column on this terminal, so it is clamped and
stripped like the job transcript, and a run whose entry the answer did not carry is dropped so the
map cannot outgrow the list.

The tests go through the real read path rather than a seam, so they prove the receipt is FOUND and
not merely that a column can draw a struct handed to it.
→ `docs/decisions.md`, "a scheduled task's last run is read from the receipt it left".
## 2027-01-01 — the chip sweep was flaky, and my first fix for it was not a fix

I shipped the all-themes chip test in #301 with "race-proof" in its own doc comment. It is not.
`apply` is process-wide and the two all-themes sweeps run in parallel, so any SEQUENCE of global
reads can straddle the other's switch.

First fix split the pure rule out and read the backgrounds into locals. Still wrong: the HUES are
global reads too, a moment later, so the comparison mixed one theme's hue with another's background.
Caught with logs kept this time — `catppuccin-frappe` computing "clears" from 1.59:1 and 1.15:1,
3 failures in 25 runs.

Real fix: the sweep reads nothing through the global. Each theme is loaded and its colours taken off
the instance. 0 failures in 25 runs by the same protocol. It also stops the sweep perturbing every
other test that reads a colour, which it had been doing all along.

I deleted the first batch of logs mid-hunt and lost the one failure they held — the exact mistake
the version-probe backlog row exists to warn about, made while fixing something else.
→ `docs/decisions.md`, "a theme sweep must read nothing through the global it is sweeping".

## 2027-01-01 — a finished far job's transcript, fetched on focus

"when i view the schedule output, i cannot see anything if i am not in the host."

The find that shaped the whole change: it is NOT remote-only. Locally a finished job shows
everything, because the wrapper tees its stream to `job.log`, which outlives the pane. Remotely
there is no `job.log` — the far branch captures the far tmux PANE, and a job's pane dies with the
job. So the panel said "the job is over — its result is on its parent's receipt" and drew nothing:
a file on another machine, named as the parent of a scheduled job that by spec HAS no parent.

`pmtui session --job-log` is a new read verb in `--audit`'s mould, with the inverse gate — job rows
only, where every other verb refuses them. The far side renders, so nothing here parses another
machine's JSON, and its default depth is the local preview's own constant rather than a second
`600`. `RemoteFleet::job_log` fetches in the background keyed `(ssh, id)`, with no TTL on success
because a finished job never writes again, and is asked ONLY from a focused preview whose far pane
is gone — one round trip per finished job somebody looks at.

A tab in the answer becomes a space, not nothing: dropping it drew `red\tgap` as `redgap`, which
misreports the agent's output rather than sanitising it. Found by a wrong expected value in my own
test, which is the only reason I looked.

LIMIT: a job that succeeds RETIRES and deletes its own `job.log`, so a successful far run has no
transcript on any machine. Parity with the host holds for the outcomes the host keeps. The user
asked for a last-run column off the receipt to cover the rest; that is next.

The CLI half was built by a subagent in a worktree and its claims checked here: the gate, the clamp,
the `"command": "session"` discriminator on every exit, and the rendering test re-read rather than
trusted. One reported "limit" was not real — the preview constant it said it could not import was
already re-exported, so the duplicate `600` is now the constant itself.
→ `docs/decisions.md`, "a far job's transcript is fetched when a human looks at it".
## 2027-01-01 — highlights for the state and the host, measured per theme

Follow-up on the entry below, same day: "Also label the host correctly. I prefer highlights for
ON/OFF and host." I had just argued that no hue can carry this cell, on figures measured for text.
A chip is not text — its field is measured against the page and the selection band — and on the
reporter's own theme a hue chip is plainly legible, which is why `pmd DOWN` reads fine for them.
"No hue works" was true of the WORST theme, and the product had been applying the worst theme's
answer to all 39.

`theme::chip_field(hue)` is now the second measured role, beside `selection_bg`: a field when the
hue clears 3:1 against BOTH the page and the band, `None` otherwise, where the caller falls back to
the ink-and-weight label. `live` and `accent.secondary` field one on 30 themes of 39, `brand` 29,
`muted` 12, `dim` 3 — `dim` bottoming at 1.00:1 on `nord`, so `off` is never a chip. Failures are
almost all light themes.

The `HOST` label needed no design work: it was always emitted, in `text_dim()`, so it was not
visible to read.

Two things cost a rewrite. A chip's field must HUG its label with the column padded around it —
padding inside the span stretched `here` to `@devbox`'s width. And a count tallied across themes is
racy, because `apply` sets a global and the suite runs in parallel: measured 30 for `brand` under
the full suite, 29 filtered. The counts are prose; the per-theme assertion is race-proof because
both its sides read the same global at once.
→ `docs/decisions.md`, "a chip is measured per theme, or it is not a chip".

## 2027-01-01 — the scheduler's columns were unreadable, and the state cell was not a label

Second report on the same view, with captures this time: the list on and the list off, plus "i
don't see any highlight or label" and "it is extremely hard to see". Both of yesterday's entries on
this view fixed the STATE cell and never looked at the columns around it.

The header and a disabled row's NEXT/WHEN were `attention::text_dim()` — the palette's quietest
token with `Modifier::DIM` on top. On the reporter's terminal neither was visible. `overlay_dim()`
already exists because the identical stacking measures 1.0:1 on a raised surface; nobody had
noticed the page has the same problem.

Three fixes, none of them a hue: `column_head()` (ink + `BOLD`) for the header, `text_quiet()`
(ink + `DIM`) for a column that recedes but must still be read, and `state_label()` — `● on` /
`○ off` — so the state has a shape. My own first plan was to hue the cells, and yesterday's entry
had already measured `live` at 1.42:1 and `muted` at 1.44:1 worst case against the ink's 3.64. That
is twice the obvious fix for this view has been a colour the palette cannot carry.

Verified from `tmux capture-pane -e`: the header is now `ESC[1m`+`#cdd6f4` where it was `#7f849c`
+`ESC[2m`; columns hold at 140/86/85/78/70 after the state cell grew 3→5. New test reads the
buffer's cells and fails on the reverted style.
→ `docs/decisions.md`, "a column a reader cannot find is not a column".

## 2026-12-31 — codex ran the three acceptance states I had just filed, and found a defect doing it

I closed #298 having written a backlog row for three states nobody had run: a replacement at
`Claimed`, at `Staged`, and a failed exec with work in flight. `pmtui-codex` ran all three on the
merged commit within the hour, using a private COPY of the broker under the existing
`scheduler_server` fixture — so the test runner never had to replace itself, which is the obstacle I
had treated as the reason it needed a whole new integration profile. Four scenarios, 8.13s.

All three hold. `Claimed` and `Staged` each gave the same pid, a new inode, exactly one engine
invocation, `Done`, zero rows. A non-executable replacement at `Ready` left the OLD broker holding
the lease and harvesting `Done` with one launch. Under contention it exited `Contended` with one
launch, and a successor harvested `Done` with still one launch.

And it found a real defect in the thing I had just shipped: **18 failed exec attempts and 36 log
lines in one failed-exec drain** (I first reported that as "inside one 8s drain" — the 8.13s was the
whole four-case run). `refresh_or_log` returns only on failure and writes two lines per attempt,
and I had put it on the frame cadence — so a replacement that would not exec buries `pmd.log`, which
for a pmd-launched broker is the file a person reads when something is wrong. Asking `replaced`
first separates "nothing changed" (ONE metadata lookup, every frame — `build` caches the baseline,
which is why the "two stats" I kept writing was wrong) from "the exec failed" (back off 60s).
The same inode is still retried, because a missing exec bit someone fixes has to be picked up.

Two things I took from this beyond the fix. The private-copy trick means the cheap in-process halves
were always available — `a_successor_at_claimed_launches_once` and its `Staged` twin exist now, and
writing them took minutes, so "a test binary cannot replace itself" was true but was not the whole
answer. And `next_refresh_attempt_after` is extracted purely so the backoff decision is reachable at
all, which is the same shape as the `unlinked_image` split earlier today: where a function's real arm
needs the process replaced, the DECISION has to be somewhere a test can stand.


THE FIX NEEDED A SECOND ATTEMPT, and codex caught that too. I made the UNCHANGED check wait
`REFRESH_MS`, writing that it "keeps the frame cadence" — it does not; phases advance at
`READINESS_GAP_MS`, five times faster. Replacing the executable while `Claimed` and polling
`/proc/PID/exe`, codex saw `Staged` at +120ms and `Launching` at +440ms both on the OLD inode, with
the new image at +631ms: the exact stale-code staging the frame-top check exists to prevent,
reintroduced by the delay meant to quieten the log. Worse, my own test had pinned that 500ms as the
contract. The delay now applies only to a failure.

That is the second time today a test of mine encoded the defect rather than the requirement — the
first was the retry that a `break` mutation left green.

→ `docs/decisions.md`, "a draining broker becomes the new build at a frame boundary".

## 2026-12-31 — a draining broker picks up a new build itself, so installing IS the trigger

The human asked whether `install.sh` could install AND trigger a refresh of a running broker. The
answer turned out to be that the installer needs no new mechanism: the broker needs to WATCH, the
way pmd already does, and then replacing the binary is the trigger.

I nearly did not build it. `broker_loop.rs` carried "a broker must not self-exec and drop its
lease", and after five refuted guesses today I was not going to override a stated rule on my own
reading. I asked `pmtui-codex` which of three designs was sound instead — and it found that the
comment had no decision entry, and that the entry it leaned on rejects a holder EXITING MID-PHASE,
which is a different act from exec'ing at a boundary. Then it measured the real thing: a `--drain`
with one waiting scheduled job, binary atomically replaced at `Ready`, kept its pid, mapped the new
inode, ran the job's argv exactly once, wrote `Done`, and exited normally.

It also corrected where I would have put the call. I had said "after the refresh, where the handover
already happens"; that is LATER than necessary and leaves a whole pass of old-code work in front of
it, including staging that can turn a schema read error into a final refusal. The top of the frame
is already between synchronous operations, so the check goes there — earliest safe point, not latest.

Draining only: a broker without `--drain` is a human's own process that keeps its lease on purpose.

`install.sh` now also names a long-running holder after an upgrade, and says MANUAL HANDOVER rather
than "refreshed" — because a drain already running from an older build has no check to run and is
unreachable by anything short of stopping it. Killing it from the installer stays refused: a claim
precedes every side effect, so an exit between a claim and its launch loses that run, and an
installer cannot know it is between frames.

Codex's shell-flock alternative was rejected with reasons I would not have found: no registry
selector, so it could make successive NEW drains stand down for a waiter that never takes the role;
no reach to a pre-waiter-protocol drain; and `flock(1)` is util-linux, which macOS does not ship.

→ `docs/decisions.md`, "a draining broker becomes the new build at a frame boundary".

## 2026-12-31 — the broker handover's request is a held lock now, not a file describing one

`pmtui-codex` then reviewed #296 and confirmed the thing I had flagged as "reasoned, not measured",
which is the category it has now caught me in four times: the CLI skipped the ENTIRE wait if its
join lost the race with a holder's own probe, and said it had waited. Exit 3 in 2ms against a real
drain on a `Ready` job, no request registered, the same 2ms and the same message when the waiters
path was a directory, and a 429ms exit-0 positive control for contrast. 5,254 of 100,000 real joins
answered `None` under continuous probing. Fixed: the join retries inside the same deadline, the
broker lock is re-tried each pass because it may have come free, and an I/O fault reports its own
cause instead of impersonating a wait. Two doc comments claiming "every caller is already retrying"
were the false premise and are corrected.

It also found one MORE flake of exactly the kind I had just fixed elsewhere: the dashboard test
asserted the external lock was free right after the guard dropped, and the `wait_until_free` above
it covers the BROKER inode, not the WAITERS inode. A controlled fork held that fd open. Now the
test asserts the dashboard's own field first and waits on the right inode before the external probe.

And it ran both mixed pairings against the exact base: old drain with new CLI and new drain with old
CLI both exit 3 with the row retained. Nothing corrupts, but a removal cannot cross the boundary, so
an upgrade needs the running holder restarted — documented.

My first attempt at testing the retry was WORTH NOTHING: a permanently held waiters file produces
the same refusal whether the loop retries or breaks, so a mutation replacing the retry with a
`break` left it green. The real test frees the file mid-attempt.

The follow-up I deliberately kept out of #295, landed on its own.

Every waiter for the spawn-broker lease now holds a SHARED `flock` on a per-registry
`.spawn-broker.waiters` file for exactly as long as it waits, and the holder probes with a
non-blocking EXCLUSIVE attempt, which fails precisely while any waiter lives. `lease::is_held` was
already that probe, so the new primitive is one function: `join_waiters`.

That answers, by construction, all three things the JSON marker could not. Two waiters no longer
overwrite each other's claim. A `SIGKILL`ed waiter leaves nothing, because the kernel releases its
lock rather than a cleanup step having to. And nothing reads `/proc`, so it works on macOS — the
regression I shipped earlier today and codex caught.

The work was not the probe, it was the DASHBOARD: `take_broker_role` asks once per frame, so a lock
taken and dropped inside one frame is invisible to a broker sampling between them. The guard lives
in `SpawnBroker::waiting` and is held across frames. The old marker API is deleted rather than left
as a second path.

One test lesson worth keeping: the overlapping-waiter assertion passed alone and FAILED under the
full suite, because a sibling test's fork inherits a just-dropped fd until it execs. That is exactly
what `wait_until_free` exists for, and its panic message already names the distinction — "a real
leak, not the fork window". I reached for the repository's remedy rather than a sleep.

→ `docs/decisions.md`, "a waiter proves itself by holding a lock, not by describing itself".

## 2026-12-31 — codex's fourth pass: the fixes hold, and I stopped at the documented limits

`pmtui-codex` ran a real CLI against a real `--drain` on a private tmux. The handover works:
ordinary removal succeeded in 428ms with the marker absent and the row cleared; against a
deliberately stopped drain it returned 3 after 3908ms with the row retained, and the retry succeeded
once the drain was back. The executable-replacement re-check passed too — `false` before, a non-empty
restart hint after an atomic rename — so the hint that never fired now fires. `state_off` confirmed
as ordinary ink and bold.

Two reproducible limits remain in the single shared yield marker. Two waiters overwrite each
other's, and whichever gives up first clears it for everyone: A published and paused, B overwrote
and timed out and cleared, and A then spent a further 3805ms retrying and returned 3 with a willing
drain still holding the lease. And `SIGKILL` skips the cleanup, so a killed waiter's marker lingers
to the 60s age bound and a fresh drain hands over with nothing waiting.

**I did not fix them, and that is the point of this entry.** Neither lost a job. The sound fix is
codex's: one per-registry waiter lockfile, a SHARED `flock` held by each waiter and a non-blocking
EXCLUSIVE probe by the drain, which fails exactly while a waiter lives — no `/proc`, no
read-then-unlink, and it works where `/proc` does not. `rustix` already has the primitive and
`src/lease.rs` already wraps it. But it needs the DASHBOARD to hold its lock across frames, and this
would be my THIRD revision of a mechanism I have already broken once in this session. It is a change
of its own, with its own review. Both limits and the four-second budget are documented at the code
and in the backlog with codex's measurements.

Also corrected: the wait is a budget, not a progress guarantee. 40 attempts carry 39 sleeps.

## 2026-12-31 — codex's third pass: the revert was clean, and all three of my survivors were wrong

`pmtui-codex` confirmed `fcae279` safe on the reverted guards — ENOENT and a stale socket each gave
exit 1, one row, a `Ready` receipt, intact state and clean checkout, with an identical live pane pid
before and after. Then it found three things wrong with what I had KEPT, and I had argued for all
three.

1. **A regression I introduced.** I made the broker check `/proc` for the yield requester's pid and
   called it a safe hint because a wrong answer only makes the asker retry. There is no asker left
   to retry: a CLI publishes its request and EXITS before the broker next samples. Four real
   removals 650ms apart all returned 3 while the holder kept its lease. On macOS, with no `/proc`,
   not even a persistent dashboard could satisfy the predicate — handover stopped existing. Fixed by
   deleting the predicate and making the ASKER wait: publish, then `acquire_with_retry` for a
   bounded window, then remove its own request either way. That also answers the abandoned-marker
   problem the predicate was invented for, where it belongs.
2. **The stale-binary hint never fired once.** `current_exe()` does NOT strip the kernel's
   ` (deleted)` marker, which I asserted it did in the function's own doc comment. So the second
   stat failed, the comparison answered "cannot tell", and the sentence was always empty.
   Reproduced here with a real child executable: `current_exe()` returned
   `".../victim3 (deleted)"` against running inode `33943674`. My unit test asserted the `false`
   arm — the only one a test runner can reach — and I read its green as coverage of the feature.
   Now `readlink` is parsed, the logic is split so every arm is reachable, and the composition is
   verified in a replaced child: `false` before, `true` after.
3. **The `off` chip.** Reversing swaps a pair rather than improving one, so the ratio is unchanged:
   2.999:1 selected on `catppuccin-mocha`, 1.439:1 on `rose-pine-moon`, under 4.5:1 on 36 of 39
   themes. I had measured the first number myself and talked past it by pointing at the product's
   other weak chips — which argues those are weak, not that this is legible. `state_off()` is now
   the row's ordinary ink with BOLD and no fill, which on a selected row is exactly the pair every
   other cell of that row already uses. The em dash, the readable task ink and the untouched
   enabled row all stood.

Three times in one session I defended a guess with reasoning and codex refuted it with a running
process. The pattern is the same each time: I claimed a wrong answer was harmless by looking at the
read rather than at the system around it.

→ `docs/decisions.md`, "the asker waits, rather than the holder guessing who asked", "a check whose
true arm no test can reach is a check nobody has run", and "a reversed chip swaps a pair, it does not
improve one".

## 2026-12-31 — two of my fixes were destructive, and codex proved it with running code

I shipped five fixes for a row a user could not remove. Two were wrong in the dangerous direction,
and `pmtui-codex` broke both against real tmux rather than arguing about them.

- A MOVED SOCKET answers "no server" while the child is untouched. codex ran a real scheduled job in
  a clean worktree, renamed its private socket, and removed the row: exit 0, rows 0, checkout gone,
  receipt `Cancelled` — with server pid 1091105 and pane pid 1091360 alive and `pane_dead=0` through
  the moved path. I had ASKED whether that hazard was acceptable because the human types
  `--remove --yes`, and talked myself into yes. It is not: the confirmation authorises ending the
  job, and the receipt then claims that happened while the pane still ran.
- `/proc` ANSWERED WRONGLY across a pid namespace — a live server read as gone — and the pid string
  was never canonicalised: for live pid 322, `322` answered false and `0322` answered true, because
  the lookup used the raw text. I reproduced that second half here in a minute.

Per the standing rule, I REVERTED the commit to its parent rather than patching on top, then
re-applied only what was not destructive: `{error:#}` at the three read-failure sites, the
broker-lease ask with exit 3, and the stale-binary hint. `ServerAnswer::NoServer`,
`Attested::NoServerThere` and `recorded_server_pid_is_gone` are gone entirely.

Codex's fourth finding also landed: the yield request was age-only for 60s, so an ABANDONED marker
moved unrelated later brokers — two fresh drains both printed `broker stopped: HandedOver` with the
receipt still `Ready`. It now requires the requester to still exist, which is a hint and never
evidence. Two tests used `std::process::id() + 1` as "somebody else", a coin toss once liveness is
read; they now use pid 1 and a pid above any `pid_max`.

The user's original problem is therefore still open in the product, though their row is gone: a row
whose server is genuinely dead needs a person taking responsibility, or a `forget` that drops the
row without claiming the child is dead. That is a new capability, not a relaxed guard.

→ `docs/decisions.md`, "an address proves nothing about a server, and /proc proves nothing about
another namespace".

## 2026-12-31 — the scheduler's off state is a label now, and measuring it changed the design twice

On the user's report that the colours were "not good" when a task is turned off.

The whole row took one `text_dim()` style, so the one row they had deliberately changed became the
hardest text on the page to read, and `off` said "unimportant" when it means "this will never fire".
NEXT also showed an occurrence for a rule that cannot fire. Now the state cell is its own span with a
muted filled chip, the task and folder keep ordinary ink, only the schedule columns dim, and NEXT
shows an em dash.

Measuring it changed the design twice. Hueing the ENABLED label looked symmetric and is worse —
across all 39 themes `theme::live()` as text falls to 1.42:1 on `gruvbox-light`, where ordinary ink
holds 3.64:1 everywhere — so only the exceptional state is coloured. And I nearly dropped the chip
too, reading its 3.00:1 on a selected row against a 4.5 bar; the product's own shipped chips measure
1.14 to 1.80 by that metric, and the figure that matters for a REVERSED chip is the field against the
glyphs showing through, 7.37:1 unselected. The bar was mine, not the codebase's.

Rendered under real tmux at 120x20 before and after, not only asserted. The tests read buffer CELLS,
and must index by cell rather than `str::find`: a byte offset lands several columns past its glyph on
a line carrying box-drawing and em-dash characters, which made my first assertion pass against
anything.

→ `docs/decisions.md`, "a disabled task is a label, not faded text".

## 2026-12-31 — an adversarial review found six, and reversed two of the day's own decisions

`pmtui-codex` attacked the far-write model at `f2c50b2` with five probes against a real target CLI
and registry. All six reproduced here before anything changed.

The worst was pre-existing and destructive: a removal whose confirmation captured no token went out
UNGUARDED, because the guard asked the board snapshot whether the row has one — and a cache saying
"no token" is also what it says about a row whose replacement it has not polled yet. A replacement
session was removed.

Two of the day's own decisions were reversed. `p` no longer shortcuts a paused far row locally: the
view is a snapshot, so after a resume it refused a pause the human could not then perform. A create
answering 255 no longer returns the form: codex made a third session with one more Enter.

Both reversals were written-down decisions with stated reasons, and both failed the same way — the
cost of refusing was priced and the cost of proceeding was not. Mutation testing missed both,
because the tests encoded the same assumption as the code.

→ `docs/decisions.md`, "six findings from one adversarial review, and two of my own rules reversed".

## 2026-12-31 — `p` on a paused far row stops pausing it again

Settling a backlog row about a test's NAME found a real defect. `p_on_a_paused_remote_row_resumes_it_too`
asserted only that something reached the host, which a `--resume` mutation survived. Asserting WHICH
verb crossed showed `--pause` going over ssh to a row whose listing already said `enabled:false`:
the already-paused refusal reads the local registry, and a remote row is not in it.

`pause_session` now answers a paused REMOTE row above the remote arm, naming the key that lifts the
pause, and sends nothing. Remote only: gating on `!enabled` alone preempted `refuse_unstartable` and
cost an incomplete fork row and a staged spawn row their specific refusals, which two tests caught.

Mutations both ways: disabling the gate fails the remote refusal, widening it to local rows fails
the two local ones.

→ `docs/decisions.md`, "already paused is not a far write".

## 2026-12-31 — the last inline write leaves the render thread

`--answer`/`--stop` dispatches, and the inline write path is deleted with it: `delegate_for_id`,
`send_session_verb`, `session_write_in_flight` and `Delegation::Sent` are gone. Every far write now
leaves through one door and comes back through the drain.

The backlog called this the hard one, because the far reply "is READ BACK". That was wrong. The
remote arm of `submit_answer` ignores the `Delegation` it gets: the overlay closes on the keypress,
and the answer is resolved locally against the options the listing carried, because a remote row has
no local registry entry or ledger to read. The conversion is a one-line swap, and it fixed the same
`after_spawn` defect the create had — `send_session_verb` discarded it, so a lost reply read as
"could not reach" over a stop that may already have been written.

Three assertions had gone VACUOUS once every verb began naming its host: `!starts_with(DELEGATED)`
cannot fail against a status that starts with the host-named form. Two now assert
`nothing_in_flight(&app)` instead, which no wording change can hollow out.

→ `docs/decisions.md`, "the last inline write leaves the render thread".

## 2026-12-31 — `n` on a far host leaves the render thread

The last create path that blocked on ssh now dispatches. While it is out the form is READ-ONLY under
a submission tag, and `Esc` dismisses it; the drain closes, navigates and selects only while that
tag is still the open form's, so a late answer cannot act on a form the human opened afterwards. One
create in flight per `(ssh target, registry)`, keyed by a constant rather than the host label.

`pmtui-codex` specified the read-only rule, the fixed key and the tag on review of the first design,
which had the form editable and keyed on the label. Four mutations pin the result; one of them
passed at first because the test left the cursor off the Directory row, so the keystroke it sent
landed nowhere.

→ `docs/decisions.md`, "a far create holds its form read-only, under a submission tag".

## 2026-12-31 — a lost answer no longer invites a duplicate session

`submit_remote_create` used `run_delegated`, which discards `Unreached::after_spawn`, so an answer
lost AFTER the far create had already run was reported as "could not reach" — words that say nothing
happened — with the form handed back one Enter away from a second session. It now uses
`run_delegated_write` and splits the three answer classes: nothing ran (form back), link died (form
back, but the words say it may already exist), command ran and the answer was lost (form gone, read
the far list). Exit 0 with no parsable document is now a success without a name rather than
"needs a pmtui update" plus the form.

`pmtui-codex` found both on review of the create-slot design, before any of that code was written.
Three mutations pin the three endings.

→ `docs/decisions.md`, "a create that may have happened is not a create that failed".

## 2026-12-31 — why the acceptance suite failed on the devbox and passed in CI

Two full local runs of the ignored suite failed on `scheduler_server` while CI's `real-tmux` passed
on the same commit. The cause is not the code and not load: tmux runs a pane's command through
`$SHELL -c`, zsh sources `~/.zshenv` on every invocation, and this machine's `~/.zshenv` prepends
six directories to `PATH` — so the real `claude` sat in front of the fixture's stub, and a live
model's verdict on the fixture task decided the assertion.

Every fixture that writes a stub engine now sets `SHELL=/bin/sh` on the process that creates the
tmux server, so the suite needs no special invocation. `scheduler_server` went from a 60s failure to
passing in 24s; `session_fork` and `session_restart`, which `.env_clear()` and so could not be
reached by an outer variable at all, went from timing out to passing in 1.26s. `AGENTS.md` records
the trap beside the decider's `PATH=` line, because the two look alike and that answer does not work
on this one.

The first wrong hypothesis was `~/.tmux.conf`'s `default-command "$SHELL --login"`. `tmux -f
/dev/null` disproved it: the config file is not what loads `~/.zshenv`. Printing the pane's own
`PATH` is what answered the question, and should have been the first step.

→ `docs/decisions.md`, "a pane's PATH is its shell's, not the server's".

## 2026-12-31 — `d` and the queued `f` leave the render thread

`--remove` was the last verb running its ssh inline, so removing a remote row froze the dashboard
for up to 8s. It now dispatches: `dispatch_removal` records the row on the `WriteSlot`, and the
drain retires that row's message draft only when the far answer APPLIED. The draft decision had to
move with the write, because `Delegation::Dispatched` is returned before the far host has said
anything.

`fork_for_row` dispatches too. `--fork` had two entry points and only `request_fork` was converted,
so the queued path still froze. Both share one gate per far session now.

Mutations run: clearing the draft on any answer, and clearing it at dispatch time, each fail
`a_far_side_failure_keeps_the_draft_it_did_not_deliver`; reading the selection instead of the
queued key fails `a_queued_fork_never_follows_the_selection_onto_another_machine`, which the drain
change could otherwise have made vacuous.

`delegate_for_id` is down to one caller, `--answer`/`--stop`.

→ `docs/decisions.md`, "a dispatched removal retires its draft in the drain, not at the call".

## 2026-12-31 — the Scheduler form stops discarding what you typed

`ScheduleForm` records its three fields as submitted, and a completion closes the form only when the
tag matches AND the form still holds that text. Closing on the tag alone discarded words that had
never been sent, because the form stays open while a delegated write is out and a person keeps
typing into it. The message composer has required both halves since "a remote send leaves the render
thread"; this form never did. Found and measured by `pmtui-codex`.

THE TEST WAS HARDER THAN THE FIX, and wrong twice before it was right. `press` drains the write
after every keystroke, so the answer landed on the FIRST character of the text meant to arrive after
it — and because `" more"` contains an `e`, the drained-closed form was then REOPENED by the edit
key, leaving the test asserting about a form it had created by accident. `type_raw` types through
`handle_key` with no drain, which is what holds a write in flight across the keystrokes.

Mutation-checked: restoring the tag-only closure fails
`a_far_form_typed_into_after_its_dispatch_keeps_the_later_text`.

## 2026-12-31 — a skill for putting a task on a clock, and a test that it is true

`skills/pmtui-schedule/SKILL.md`, the sixth published skill. An agent in a managed session can now
create, retime, disable and remove a scheduled task without being told the surface first.

It teaches the four things the exit codes cannot: `--op-id` is what makes a create idempotent after
a lost ssh reply, `--expect` is what makes an edit refuse to land over somebody else's change,
`--tz-offset` decides the date fields and not only the hour, and a missed occurrence is skipped
rather than stacked up. The last one is a real constraint on what a scheduled task may assume, so
it says plainly: do not write a task that assumes every occurrence ran.

Registered in `src/skills.rs`, added to `install.sh`'s `SKILLS`, and added to `shipped()` in
`src/skills/tests/plain_language.rs`, which holds it to ASD-STE100 alongside the other six.

IT SHIPPED WITH TWO FALSE CLAIMS AND NOTHING CAUGHT THEM. Written against the parser as it stood, it
taught that a `*` field abstains from the day-pair rule and that `5/10` is refused. Five review
rounds then changed both, and the prose stayed as it was, because prose has no compiler.

`src/skills/tests/schedule.rs` reads each cron example OUT of the shipped text and asserts the
behaviour the text claims for it. A quoted line that is edited away fails the test by name, which is
the same convention `plain_language.rs` already uses. Verified by restoring the original `5/10`
sentence: `the_step_example_runs_to_the_top_of_the_field` fails on it.

AND THE SIXTH SKILL BROKE A SILENT COUNT. `tests/repo_contract_test.sh` asserted `skills/` holds
exactly five directories, as a bare `test ... -eq 5` with no message, so CI's `tests` step exited 1
in 34 milliseconds printing nothing, on a branch whose `cargo test` was green. I had run the contract
test on this work exactly once, BEFORE committing the skill, and never again — it is on the required
list and I skipped it. The count now names what to change, and `pmtui-schedule` is in the loop that
checks a published skill stays installable.
## 2026-12-31 — the merge blocker was backward compatibility

Fifth `pmtui-codex` round, and the first to find something that had to be fixed BEFORE merge rather
than after. Its broker race check came back clean: three real-tmux rounds, two drains per request,
exactly one engine invocation each, including a round that killed the winning broker after the child
started.

- `update_schedules` serialized unconditionally, so a REFUSED edit rewrote the file in this build's
  shape and the installed pre-cron v0.5.3 CLI then failed on its own registry. The closure now
  reports whether it changed anything, and `Already`/`Refused` leave the bytes alone.
- A plain daily rule serializes `at_sod` alongside `cron`, because `M H * * *` IS an `at_sod`. That
  fixes the second half, which needed no contention: every `--expect` went out in the new shape and
  a legacy far host refused it outright, so cross-version edit and delete were impossible.
- A rule with no honest `at_sod` omits it, so an old build refuses that entry rather than firing it
  at an invented hour.

One pre-existing defect backlogged rather than fixed here: a still-open form loses text typed after
a successful write, because it closes on a tag alone where the composer requires a tag AND a text
match. → `docs/decisions.md`, "a refused write leaves the file exactly as it found it".

## 2026-12-31 — a clamp that lies, and a column that overflowed

Fourth `pmtui-codex` round on the cron branch. Two things it tried to break held: no double-spend
across 41 paired `pmd --once` starts on one registry, and far rows with and without a host zone
render distinctly. Two defects:

- `cron::instant` saturated, which stopped last round's debug panic by returning a representable
  WRONG answer — `last_at_or_before` gave an instant 30,592s in the future. It now works in `i128`
  and converts with `try_from`, so an unrepresentable occurrence is `None`. The test asserts the
  direction contract over ten extreme instants and five offsets.
- `{next:<7}` is a minimum, not a cap, so a leap-day Sunday drew `00:00+1886` and displaced every
  column after it, clipping the folder at 128 and 80 columns. The marker is a bare `+` past nine
  days, and the column is padded to exactly its budget.

Verified by rendering both widths under real tmux, which is also where the fix was confirmed. One
mutation SURVIVED and is left that way on purpose: the defensive truncate is unreachable once the
marker is bounded, so no test can distinguish it, and the source says so rather than implying
coverage it does not have. → `docs/decisions.md`, "a clamp is a wrong answer, and a column width is
not a cap".

## 2026-12-31 — the search bound was the defect, not its size

Third `pmtui-codex` round on the cron branch. `0 0 29 feb */7` is leap-day Sundays, and its
consecutive occurrences are 10,227 days apart — past an eight-year bound, so both finders answered
`None` and the tab drew `?`.

- `SEARCH_DAYS` is now 146,097, one Gregorian cycle, which is a COMPLETE bound rather than a third
  guess fitted to the latest failing case.
- `Cron::scan` skips an excluded month whole, which is what keeps that span cheap: 0.1us for
  `0 9 * * *`, 3.6us for the leap-day Sundays, 216us for a rule that can never match.
- Both finders saturate at the integer extremes instead of panicking in debug.

Five mutations, each killing a test, and this time the mutation harness ASSERTS ITS PATCH APPLIED —
last round two probes reported "not caught" when the patch had silently missed fmt-reflowed text.
→ `docs/decisions.md`, "the occurrence search is bounded by the Gregorian cycle, not by a guess".

## 2026-12-31 — the same peer broke the fix

`pmtui-codex` re-ran against `f9b8363` and found the OR-rule fix wrong in the other direction, plus
two ways `Display` rewrote an expression into a different one.

- `date_matches` now ANDs the date pair when EITHER field is star-led, which is Vixie's actual
  rule. My abstain rule made `0 0 */2 * *` fire daily by discarding the step.
- `Display` returns the text it parsed. Rebuilding from the masks turned `*/7` in day-of-week into
  `0` and `*/31,4` into `*/3`, both selecting different days. Nothing in production ever called it.
- `PartialEq` is hand-written over the masks, so holding the text does not make two spellings of one
  rule unequal.
- The legacy day index's missing zone is documented as a bound rather than fixed: a zone change
  across the upgrade boundary can duplicate one firing, and the conservative alternative is the
  over-stamp that already lost two midnights.

AND A PROCESS NOTE WORTH MORE THAN THE FIXES. Three of my patch attempts this wake silently did
nothing, because a `python` string replace did not match text `cargo fmt` had reflowed — including
one that left a stale test passing while I believed I had replaced it, and one that made a mutation
probe report "not caught" when the mutation had never applied. Patch by line range, and assert the
match. → `docs/decisions.md`, "the cron date pair ANDs when either field is star-led, and Display
returns its own text".

## 2026-12-31 — six cron defects a peer found by running it

`pmtui-codex` reviewed the cron branch against real code and `cronnext`, and found six bugs the
local suite, real tmux and the coverage gate all passed over. Each was reproduced here first, then
fixed, then mutation-checked.

- The serde latch migration is gone. A day index means nothing without a zone, and the zone is
  per-entry, so `SchedulerState::spent_before(id, zone)` resolves it in the fire loop instead. The
  old over-stamp lost TWO local midnights at UTC+14.
- `*/1` in a date field no longer restricts it: the OR rule reads the field's first character, as
  Vixie cron does, so `0 0 */1 * mon` is every Monday and not every day.
- `5/10` now spans to the top of its field instead of silently meaning `5`. The subagent that wrote
  the parser had reported this form as REJECTED; it was not.
- The occurrence search runs 2,940 days, because 2100 is not a leap year and `29 2` skips 2,920.
- An occurrence fires while the clock is inside the minute it names, before the midpoint rule
  applies. `0,1 9 * * mon` was dropping its 09:00 slot at 09:00:31.
- A corrupt `fired_day` no longer panics pmd through integer overflow.
- `fired_day` is written alongside `fired_at` so a rollback still sees a latch.

Two of my first six mutation probes SURVIVED, and both were my tests being too weak rather than the
fixes being wrong: the leap-day test measured 1,460-day gaps that a four-year bound clears, and the
rollback probe never applied because `cargo fmt` had reflowed the line it matched. Both rewritten,
and all six now kill a test. → `docs/decisions.md`, "a legacy day latch is resolved in the entry's
zone, not at parse time".

## 2026-12-31 — the scheduler takes a cron rule

`ScheduleEntry.at_sod` becomes `cron`, a five-field expression; `SchedulerState.fired_day` becomes
`fired_at`, an occurrence instant. Both migrate at the serde edge, so no file is rewritten and
`--at HH:MM` keeps working as sugar for `M H * * *`.

- `src/schedule/cron.rs`, new and pure: the five fields as bitmasks, `last_at_or_before` /
  `next_after`, and `civil_from_days` written out longhand because this crate has no date
  dependency. 16 tests.
- `schedule::due` answers about the LATEST occurrence only, so the catch-up policy — at most one
  missed run, never a backlog — falls out of the shape instead of needing a counter. It stops
  catching up at the midpoint to the next occurrence, which is what keeps an hourly rule from
  firing 09:00 a minute before 10:00.
- `occurrence_id` hashes the instant. On the day key, `*/10 * * * *` published six identical
  request ids an hour and the broker's claim folded them into one child.
- The `3` tab splits into NEXT (the next occurrence, on the viewer's clock) and WHEN (the rule, as
  its own machine stores it). `schedule::in_zone` and `day_shift` are deleted: they converted a
  clock face because that was all an `at_sod` entry had, and an instant needs no such thing.
- `--cron` beside `--at` on `pmtui schedule`, reported by whichever name the caller typed.

Five mutations run against the new logic — the day key restored, the midpoint clamp removed, the
high-water mark reduced to equality, the legacy latch under-stamped, and the `at_sod` migration
dropped — and each killed a different test.

Informed by a read of `kirodotdev/KiroCrew`'s scheduler: their per-occurrence keying confirmed the
latch change, and their stamp-at-run-end, DOM/DOW default, tagged union and jitter were each
rejected with the reason recorded. → `docs/decisions.md`, "a scheduled occurrence is keyed by its
instant, not by its day".

## Entry format

```markdown
## YYYY-MM-DD — short title

**What changed** — the files and the behavior.

**Why** — the problem that forced it, in one or two sentences.

**Evidence** — the commands run and their results. Record what was NOT run, and why.

**Follow-ups** — what is still open. Write "none" if nothing is.
```

## 2026-12-31 — pause, resume and the dial stop blocking the dashboard

**What changed** — `App::dispatch_if_remote`, and `--pause` (`app/lifecycle.rs`), `--resume`
(`app/enter.rs`) and `--tier` (`app/autopilot.rs`) now use it. Each caller only asked `is_remote()`,
so none branched on success.

**Why** — these three ran inline, so a keypress aimed at a slow host stalled the whole dashboard for
up to ssh's `ConnectTimeout`: measured at 40 s on a real far host, with `Esc` taking effect 40.2 s
after `Enter`. They are the keys a person actually presses on a far row.

**Evidence** — the new test drives the REAL entry points with the writes held and asserts nothing
reached the wire. A first version called `dispatch_for_id` directly and PASSED with `--pause` put
back on the inline path, which is the trap: it tested the dispatcher, already converted, rather than
the conversion. Each of the three was then mutated back and killed a test.

**Follow-ups** — one doubt recorded rather than resolved: `p_on_a_paused_remote_row_resumes_it_too`
survived the `--resume` mutation, which it could only do by taking the pause path instead. Its
sibling covers the conversion, so nothing is uncovered; what may be wrong is a test's name.
→ `docs/review-backlog.md`.

## 2026-12-31 — the backlog was overstating what is broken

**What changed** — the "scheduler across hosts" row in `docs/review-backlog.md` now says what is
true of the code.

**Why** — it still claimed `session --message` off the render thread was "SPECIFIED, not written"
and described the dashboard freezing on every delegated keypress. The first shipped in #263 with
every clause of that specification implemented; the second is now true of four verbs rather than
all of them. A backlog that overstates what is broken sends the next reader at phantom work, and it
cost me a re-derivation today before I checked the code.

**Evidence** — audited each call site: eight verbs reach `dispatch_for_id`/`deliver_remote` and
`session_write_in_flight` gates them per far session; `--pause` (`app/lifecycle.rs:24`), `--resume`
(`app/enter.rs:66`), `--tier` (`app/autopilot.rs:40`) and `--remove` (`app/lifecycle.rs:579`) still
reach `delegate_for_id`, which runs inline.

**Follow-ups** — the row now records WHY `--remove` converts last: its caller branches on the answer
to decide whether the row's draft goes, and `Delegation::Dispatched` deliberately clears nothing, so
the draft decision has to move into the drain. The create slot stays unbuilt and is named as such.

## 2026-12-31 — the Scheduler is findable, and its zone flag is documented

**What changed** — `docs/GUIDE.md`: the Scheduler is a top-level section with a contents entry
instead of a `###` nested under "Watch your sessions" (the heading TEXT is unchanged, so every
existing `#the-scheduler-view-3` link still resolves). `docs/INTERFACES.md`: `--tz-offset` in the
usage block and its own rule. `schedule_cli`: `--tz-offset` without `--at` is now exit 2.

**Why** — reported: "I think we forgot the guide for scheduler". The section existed, but it was
invisible in the contents, filed under watching when scheduling is not watching. And `--tz-offset`
shipped in #279 documented in GUIDE and SPEC but NOT in INTERFACES, which is the file that owns
command surfaces — a straight miss.

**Evidence** — writing the rule down exposed that the flag was silently IGNORED without `--at`,
which would let a caller believe they set a zone that nothing applied. That is the inconsistency
`--stop`, `--launched-on` and `--expect-instance` all avoid by refusing, so this refuses too, with
a test for both halves.

**Follow-ups** — none.

## 2026-12-31 — the dial is written after the half that can be refused

**What changed** — `set_tier` in `src/bin/pmtui/session_ops.rs` writes `config.json` after
`set_enabled` rather than before.

**Why** — a contended registry lease returned through `set_enabled`'s `?` with the dial already on
disk, leaving autopilot set on a row that was still `enabled:false`. Nothing drives such a row and
nothing says so.

**Evidence** — `a_contended_registry_leaves_the_dial_where_it_was` holds the real write lock and
asserts the refusal is retryable, the config is absent and the row is still paused; it FAILS on the
old order at the dial assertion (verified by restoring it). A second test pins the case the reorder
must not drop: an already-Autopilot paused row still gets its pause lifted.

**Follow-ups** — none. The remaining partial state is `enabled:true` with a Standard dial, which is
a running session its human drives.

## 2026-12-31 — one stub script, two stubs, one live reader

**What changed** — `stub_host` in `src/bin/pmtui/tests/schedule.rs` writes a UNIQUE script path per
call.

**Why** — `an_older_far_pmtui_and_an_unreachable_one_are_both_reported_and_neither_is_a_success`
failed intermittently in full runs and never in isolation. Every `stub_host` call wrote the same
`ssh-schedule` filename, and the test swaps one stub for another mid-test — so a far listing, which
runs on a THREAD, could exec the next phase's script, or a half-written one, and answer the first
phase with the second's document. Only a full run is slow enough for that thread to still be in
flight at the swap, which is exactly the shape the failure had.

**Evidence** — reproduced twice in three full runs before the change (the failing test named both
times), then nine consecutive clean full runs after it. Nine clean runs is not proof; it is one
mechanism removed, and the mechanism explains the isolation-passes/full-run-fails signature that the
flake always had.

**Follow-ups** — none. Any other test that re-stubs a host now gets its own path for free.

## 2026-12-31 — a scheduled time knows which clock it is on

**What changed** — `ScheduleEntry.tz_offset_secs`; per-entry zone and per-entry day index in
`keep_schedules`; `in_zone`/`day_shift` in `src/schedule.rs`; `--tz-offset` on `schedule
--create/--edit`; the host's offset on the listing document and through `RemoteSchedules::Listed`;
`ScheduleRow.zone`; the tab and the form on the reader's clock; a `Time zone` Settings row; SPEC and
the journals.

**Why** — reported from use: a time typed for a UTC devbox meant 09:00 there, and the tab drew a
bare `09:00` for it beside a local `09:00` under one heading.

**Evidence** — two firing tests FAIL when the entry's own zone is ignored (verified): it fires at
02:00 UTC for a 09:00+0700 entry and stays idle at the machine's own 09:00. Render tests assert the
far row is drawn at 02:00 and that an unknown zone draws `09:00?`. 1939 bin + 1493 lib; real tmux
84/0 before the Settings row. The suite caught the Settings summary, which must fit 80 columns.

**Follow-ups** — a fixed offset is an hour out in a DST zone after a transition until the entry is
re-saved; `shortcut:` names when to upgrade to a zone name.
## 2026-12-31 — a row carries its own identity, and the guarded verbs compare it

**What changed** — `instance_id` on `ProjectEntry`, minted by create, fork and broker staging;
`Registry::migrate_instance_ids` under a lease it checks is held; `instance_id` on `SessionSummary`;
capture at `d` and at `s` carried through `ConfirmTarget`, `UiMode::Confirming`, `keys.rs`,
`remove_project` and `SendTarget`; `--expect-instance` on `session --remove` and `--message`;
`Refusal::Stale`; a startup stamp in `main`. SPEC, DESIGN and INTERFACES.

**Why** — SPEC already promised that a removal changes nothing if a new session took that id and
folder first, and the code did not keep it. `keys.rs:496` forwarded only the key and the session, so
`y` acted on whatever answered to that id.

**Evidence** — `confirming_a_removal_after_the_row_was_replaced_kills_nothing` is codex's local repro
and FAILS with the guard removed (verified): replacement row gone, state gone. The local send test
fails the same way and asserts nothing was typed. Mutations also killed: ignoring the entry's own
token, and clearing the draft on an identity refusal. 1939 bin + 1492 lib; real tmux 84/0.

**Follow-ups** — a later release drops the legacy asset name; the runtime lock root still says
`agent-manager`. Both are backlog rows.

## 2026-12-31 — the installed name is pmtui

**What changed** — `install.sh`'s `APP` is `pmtui` with `LEGACY_APP` as a compatibility surface;
`release.yml` publishes both asset names from one build; `install_prebuilt` asks for both;
`adopt_legacy_state` carries the version marker forward; `app::updates::installer_in` answers either
installer root by existence; `PMTUI_*` env vars with `AGENT_MANAGER_*` as fallback; the
source-checkout detector matches `$REPO` instead of `$APP`; `--uninstall` clears both roots;
`docs/GUIDE.md` paths.

**Why** — the project is `pmtui` everywhere a person reads it, and the installed directories and
release assets were the last place still saying otherwise.

**Evidence** — three new install.sh cases and one new unit test. Mutations: deleting `$LEGACY_APP`
from the asset loop fails `test_a_release_before_the_rename_is_found_under_the_old_asset_name` with
rc 10 (verified). The existing `test_checksum_mismatch_is_fatal` was passing for the wrong reason
after the rename — the planted checksum named the legacy asset, so the run died on "not listed"
rather than on a mismatch — and its fixture now names the current asset. 1936 bin tests.

**Follow-ups** — the runtime lock root and the ssh control directory still say `agent-manager`;
moving the first needs a release that takes both lock paths. A later release drops the legacy asset
name. Both are backlog rows.

## 2026-12-31 — the Scheduler's folder row completes on a remote box

**What changed** — `tend_far_dir_completion` tends the Scheduler form as well as the create
overlay, through one `far_completing_form` accessor; a SPEC rule for the Scheduler form's Folder
row.

**Why** — reported from use: no completion at all for a task aimed at a remote box, normal
completion for a local one. Naming a host suppresses local completion by design, and the far ask
that was meant to replace it only ran for the create overlay.

**Evidence** — `the_schedule_form_on_a_far_host_offers_that_hosts_directories` FAILS with the
accessor's Schedule arm removed and passes with it (verified both ways), asserting the ghost, the
candidate path and the `'--complete-dir' '/srv/far/pro'` that reached the host. 12 far-completion
tests green. Audited the other two `CreateForm` holders: `UiMode::ConfirmCreateDir` has no folder
row to complete.

**Follow-ups** — none.

## 2026-12-31 — restart and fork stop blocking the render thread

**What changed** — `--restart` and `--fork` dispatch through `dispatch_for_id`;
`dispatch_session_verb` now goes through the shared `--start-pmd` fallback; a dead `Refused` arm in
`restart_agent` is gone.

**Why** — the last two verbs whose callers do not branch on the answer.

**Evidence** — converting `--restart` exposed that the dispatcher had NO `--start-pmd` retry: every
verb moved off the render thread before this had quietly lost it, and nothing noticed because none of
them carries the flag. Three mutations: skipping the fallback (killed), the dispatcher dropping the
skew suffix (killed by the same test), and removing the `Refused` arm — which SURVIVED, because
`is_remote()` already covers a refusal, so the arm was dead code and is deleted. 1934 bin tests.

**Follow-ups** — `remove` is the eleventh and is blocked on an attested identity over the wire, not
merely unscheduled.

## 2026-12-30 — the goal and its dial run as one operation off the render thread

**What changed** — `dispatch_goal_then_tier` runs both stages in one worker under one session slot;
`goal_outcome` and `tier_outcome` compose every sentence; `run_verb_with_start_pmd_fallback` is now one
shared definition of the compatibility retry. `submit_remote_goal` is four lines.

**Why** — the last pair of delegated writes still blocking the render thread, and the one whose
ordering could not be expressed as two chained dispatches.

**Evidence** — five mutations. THREE SURVIVED FIRST and each exposed a missing test, which is the
whole value of the exercise: arming the dial after a REFUSED goal (my test asserted the status, and a
stub that refuses everything refuses the wrongly-sent dial too — so the assertion had to move to the
WIRE); arming it after an UNKNOWN goal (a separate case, because the wording differs); and reporting
an empty goal as "saved" rather than "kept". The retry extraction landed separately and changed no
test. 1925 bin tests, coverage, real tmux.

**Reviewed by `pmtui-codex`, which confirmed the unknown-goal call and found three more** — the
refused-dial wording overclaimed ("autopilot is NOT on" is not something the exit code can support,
and it measured a refused write that had already set the dial); the GOAL field still lost its typed
text on an immediate refusal, which I had fixed for the directive and rename fields in the same
change and missed here; and a tier write that exits 0 can carry "— but pmd could not be started",
which the composed receipt discarded. All three fixed with tests.

**Follow-ups** — two new backlog rows: the pre-existing partial tier write (`config.json` is written
before the resume that can fail), and `remove`'s prerequisite. `pmtui-codex` answered the question I
took to it BEFORE writing: `remove` may go off-thread, but only once the wire carries the identity the
human confirmed and the far side checks it before the kill. That shares the identity work with the
`session --message` row, so the two land together. `restart` and `fork` are next.

## 2026-12-30 — four more delegated verbs stop blocking the render thread

**What changed** — `App::sending_writes` holds every dispatched delegated write, of every kind;
`drain_sent_writes` collects them; `Delegation::Dispatched` says "handed over, not yet answered"; and
`--rename`, `--cadence`, `--directive` and `--rescind-directive` dispatch through `dispatch_for_id`.

**Why** — the freeze #260 measured at 40.2s is reachable from eleven call sites, not the two I said it
was. I reported that correction before starting.

**Evidence** — the registry move landed as its own commit and changed no test (1919 before and
after). Three mutations, each killed by its own test: answering `Sent` instead of `Dispatched`,
dropping the duplicate gate, and prefixing a session answer the way a schedule's is prefixed. The
first of those SURVIVED until a test was written for it — nothing branched on the difference yet,
which is the gap the test now closes. A fourth attempt, having the drain re-read the board, was
reverted because a test caught it contradicting a measured decision on the inline path.

**Reviewed by `pmtui-codex`, which found three defects this change introduced** — an inline `--fork`
overtaking a dispatched `--directive`, so the child inherited the replaced instruction; an immediate
refusal closing the directive and rename fields and discarding the typed text; and
`report_sends_at_exit` reading only the message registry, so a dispatched verb in flight at `q`
reported nothing. All three fixed with their own tests, plus the host added to a parsed session answer
— the same miss it had already found on `--message`.

**Follow-ups** — four verbs still inline because their callers branch on the answer: `remove`,
`restart`, `fork`, and the goal-then-tier pair. `pmtui-codex` specified the goal-then-tier shape:
capture target, registry, socket and id ONCE, run both stages in one worker under one session slot
through to the final answer, tier only after confirmed goal success for a non-empty goal, preserve the
empty-goal and affirmative-compatibility paths, and report the goal saved separately if the tier write
fails or is unknown. Also a new backlog row for a Linux flake this surfaced.

## 2026-12-30 — v0.5.0, and the silent downgrade installing it revealed

**What changed** — v0.5.0 released: the Scheduler tab, both render-thread freezes, editor arguments,
the deleted-task fix, the removal fence, one definition of "which failure", and the prose rename.
Then `install.sh` gained `drop_displaced_backups`, called after each path that installs the pair.

**Why** — installing v0.5.0 on this devbox produced commands reporting 0.4.12 while
`install.sh --check` said `current=v0.5.0`. `scripts/link-release.sh --restore-installed` had put
back a backup the daily auto-update had already superseded.

**Evidence** — `pmtui-codex` reproduced it with real release binaries and a real launcher update, and
found the part that makes it dangerous: `--update --if-newer` reports "Already up to date" and leaves
the old pair running. It also refuted the fix I preferred — comparing versions would refuse the
ORDINARY restore, which goes backwards by design. Two new tests in `tests/install_sh_test.sh`, each
mutation-checked: removing the invalidation fails the first, invalidating on a REFUSED release fails
the second. The release itself: the tagged commit's CI concluded success before anything else merged,
which is the failure that killed v0.3.11.

**Follow-ups** — neither the installer nor `link-release.sh` takes the launcher's `update.lock`, so a
background update can interleave with either. Recorded as a backlog row; `pmtui-codex` states it did
not exercise simultaneous writes.
## 2026-12-30 — the Scheduler form's labels are visible in every theme

**What changed** — `src/attention.rs` gains `overlay_dim()`, used by the Scheduler's form and delete
dialog, the one-line and multi-line prompts, the empty hosts list, the composer's placeholder, the
theme picker's dark/light note, the switcher's match count and the Answer overlay's scroll hint.

**Why** — in `tokyo-night-moon` the form's `Host`, `Folder`, `Time` and `Task` labels and its
`HH:MM` hint were the same colour as the form. Reported by a person on 0.5.0.

**Evidence** — contrast measured over all 39 themes (figures in the decision entry). A new test fails
on the old styles. An independent review found
the last three. Clippy, fmt, audit and both script suites ok. `cargo test` on macOS: 2 failures, the same 2 as unmodified main, because
the tests compare a `/var` temp path with its `/private/var` form or need it to fit the row. The
real-tmux suite and coverage are CI's.

**Follow-ups** — two Scheduler tests fail on macOS: `an_edited_task_returns_to_the_form_flattened_…`
and `the_form_draws_the_ghost_…`.

## 2026-12-30 — call the project pmtui where a person reads it

**What changed** — the titles of `docs/SPEC.md`, `docs/DESIGN.md` and `docs/INTERFACES.md`,
`AGENTS.md`, `SPEC.md`'s opening prose, both shipped skills' descriptions and headings, the crate
doc, `pmtui --help`'s banner, and `install.sh`'s banner, usage line, launcher comment and uninstall
text.

**Why** — the repository is `hung-phan/pmtui` and `install.sh` already knew it; 160 files did not.

**Evidence** — the 160 files sort into four categories and only one is prose. `install.sh`'s `APP`,
the runtime lock and ssh-control directories, the release asset name and the crate name are all
unchanged, each for a reason in the decision entry. `cargo test` 1917 bin + 1489 lib, clippy clean,
`install_sh_test.sh` and `repo_contract_test.sh` ok, coverage and the real-tmux leg re-run because
the rule is to run every gate even for a change that touches no source file. The shipped-skill
plain-language lint passes, which is the gate a SKILL.md edit can fail.

**Follow-ups** — one new backlog row: moving `APP`, the paths and the asset name needs a migration
release that publishes both names and reads both roots, because an installed copy self-updates by
asset name and the dashboard's single-instance lock lives under those directories.

## 2026-12-30 — a remote `s` stops blocking the dashboard, and keeps the prose

**What changed** — `deliver_remote` dispatches `session --message` through `spawn_write` and answers
`Delivered::Dispatched`; `drain_sent_messages` collects the far host's words on every frame.
`Delivered` replaced the `Option<String>` whose `None` meant LOCAL. `submit_send`'s five success
effects are one `finish_send` the drain shares. A second send to a session already in flight is
refused.

**Why** — the same render-thread freeze #260 fixed for the Scheduler, on the surface where a human is
mid-sentence. The composer could not simply close on dispatch: `s` carries prose.

**Reviewed by `pmtui-codex`, which broke four of these by running them** — the row-and-bytes
identification of a submission (fixed with a tag), `Err` after `spawn` reported as a failed send
(fixed with `fleet::Unreached`), a host-only failure sentence that two rows share (fixed by naming the
row), and quitting with a send out saying nothing (fixed with a warning after the restore). Its two
remaining asks are declined with reasons in the decision entry.

**Evidence** — seven mutations, each killed by exactly its own test: the in-flight refusal and the
answer's text comparison (`a_second_send_is_refused_and_the_first_answer_spends_only_its_own_text`),
the ssh-loss arm (`a_dropped_link_leaves_the_send_unknown_rather_than_failed`), a dispatch that spends
the send at once (`a_message_typed_here_is_delivered_over_there`), the drain's wiring both removed and
moved below the `handled_key` gate (`a_dispatched_sends_answer_is_collected_by_the_frame_itself`), and
the submission tag reverted to the row-and-bytes comparison
(`a_second_send_is_refused_and_an_answer_closes_only_its_own_composer`).
That last test exists because reverting a mutation with `git checkout` silently DELETED the wiring
line — the line was unstaged — and nothing else in the suite noticed, since every other test calls
the drain itself.

**Follow-ups** — the remaining inline call sites in `remote_ops.rs`: session create (no id to key on
yet), `--fork`, `--restart`, and the two compatibility continuations; plus the inline remote audit and
steering reads. Untested: the drain when a row is REMOVED while its send is out — reasoned safe (the
answer only reports, and nothing recreates the row) but not exercised.

## 2026-12-30 — five more surfaces stop blaming an update for a dead link

**What changed** — `remote::fleet::no_document_reason(code)` answers "no document, why" once, and
six sites in `message_cli.rs` and `app/remote_ops.rs` call it instead of naming both readings.

**Why** — #255 fixed this on the Scheduler surface only. Found while reading `session --message` for
the next async conversion, which is the better outcome of that reading than the conversion was.

**Evidence** — `cargo test` green; the new test fails with the clause forced. My first pass LEFT A
DUPLICATE: the method kept its own copy because my edit's search string did not match and the replace
silently did nothing, so the create path read the copy and the mutation check passed. Caught, deduped,
re-checked. Twice now a Python replace without a count assertion has edited nothing and said ok.

**Follow-ups** — `session --message` is still inline and is the conversion this reading interrupted;
a duplicate there types two turns into a live agent.

## 2026-12-30 — the Scheduler's keys stop waiting for ssh

**What changed** — `dispatch_schedule` + `drain_sent_schedules` in `app/schedule.rs`: a delegated
schedule write goes out under a `WriteKey` of `(ssh target, registry, kind, id)` and answers on its
own thread, with a tag per submission, a recorded landing spot for the cursor, and a refusal for a
second submit to the same key. New `SpawnWrite` seam on `App`. The five delegated call sites in
`remote_ops.rs` still run inline.

**Why** — measured at 40.2 s for an `Esc` after `Enter` with ssh stalled 40 s. Taken on the
supervisor's decision after I had deferred it.

**Evidence** — all 7 test blocks green. Three new tests cover the behaviours the review named, and
the two guards are mutation-checked. The tests use the spawn seam rather than waiting on a thread:
one runs writes inline, one holds them to inspect the in-flight state. Full gates below.

**Follow-ups** — the other five delegated verbs are still inline, and each needs its own duplicate
rejection before it moves; `session --message` types two turns on a duplicate, so it is the one that
most needs the gate. The remote audit and steering reads at `remote_ops.rs:397,451` are also inline
and are their own row.

## 2026-12-30 — EDITOR="code --wait" works, in all five hand-offs

**What changed** — `editor_argv_for` parses the editor setting with POSIX quoting and appends the
temp path as one literal word; one `spawn_editor` replaces the three hand-offs that each built their
own `Command`. New dependency: `shell-words` (MIT/Apache-2.0, no transitive deps).

**Why** — the whole variable was the program name, so every hand-off was dead for an editor with a
flag. My own proposed fix, `sh -c`, was refuted by codex RUNNING it: a quoted expansion is one argv
word, so it exits 127 too.

**Evidence** — `cargo test` green; both guards mutation-checked, and each kills only its own test.
Context7 has no entry for this crate, so its API was read from the vendored source. Full gates below.

**Follow-ups** — an unquoted path with spaces that names a real file is kept whole for
back-compatibility, which is the one narrow legacy case; a non-existent path is still split.

## 2026-12-30 — a deleted scheduled task can no longer come back and fire

**What changed** — `Schedules` carries the ids a delete removed, bounded to the newest 64, and
`--create` refuses an id in that record. Five test literals gained the field; the integration ones
only showed up under `--all-targets`.

**Why** — `pmtui-codex` reproduced it while answering a question about async writes: create, delete,
then a delayed identical create puts the entry back, because the create's replay record is the entry
and a delete removes it. A resurrected task fires.

**Evidence** — `cargo test` green on all targets. Both guards mutation-checked: removing the
tombstone check resurrects the task, and removing the move-to-newest lets a repeated delete evict
the rest of the record. Full gates below.

**Follow-ups** — the async delegated-write work stays deferred, on the supervisor's decision; this
was its prerequisite. A count rather than a clock is a recorded shortcut with its upgrade condition.

## 2026-12-30 — two messages that lied to a human about their own action

**What changed** — the remove confirmation reads this row's liveness from the current frame and
stops claiming a kill when there is no agent to kill. `schedule --edit` answers a repeated edit with
`already there` instead of refusing it as stale, by comparing what the caller MEANT to write against
what is on disk before it compares against the expectation.

**Why** — both came out of the far host's testing. The confirmation's line was always "The agent is
still live", even on a row drawn `offline`; the edit's refusal blamed another writer for the
caller's own landed write after a cut ssh.

**Evidence** — `cargo test` green. Each fix removed kills exactly its own test. The confirmation's
one warning had NO test on either line before this, which is why it could be wrong for so long; the
new test asserts both arms and that both still say what is deleted. Full gates below.

**Follow-ups** — `--delete` deliberately keeps its refusal: a retried delete finds the entry absent,
and absence cannot tell a landed delete from a typo'd id. The last row from this batch, the inline
delegated write that freezes the keys for the length of an ssh stall, is untouched — it is a change
to every delegated verb, not to the scheduler.

## 2026-12-30 — a dropped ssh stops pretending to be an old build

**What changed** — `Answer::ssh_itself_failed` in `src/remote/fleet.rs` names the 255-or-signal
reading once, and `app/schedule.rs`'s delegated write splits its unparseable-answer arm on it. A cut
link now tells the reader the change may or may not have landed and to read the list again.

**Why** — the far pmtui host cut ssh on a real fleet with a wrapper that touched only schedule
writes. Every cut advised a pmtui update for a network fault, and never said the write had probably
landed — which it had, in 7 of the 8 `kill -9` creates it checked before retrying. The retry was
always safe: one entry every time, so `--op-id` and `--expect` both hold under a dropped reply.

**Evidence** — `cargo test` green; the ssh-failure arm removed makes
`an_older_far_pmtui_and_an_unreachable_one_are_both_reported_and_neither_is_a_success` fail. That
test is why this lasted: it asserted only the older-build half while its own doc comment claimed
both halves, so the ssh half had never been run. Full gates below.

**Follow-ups** — the far host's defect E (a stalled write freezing the keys, measured at 40.2 s) is
the existing backlog row "a delegated schedule write blocks the dashboard"; I added the measurement
to it rather than opening a duplicate, and it agreed independently that the write must not get a
deadline. A retried edit whose first attempt landed is refused in words that blame another writer —
new backlog row, because what `--expect` is for needs deciding first.
## 2026-12-30 — the removal's fence, and why it is not the broker lock

**What changed** — `session_ops::remove` takes the registry write lease before the read it acts on
and holds it across the kill and the deletions, passing it to `drop_row`; `retire` likewise. New
`WriteLease::is_locked` lets a destructive caller refuse a lease that holds no lock, while every
ordinary mutation keeps proceeding unlocked exactly as before. A leased read that finds a job the
hint missed refuses before any kill.

**Why** — the backlog row said "re-read under the lease and refuse on disagreement", which cannot
apply: in the branch that matters the lease is never taken. My replacement — take the broker lock
first — was refuted by `pmtui-codex` with an interleaving it reproduced on a scratch flock harness,
in which the broker lock never excludes the staging broker at all.

**Evidence** — `cargo test` 1894 passed / 0 failed on the bins, full gates below. Both new guards
are mutation-checked and each kills only its own test. I disagreed with one of codex's asks and did
not do it: `Registry::lease` keeps failing OPEN on an unopenable lock, because `docs/decisions.md`,
"Every registry mutation takes a write lease" records that as the chosen behaviour with the
fail-closed alternative explicitly rejected and the reason measured. The refusal moved to the
destructive caller instead.

**Follow-ups** — one test changed its mind rather than its wording: a contended registry now refuses
a removal with the terminal still ALIVE, where it used to kill the pane and then report "nothing was
changed". That is the point of the change, and the refusal is retryable.

## 2026-12-30 — three things the scheduler said wrong, found by a laptop test pass

**What changed** — `refresh` asks the server a row NAMES about that row, through the new free
`scheduled_job_socket` in `app/spawn_harvest.rs`, which `scheduled_job_server` now also calls;
`pmtui schedule` names a missing supervisor in `detail`, not only in `--json`'s `pmd_ready`; and the
scheduler tab's empty line counts only the machines that answered, while the pane title still names
the fleet.

**Why** — a far host ran the four scheduler items from its own laptop against `main` `3084109`. All
four PASSED, and it reported three smaller defects on the way: a running scheduled job drawing
`offline` under `0 running · 1 idle` while `d` warned the agent was live, a create with no pmd
printing only `scheduled daily at 23:59` and exiting 0, and `no scheduled tasks on this machine and
deadhost` one line above `its tasks are unknown`.

**Evidence** — `cargo test` 1892 passed / 0 failed on the bins. Each fix removed in turn kills its
own test and nothing else: the liveness test fails on `ready`, the CLI test on
`sched-op-1: scheduled daily at 09:00`, and the empty-view test prints the contradictory frame
verbatim. The first pass of the CLI note keyed on `any_enabled` and appended "nothing fires it" to a
DELETE; `a_delete_that_matches_what_was_seen_removes_the_task` caught it, and the note now keys on
the task the verb wrote. Full gates below.

**Follow-ups** — the Remove confirmation still says "The agent is still live" about every row,
offline ones included; it renders from `Confirmable` and an id with no view. Backlogged rather than
fixed, because it is pre-existing and not the scheduler's. The far host did not test version skew,
an ssh drop mid-write, or a second day's run, and offered the ssh drop.

## 2026-12-30 — the fork-window lock bug, for the third time, written by me after fixing it

**What changed** — `a_dashboard_that_loses_the_lease_asks_for_it_and_stops_asking_once_it_has_it`
waits for the broker lock to be observably free after dropping its lease, instead of stepping
straight into code that takes it with one `try_acquire`. The three locks the hand-over tests expect
to be free now use `acquire_free_lease`.

**Why** — CI failed it on #252, which touches none of that code. `step_spawns` takes the lock with a
SINGLE `try_acquire` and a test cannot retry that branch, so a sibling test's fork — holding the fd
dropped a line earlier until it execs — made the step silently do nothing.

THIS IS THE THIRD TIME THIS SESSION. #249 fixed two instances and wrote the reason down; `tests/
mod.rs` has carried `wait_until_free` for exactly this case, with a doc comment naming it, since
before any of this. I then wrote a fourth instance in #250 without applying what I had just
learned. The pattern to watch is not "a lock assertion" but "a lease dropped, then code that takes
the same lock once".

**Evidence** — the CI log names the line. It passes locally either way, which is why it shipped: the
devbox wins the fork race and a shared runner loses it.

**And then swept for the class instead of waiting for the fourth.** A scan of every `drop(held)` in
the test trees, for one followed within a few lines by code that takes the same lock ONCE and an
assertion that depends on it, found two more — `daemon::tests::sweep` before `daemon.sweep`, and a
SECOND one in `scheduler::tests::fire` before `keep_schedules`, in the very file #249 had already
fixed at a different line. Both are now guarded, 10 whole-lib runs clean. Neither has failed CI; they
were found by matching the pattern rather than by waiting for a red build.

**Follow-ups** — `tests/broker_headless.rs` lines 87 and 108 take the same lock with the single-shot
form, but nothing follows that depends on the acquire, so they are left alone rather than churned.
The scan is a grep, not a test: a new instance will not be caught automatically.

## 2026-12-30 — a scheduled job whose receipt store moved no longer disappears

**What changed** — `finish_job_row` keeps the row, log and checkout of a parentless launch whose
destination holds neither its receipt nor its request, instead of retiring it. A named parent that
genuinely left the list still retires.

**Why** — the last open row of "what a job is NOT checked against". Retiring read the absence as
"nobody is waiting", which is true for a removed parent and false for a scheduled task.
→ `docs/decisions.md`, "a parentless job with no destination is kept, not retired".

**Evidence** — it took two readings. `pmtui-codex` reported the loss; four instrumented runs of mine
showed the replacement holding the receipt and NOTHING lost, so I reverted my guard and asked it to
re-run. It then reproduced both outcomes twice each and named the discriminator: `launch.outcome`.
`None` — before readiness finishes — keeps `SpawnJob.dir` live, so a replaced store receives the
answer; `Ready` re-derives the destination from the row and the files, finds neither, and retires.
My first test waited for the CHECKOUT, which arrives long before readiness, so it pinned the safe
timing and reported the defect absent. BOTH timings are now tests. The guard is mutation-checked:
removed, the row vanishes and the test fails.

**Follow-ups** — a stale `ready` receipt survives in a store nobody restores. That is a tombstone,
not a loss, and it is not worth a migration to clear.

## 2026-12-30 — the same write-ordering race, shipped again by me, in the same file

**What changed** — the pmd-starts-a-drain end-to-end test waits for the job's summary line instead
of reading the log once.

**Why** — it failed in CI on a DOCS-ONLY pull request. The receipt goes terminal when the child's
work ends; the harvest writes what it achieved afterwards. The log at failure held
`draining: 1 request(s) are mid-phase` and the unknown-outcome line, but not yet the summary. So the
assertion raced one write against a later one — THE SAME MISTAKE `has_checkout` was added to fix one
pull request earlier, in this same file, which I wrote two pull requests ago and did not apply to my
own new test.

**Evidence** — the CI log above. It passes locally either way, which is why it shipped: the
devbox wins this race and a shared runner loses it. `cargo test --test integration a_due_task_runs
-- --ignored` passes here, and a green CI run is the confirmation.

**Follow-ups** — every assertion in `tests/integration/scheduler_server.rs` that reads a file
immediately after a state change is suspect for the same reason. The file's own convention is
`wait_until`; the exceptions are what to look at.

## 2026-12-30 — `d` keeps working while a scheduled job runs

**What changed** — a dashboard that tries to broker and finds the lease held writes
`<registry>.spawn-broker.yield`; `pmtui broker --drain` reads it after each refresh and exits,
releasing the lease. A broker a person started themselves ignores it. The drain's exit now
distinguishes `Drained`, `Contended` and `HandedOver`.

**Why** — draining fixed the idle case only. The lease is held for a process life, so a drain
harvesting an hour-long job blocked a dashboard opened meanwhile and `d` on that row was refused for
the length of the run — the half of the owner's request that #247 did not deliver.
→ `docs/decisions.md`, "a drain yields the broker lease to a dashboard that wants it".

**Evidence** — `cargo test` 3448 passed 0 failed; real-tmux 82 passed 0 failed; coverage from wiped
profiles green; fmt, clippy, contract, install and audit clean. Five mutations, each killed by a
named test: a headless broker asking (it must not), the staleness window, the withdrawal on
acquiring, the drain ignoring the request, and the write-failure arm that coverage caught. The read
site is after `refresh` on purpose, so the lease is never dropped mid-harvest or between a claim and
its launch; `pmtui-codex` named both windows.

NOT VERIFIED: no test runs a real dashboard and a real drain as two processes. Each half is tested
at its seam, and the pid check that makes a request "somebody else's" cannot be exercised by a
single-process test — it is written directly instead. `pmtui-codex` reported a live two-process
hand-over at `Ready` with exactly one launch, which is evidence for the long-job case and not for
every phase.

**Follow-ups** — a drain starts and exits `Contended` once per backoff window while a job runs with
a dashboard open. Avoiding it means pmd probing the broker lock, which races a real broker's acquire
and which `--remove` also holds without being a servicing broker, so the churn is the cheaper of the
two: one short-lived process a minute, only during a run.

## 2026-12-30 — two lock assertions a sibling test's fork could defeat

**What changed** — `scheduler::tests::fire`'s contended-sweep lease and
`schedule_cli::tests`'s held-write lease both take their lock with the RETRYING form instead of a
single-shot `try_acquire`.

**Why** — both failed intermittently with `Ok(None)` against a path inside their own tempdir, which
no other process can hold. The cause was already written down here three times (`takeover.rs` at
`claim`, `tests/mod.rs` at `acquire_free_lease`, `daemon/tests/mod.rs` at `lock_is_free`): a forked
child inherits every open descriptor until it execs, because CLOEXEC fires at exec and not at fork,
so a descriptor another thread just opened or released keeps its `flock` alive for the fork→exec
window. The lock is free and reads as held.

**Evidence** — `scheduler::…::watching_counts_the_enabled_entries_through_every_early_return`: 1
failure in 4 whole-lib runs, 0 in 10 after. `schedule_cli::…::a_held_write_lease_asks_again…`: 1 in
19 whole-suite runs and 0 in 40 of its own group, 0 in 8 whole-suite runs after. Neither has ever
failed CI, so this is a devbox-visible fix rather than a red build. It stays honest: a real owner
holds for life and loses every retry.

**Follow-ups** — the backlog row that recorded the second one is deleted.

## 2026-12-30 — the scheduler row test was reading one registry write too early

**What changed** — `scheduler_server`'s checkout test waits for `has_checkout` (the branch on the
row) instead of `launched` (the socket). The panic also prints the row and the job log.

**Why** — CI failed `a_finished_job_whose_server_cannot_be_reached_keeps_its_row_log_and_checkout`
TWICE in three runs on `main` (`6f2b88e` and `68d2276`), while the devbox passed 82 of 82. The first
failure said only `None`, because a bare `expect` threw away the reason `prepare_worktree` records.
With the log printed, the second failure named itself at once: `state: Attempted,
socket: Some("pm-sched-…"), branch: None` and AN EMPTY LOG. So no worktree had failed and nothing
had been refused — the socket is written by the staging pass and the branch by a later one, and the
test was racing one against the other. A loaded shared runner loses that race; a devbox wins it.

**Evidence** — the CI row dump above is the whole of it. The race cannot be demonstrated locally:
the group passes here either way, which is exactly why it reached `main` twice. The fix is justified
by CI's own evidence rather than by a local run, and a green CI run is the confirmation.
`cargo test --test integration scheduler_server -- --ignored` passes 3 of 3 here.

**Follow-ups** — none. The backlog row that asked for this diagnosis is deleted.

## 2026-12-30 — a scheduled task runs with no dashboard open

**What changed** — `pmtui broker --drain` stops once it owes the registry nothing, and stops at
once when another process holds the broker lease. pmd starts one whenever scheduled work is
outstanding, at most once in 60s, detached in its own process group so it survives pmd stopping or
self-exec'ing. The test both ask is the new `spawn::debt`, in the library because pmd is not a
broker and must not carry a second definition of "finished". `--drain` is refused on the dashboard
rather than silently ignored.

**Why** — pmd published a request and nothing claimed it, so a due task simply did not run unless a
dashboard happened to be open. The owner asked for the draining shape.
→ `docs/decisions.md`, "a headless broker drains, and absence has to be proven".

**Evidence** — `cargo test` 3445 passed 0 failed; fmt, clippy, contract, install and audit clean;
coverage from wiped profiles green; the real-tmux leg including the new end-to-end test. Ten
mutation checks, each killed by a named test; the full table is in the PR. The condition correction
has its own test over eight receipt states, because the subagent's five tests all passed under BOTH
the wrong condition and the right one — a request with no receipt is outstanding either way.

THE COVERAGE GATE FOUND MORE THAN THE TESTS DID, three times over, and each was a real gap. (1)
`drain_command` is compiled into the SHIPPED pmd, and a binary's test harness is a separate
compilation, so ten green unit tests covered none of what runs — fixed by the end-to-end test,
which is now a third aggregated profile in `tests/coverage_test.sh`, with the lesson in `AGENTS.md`.
(2) `reconcile` was generic over its two closures, so every caller minted a copy and the production
instantiation read as dead; it takes `&dyn Fn` now. (3) Two inline closures on a two-function file
were worth 25% each, so they are named methods; `reap` is a loop rather than `retain_mut`, because
a closure handed to a std generic reports zero executions while its lines read as covered.

**Follow-ups** — `d` still waits while a scheduled job RUNS, because the lease is held for a
process life; draining frees the idle case only. A cooperative hand-over needs a registry-scoped
signal and is a `docs/review-backlog.md` row. Also recorded there: a flake in
`schedule_cli::tests::a_held_write_lease_asks_again_and_writes_nothing`, which failed 1 of 19
whole-suite runs and 0 of 40 runs of its own group — load-dependent, and older than this change.

## 2026-12-30 — three save defects the editor hand-off had, found on the real dashboard

**What changed** — an editor save of the Task field runs the new `advise::flatten_to_one_line`
instead of `sanitize_control_bytes`, so lines join but interior spaces survive. A save that cleans
to nothing is reported as an empty save and keeps the draft. `scheduler::task_refusal` caps a task
at 4 KiB and is called by the form's Enter, the editor save and `pmtui schedule --task`. A save
that returns to a form that has since closed now says so instead of "task updated". The chosen
editor name is trimmed before it reaches `Command::new`.

**Why** — `pmtui-codex` reviewed `6b19287` on the real dashboard. A no-op save rewrote
`check "a  b"` to `check "a b"`; 70,000 bytes saved, then pmd spent the day and the broker refused
the request file; a buffer of one control byte reported success and emptied the draft.
→ `docs/decisions.md`, "composing a scheduled task must not rewrite the task".

**Evidence** — `cargo test` 3423 passed 0 failed (was 3419, four new tests). `cargo fmt --all --
--check` and `cargo clippy --all-targets -- -D warnings` clean. Six mutation checks, each killed by
one named test: flatten→sanitize, the empty-save guard, the cap in each of its two gates
separately, the trim, and the form-closed status. The real-tmux ignored leg ran 81 passed 0 failed
on `6b19287`, which is the tip these fixes sit on; it was NOT re-run after them, because nothing
here touches a terminal, a pane or a process.

**Follow-ups** — an editor command with arguments (`EDITOR="code --wait"`) is unsupported in all
five handoffs. Backlog row added; it wants a decision about shell splitting.

## 2026-12-30 — `^X^E` composes a scheduled task, and an empty `$VISUAL` stopped being an editor

**What changed** — the Scheduler form's Task row hands off to `$VISUAL`/`$EDITOR` on `^E`, which is
what `^X^E` arrives as. `editor_command_from` now ignores an empty or blank variable.

**Why** — the owner asked for `^X^E` on the task. The chord was already the product's convention in
the `s` composer and the goal field; the Scheduler form wraps `CreateForm`, which has no chord
handling, so it never reached it.

**Evidence** — driven under real tmux with `EDITOR` set to a script that appends a line: the form
came back with the appended text in the Task field, Folder and Time untouched, and the status said
`task updated (2 lines joined into one)`. `^X^E` on the Folder row did nothing and its hint does not
offer it. Five mutations, each killed: removing the interception, dropping the Task-row gate,
dropping the flattening, clearing the field on a failed editor, and removing the hint.
`cargo test` 3419 passed, the same with the decider hidden, `cargo audit`, the contract and install
tests, and the ignored real-tmux leg 81 passed.

The handoff that was being ADDED found a bug in the four that already existed: a shell exporting
`VISUAL=` yielded `Some("")`, which out-ranked `$EDITOR` and the `vi` fallback, so every editor key
in the product failed with `could not launch editor ""`. Hit live, not by a test — the three tests
that existed covered both-set, editor-only and neither, never empty. Now covered, and the fix is
mutation-checked.

**Follow-ups** — `^X^E` works because `^X` is swallowed by the form's CONTROL guard rather than
because a prefix was built, so binding `^X` in this form would break it. Recorded in
`docs/decisions.md` rather than designed around.

## 2026-12-29 — the Scheduler tab covers the fleet, and my reading of the defect was backwards

**What changed** — `3` lists this machine and every configured host. Its title names the scope, each
row carries its owner in a HOST column, and every remote write is delegated to that host's own
`pmtui schedule` with the task as it was shown. `fetch_schedules` reads a far list over ssh.

**Why** — the far machine reported that its tab 1 showed this host's rows while tab 3 said
`no scheduled tasks`, with fleet-wide counts in the header above a single-machine list.

**I briefed that backwards.** I called it a lying header. `counts()` in `render/status.rs` already
walked all of `app.projects`, remote rows included, so the header was fleet-wide the whole time and
the LIST was the single-machine half. Making the list fleet-wide removed the mismatch and
`render/status.rs` needed no change. The agent that built it found this and said so rather than
following the brief.

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`,
`cargo clippy --all-targets -- -D warnings`, `cargo test` (3417 passed, 0 failed), the same with the
decider hidden from `PATH`, `cargo audit`, `tests/repo_contract_test.sh`, `tests/install_sh_test.sh`,
and the ignored real-tmux leg (81 passed, 788s). 21 mutants were applied to production code and all
21 were killed, including: a failure erasing cached rows, `Space` becoming a toggle, a write using
THIS machine's registry, a delete resolving against the CURRENT row rather than the one shown, an
op-id minted per attempt, and any JSON being read as a schedule answer. The tab was rendered under
real tmux at 80, 100 and 120 columns, empty, mixed, and with a host gone unreachable after a good
listing.

**Follow-ups** — a delegated write runs inline, so a keypress aimed at a slow host blocks the
dashboard for up to ssh's `ConnectTimeout`; `Space` now pays what every delegated verb already paid.
The far list is read once per tab-open and once after each write, so somebody else's change to a far
schedule appears when you leave the tab and return. Both are in `docs/review-backlog.md`.

## 2026-12-29 — remote hosts for the scheduler, and the blocker a second machine found

**What changed** — `pmtui schedule`, a new top-level command, plus a tmux server scheduled jobs own.

- `src/bin/pmtui/schedule_cli.rs`: `--list`, `--create`, `--edit`, `--delete`, `--enable`,
  `--disable`. This is the surface a far dashboard delegates to over ssh. 32 tests, each
  mutation-checked on its own.
- `src/scheduler.rs`: `job_socket(registry)`, and a scheduled job now launches there with
  `exit-empty off` so the server outlives it and can still answer the cleanup attestation.
- `src/bin/pmtui/app/schedule.rs`: one home expansion, shared with the CLI instead of copied.

**Why** — the owner asked whether the scheduler had been tested against a remote host. It had not,
and it was worse than untested: there is no host awareness anywhere in it, so `3` reads as a
fleet-wide view while covering one machine. The pmtui session on the owner's OTHER machine confirmed
that from the user's side and added the part I had not seen — the header above the task list still
shows fleet-wide counts fetched from this host over ssh, so one screen mixes a fleet count with a
local-only list.

That same machine then found a blocker by controlled experiment: two jobs at the same moment, same
task, separate registries and private sockets, with ONE variable, whether another tmux session shared
the agent server. Alone, the row survived 240 seconds of one-second polling after `done`; with one
extra `sleep 900` session it retired inside the same poll. A spawned child has its PARENT'S terminal
on that server; a scheduled task has no parent, so the server exits with the job and nothing ever
attests it. One unremovable row per day.

**Evidence** — I proposed letting a proven process exit authorise retirement while attestation stayed
required for the kill. `pmtui-codex` refuted all three premises from the source, and the guard
stayed: a genuine exit 0 has been measured coexisting with a live pane and an ATTACHED client on a
moved socket, the wrapper does not wait for detached helpers that closed the pipeline fds, and
`job.done` is job-writable and not writer-authenticated. The fix makes the attestation answerable
instead. → `docs/decisions.md`, "scheduled jobs get their own tmux server, kept answering" and
"a proven process exit does NOT authorise cleanup, and the done signal is not evidence".

The negative control is the real test: widening `may_prune` to accept `NobodyAnswered` makes
`a_finished_job_whose_server_cannot_be_reached_keeps_its_row_log_and_checkout` fail at once, with the
row retired while a client is still attached.

One latent bug fell out of it that no test would have found: Enter on a RUNNING scheduled job read
the live pane as absent, and would have started a SECOND interactive agent in the job's own checkout.

**Follow-ups** — remote FETCH and tab aggregation are not built yet, so `3` is still local-only. The
jobs server lingers for ever once created, one idle tmux process per registry, deliberately: killing
it could race a job that outlives the dashboard. A one-off test flake was reported in the sweep tests
and did not reproduce in 8 runs, with the reporter's own mutation runs touching the tree at the time.

## 2026-12-29 — six defects in the folder scheduler, four of them found by running it

**What changed** — `pmtui-codex` reviewed the rebuilt scheduler live, with real processes and its own
clocks, and found six defects. All six are fixed.

1. **A scheduled-only fleet exited and never fired again.** pmd decides whether to keep running from
   session ROWS, and an entry is not a row. Codex ran real pmd instances with zero rows and private
   registries and advanced only their test clock by 301s: enabled, last-disabled and last-deleted all
   exited 0 with "nothing to drive for 300s". `keep_schedules` now reports how many entries are ON,
   counted BEFORE the lock so a sweep that loses the race keeps the same reason to stay, and that
   outranks both exits.
2. **A finished job's result was lost.** With the receipt at `Ready`, codex made the receipt
   directory unavailable and let the child finish: the broker removed the row and left the receipt
   falsely `Ready`. A lookup error now keeps the row and the result and retries. Fixing it turned up
   a SECOND path to the same loss that the trace had not named: `job_terminal_answer` read a lookup
   error as "not answered yet" and a second lookup then chose the destination, so a fault clearing
   between the two could overwrite a final receipt. One lookup up front closes both.
3. **Every v0.4.12 ledger failed to load.** `AgentLoopState` is `deny_unknown_fields`, so deleting
   the per-session `schedule_fired_day` made the shipped build's own files fail with "unknown field".
   The field is back as a tombstone: read, never written, gone on the first rewrite.
4. **Folder authorisation was a union checked at staging.** The reader erased the entry id, so a
   request could borrow the folder of a DIFFERENT enabled entry, nothing confirmed the kind was a
   job, and the launch happened later with no re-check. A scheduled request is now matched against
   the ONE entry its id names, at staging and again before launch, with the id taken from the
   directory that owns the request rather than the request body.
5. **A second dashboard's edit was overwritten.** Two `App` instances on one file: A saved new task
   text and B's TIME-ONLY save put the old text back. The write lease serialises writes and cannot
   stop a stale form assigning all three fields, so a save now writes only the fields that differ
   from what the form opened with. Found alongside it: a lock that could not be OPENED proceeded
   unlocked, which is the one outcome that loses an edit silently. It now fails closed.
6. **The mid-sweep edit window had no stated rule.** pmd reads the task list, then takes the state
   lock, and an edit saved in between still publishes the old text. The read is the commit point, and
   a save is not live revocation. A re-read under pmd's lock would only NARROW the window, because
   pmtui saves under the schedules file's own lock and not pmd's. The folder IS live, because the
   broker re-checks it.

**Why** — the first pass shipped with two data-loss bugs and an upgrade break. A unit suite cannot
find any of them: each needed real processes, a clock, or an induced storage fault.

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`,
`cargo clippy --all-targets -- -D warnings` (no issues), `cargo test` (3349 passed, 0 failed),
`cargo audit`, `tests/repo_contract_test.sh`, `tests/install_sh_test.sh`, `tests/coverage_test.sh`
and the ignored real-tmux leg. Every fix is mutation-checked. Two mutation checks had to be re-run in
an ISOLATED worktree, because concurrent edits in the shared tree broke the build mid-check and a
compile error is not a failing test.

**Follow-ups** — three gaps are recorded in `docs/review-backlog.md` under "scheduled tasks: what a
job is NOT checked against": a retimed entry still launches, the task text is not compared, and a
destination directory replaced by an EMPTY READABLE one still retires the row. None is a security
boundary; a same-user job can write `schedules.json`, so the whole check is defence in depth.

## 2026-12-29 — the scheduler is rebuilt around folders, because the owner rejected the first one

**What changed** — a scheduled task is `ScheduleEntry { id, folder, at_sod, task, enabled }` and
needs no session. `src/scheduler.rs` holds the record and the paths, `src/scheduler/fire.rs` is
pmd's sweep, the broker claims from a directory no row owns, and the `3 Scheduler` tab is a task
list with create, edit, delete and on/off. The per-session schedule is removed, not kept beside it.

**Why** — the owner installed the merged build and tested tab `3`: *"i try the tap 3, but it looks
ugly. also why do it starts with other session directly? I shouldn't see those info since i haven't
do any scheduling. i should go there and see a scene where i can create new scheduling task in a
folder."* They saw three rows of em-dashes, an empty Task column, every row reading
`needs Autopilot (m)`, and 22 blank lines. The model was the defect: a schedule could exist only on
a session that already existed and was on Autopilot, so the tab had to list every session to have
anything to hang a time on. `SpawnArgs.dir` already named a child's directory, which is why the
rewrite cost one new module rather than a second system.
→ `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no session".

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`,
`cargo clippy --all-targets -- -D warnings` (no issues) and `cargo test` (3319 passed, 0 failed).
Every new test was mutation-checked by reverting its guard and recording the failing assertion; the
tab's 15 checks were each run on a copy of the tree. The tab was rendered under real tmux at 80, 100
and 120 columns, empty and with three entries, and the captures are in the branch's review.

Three defects were caught by the agents' own reports rather than by a test, and all three are fixed
here:

- **A folder authorised itself.** A scheduled request is confined by its own `dir`, because it has
  no parent row to sit inside, and the broker never checked it against the human's file. A job runs
  as the same user and can write the request directory, so one dropped file would have started an
  agent in ANY existing directory. `scheduler::allowed_folders` is now the authority and a folder
  nobody enabled is refused with `invalid_argument`.
- **pmd never started.** It is started only for rows on Autopilot, and an entry has no row, so a
  fleet of scheduled tasks and nothing else opened on `pmd DOWN` and stayed silent for ever.
- **Two of my own mutations survived the first test round**, both the test's fault: an early return
  hid the sweep's `enabled` filter, and the lease test stamped the day first so the latch answered
  `Idle` and a sweep with no lock looked just as quiet.

NOT run yet at the time of writing: `tests/coverage_test.sh` and the ignored real-tmux leg.

**Follow-ups** — nothing starts a broker, so a task publishes and waits. The owner chose a draining
broker that exits when there is nothing left to broker, which is not built yet. The tab reloads on
open and after its own writes, so a second dashboard's edits appear when the tab is reopened.

## 2026-12-29 — the scheduler's review round: two holes closed, one claim withdrawn

**What changed** — seven findings from `pmtui-codex`'s live review of the scheduler branch.

- `src/schedule.rs`: `due` is a high-water mark (`today <= fired_day`), not an equality test.
- `src/job_engine/appointment.rs`: `keep_appointment` refuses before stamping unless the config it
  just read says `Tier::Autopilot`.
- `src/bin/pmtui/session_ops.rs`: `remove` takes the spawn-broker lease itself for a job row and
  holds it across the removal. New `Broker::Held` / `Broker::Take` says whether the caller already
  holds it. `session_cli.rs` and `app/lifecycle.rs` pass it.
- `src/bin/pmtui/render/schedule.rs`: a disabled row reads `paused`, a staged spawn reads
  `starting…`, and a stamped day reads `day processed` in the muted colour instead of
  `fired today` in the live one. The spent-day test is `<=`, matching `schedule::due` — a second
  review pass measured `==` here reading `next 09:00` for a day `due` had already suppressed.
- `src/bin/pmtui/app/refresh.rs`: a host that brokers without a UI sends no terminal notification.
- `src/clock.rs`: the DST shortcut note said an hour out "for one day". The offset is cached for the
  process's life, so it is an hour out until restart.
- `docs/DESIGN.md`, `docs/INTERFACES.md`, `docs/SPEC.md`, `docs/GUIDE.md`: "the dashboard claims a
  request" is now "the broker claims a request", and GUIDE's new `3 Scheduler` section says in bold
  that a task runs only while BOTH `pmd` and a broker run.

**Why** — the review drove the branch over private sockets rather than reading it, and two of its
findings were reproductions, not opinions. It fired days 1 and 2, moved the clock back to day 1 and
got a second request for a spent day. It drove a tick whose freshly read config said Standard and
got a published request for a row the human had taken off Autopilot.

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`,
`cargo clippy --all-targets -- -D warnings` (no issues), `cargo test` (3294 passed, 0 failed),
`cargo test` again with the decider hidden from `PATH` (0 failed), `cargo audit` (5 allowed
warnings, all pre-existing), `tests/repo_contract_test.sh` ok, `tests/install_sh_test.sh` ok,
`tests/coverage_test.sh` (every production file at or above 95% for regions, functions and lines),
and the ignored real-tmux suite. Every new test was mutation-checked by reverting its fix and
recording which assertion failed; the three removal tests each fail for their own arm and no other.

`pmtui-codex` then ran a SECOND live pass over the fixes, with its own scratch control, separate
real `pmtui broker` and `pmtui session --remove` processes, and a clock it moved. It could not break
the latch (days 1/2/1/2 republished nothing), the tier guard, the removal gate (exit 1 on a held
lock, exit 3 on an unopenable one, the job row intact both times), the notifier guard or the clock
note. It found the view's `==`, which is fixed here, and three overstatements in the new GUIDE
section, also fixed: the two processes need not overlap, the daily limit bounds publication rather
than execution, and a standby broker blocks no removal because it holds no lock. Its two remaining
findings are by inspection only and are recorded in `docs/review-backlog.md` under "found by
inspection, not reproduced".

**Follow-ups** — nothing starts a broker, so a schedule set from the dashboard and then closed still
publishes and waits. The obvious fix, pmd running `pmtui broker` as a child, costs the dashboard's
`d` on a job row: a broker holds the lock for its whole life, and that key is refused while another
process holds it. It needs a decision, not an implementation. This closes the `fired today`
follow-up recorded under "the dashboard creates and shows daily appointments" (2026-12-29).

## 2026-12-29 — the dashboard creates and shows daily appointments

**What changed** — a `3 Scheduler` view and the `t` field write `config.json`'s `schedule`.

**Why** — an appointment has to be created and seen from the dashboard.

**Evidence** — `cargo test`, `clippy -D warnings`, `tests/coverage_test.sh`, and the ignored real-tmux suite (79 passed).

**Follow-ups** — pmd stamps a missed day too, so the view reads `fired today` for it. A paused row still
reads `next HH:MM`.

## 2026-12-29 — `pmtui broker`, the spawn broker with no dashboard

**What changed** — new `pmtui broker [--registry] [--socket]` (`src/bin/pmtui/broker_loop.rs`).
`d` on a job row refuses in a process that does not hold the spawn-broker lock. Also repaired the
base commit: a dangling doc comment in `display.rs` failed clippy, and `src/schedule.rs` had not
been committed.

**Why** — a spawn request waited for a dashboard to be open.

**Evidence** — `cargo test`, clippy and the new `tests/broker_headless.rs`. NOT run: a real tmux
session with a real agent under `pmtui broker`.

**Follow-ups** — nothing starts the broker yet; `pmd` could.

## 2026-12-29 — pmd publishes a session's scheduled run

**What changed** — `src/job_engine/appointment.rs` is new: each tick of an Autopilot row checks
`Config::schedule`, stamps the day, and publishes one spawn request. `docs/SPEC.md` "Guarantees for
a Spawn Request" now allows that. See `docs/decisions.md`, "pmd publishes a scheduled run as a
spawn request" (2026-12-29).

**Why** — the schedule record existed and nothing fired it.

## 2026-12-26 — the guide teaches the coordinator report a reader now sees

**What changed** — `docs/GUIDE.md` gains what a coordinator's report means, since that report changed
shape in v0.4.12: the status line names the blocker holding the goal, `v` gives each child's state,
and the checkpoint holds the queue. It also says the coordinator must not invent an order, where a
child's evidence lives and how to read it, and that a child ASSERTS its evidence while git supplies
the branch and commit. The skill table gains an "It applies when" column and says how to make a
coordinator at all. `README.md` gains the release-pinned `npx skills add` form and a pointer into
the guide.

**Why** — v0.4.12 changed what a human reads on a coordinator's status line, and no document said so.
The guide's coordinator section predated the change, and nothing told a reader that a job answers
evidence or how to reach it.

**Evidence** —

- `cargo test` 3246 passed, `tests/repo_contract_test.sh` ok.
- The `README.md` link resolves: `docs/GUIDE.md:392` is `## Work with jobs and peers`.
- I nearly "fixed" README's claim of FOUR skills to five. `skills/pmtui-decider/SKILL.md` carries
  `metadata.internal: true`, so four is the count a user installs and the README was right.

**Follow-ups** — whether `npx skills add` installs `pmtui-decider` despite `internal: true` is
unchecked. If it does, the uninstall lines at `README.md` and `docs/GUIDE.md` leave that folder
behind, because both name only the four.

## 2026-12-26 — a coordinator learns to read what its children found

**What changed** — `src/spawn/prompt.rs` tells a job that `detail` is evidence its PARENT reads, not
only a person: the check it ran, what it observed, the artifact or commit holding it, and what stays
uncertain. `src/spawn/result.rs` matches the schema description to it. `skills/pmtui-spawn/SKILL.md`
names `.receipt.result.detail`, how to reach it later, and the second-child hazard of doing so.
`skills/pmtui-coordinator/SKILL.md` reads a child's evidence only when it changes a decision, and
reports which blocker holds the goal instead of listing states. `docs/INTERFACES.md` records that
the listing carries `summary` and not `detail`, and why.

**Why** — the owner asked for a coordinator that gathers findings from its children. The channel
already existed at 16 KiB and neither skill mentioned it once, so no child filled it and no parent
read it. → `docs/decisions.md`, "a child's evidence channel existed, and nothing told anyone it was
there".

**Evidence** —

- `grep -c detail` on both skills before the change: 0 and 0.
- `pmtui spawn --request-id <uuid> --json` answers `spawn: --message is required`, so the deep read
  I first proposed does not exist. I had inferred it from the `Envelope` struct without running it.
- `spawn_cli.rs:485-507` falls through to `publish_request` for a terminal receipt whose request
  file is gone, so a careless repeat makes a second child. Its own comment records that conflating
  the two questions "re-dispatched a task".
- MY FIRST DRAFT FAILED TWO GUARDS. `src/skills/tests/coordinator.rs:67` rejected `--wait` in the
  coordinator ("two copies will drift"), so the command moved to the dispatch skill.
  `src/skills/tests/spawn.rs:163` locates an error rule by its code, and my paragraph naming
  `request_conflict` captured that search and failed the assertion; the prose now names the conflict
  without the code.
- `cargo test` 3246 passed, `clippy --all-targets -D warnings` clean, `cargo audit` clean with the 5
  allowed warnings, `install_sh_test.sh` and `repo_contract_test.sh` ok, and the suite green with
  the decider hidden from `PATH`.
- `plain_language` passes, so both skills keep the 20-word sentence bound and take no em dash.

**Follow-ups** — a child's `detail` is an assertion, and nothing verifies it. The skills now tell a
reader to check a consequential claim against the named artifact, which is a habit and not a gate.
Binding a verdict to a commit is the deferred work in "a review endorses a commit, and nothing here
compares it to the head".

## 2026-12-24 — the integration fixture sweeps the servers a killed run abandoned

**What changed** — `tests/integration/pmtui_fixture.rs` gains `reap_abandoned_servers`, called once
per test process before it names its own sockets: it kills any `am-*-<pid>` tmux server whose
owning pid is dead, and deletes the socket file. New `tests/integration/fixture_reaper.rs` covers
both directions. No production source file is touched.

**Why** — teardown is `Drop`, and `Drop` does not run on SIGKILL, so a cancelled run leaves its
servers alive holding whatever their panes started. Found while checking for leaks after an
unrelated gallery run: five live scratch servers from four DEAD runs, one holding a `claude` REPL
started Dec 23 09:33 — alive 21 hours. The same class had already cost a 7h22m orphaned REPL
earlier in the same day, which makes it recurring rather than an incident.
→ `docs/decisions.md`, "a killed test run cannot clean up after itself".

**Evidence** —

- The leak, before the fix: `am-rsta-3744493`, `am-rsth-3744493`, `am-spwnesta-3603649`,
  `am-spwnesth-3603649`, `pm-l2-degrade-1571221` all answered `list-sessions`; runs 3744493,
  3603649, 1571221 and 2940286 were all `DEAD`; `pgrep -af claude | grep -c tmpwcYCTL` was `3`.
  Cleaned up by hand; only the real `pmd` socket was left live afterwards.
- `cargo test --test integration fixture_reaper -- --ignored --test-threads=1` — 2 passed.
- MUTATION CHECK: replacing the sweep's `Command::new("sh")…status()` with `let _ = script;` fails
  `the_sweep_kills_a_server_whose_owning_run_is_dead` with
  `am-reapchk-566288 names a dead owner and the sweep left it running`, and leaves
  `the_sweep_spares_a_server_whose_owning_run_is_alive` passing — so the kill half is really
  asserted and the spare half is not asserting a vacuous truth. Restored and re-ran green.
- NOT run yet at the time of writing this entry: the full required suite and the whole ignored
  integration leg. This change is test-only, but it runs inside the fixture every acceptance test
  builds, so the full leg is what proves it harmless.

**The fix was observed working on a live run.** While the ignored leg was running, the socket
directory showed its own two servers (`am-spwcancela/h-624463`, pid alive) KEPT and every dead
run's socket already gone — the spare half and the kill half, both in situ rather than in a test.

**Follow-ups** — none in code. The sweep covers `am-*`, which is every socket the repository
creates; it deletes an inert `am-*-<pid>` file too, because a dead owner whose server already
exited still fails `kill -0`. The 20 remaining pid-less sockets (`pmdog`, `pm-race`, `probe-a`,
`pmbindchk`, `esc-proof-*`) matched nothing under `tests/`, `src/` or `scripts/`: they were ad-hoc
servers started BY HAND during live-tmux testing, not by any code here. Deleted by hand, and
deliberately NOT added to the sweep — a fixture that deletes sockets the repository never created
would be reaching outside its own namespace.

## 2026-12-23 — a peer audit of the backlog, which corrected me five times

**What changed** — `docs/review-backlog.md` only. Open rows 8 -> 6. `pmtui-codex` reviewed all eight
at `56b4544`; I checked its two strongest claims against the tree before accepting any of it, and
both held.

**One row CLOSED, and I had checked the wrong thing.** The wrong-socket handover row is fixed:
retirement resolves and probes the RECORDED endpoint (`spawn_harvest.rs:108`), cancel does the same
and binds its `TERM`/`KILL` there (`:463,:479`), and regression controls exist for foreign
retire/cancel (`tests/spawn_jobs.rs:3219,3442`). Registry-wide broker ownership is intentional, not
the defect. I had verified this row's CITATIONS were still accurate and concluded it held — codex
asked whether the defect still manifests, which is the better question and the one I skipped.

**Five corrections to my own text and claims:**
1. I said twice that two rows were flakes with no captured panic. The `job_scheduler` row HAS its
   failing assertion recorded, in the row itself. Only `turn_end_hooks` lacks one.
2. That same row states a load/macOS/late-pane diagnosis as FACT. The stub clears at
   `job_scheduler.rs:936` and CI never established that nudge text displaced the label; the
   diagnosis is now marked as hypothesis, and the second `autopilot_dial` failure it bundles is
   flagged for separating.
3. Row 89's `Liveness::Gone` is obsolete, and — worse — its own suggested fix is REFUTED: the orphan
   sweep takes `Ready` receipts only and excludes listed rows (`spawn_harvest.rs:219-230`), so it
   cannot reach a listed row at all. It is reclassified as a diagnosed retention limitation.
4. I implied `d` clears such a row. It does not: a silent identity-bearing launch is refused
   (`session_ops.rs:1023-1042`), and `--launched-on` fills a missing ADDRESS, never a missing server
   ANSWER.
5. My replacement claim on the arm64 row was still too strong. Five samples do not make fifteen
   minutes a documented allocator guarantee, and "a retry eventually wins" is a promise the row
   cannot make. It now reads as an external availability risk.

**Also** — the forgeable done-signal row moved to a new "accepted bounds" section, since its blast
radius is traced and journaled and there is nothing left to decide.

**What I broke while fixing it** — closing the wrong-socket row deleted the section header BELOW it,
filing the codex turn-gate row under "two dashboards on one registry". Caught by reading the
structure back and restored from `main`; the emptied section is removed.

---

## 2026-12-23 — the release pipeline, and what the owner's screenshot showed that the API did not

**What changed** — `release.yml`'s two artifact pins: `upload-artifact` v4.6.2 -> v7.0.2 and
`download-artifact` v4.3.0 -> v8.0.2, both SHA-pinned with their tags.

**Why** — every darwin build warned that the old upload action targets Node.js 20 and is being
FORCED onto Node 24. The owner read that in the web UI; the API never showed it. When the forcing
ends, the upload breaks, every `build` leg's handoff to `release` breaks, and nothing publishes.
v6 is the release that moved to `runs.using: node24`; v7 and v8 are the matched pair that carries it
now.

**Checked, not assumed** — these are several majors apart and upload v4 was itself a breaking
redesign, so the inputs this workflow uses were read from each manifest AT THE PINNED SHA: `name`,
`path`, `if-no-files-found` on upload; `path`, `merge-multiple` on download; both `using: node24`.
download v8 also makes a digest mismatch an ERROR instead of a warning, which is kept deliberately —
a corrupted asset should fail the run rather than publish.

**What this does NOT fix, said plainly because it would be easy to present as progress** — v0.4.11
is tagged and still UNPUBLISHED. `build darwin/arm64` was cancelled three times, each at exactly
fifteen minutes with `steps=0`, which GitHub's own annotation attributes to macOS arm64 capacity.
A current upload action cannot publish when a build leg never receives a runner. The owner chose to
retry later rather than change runners, on the evidence that v0.4.10 published after one rerun on
this same label — so this is congestion, not an unsupported label, and my earlier guess otherwise
was wrong.

**Follow-ups** — the pins are verified by manifest inspection and NOT by use: only a real release
exercises upload and download together, so the next release is their first real test. The arm64
capacity row stays open with GitHub's annotations quoted in it. Backlog 9 -> 8.

---

## 2026-12-23 — v0.4.11, for the one fix the owner would feel

**What changed** — `Cargo.toml` and `Cargo.lock` to 0.4.11. `install.sh` is the authority on
versions and resolves the latest from GitHub, so nothing else moves.

**Why now rather than accumulating** — the decider-latch fix is the only thing in #233 the owner
would NOTICE: an Autopilot row that goes quiet and never recovers until pmd restarts. It reaches
them through a release and a reinstall, because they run the installed binary rather than this
checkout. Everything else in #233 guards against conditions their fleet does not currently have.

**What is in it** — #233: four of the five breaking rows fixed, the fifth dropped on the owner's
answer, nine defects three `pmtui-codex` review rounds found in those fixes, and two CI round trips
caused by my own fixes rather than the original work. Backlog 26 -> 7.

**The release rule that bit v0.3.11, and still applies** — nothing may merge to `main` while the
tagged commit's CI is still running. `ci.yml` sets `cancel-in-progress` on a group keyed by
`github.ref`, which is ONE group for the whole branch on a push to main, so the next merge cancels
the tagged run and `release.yml` reads that cancellation as a non-success. → `docs/decisions.md`,
"a release tag's CI gate is cancelled by the next push to main".

---

## 2026-12-23 — the two smallest real items, and one of them deleted code

**What changed** — the first two items after the owner's call that `--forget` is not worth building.
Branch `fix/two-smallest`, on top of #233.

**The probe-timeout bounds are now named for what a timeout MEANS there.** The row blamed an
uncaptured flake and deferred the fix, but its own comment said "only the hang case uses the short
bound" and that was wrong twice: two assertions used it, and the absent-binary case never consumes a
bound at all because `spawn().ok()?` fails with no child to wait for. `ok` is the only assertion that
can FAIL wrongly from a slow exec; `fails` can only pass for the wrong reason; `hangs` and `absent`
cannot be affected. The bounds are `no_timeout` (120s) and `timeout_is_the_answer` (300ms). The row
stays open: the panic was never captured, so which assertion flaked is still unknown, and this makes
the bound choice reviewable rather than claiming a fix.

**The endpoint is now read once per decision, and `row_endpoint` is gone.** Codex noted the cancel
path resolves an endpoint once and looks it up twice more to write receipts. Tracing the rest found
`stage` doing it too. All four callers already held a registry, so every reload was a second read
that could disagree with the first — three of them while writing a receipt recording where the child
ran. With the last caller converted the wrapper was dead, so it is deleted; a wrapper whose doc had
grown a warning telling callers to prefer the other form is better removed than documented.

**What it cost** — a net deletion in `spawn_harvest.rs`. No new tests: the behaviour differs only
when two reads disagree, which is a race a single-threaded test cannot stage, so the suite, coverage
and real-tmux passing unchanged is evidence nothing regressed and NOT evidence the race is closed.

**Follow-ups** — seven backlog rows remain, none of which demands a start on its own merits. #233 is
awaiting its last CI job and a merge decision.

---

## 2026-12-23 — CI failed three tests that pass on this machine, and the probe fix is why

**What changed** — `set_decider_binary_available` now PINS its answer and the probe's fresh
re-check honours the pin; the one test that wants a real `PATH` walk clears it in one line.
`AGENTS.md` gained the command that would have caught this before CI.

**What happened** — PR #233 opened green on every local gate, including coverage and the real-tmux
suite, and CI's `tests` job failed three probe tests. The cause is the probe fix itself: a probe
re-checks the decider binary and deliberately BYPASSES the cache, so the fixture's
`advise_binary = Some(true)` stopped covering that path and `binary_on_path` walked the real `PATH`
for `claude`. This devbox has it at `~/.toolbox/bin`; CI does not. The probe was refused,
`latch_off` stamped a fresh `latched_at`, and all three assertions moved together.

**Reproduced before fixing, and verified after.** `PATH=/usr/bin:/bin cargo test --lib
job_engine::tests::fallback` reproduces exactly those three and no others. With the pin they pass,
and the WHOLE suite passes under the same restricted `PATH` — so no other test carried the same
hidden dependency.

**What it says about "mutation-verified".** Those three tests were reported as mutation-verified, and
they were. Mutation testing asks whether a test fails when the code is wrong; it does not ask whether
the test passes for the right REASON. These passed because of a binary on my machine. That is the
fourth test this session that looked like coverage it did not have, and the first one caught by CI
rather than by review or by my own mutation runs.

**Follow-ups** — the two smallest real backlog items are still queued: the probe-timeout bound
principle in `turn_end_hooks`, and passing cancel's first endpoint value through instead of looking
it up twice more.

---

## 2026-12-23 — the third pass cleared the fixes and found a bug behind my own false claim

**What changed** — `pmtui-codex` verified the two things I could not check myself. My tmux absence
wording is correct for this code path, traced to upstream 3.6a `cmd-find.c:1085/:1227/:983`,
`cmd-queue.c:891-892` and `file.c:278`: stderr, newline-terminated, no prefix or suffix for an
ordinary unattached non-control client. The three manual-removal fixes hold and the no-socket guard
is correctly scoped, so chat removal still works.

**And my claim that both `endpoint_of` wrappers are safe on a read error was false.**
`launch_endpoint` is safe. `row_endpoint` also feeds SPAWN RECOVERY, which writes: `Unknown`
serializes as an empty socket and `write_receipt` replaces the file, so for a legacy row whose
receipt is its only placement evidence, a failed lookup could put an empty socket over the one
record of where the child runs. `precheck` now resolves through `try_launch_endpoint` with the
registry it already holds — which removes the redundant reload outright — and holds the phase on a
failed receipt read.

**What it cost** — about 20 lines, one new fallible wrapper, and a redundant registry load removed.

**WHAT THE TEST DOES NOT PROVE.** Mutation-testing shows the new regression does NOT pin the hold:
reverting it leaves the test green, because the frame-level disposition check holds an unreadable
receipt before `precheck` looks anything up. Both failure modes the hold closes are races a
single-threaded test cannot stage. The hold is correct by construction; the test guards the outcome.
That is written into the test's own comment and its decision entry, because the comment I first wrote
claimed more than mutation supported — **the third test this session that looked like coverage it did
not have, and the first two were caught by review rather than by me.**

**Follow-ups** — codex also noted cancel resolves an endpoint at `spawn_harvest.rs:378` and looks it
up twice more at `:530` and `:1061` to write receipts; neither second lookup licenses a kill, so this
is redundancy rather than a defect, and passing the first value through is the tidy-up. Not done.

---

## 2026-12-23 — the re-review found two blockers in the fixes, one hidden by my own test

**What changed** — `pmtui-codex` reviewed the FIVE FIXES from the round below, its own findings
being the spec for them. It confirmed 2 and 5 correct, and found two blockers plus a residual hole.
All three are fixed.

1. **The receipt was read TWICE.** My fix added a `receipt_lookup_failed` predicate and left
   `endpoint_of` to read again. A valid FOREIGN receipt on read one and an I/O error on read two
   answer "the read was fine" then "nothing names a server" — which admits a local vouch over a
   record naming somewhere else, the exact outcome the fix existed to prevent. **And my test could
   not see it**, because it kept the receipt bad throughout and so only ever exercised read one. I
   had asked codex specifically whether any fix was pinned only by a test sharing my assumption;
   this was one. `try_endpoint_of` now returns `Result<Endpoint>` from ONE read.
2. **The absence diagnostics were matched as substrings.** A kill of `pm-live` accepted an absence
   reported for `pm-live-old`, because one name is a prefix of the other, and any text merely
   mentioning `no current target` counted — including in a SUCCESS response that never printed
   `KILLED`. Codex checked upstream 3.6a `cmd-find.c` and measured both wordings on a private
   server. Whole lines now, and only on an unsuccessful status. My earlier wrong-name control could
   not catch the prefix case because its names did not overlap.
3. **The no-socket fix closed half its hole.** The attestation does now run for a socket-less driver
   whose row records an identity — but with neither a socket nor a `launch.server`, a row that NAMES
   an endpoint still got an unbound kill having passed nothing. That refuses now.

**What it cost** — five more tests, each mutation-verified. One of them pins the half the two-read
bug would have broken: a receipt that reads fine and names another server must beat a vouch.

**What this round is really about** — two consecutive reviews each found real defects in the fix
written for the previous review's findings. Every gate was green before each of them, including
coverage and the real-tmux suite. The gates test what I thought to test, which is the same blind
spot twice over; the review is what found the assumption itself.

---

## 2026-12-23 — the peer review found three defects in the fix itself

**What changed** — `pmtui-codex` reviewed the merged branch, which is the one thing neither agent
could review: the two fixes landed in the same function and each agent only ever saw its own half.
It cleared the interaction I was most worried about — no cross-wiring of a vouch to a foreign
incarnation on the production CLI, traced through `session_ops.rs:931-969` and `real.rs:1099-1108`,
and no tmux command delimiter in the accepted alphabets. Then it found three real defects in the new
code, all fixed here.

1. **`classify_bound_kill` read every non-`KILLED` reply after `BOUND` as absence.** `BOUND` proves
   who answered, not that the session was gone, and `AlreadyGone` satisfies `kill_is_settled`, so an
   ambiguous reply could have deleted files. It now requires `can't find session` AND the session's
   name, which is what the UNBOUND path has required since `real.rs:1049`. Binding the kill was
   meant to add evidence, not license a weaker reading of it.
2. **The reviewed target and the killed target could differ.** The caller's name comes from an
   earlier registry snapshot; the attestation uses the row reloaded inside `remove`. An id reused
   with a different root between the reads clears one session and kills another, on the same server.
   `remove` now refuses on that mismatch — which SPEC already required and a code comment denied.
3. **An unreadable receipt was indistinguishable from an absent one.** `--launched-on` made that
   difference load-bearing, because `Unknown` now also means "a person may name the server". A failed
   read refuses, and does not invite a vouch it would not honour.

**What it cost** — four test fixtures were hand-writing session names that disagreed with their own
rows, which is how defect 2's assumption survived; they now ask the registry, as the CLI does. Four
new tests, each mutation-verified: reverting its fix fails exactly it.

**AND THEN ALL FIVE WERE FIXED, not two of them.** I first recorded codex's remaining two findings
as backlog rows. The human challenged that — "why don't you fix the issue but increase the backlog" —
and the challenge was right, because I had taken each row's stated "fix shape" as the only option:

4. **A driver reporting no socket skipped the identity attestation entirely** and handed back an
   unbound kill for a row that records an incarnation. Unreachable today, since `session_cli.rs`
   always passes a socket — which is the kind of claim that rots, because the guard would vanish
   silently the first time a destructive path met such a driver. Comparing sockets needs `ours`;
   proving an incarnation does not. One `Option` and a guard clause.
5. **A proved absence was still followed by a kill.** The row named the large fix — a
   session-instance stamp the row does not record — so I deferred it. The SMALL fix is better than
   both: if the launch's own server already proved the pane gone, issue no kill. That removes the
   window instead of narrowing it, and deletes code. `Reach::AlreadyEnded` carries it.

Neither had a test pinning the old behaviour, which is why nothing failed when I changed them; both
now have one, each mutation-verified against its own fix.

**What it cost** — backlog 7 -> 9 -> 7. The lesson is the one the earlier batch already recorded in
a different form: a row's own "Fix" line is a suggestion, not a bound. Two of these were cheaper than
the row claimed, and one was a simplification.

**What I got wrong** — I had the integrated tree fully green, including coverage, and was ready to
push. Three defects in my own new code were still in it, and the gates did not see any of them. The
review did.

---

## 2026-12-23 — two rows closed by deciding not to build them

**What changed** — no behaviour. `docs/review-backlog.md` lost three rows and gained a section.

**The headless-dispatch row is DROPPED on the owner's answer**: "I do not need spawn work to run
with no dashboard open." It moves to a new "dropped by the owner — do not re-derive" section, with
the sizing that an agent refused to start on, so the next reader does not re-derive a port nobody
wants. The honesty half shipped in 2026-12-20 and stays: `spawn --status` still reports a
receipt-less request as `unclaimed` rather than `children: []`.

**The forgeable done-signal row stays recorded, with its bound traced in code rather than reasoned
from.** `Attested::may_prune` is `matches!(self, Attested::ThisLaunchIsGone)`
(`app/spawning.rs:217`) and the harvest passes it straight into the destructive step
(`app/spawn_harvest.rs:189`), so a forged signal publishes a wrong answer and CANNOT delete a
checkout. The layout migration that would fix it properly is large and its payoff is bounded by
exactly that. I checked both line numbers myself instead of transcribing the claim.

**Also closed** — the two rows this branch's commits actually fixed, which the agents left for me:
`a destructive step opens its own connection` (c633bc6) and `a launched row nothing can place
cannot be removed at all` (d838528). And a stale header: the "observed, not yet diagnosed" section
said 17 and held 4. An emptied peer-review section was removed, since a heading with no rows reads
as an open group.

**What it cost** — backlog 10 -> 7.

**Follow-ups** — the done-signal row's own fix is still unbuilt and now says why. The `--forget`
verb remains unbuilt: a supervisor decision named it as the next row, but the owner has twice
questioned its value and a measurement found zero live rows that need it, so it is NOT started on
that recommendation alone.

---

## 2026-12-23 — the kill carries the identity instead of reconnecting by path

**What changed** — `Driver::terminate_bound` and `Driver::request_stop_bound` (`src/tmux/driver.rs`),
implemented in `src/tmux/real.rs` as ONE `if-shell -F` connection that tests `pid` and `start_time`
and holds the mutation in its true branch, classified by the markers both branches print
(`classify_bound_kill`, `only_on_server`, `plain_name`). `session_ops::remove` carries the attested
identity out of `reach_for_removal` as `Reach::EndIt { bound }`; the harvest's cancel passes
`recorded`. `request_stop`'s signal tail is now the shared `term_group`. Everything with nothing
recorded passes `None` and keeps the unbound call.

**Why** — `observe_server` cleared a server and `terminate` then opened its OWN connection to the same
ADDRESS. A socket path is an address, so the process behind it can change in between, and
`kill-session`'s stderr carries no `#{pid}` to notice. `Killed` ruled out silence and never
substitution.

**Evidence** — the three outcomes reproduced on this devbox (tmux 3.6a) before any code was written,
on a private socket, with a keeper session: wrong `start_time` → rc 0, `pmmismatch`, target ALIVE;
correct pair, absent target → rc 1, `pmbound`, `can't find session: nosuch`; correct pair, present
target → rc 0, `pmbound`+`pmkilled`, session gone, and the next invocation reports no server. Two more
measured here: a socket nothing listens on prints no marker (`error connecting to`), and a
live-but-empty server (`exit-empty off`) with a MATCHING identity prints `pmbound` and `no current
target` — the case that settled reading markers rather than stderr. Five new tests
(`src/tmux/tests/bound_kill.rs`, `tests/integration/driver.rs`,
`src/bin/pmtui/tests/session_ops.rs`, `src/bin/pmtui/tests/spawn_jobs.rs`) and four mutations, each
failing the named test — listed in `docs/decisions.md`, "a kill reaches the server the probe cleared".
`cargo test`, `clippy -D warnings`, `fmt --check`, `cargo audit` and the real-tmux acceptance suite
all run. Local coverage was NOT read as a verdict (no `rustup` here).

**Follow-ups** — `fork_core::discard`, the `job_engine` reaps and `daemon::reap` still kill unbound,
each for a reason recorded in the decision; binding `job_engine` needs `StepHandle.server` threaded
through `JobRun`, which is its own change.

---

## 2026-12-23 — the row nothing could place now has an exit, and it is a person's own answer

**What changed** — `session_ops::remove` takes `launched_on: Option<&str>`, and
`reach_for_removal` substitutes it for `Endpoint::Unknown` on a launched row — one arm, one place.
`pmtui session --remove --yes --launched-on <socket>` passes it; `App::remove_project` passes
`None`. The refusal now names the command that clears the row. Docs: `SPEC.md` (the removal rules),
`INTERFACES.md` (the modifier), `GUIDE.md` ("A row `d` will not remove"), `decisions.md`.

**Why** — `docs/review-backlog.md`, "a launched row nothing can place cannot be removed at all":
`remove` refused such a row and the harvest would not retire it either, so nothing could clear it.
The refusal is correct — dropping the row anyway destroyed a running child's checkout on 2026-12-21
— but what was missing is one FACT, not a verb. A person can read their own tmux servers.

**What this is not** — not `--forget`. It kills and deletes what any removal does, and asserts
nothing about whether the child still runs. The harvest is untouched and still will not retire a row
it cannot place. The five gates in
`docs/superpowers/specs/2026-12-22-forget-a-row-without-deleting-its-work.md` are all still open,
and the affected population is still zero rows on this machine.

**Evidence** — four new tests in `src/bin/pmtui/tests/session_ops.rs`
(`a_person_who_names_the_server_can_clear_a_row_nothing_could_place`,
`a_vouch_for_another_server_refuses_here_and_kills_nothing`,
`a_vouch_never_overrules_the_server_a_row_records`,
`a_vouched_socket_answered_by_a_stranger_is_still_refused`) plus
`launched_on_qualifies_remove_and_nothing_else` in `tests/session_cli.rs`. With the one-arm
substitution reverted to `Endpoint::Unknown`, THREE of the five fail — the clearing test, the
wrong-server refusal and the stranger-identity refusal all get the blanket refusal instead, which
names neither server. The two that still pass are the ones that must: the flag's parsing, and
`a_vouch_never_overrules_the_server_a_row_records`, whose row is placed by its own record and so
never reaches the substituted arm. The loss the original refusal prevents is pinned by
`remove_refuses_a_launched_row_that_records_no_server`, which is unchanged and green with the fix
in: without a vouch the row is still refused, nothing is killed, and the row stays.
`cargo build --locked`, `fmt`, `clippy -D warnings`, `cargo test`, `cargo audit`,
`tests/repo_contract_test.sh`, `tests/install_sh_test.sh` and the ignored integration suite all
green.

Also driven over REAL tmux on a scratch socket and a scratch registry, against a hand-written row
with `state: started` and no `socket`: no vouch refuses and keeps the row; `--launched-on` on
`--pause` is exit 2; a vouch naming a server this invocation is not driving takes the ordinary
"runs on tmux server X, not Y" refusal and keeps the row; a vouch naming the driven server answers
`{"state":"done"}`, exit 0, and the row is gone. The dashboard was NOT driven: nothing it draws
changed, and the one behaviour change is reachable only from the CLI.

**Follow-ups** — the backlog row stays open for the verb it names: `--forget`, an abandonment
receipt state, and the refusal of an unsafe manual removal (row 2 of that spec) are untouched. The
dashboard still cannot clear such a row by keypress, by design.

---

## 2026-12-23 — v0.4.10, and three plans dropped on evidence

**Released v0.4.10** (`cd83063`, 5 assets). The first release run CONCLUDED AS FAILURE — `build
darwin/arm64` was cancelled, so the `release` job was skipped — and I reported it as healthy because
I read that job's `queued` state instead of the run's conclusion. The human caught it. Recovery was
the documented one: `gh run rerun --failed`, no re-tag, because `verify` and CI were already green on
the tagged commit. The rule in `AGENTS.md` covers a release cancelled by a later MERGE; this one was
cancelled by runner availability, and the recovery is the same.

**Three planned tasks dropped, each on a measurement rather than an opinion.** All three were plans I
had already stated, so this entry exists to stop them being re-queued.

- **The `--forget` verb.** `d` already removes rows. `session_ops.rs:991` refuses only when a launch
  got past `pending` AND nothing records its socket. `LaunchRecord.socket` landed 2026-12-21, and the
  live registry has ZERO rows with any launch record — so the verb has no users. Its own row already
  said "a recovery exception rather than an ongoing state"; I had read that and queued it anyway. Do
  not start it, and do not start the registry forward-compatibility work it needs, until a row that
  `d` actually refuses is SEEN.
- **The registry catch-all (gate 1 of that spec).** Measured: an unknown `ProjectEntry` key does not
  survive a load→save round-trip. But every field dates to the initial commit, so nothing has ever
  been dropped — a latent prerequisite, not a live hazard, and I had presented it as the latter. Note
  the asymmetry for whoever does add a field: the LEDGER refuses unknown fields (an old pmd fails
  loudly, erasing nothing) while the REGISTRY silently drops them.
- **The "remote trio".** Justified as affecting this fleet; `pmtui.json` here is
  `{"theme": "catppuccin-mocha"}` with NO hosts, and there is no spawn history on this machine. The
  three rows are also not one group — the third is two dashboards on one registry, not a remote at all.

**The `s1_steady_progress` flake did not reproduce: 0 failures in 40 full-suite runs under a 24-way
fork/CPU load**, panics captured with backtraces, no panic files written. Row closed. Reading
established only half a mechanism — `marker_is_mid_write` compares the marker mtime against REAL wall
clock with a 1s grace, deliberately, while the scenario drives a FAKE clock, and `s1`'s last step
leaves 2s against that 1s grace. But load makes `mtime.elapsed()` LARGER, which clears the grace more
easily, so that story does not produce the observed `left: 3, right: 4`. Recorded rather than patched:
`set_marker_mtime` already exists for the fake-clock base, and swapping to it blindly would defeat the
write-race guard the grace exists for.

**Follow-ups** — a leaked `pmd` and a live `claude` REPL from a deleted agent worktree are still
running; auto mode refused the kill and it was not routed around. 14 rows remain and none of them
earns a start on its own merits right now.

---

## 2026-12-23 — clearing the backlog, and what clearing it actually found

The human asked for every open row fixed and validated in ONE PR. This entry is the batch. Branch
`fix/clear-the-backlog`. Backlog 26 -> 14 so far.

**The headline is a LIVE defect the human reported, not a backlog row.** "When I am on autopilot,
claude sends me something to input, but the autopilot decider doesn't work on it." `pmd.log` had the
answer: `start-up`'s decider was LATCHED OFF after "3 consults in a row were unusable", and the three
refusals were three DIFFERENT questions, one of which the decider correctly declined as human-owned.
`SUPERVISOR_MAX_REFUSALS` was never scoped to one decision despite its own doc saying it was.
→ `docs/decisions.md`, "three right refusals are not a broken decider".

**What landed, mine**

- The refusal streak keys on the consult question; `pmd doctor` reports a latched row with its reason.
- The poison pause no longer says "(corrupt state?)" about a ledger a NEWER pmd wrote — measured on
  this session's own row with `human_held_for`.
- `PaneDialog::floor_text`: the authority floor takes the UNION of both wrap joins, so a mid-word
  wrap cannot hide a marker. The row had assumed pane width was the only way out.
- `reap_consult`, and three operator-facing strings that were false.

**What landed, from five subagents in isolated worktrees** — each verified here before merging, and
each asked to report a refutation as a valid outcome:

- 20 ETXTBSY sites (not the row's 29) share the library's exec guard by `#[path]`, not a third copy.
- `terminate` asks the listing when tmux names no target, so a live-but-EMPTY server is an absence
  rather than a failure. I reproduced the tmux measurement myself; it needs `exit-empty off`, which
  the row did not know.
- One of three "silence-collapsing readers" guarded, two REFUTED: `child_terminal_running` has one
  caller, and `activity.rs` never held the code its line number named.
- The `remote::tests::fleet` flake row was already fixed by #206 twelve days after the row was
  written. Closed on dated `git log -S` evidence, not on its 110 clean runs.

**The finding that changes how this file should be read.** Six of the twelve rows closed in this batch
needed NO code: four were already fixed and nobody deleted them, and two were decisions whose every
mechanical route the row itself had already refuted. `docs/review-backlog.md` says "tick and delete";
that has been neglected, so a third of the "backlog" was bookkeeping debt. Before measuring or fixing
a row, check whether its own text already says FIXED, and check `git log -S` for its mechanism.

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -D
warnings` (0), `cargo test` (1410 lib + 1738 bin + 38 + 20, 0 failed), `cargo audit`,
`tests/install_sh_test.sh`, `tests/repo_contract_test.sh` all green on the integrated tree. Real-tmux
and coverage are the two that must run on the FINAL integrated tree and had only been run per-worktree
when this was written.

**Follow-ups** — a latched decider still has no reset path (its own row). On an unanswered socket a
child's parent still gets a final `outcome_unknown` rather than a retry; only the sentence is true now.
`AlreadyGone` does not compare server identity. All three need a fourth `ServerAnswer` variant shared
by every reader of the type.

---

## 2026-12-23 — the prescribed fix was wrong, and three strings were false

**What changed** — `src/job_engine/supervisor.rs` gains `reap_consult`, which centralises the four
consult `terminate` calls, keeps `Killed::Unconfirmed` NONBLOCKING, and logs one terse line so a
leaked `pmsup-*` pane is attributable. Three operator-facing strings are corrected: "no answer
**collected** within {N}s", "the deadline was extended once for an attached human and still expired
after {N}s", and "the consult recorded no usable exit code".

**Why** — `docs/review-backlog.md` prescribed guarding those four sites against `Unconfirmed`. None
of them acts ON the kill: each holds its own evidence and terminates as cleanup afterwards, so the
guard would only make the decider refuse more often. The row's reads were right and its prescription
was a regression.

**Evidence** — `pmtui-codex` ran the cases in a scratch copy of the scheduler rather than reading
them. A valid nonce-bearing verdict with exit 0, written before the clock passed the deadline, still
recorded "no answer within 210s" and still counted streak 1 — the deadline runs before `observe`, so
it only ever proved pmd did not COLLECT an answer. An attach at +10 with a detach at +11, left to
expire, told that human they had been attached for longer than 210s. And `Observation::Orphaned`
covers a corrupt done-signal on a LIVE session (`tmux/driver.rs`), so "the session died" was
unsupportable. 60 supervisor tests pass;
`an_unconfirmed_reap_does_not_change_what_a_timed_out_consult_records` fails when `reap_consult` is
mutated to refuse on `Unconfirmed`, which is the backlog's own prescription.

**My second wrong turn in the same row.** Having rejected the guard, I proposed exempting
`Unconfirmed` from the no-result streak, on the theory that an unreachable socket latches the decider
off in three consults — and wrote a test asserting it. Both halves were wrong: `advice_failed` is the
consult-DELIVERY circuit breaker and a transport fault is what it exists to count, a kill can fail
after a genuine no-result or a successful exit with nothing here to separate them, and
`ensure_session` runs first and treats an unreachable worker as absent, so a lost socket latches on a
failed SPAWN rather than needing three timeouts. The test was deleted rather than retitled.

Also closed a STALE row in the same pass: "a remote peer named, not its id" was fixed by #229
(`a_cross_host_name_is_refused_with_the_id_and_spends_no_hop`) and nobody deleted it.

**Follow-ups** — the leaked-pane bound on an unreachable socket is still only the consult's shell
`timeout`; nothing reclaims such a pane. Backlog 26 -> 24.

---

## 2026-12-23 — three warnings that were wrong about their own row

The tail of the same batch. Each of these told a human something untrue and asked them to act on it.

**What changed**

- `src/state/turn_signal.rs` — `turn_signal_health` now needs a RATIO as well as the absolute
  `TURN_SIGNAL_LAG_MAX`: `TURN_SIGNAL_SHORTFALL_NUM/DEN` (1/5). A long session is judged on its
  rate, a short one keeps the floor.
- `src/doctor/checks.rs` — `inspect_turn_signal` takes the expected `Engine` and PASSES on codex,
  carrying BOTH counts and telling an absent signal from an unreadable one: "(1 fired, 40 reports)",
  "(none yet, 7 reports)", "(unreadable: …, N reports)".
- `src/job_engine/drive.rs` — the `Partial` stop reports its two counts instead of naming a cause,
  and is only attributed to the hook when `turns <= turn_count_at_nudge`.
- `src/bin/pmtui/keys.rs`, `bindings.rs` — in `Normal` mode `Esc` clears a non-empty status and
  quits only with nothing to dismiss. `q` is unchanged.

**Why** — `turn_signal_health` called the repository's own 661/668 fixture `Partial`, and
`drive.rs:591-594, 628-632` then said "pmd misses most turn ends … restart the session" at 98.95%
present. `pmd doctor` warned about a codex row's turn signal, which the engine owns and pmd cannot
repair. And a remote row's `e`/`w` refusal opens no overlay, so the next `Esc` quit the dashboard.

**Evidence**

- 0 of 5 real codex sessions missed their conversation id (laptop, codex `0.179.0.1081`, pmtui at
  `11667c3`): each wrote a UUID matching that run's newest rollout thread, `turn-complete` 1 byte,
  5/5. So the codex signal is not broken on a fresh first turn — it is simply not pmd's to warn
  about. The same runs found the "Hooks need review" dialog returns on EVERY launch and that its
  option 3 does NOT stop pmtui's own notify hook.
- The same 0/5 RETIRES the backlog row "a missed notify loses the conversation id, and the next
  launch starts a NEW conversation" (`src/worker/launch.rs:722`). Its fix was blocked on exactly this
  measurement, and the measurement says the path does not fail on a fresh first turn. Not covered:
  resumed sessions, long or tool-using turns, and Autopilot under pmd.
- The `Esc` bug was reproduced twice from the laptop's dashboard against this devbox: `e` on a
  remote row, 0 overlays open, one `Esc` exits. The laptop picked the general status rule over a
  dismissable overlay, on the grounds that an overlay would also capture `Enter`.
- Mutations killed: removing the ratio fails `a_long_session_missing_one_percent_of_its_turns_is_healthy`;
  removing the absolute floor fails three older tests; removing the codex arm fails
  `a_codex_rows_turn_signal_is_advisory_rather_than_a_warning`.

**Reviewed by `pmtui-codex`, which refuted three of my own claims before this landed.** It read the
working tree and reported: the ratio did NOT make the `drive.rs` wording honest (80/100 still said
"misses most turn ends"), so the SENTENCE changed too — the stop now reports both counts and says
the agent may be mid-task, with a test that asserts "misses most" is gone. The codex doctor pass had
thrown away its denominator (`unwrap_or(0)` made 1-of-40 and 1-of-1 read alike, and a metadata error
read as zero), so it now carries both counts and tells absent from unreadable, with two more tests.
And it reproduced a genuinely invisible `Esc` in real tmux at 80x7 — better evidence than the narrow
keybar I had reasoned to — while correcting my mechanism: staleness is consulted only in
`keybar_layout`'s non-`Normal` arm, so it is not involved.

Then it refuted a FOURTH claim, this one defending the first fix. I argued a
`turn_count_at_nudge` gate would be dead code and declined to add it; codex traced the reachable path
(`report_debt_backstop` at `drive.rs:406` returns before the byte is read at `:423`, so the ceiling
fires with `turn_finished_since_nudge()` true) and pointed out that the repo's own intermittent-hook
test is in exactly that state. My replacement wording therefore said "pmd saw no turn end" about a
session whose signal had just grown from 0 to 1. The gate is in, the wording says "none since pmd
last nudged it", and the test is split three ways — a before-nudge control, an after-nudge
counterexample, and an absent baseline — with both mutation directions killed.

**Follow-ups** — the windowed-count instrument for `turn_signal_health` is still the better one and
is not built; it needs per-report history `AgentLoopState` does not keep. 20% is an explicitly chosen
lifetime advisory threshold, uncalibrated as a detector of a present failure: from 1000/1000 with no
further bytes, 1000/1250 is the first `Partial`, and if the outstanding wake produced no report
either, neither counter advances and that crossing never comes. `Esc` dismissal is not scoped to the
status the frame displayed. The every-launch codex hooks dialog is recorded and NOT fixed: answering
it automatically is a trust decision the design forbids. The 0/5 covers fresh first turns only.

---

## 2026-12-23 — one batch: silence, a cross-host name, a contended lock

Four changes in one PR rather than four. The per-SITE investigation still earned its keep — three of
today's rows turned out not to need the fix they prescribed — but the per-PR shipping did not, and
five gate cycles went where one would have done. Human called that out.

**1. `tmux::observe` — silence is not an orphan.** Swaps `is_alive` for `observe_server`, compares
the identity the launch recorded, and adds `Observation::CannotObserveYet`, which
`supervisor.rs:658` retries in the same arm as `Running`. Traced by `pmtui-codex`: `has-session`
answers `Ok(false)` for an unreachable socket and a finished session alike, so a decider consult was
abandoned before its deadline and counted toward the three failures that latch the decider off.

**2. A cross-host name is refused with the id, and spends no hop.** Measured from the laptop pmtui
against `36b7112`: `--to pmtui-claude@<host>` answered "is gone from the list" for a LIVE peer, and
the refusal advanced the sender's hop count. One change above the hop ledger closes both.

**3. A contended lock is not a live owner.** `daemonctl` and `takeover::claim` now retry, as `pmd`
already did on the same path. Filed as two test flakes; it was a production hazard —
`ensure_daemon` could report "belongs to another registry" and start no daemon.

**4. `PM_TEST_TRACE: 1` in CI's real-tmux step, and the codex probe prints its exit status.** Both
turn on diagnosis that already existed. The probe row asked for stderr, which was never missing;
the gap was HOW the child died, and `status` renders `signal: 9` versus `exit status: 101`.

**Evidence** — `fmt --check` clean, `clippy --all-targets -D warnings` 0, `cargo test` 1734 + 1394 +
38 + 19, 0 failed. Mutations: three on `observe`, each caught by a named test.

**5. `HoldReason::Draft`.** An idle pane holding the human's own unsent text was reported to that
human as "agent working". Now "your unsent draft" — at all THREE hold sites, not just the nudge path,
and never for a dialog or a streaming agent. `pmtui-codex` found both of those after the first cut,
and `tmux::styled_activity` is deleted: discarding the styled frame was its only job and that was the
bug.

**6. The multi-choice stub stops drawing its dialog once answered.** Its caveat — that this could
turn the flaky test permanently red — was MEASURED, not deferred: 6 of 6 passes on the single test.

**7. Backlog hygiene.** The two `takeover.rs:268` rows were one finding; merged. Both its prescribed
fixes were wrong, and so was my own earlier correction to the `pmd.rs:744` row, which stopped one
step short of the inherited-descriptor mechanism. Section count corrected 29 -> 25.

**8. Two failure messages now print evidence from the moment that failed.** `autopilot_dial`'s early
assertions printed `off_pane`, captured after an unconditional 35-second sleep that only runs when
those assertions already passed — so a CI failure was diagnosed against a pane that could not speak
to it. `ui_gallery::await_pane` polled every 100 ms and discarded every capture, then took one fresh
one after failing, so it could not tell "never rendered" from "rendered, then scrolled". It now
reports every distinct pane it saw.

**Follow-ups** — none held back. An earlier draft of this entry deferred items 5 and 6; the human
asked why, and neither reason survived the question: one was a caveat I could measure in ten
minutes, the other was already covered by the gate cycle this PR pays for anyway.

## 2026-12-23 — a reaped count means a kill this process made

**What changed** — both reapers in `daemon/reap.rs` count only `Killed::Confirmed`.

**Why** — `.is_ok()` counted `Unconfirmed` as reaped. I had recorded this as not worth fixing;
`pmtui-codex` refuted the reasoning — listing the sessions moments earlier proves only that the pane
existed then.

**Evidence** — `fmt --check` clean, `clippy --all-targets -D warnings` 0, `cargo test` 1732 + 1391 +
38 + 19, 0 failed, `repo_contract_test.sh` ok. Two mutations, and the second survived the FIRST
version of the test: scripting a kill that reaches no server excludes `Unconfirmed` and `AlreadyGone`
alike, so a `kill_is_settled` filter passed. The test now also scripts an answering server that names
the target absent.

**Follow-ups** — `pmtui-codex`'s observation-layer finding at `supervisor.rs:672` is recorded on the
`three more readers collapse silence` row; it is not a kill-path problem and must not be fixed as one.

## 2026-12-23 — a discard that proved nothing keeps the row

**What changed** — `fork_core::discard` refuses on `Killed::Unconfirmed` as well as `Err`. Corrects a
false claim in yesterday's entry and in PR #226: `fork_core.rs` DOES exist, at
`src/bin/pmtui/fork_core.rs`, and its line 523 is a real destructive caller.

**Why** — `discard` removes the staged row and the reserved state directory. Its own doc says a
terminal it could not stop keeps its row, because removing the row would hide a live process; an
`Unconfirmed` kill is that case wearing an `Ok`.

**Evidence** — `fmt --check` clean, `clippy --all-targets -D warnings` 0, `cargo test` 1733 + 1390 +
38 + 19, 0 failed, `repo_contract_test.sh` ok. One mutation, caught by
`a_fork_whose_kill_proved_nothing_keeps_its_disabled_row`.

**How the false claim happened** — the existence check used `src/bin/pmtui/app/fork_core.rs`, a path
the backlog row never gave. A wrong path reports "no such file" the same way a deleted file does.
`grep -rn "fork_core" src` finds it at once.

**Follow-ups** — four `supervisor.rs` decider reaps remain, deliberately; see the row.

## 2026-12-22 — an abort that proved nothing records nothing

**What changed** — `JobScheduler::abort` routes both kills through `settled_kill`, which refuses on
`Killed::Unconfirmed`. `FakeDriver::unconfirmed_terminate` arms an `Ok` kill that leaves the session
ALIVE. The five decider-consult reaps are unchanged, on purpose.

**Why** — `abort` exists to stop the agent editing and then records an end. On an unconfirmed kill it
recorded an end for a terminal that may still be running.

**Evidence** — `fmt --check` clean, `clippy --all-targets -D warnings` 0, `cargo test` 1732 + 1390 +
38 + 19, 0 failed, `repo_contract_test.sh` ok. Two mutations, both caught by
`abort_refuses_when_nothing_proved_the_loop_session_was_killed`. Read, not run: both `abort` callers
in `daemon/mod.rs` already handle `Err` conservatively, so the refusal strands nothing.

**Follow-ups** — five of the ten callers that backlog row names are still unguarded, deliberately:
they reap a decider consult, which leaks a pane rather than destroying work. Each wants its own
evidence.

## 2026-12-22 — a kill on a stranger is not a kill

**What changed** — `reach_for_removal`'s `Endpoint::At(_)` arm verifies the ANSWERING SERVER against
the identity the launch recorded, through `attest`, before anything is killed. `attest` and `Attested`
widen to `pub(crate)` so the identity rule has one home. Scoped to `launch.server.is_some()`.

**Why** — a socket name is an address. `pmtui-codex` reproduced a removal taking a live job's checkout
against a stable replacement server at the same name, where the kill answered `AlreadyGone` and so
satisfied `kill_is_settled`. That predicate rules out silence and cannot rule out substitution.

**Evidence** — `fmt --check` clean, `clippy --all-targets -D warnings` 0, `cargo test` 1732 bin + 1389
lib + 38 + 19, 0 failed. Three mutations killed by three distinct tests. One of them found that the
scoping test was passing for the wrong reason: it used the shared `fixture()` row, which has no launch
and so never reaches the guarded arm, and it stayed green when the guard was widened to every launched
row. Rebuilt around a real chat child.

**The backlog row it closes, and what that row got wrong.** `session_ops.rs:911, :1004` — "manual
removal routes around the new safeguard" — is deleted: both of its actionable parts landed. Its stated
reason for surviving was that refusing an operator's explicit removal "needs a verb that forgets a row
while keeping its artifacts, which does not exist", and `pmtui-codex` answered that directly — ship
the refusal without it, and name the kept paths instead. 29 open rows.

**Follow-ups** — the probe-then-kill race is NOT closed: the kill opens a second connection. Its fix,
measured by `pmtui-codex` and reproduced here, is on the `terminate, request_stop` backlog row. The
forget verb stays refused, and this change does not need it.

## 2026-12-22 — a kill nobody answered is not a kill

**What changed** — `Driver::terminate` returns `Killed { Confirmed, AlreadyGone, Unconfirmed }`
instead of `Result<()>`, across nine driver impls. `session_ops::remove` refuses on `Err` and on
`!kill_is_settled` with a distinct message each. The harvest's cancel arm matches the variants
explicitly, so a new variant is a compile error rather than a silent `cancelled`. Two new backlog
rows record what this does NOT fix.

**Why** — `pmtui-codex` reproduced a data loss against `aedc818`, with the previous guard already in
place: it moved a live child's socket pathname with no replacement server, verified the pane alive,
and `session --remove --yes` still returned 0 and took the checkout and the row. `error connecting
to` is normalised to success for idempotence, so it never reached the `Err` guard.

**Evidence** — `cargo test` 1727 bin + 1388 lib + 38 + 18, 0 failed. `clippy --all-targets -D
warnings` 0. `fmt --check` clean. `repo_contract_test.sh` ok, `install_sh_test.sh` ok. The real-tmux
`terminate_separates_a_kill_from_an_absence_from_a_silence` drives all three variants off real
stderr; each of the three branches was mutated in turn and each failed exactly one named assertion.
Removing just the `!kill_is_settled` arm leaves the earlier guard's own test passing and fails
`remove_refuses_when_no_server_answered_the_kill`. NOT RUN: `coverage_test.sh` locally — its absolute
numbers are CI's, and CI's `tests` job covers it.

**Coverage caught a third untested arm, and the fake could not express it.** CI's `tests` job failed
at 94.9477% LINES on `spawn_harvest.rs` — the `Unconfirmed` cancel arm had no test. The local run
reproduced CI's figure to every digit, so this was verifiable here rather than only in CI. The first
attempt failed on "the kill was attempted": `FakePane::unanswered` also silences `observe_server`, so
`attest` never says `StillRunning` and the cancel path never reaches its kill. The state that needs
covering is a server that answers every observation and a kill that proves nothing, which is now
`FakePane::unconfirmed_terminate`. Mutating the arm to `CancelStep::Killed` fails the new test. Two
`terminate` arms real tmux cannot be made to emit — an absence naming another session, and a wording
in no arm at all — are covered through a stub `tmux` binary, since `TmuxDriver::tmux` is a public
field; three mutations, three distinct failing assertions.

**Follow-ups** — two recorded, not fixed. A live but EMPTY server answers `no current target`, which
names no session and so reaches `bail!`; `pmtui-codex` refused the add-a-substring fix, and the
identity-aware listing is what settles it. And six destructive callers (`fork_core.rs:523`,
`job_engine/fallback.rs:86`, `supervisor.rs`, `mod.rs`) still branch on `Err` alone. Substitution is
untouched: `reach_for_removal` still compares socket NAMES.

## 2026-12-22 — the backlog loses three rows, and the kill row gains a reproduction

**What changed** — `docs/review-backlog.md` only: three rows removed, one sharpened. 32 open rows to
29. Their substance is recorded here, which is where a closed or refused row belongs.

**Why** — a backlog row earns its place by telling the next agent to do something. A row whose fix
has landed, or been refused, or was never planned, costs a reading and returns nothing.

**The three removed, and where each went.**

1. **`src/tmux/real.rs` · `liveness` · "a socket path is an address, not a server process"** — its
   fix is BUILT. `pmtui-codex` specified binding the observed server to a process incarnation at
   launch, taking the identity and the listing from ONE responding server, and accepting a negative
   listing only from that same incarnation. That is `observe_server` returning
   `#{pid}:#{start_time}`, `attest` comparing it against `launch.server`, and `may_prune` admitting
   only `ThisLaunchIsGone` — with `Unverifiable` retaining the files, which is the row's own
   "rows launched before this evidence exists keep conservative retention". Its last caveat is met
   too: an empty `list-sessions` needed an UNCONDITIONAL identity in the same connection, and
   `observe_server` carries one.
2. **"chat children have no recorded incarnation"** — its fix was designed, reviewed and REFUSED the
   same day. → `docs/decisions.md`, "a chat child records no server incarnation, and that is
   correct". The CLAIM was true and stays true in that entry: `d`, `remove` and restart do operate on
   chat children; they are human verbs that do not read `Attested`, which is why a true claim did not
   make the fix right.
3. **`settle_without_row` · "two hold arms are unpinned"** — "Fix — none planned", recorded so the
   arms read as deliberate. That is a note about code, not work to do, and it belongs in the comment
   at the site rather than in a queue.

**And the row that got more important, not less.** `pmtui-codex` REPRODUCED "a kill that never
reached a server reports success" against `aedc818`, with no replacement server: an inert child still
working, only its private socket pathname moved, its pane independently verified. `session --remove
--yes` returned 0, `changed: true`, "proj: removed" — the original pane still alive, the checkout and
row gone. The connection error was normalized to `Ok(())` by `session_already_gone` BEFORE the new
`Err` guard could see it.

So "a kill that failed stops the removal" does NOT close it, and the reason my decision entry gave
for deprioritising it — that a terminate outcome can only ever be address-level — was right about
identity and wrong as a reason to retire the distinction. The fix does not need identity: it needs
MUTATION EVIDENCE. Exit 0 means an addressed server executed the kill; a connection failure or an
unclassified nonzero confirms no kill and must not authorize cleanup. Idempotent restart callers keep
`session_already_gone`'s behaviour, which is what it exists for.

`bash tests/repo_contract_test.sh` ok. Docs only.

**Follow-ups** — the unconfirmed-kill fix is the next change and is the most valuable thing open: it
is the only row with a reproduction attached. The substitution row stays separate from it on
`pmtui-codex`'s explicit instruction — a strict unconfirmed outcome fixes silence, binding the kill
to the expected server fixes substitution.

## 2026-12-22 — three backlog rows pointed at work already done or already refused

**What changed** — `docs/review-backlog.md` only. No code, no tests.

**Why** — going down the rows in order, verifying each claim against today's code before acting on
it, three rows turned out to send the next reader somewhere wrong. None of the three was visible
from reading the row alone.

- **chat children have no recorded incarnation.** Its `Fix` was verbatim the design that was written,
  reviewed and REFUSED this same day — `launch_interactive` reporting the identity the way
  `spawn_step` does. Acting on it would have cost someone the whole cycle: design, review,
  refutation. The row now carries the refusal, the three `LaunchKind::Job` gates that caused it, and
  the `AlreadyAlive` trap that survives it. Its CLAIM still stands and is marked as standing: `d`,
  `remove` and restart do operate on chat children; they are human verbs that do not read `Attested`,
  which is exactly why a true claim did not make the fix right.
- **manual removal routes around the identity rule.** Half of its claim had gone stale under my own
  change: "ignores `terminate`'s result" was fixed by "a kill that failed stops the removal". Noted —
  together with why that does NOT close the row, because in the measured case the replacement server
  answered `kill-session` perfectly well, so a kill aimed at the wrong server SUCCEEDS and there is no
  `Err` to refuse on. The remainder is the whole of it: a socket name is not an incarnation.
- **a launched row nothing can place cannot be removed at all.** Its fix is the forget verb, which is
  now designed and marked NOT BUILDABLE behind five gates. A reader would have started building it
  unaware. The row now points at the spec first.

**Evidence** — two more rows were read and correctly left alone, which is the other half of the
exercise. The held-seat budget row's claim is accurate — the frame hold at `spawning.rs:641` emits a
`note_once` and nothing else, while the discovery hold has a count and a status line — but the row's
own guidance says not to act until a frame-held job is seen in use, and it has not been.
`settle_without_row`'s unpinned arms are explicitly "Fix — none planned". Neither got a "still true"
annotation: adding confirmation noise to a well-written row is thoroughness for its own sake.

`bash tests/repo_contract_test.sh` ok. No `cargo` gate beyond that: no source, test or skill file
changed, and the one thing that would have needed it — a `.claude/skills/**/SKILL.md` edit — is not
part of this.

**Follow-ups** — 32 rows remain open. The pattern worth carrying: the backlog's CLAIMS are mostly
accurate, but their stated FIXES go stale, because a fix is a plan about the future and a claim is an
observation about the past.

## 2026-12-22 — deleting dead code found a property nothing was pinning

**What changed** — `Driver::liveness`, its default, the `Liveness` enum and `TmuxDriver`'s
implementation are gone (`src/tmux/driver.rs`, `src/tmux/real.rs`, `src/tmux/mod.rs`), with their
fake impls and tests. Two assertions moved rather than died: into
`observe_server_names_the_process_behind_the_socket` (`tests/integration/driver.rs`) and
`every_optional_probe_defaults_fail_safe` (`src/tmux/tests/driver.rs`). The backlog row is ticked and
deleted. Reasoning in `docs/decisions.md`, "a superseded probe is removed, and its measurements are
not".

**Why** — zero production callers, and the hazard is live rather than hypothetical: the terminate
audit two changes ago named `liveness` as the cautionary tale WHILE reaching for a probe of exactly
its shape. A documented, superseded, identity-blind API is the next reader's obvious choice.

**Evidence** — the row's own precondition was verified before acting, which is the discipline this
window kept earning. `observe_server`'s real-tmux test covers every case the deleted tests prove, in
a strictly stronger form including the live-but-EMPTY server that disproved the first `liveness`.

Then the cleanup turned up something the row did not mention.
`the_default_liveness_never_claims_an_absence_it_cannot_prove` pinned that a trait DEFAULT must never
promote a two-valued `false` into proof — and NOTHING pinned the same property for `observe_server`.
Checked, not assumed: `every_optional_probe_defaults_fail_safe` covers eleven other defaults and not
that one. So deleting the test would have removed the only coverage of the invariant, on the API that
replaced the one being deleted. A cleanup would have quietly cost coverage. It is now asserted
against `MinimalDriver`, in the test that exists for exactly this.

Gates: `cargo fmt --all` (two double-blank-lines the deletions left, fixed), `cargo clippy
--all-targets -D warnings` clean, `cargo test` 1726 bin + 1387 lib, 0 failed, failure NAMES captured,
and the ignored real-tmux suite.

**Follow-ups** — none. The row is closed rather than deferred.

## 2026-12-22 — a removal that could not kill went ahead and deleted everything

**What changed** — `session_ops::remove` refuses on a failed `terminate` instead of discarding it
(`src/bin/pmtui/session_ops.rs`), with `remove_refuses_when_the_terminal_cannot_be_stopped`
(`src/bin/pmtui/tests/session_ops.rs`) and a `failing_terminate()` builder on the test fake
(`src/bin/pmtui/tests/mod.rs`). Reasoning in `docs/decisions.md`, "a kill that failed stops the
removal".

**Why** — `let _ = driver.terminate(session);` threw away a genuine failure exactly like an
already-gone session, and `drop_row` then published a final `cancelled`, purged the session state
subtree and pruned a clean checkout while the agent was still running. Exit 0, "removed".

**Evidence** — the defect is shown, not argued: reverting the guard makes the new test fail with
`Removed { warnings: [], state_kept: false, row_kept: false }` — the row dropped while the kill
failed. A second mutation, `Retryable` for `Terminal`, fails the `is_retryable` assertion. All 61
pre-existing `session_ops` tests passed before the guard was added, which is itself the finding: the
branch was covered by nothing.

I went into this wake intending to build the backlog row's own fix — separating `terminate`'s
collapsed outcomes — and an audit briefed WITHOUT my conclusion said that fix is second, not first.
Two things sit in front of it: this ignored `Err`, which needs no new API; and the fact that
`kill-session`'s stderr carries no server identity, so a perfectly reported outcome is still
`Liveness`-grade and `Liveness` is already superseded for destructive decisions with no production
caller left. It also pointed at `liveness` as the cautionary tale for the shape I was about to
propose: added as a defaulted additive method, now dead. That is the third time this window that
asking without supplying an answer returned something I would not have found.

**A note on where the test lives.** `src/bin/pmtui/tests/session_ops.rs` is included by `#[path]`
from the production module, so it is `crate::session_ops::tests` and NOT a descendant of
`crate::tests` — `PaneInner`'s private fields are unreachable from it, which is why every knob those
tests use is a method. `failing_terminate()` follows that, rather than widening a field.

Gates: `cargo fmt --check` clean, `cargo clippy --all-targets -D warnings` clean, `cargo test` 1726
bin tests 0 failed with failure NAMES captured, and the ignored real-tmux suite.

**Follow-ups** — `docs/review-backlog.md`'s "a kill that never reached a server reports success"
stays OPEN. This does not close it; it records why its own proposed fix is second.

## 2026-12-22 — a test that would have passed for the wrong reason

**What changed** — one test,
`removing_a_job_with_a_clean_worktree_deletes_it_and_the_repository_forgets_it`
(`src/bin/pmtui/tests/spawn_jobs.rs`). No production code.

**Why** — the audit behind "the refusal nobody could read now names all three losses" (2026-12-22)
reported, as an aside nobody asked for, that NO test anywhere asserts a clean worktree is deleted by
`remove`. Checked and true: the three worktree-existence assertions in the tree cover a worktree that
could not be RECORDED, the dirty case that KEEPS, and an uncommitted outcome that keeps the ROW. The
destructive side — whose real-world failure, a removal pruning a running child's clean checkout, is
why that refusal exists at all — was described only by prose.

**Evidence** — the load-bearing assertion is "the repository forgot it", NOT `!wt.exists()`.
`git_worktree` puts the checkout INSIDE the session state dir, so the directory also disappears when
the state purge runs, and a filesystem-only test would pass whether or not `git worktree remove` ever
ran. That is not a guess; two mutations separate the two:

- Removing the prune entirely (`job_worktree(row).filter(|_| false)`) left `!wt.exists()` **passing**
  and failed ONLY `and the repository forgot it, which is what proves the prune ran`.
- Forcing `worktree::prune` to `bail` failed `and its clean worktree with it`.

So the first draft of this test would have passed for the wrong reason, and the mutation is what
showed it rather than a later review. Gates: `cargo fmt --check` clean,
`cargo clippy --all-targets -D warnings` clean, `cargo test` 1725 bin tests 0 failed with failure
NAMES captured, and the ignored real-tmux suite.

**A process note worth keeping.** This was first committed onto the previous change's branch, to
avoid two entries competing for the top of this file. That was the wrong trade: by the time it was
ready, that PR was fully green including coverage and real-tmux, so pushing would have discarded a
complete green run to save a conflict that merging first removes entirely. Merged first, branched
second, no conflict. Restoring the landed entry also mattered — the stash had re-applied this text
INSIDE it, which append-only forbids.

**Follow-ups** — `terminate`'s result is still ignored on the removal path, which neither this nor
the refusal change touches.

## 2026-12-22 — the refusal nobody could read now names all three losses

**What changed** — `reach_for_removal`'s unplaceable-row refusal (`src/bin/pmtui/session_ops.rs`)
is rewritten, and `remove_refuses_a_launched_row_that_records_no_server`
(`src/bin/pmtui/tests/session_ops.rs`) asserts each of the three losses and the leading id.
Behaviour is unchanged: the refusal still refuses, and nothing is killed or deleted.

**Why** — an independent audit found the sentence overclaimed one loss and omitted two, and reading
it myself found a third problem: it lands in `self.status`, which truncates, so at 80 columns a
person saw "nothing records which tmux server alpha was launched on. Ending a ter" and reached no
consequence at all. Full reasoning in `docs/decisions.md`, "a refusal names every loss it prevents,
and leads with the id".

**Evidence** — the audit was briefed differently from every other review this window: it got the
call path and was explicitly NOT given my conclusion, because `/delegate-and-verify` says not to
hand a reviewer one and I had been doing exactly that. It came back with two consequences I had not
found — the state purge, and the `cancelled` receipt whose `is_job_terminal` makes the wrong answer
durable — alongside the overclaim I had found. Each verified afterwards against `receipt.rs` and the
fixture before any edit.

Two mutations run, each killed by exactly one named assertion: replacing the receipt clause with
"do nothing else" failed `the refusal must name "answer its parent as cancelled here"`, and moving
the id back to mid-sentence failed `the refusal must lead with the id`. Gates: `cargo fmt --check`
clean, `cargo clippy --all-targets -D warnings` clean, `cargo test` 3171 passed 0 failed. This run
captured failure NAMES rather than counts, after last wake's single unreproduced failure went
unidentified because the grep took counts.

**Follow-ups** — the dead end itself is unchanged and still open: a row nothing can clear. The forget
verb that would close it is marked NOT BUILDABLE behind five gates. The audit also re-confirmed two
existing backlog rows it was not asked about — `terminate`'s ignored result, and no test anywhere
asserting that a CLEAN worktree is deleted by `remove`, so the old message's central claim was
untested in both directions.

## 2026-12-22 — a design was written, refuted, and withdrawn without being built

**What changed** — docs only. `docs/decisions.md` gains "a chat child records no server incarnation,
and that is correct". `docs/review-backlog.md`'s autopilot-flake row records the ten-run result. A
spec, `docs/superpowers/specs/2026-12-22-a-chat-child-records-which-server-started-it.md`, was
written and then DELETED rather than landed — the decision entry is what survives of it. No source
file changed.

**Why** — a chat child's `launch.server` is `None` for every one this build has launched, and the
spec argued that was a gap worth closing. An independent review refuted its motivation before any
code: every reader of an `Attested` verdict is gated on `LaunchKind::Job`, so the false reason string
the spec said a person would read cannot be printed for a chat child on any build; and the "never
prunable" it called a defect is the contract a broker test states in words. The spec's own mechanism
was sound, which is what made it dangerous — a correct implementation of a change with no reason to
exist, carrying a `Copy` derive change, a `.status()`→`.output()` switch, a stub that would have to
emit a new format, and one test that asserts exact slice equality on the very command it would edit.

**Evidence** — the two refutations were checked against the code rather than accepted: the three
`attest` call sites in `src/` are `spawn_harvest.rs:142`, `:272` and `:416`, gated by the
`LaunchKind::Job` filter at `:62-66` (covering `:142` and, via the `cancel_asked` arm at `:99`,
`:416`) and the `receipt.kind != LaunchKind::Job` refusal at `:219` (covering `:272`). All eight
file:line citations in the new decision entry were opened and confirmed one by one; a ninth — a
cross-reference to a decisions entry titled "forgetting a row is not deleting its work" — was found
to name an entry that DOES NOT EXIST and was replaced with the spec link. That is the third false
claim of this shape this series has produced, and the only one caught by its author.

The autopilot flake measured: ten consecutive runs of
`autopilot_dial::autopilot_off_stops_the_nudges_without_killing_the_session` on `main` at `fb6d16f`,
the tree CI failed one run of, came back 10/10 PASS. Linux local evidence is now 50 clean runs
against one CI failure, so the remaining difference is CI's environment against a local run — not the
platform, not the load. The loop's actual question is still open: nothing failed, so no pane was
captured, and whether the row label never appeared or appeared and was overwritten is unanswered.

The gallery ran at all three matrix sizes and wrote a complete capture set for each, which the
harness does not do for a size whose assertions fail. One suspected narrow-width defect was raised
and withdrawn in the same pass: at 80 columns the view tabs read as `1    2    0`, three bare digits,
in the plain capture — but the `.ansi` shows three reversed chips with the current view UNDERLINED,
which is the designed badge-only tier (`render/status.rs`, `TAB_MIN_W` 33 / `TAB_LABELS_W` 84) and
whose comment says the location cue must not be what narrowness removes. The plain text drops
exactly the styling that carries the meaning. `.claude/skills/pmtui-ui-testing/SKILL.md` gains that
as a gotcha, because the skill said to capture colours without saying when doing so is mandatory.

That skill edit then FAILED CI, which is worth recording rather than quietly fixing. An earlier draft
of this entry said no `cargo` gate was run "because no source file changed" — wrong, and wrong in a
way the suite catches: `src/skills/tests/plain_language.rs` enforces ASD-STE100 on every SHIPPED
skill, so a `.claude/skills/**/SKILL.md` edit is under `cargo test` exactly as source is. The gotcha
as first written tripped both `every_shipped_skill_keeps_its_sentences_short` (22 and 28 words
against a 20-word cap) and `no_shipped_skill_stacks_clauses_behind_an_em_dash`. Rewritten in short
sentences with no em-dash aside; `cargo test --lib skills::plain_language` is 4 passed, 0 failed.

The review did not build, test, or exercise real tmux either — its breakage claim about the `-e`
ordering assertion is read from the slice equality, not observed failing, and the decision entry
inherits that limit.

**Follow-ups** — The forget verb stays unbuilt behind its two open decisions; if it ever needs to
attest a chat terminal, the decision entry carries the `AlreadyAlive` trap and says the guard belongs
at the driver, not the broker. `pmtui-codex` has not appeared in the peer list this whole window;
every review here came from subagents.

## 2026-12-22 — a command that could not look does not get to say what you did

**What changed** — `run_cancel` (`src/bin/pmtui/spawn_cli.rs`) distinguishes `ErrorKind::NotFound`
from every other read failure. Absent means `invalid_argument`, "this session never asked for X";
anything else means `request_unwritable`, "rerun this command later".

**Why** — with the requests directory unreadable, both the receipt read and `request_file_present`
answered false, so `--cancel` asserted "this session never asked for request X" — a positive claim
about history, from a command that never managed to look. The spawn skill turns that code into
"nothing ran. Fix the argument, then retry with a NEW id" — so a transient permission fault made an
agent abandon the request id and dispatch under a fresh one, which the same skill forbids everywhere
else ("Never make a new id for the same task"). An earlier draft of this entry said the skill tells
the agent to stop and ask a human; that is MILDER than the truth, and an independent review caught
it. Found by an
independent review of the disposition change and recorded as a `docs/review-backlog.md` row; the
comment that row contradicted claimed the caller's own next write covers this, which holds for
discovery, `settle_without_row` and the dispatch form but never for `--cancel`, which has no write.

**`ErrorKind` is the same discriminator the receipt side already uses** — `read_receipt_disposition`
answers `Missing` only when `symlink_metadata` fails, on exactly this reasoning: a read that could
not look is not a reading of absence.

**Evidence** — asserted in `a_request_the_dashboard_could_never_read_or_write_is_refused_by_the_command`,
whose fixture is a FILE where the requests directory belongs (ENOTDIR, not EACCES — both reach the
arm). Making every read failure take the `NotFound` branch kills it. `clippy --all-targets -D
warnings` and the full suite green.

**Follow-ups** — one `#209` row left: a job held in the frame loop keeps its `spawn.jobs` slot, and
`live_child_budget` subtracts `jobs.len()`, so held jobs spend the host-wide child budget.

## 2026-12-22 — a held request now appears on screen

**What changed** — `step_spawns`'s discovery loop counts the requests it holds on an unreadable
receipt and writes a status line for them, AFTER the `deferred` line so a hold outranks a slot wait.

**Why** — found by dogfooding the dashboard, not by reading code. A held request takes neither a
queue slot nor the `deferred` count, so its only trace was a `note_once` line that never repeats: a
person watching rows saw a request that simply never started, with nothing on screen saying why. The
`deferred` sentence would have been a lie for it in any case — it blames "children are already
running", and for a hold nothing is running.

**Why a hold wins the line** — a request waiting for a seat resolves itself when a child exits. A
hold does not resolve until a person upgrades pmtui or restores the receipt, so it is the condition
worth the one line there is.

**Evidence** — asserted in `a_receipt_from_a_newer_writer_is_held_rather_than_relaunched`, which
already drives three fixtures through the real broker; deleting the `held += 1` kills it. `clippy
--all-targets -D warnings` and the full suite green. The line is 63 characters, so it survives 80
columns.

**Follow-ups** — only the reporting of a job held AFTER it was already queued, which still has just
a `note_once` line. The budget half of that row is not a defect; see the next commit.
## 2026-12-22 — Release v0.4.9

**What changed** — `Cargo.toml` and `Cargo.lock` to 0.4.9. `install.sh` resolves the latest release
from GitHub rather than pinning a version, so it needs no edit.

**Why** — v0.4.8 does not have `#209`, which is a DATA-LOSS fix: `job_terminal_answer` collapsed an
unreadable receipt into "no answer", so a finished job wrote a fresh receipt over its parent's
durable answer and then retired the row — deleting the worktree, the log and the result. Every user
of spawned jobs wants that released. It also carries the launch-path holds, the `receipt_unreadable`
refusals at the dispatch replay, `--cancel` and `--wait`, and `spawn --status` listing an entry it
used to drop entirely.

**Evidence** — on the merged `f3b2b7e`: `clippy --all-targets -D warnings`, 3170 tests, `cargo
audit`, `install_sh_test.sh`, `repo_contract_test.sh`, `coverage_test.sh` at 95% per file, and the
ignored real-tmux suite 77 passed / 0 failed locally. CI green on both `d88eff3` and `f3b2b7e`.

**The v0.3.11 trap, avoided deliberately** — `release.yml` gates on CI's `verify` for the TAGGED
commit, and `ci.yml` sets `cancel-in-progress` on a group keyed by `github.ref`, which is ONE group
for the whole branch on a push to main. So a merge landing while the tagged commit's run is live
cancels it and the gate reads that cancellation as a non-success. The tag waits for this commit's
own run to CONCLUDE, and nothing is merged in between.
→ `docs/decisions.md`, "a release tag's CI gate is cancelled by the next push to main".

**Follow-ups** — the three `docs/review-backlog.md` rows from `#209`. The cheapest, and the one
dogfooding points at, is that a held job is absent from the dashboard's `deferred` count, so the
on-screen line does not say why nothing is starting.

## 2026-12-22 — the half of a hold that lets go

**What changed** — three tests and two comments, no behaviour. The spec's last two acceptance items:
`restoring_a_readable_receipt_lets_the_same_dashboard_finish_the_held_job` (`spawn_jobs.rs`) and
`a_receipt_with_a_future_next_action_offers_a_parent_no_command_to_run` (`spawn_cli.rs`), plus the
restore in the first one now restores the STAGED receipt rather than deleting the file, because
absence and a readable receipt take different arms of `job_terminal_answer`. The spec's status line
says built, and its acceptance list names the test covering each item.

**Why** — every hold in #209 was tested for holding and none for letting go. A hold that outlives its
cause is a stall nobody can clear, and the release is reachable only on the same actor, with no
restart.

**AND THE `disable_row` I ADDED COULD HAVE MADE THE HOLD PERMANENT.** The harvest selects rows by
`launch.kind` and `launch.state`; had it also filtered on `enabled` — which is exactly the kind of
filter a later change adds for tidiness — a held row would have left the sweep and never come back,
even once its receipt was readable. It does not filter on it, verified by adding
`.filter(|row| row.enabled)` as a mutation: my new test fails, and so does the pre-existing
`a_later_gone_finishes_the_cleanup_the_silent_frame_left`. The constraint is now a comment at the
filter naming the test, because nothing about that line says a hold depends on it.

**On the `next_action` item** — satisfied by the shape of the code rather than by anything added:
pmtui executes no `next_action` at all. It writes its own, and the one production reader PRINTS it as
`; next: <argv>`. An unknown `kind` fails the whole-receipt parse, so the command refuses with
`receipt_unreadable` and the parent is offered no argv. The test pins the printing, which is the half
a person could act on — a line offering a command is an invitation.

**Evidence** — `clippy --all-targets -D warnings`, 3170 tests, repo contract. Two mutations, each
killed: the harvest filtering on `enabled`, and (from the same run) the pre-existing cleanup test.

**Not run** — `coverage_test.sh` and the ignored real-tmux suite for this change alone; it adds tests
and comments and no production branch, and both were green on `d88eff3` an hour ago.

**Follow-ups** — a release. v0.4.8 is current and #209 is a data-loss fix every user of spawned jobs
wants.

## 2026-12-22 — the readers that answered now refuse

**What changed** — `ReceiptRead` and `read_receipt_disposition` in `src/spawn/files.rs`, with
`hold_reason()` as the single place that says which dispositions stop a caller. Holds at the three
launch sites (`spawning.rs` discovery, `spawn_phases.rs::settle_without_row`, and the acting frame
of `step_spawns`). Refusals with a new `ErrorCode::ReceiptUnreadable` at the dispatch replay,
`--cancel` and `--wait` in `spawn_cli.rs`, an `Err` hold in
`session_ops::write_cancel_receipt`, and the same in `spawn_harvest::job_terminal_answer`, which
guards the completion path that retires a row. `spawn --status` gained `StatusState::Unreadable` and now
lists the entry it used to drop. `skills/pmtui-spawn/SKILL.md` gained the `unreadable` bullet and a
catch-all for any state a newer pmtui names.

**Why** — a receipt crosses versions and nine readers collapsed "cannot parse" into "nothing
recorded". Two of them launch, so an unknown value became a second child doing work the first
already did. A truncated file reaches it today without any new wire format.

**Evidence** — the full gate green: `cargo build --locked`, `fmt --check`, `clippy --all-targets -D
warnings`, 3166 tests, `cargo audit`, `install_sh_test.sh`, `repo_contract_test.sh`, and the ignored
real-tmux suite at 77 passed / 0 failed on a quiet machine. FIFTEEN mutations across the four
commits, each killed by exactly one named test: dropping the acting frame's re-read; making `Illegal`
hold; never reporting a hold reason; restoring the listing's old invisibility; asserting a `kind`;
reading `unreadable` as `running`; dropping the raw state from the summary; removing either clamp
(two); each of the four new refusals; collapsing `job_terminal_answer`'s error again; taking the
unreadable entry's time from the target rather than the link; and checking a state by re-quoting it.
One mutation in the first commit survived and the answer was DELETION — `reads_as_absent` had no
caller. TWO ARMS ARE KNOWINGLY UNPINNED, both because they are unreachable from the only entry point
tests drive: `settle_without_row`'s hold, and the `note_once` key split, whose three sites cannot
co-occur for one request id. Both have `docs/review-backlog.md` rows. A third review measured the
mutation battery independently and found the earlier count short by two.

**An earlier ignored run on this same tree reported 75/2**, failing
`autopilot_dial::m_starts_autopilot_even_when_a_chat_holds_the_conversation` ("the m flip never
reported Autopilot") and `pdeathsig::the_attach_client_dies_with_the_pmtui_that_spawned_it` ("the
parent never attached a client"). Two review agents were competing for the machine during it. The
clean 77/0 run is the SAME tree, so the change is not implicated; load is NOT claimed as the cause,
because `docs/review-backlog.md` records 80 runs that tested and rejected load for a sibling
`autopilot_dial` failure on Linux. Recorded as unattributed.

**Three findings of my own, two of them from tests that already existed.** `pmtui-codex`'s
discovery-to-launch case failed my first implementation exactly as it predicted. An EACCES on the
requests DIRECTORY was being reported as `receipt_unreadable` when the honest code is
`request_unwritable`, caught by `a_request_the_dashboard_could_never_read_or_write_is_refused_by_the_command`.
And returning `Ok(())` for a hold in `write_cancel_receipt` made the harvest clear the cancel marker
with no answer written, caught by `a_cancel_on_a_stranger_keeps_its_intent_when_the_answer_cannot_be_written`.
That first test's fixture is a regular FILE where the requests directory belongs, so it exercises
ENOTDIR rather than EACCES; both reach the same arm, and the test names the behaviour correctly but
not the fault.
I also reversed a stated premise with evidence rather than reasoning: "the dashboard replaces it" no
longer holds for a torn receipt, because the writer is atomic and the broker now holds.

**THEN TWO INDEPENDENT REVIEWS FOUND SIX MORE, AND ONE OF THEM DESTROYS DATA.** Both reviewers
reached `job_terminal_answer` (`spawn_harvest.rs`) separately: the guard that exists to stop a later
pass replacing a recorded answer collapsed the error itself, so a finished job wrote a fresh receipt
OVER an unreadable one and then retired the row — worktree, log and result. The design spec
tabulated nine call sites and this was a tenth, in the file that does the deleting. Also: the
classifier tested `unclaimed` before the request-id check while its reader tests them the other way
round, so a receipt that was both foreign and `unclaimed` read as absence and got overwritten; the
dogfood message fix asserted `its state "failed" is not one this build knows` for any future NESTED
value, about states this build knows; `settle_without_row` answered `SpawnPhase::Done` on a hold,
which dropped the request for the life of the process; all three hold sites shared one insert-only
`note_once` key, so the first silenced the other two; and `--status`'s `Path::exists` dedup follows
a symlink, so one dangling receipt link listed a request twice — the second entry being the
`unclaimed` claim an earlier review had already measured as harmful.

**A THIRD REVIEW OF THE FIXES THEMSELVES FOUND THAT ONE OF THEM DID NOTHING.**
`settle_without_row`'s hold returned `job.phase`, and `step_spawns` does
`std::mem::replace(&mut job.phase, SpawnPhase::Done)` before calling `advance` — so the field is
already `Done` in there and the fix returned the very value it was written to avoid. Proved two
ways: an assertion that `job.phase == Done` at the top of `advance` passed 257 tests, and mutating
the line back to a literal `Done` broke nothing. The phase is now passed in. The review also found
that the `--status` entry took its time from a dangling link's missing TARGET (sorting it to the
front of a listing documented as newest-last), that checking a state by re-quoting the DECODED
string let serde decode it twice so `"do\u006ee"` passed for `done`, that a held row stayed enabled
and so read on screen as a running one for ever, that five of seven new classifier tests are
regression pins rather than fix pins and one of them claimed another test's credit, and that the
"two sites left collapsed" count missed `answer_orphan_receipts` — in the file whose lesson this
change had just written down.

**AND THE STATUS LINE THE HOLD WRITES DID NOT FIT 80 COLUMNS.** Laid out at the gallery's
constrained width, `{name} · finished, and its files are kept because its parent's receipt cannot be
read — {reason}` was cut at "cannot be re", losing the only words that said what was wrong — the same
class of loss `docs/decisions.md`'s "the kept row, seen in a real dashboard" already measured once.
Reworded to `finished, its files kept until its receipt can be read`, which is 60 characters before
the row's name, reads as CONDITIONAL rather than final, and matches `kept-unattested`'s wording in
the same position.

**The docs reviewer found eight false claims in my own entries**, all corrected here and in
`docs/decisions.md`: "nine call sites" (eleven), "every reader now reads the disposition" (two are
deliberately left collapsed because neither can act), `registry_unreadable` called CLI-only (the
broker writes it into a receipt), a mutation count below its own list, an unqualified SPEC MUST that
contradicted the shipped `unclaimed` carve-out, an INTERFACES promise that `summary` always carries
the raw state spelling (only when the file parsed as JSON with a `state` string), the wrong fault
named above, and `docs/DESIGN.md` left unupdated for a changed `d` rule. It also caught that my new
SKILL.md catch-all made the skill WORSE: "any other state: stop and tell the human a newer pmtui
wrote it" captured `ready`, `claimed`, `staged` and `launching`, which this build emits for a
perfectly healthy child. Those now have their own bullets, and two pre-existing errors in the same
paragraph went with them — `--status` never emits `in_progress`, and an unclaimed request IS listed.

**Dogfooded** — the real `pmtui spawn` binary against a scratch session with a receipt naming
`paused_for_review`: `--status`, the replay and `--cancel` all behave, and the receipt's md5 was
unchanged afterwards. It found a message problem no test would have: serde's variant list crowded
out the one actionable fact, so `Unsupported`'s detail now names the state and drops the list, and
the unread `raw_state` field went with it. The 380-character line was measured against `dc0d400`,
which had no clamp; no current build can emit it, because a detail now caps at 240.

**Not run yet** — `coverage_test.sh` on this branch. No dashboard dogfooding of the harvest hold:
the three fixes to it are covered by unit tests against real fixtures, not by a live terminal.

**Follow-ups** — the three new `docs/review-backlog.md` rows: a hold spends the host-wide child
budget with no release, `--cancel` still says "never asked for" on an unreadable requests directory
(pre-existing), and `settle_without_row`'s hold arm is unreachable from the only entry point tests
drive.

**Follow-ups** — a future nested `error.code` and `next_action`, and restoring to a valid `Ready` or
`Done` to prove processing resumes. The WRITER rollout boundary stays open: an old installed binary
still re-dispatches.

## 2026-12-22 — an unreadable receipt is not an absent one (designed)

**What changed** — nothing in the code yet. `docs/superpowers/specs/2026-12-22-unreadable-receipt-disposition.md`
records a design that took four rounds with `pmtui-codex`, because it is bigger than a backlog row and
I was about to build the wrong version of it twice.

**What it is for** — a spawn receipt crosses VERSIONS, and its three enums are closed, so a value a
reader has never heard of fails to deserialize the whole file. Nine call sites then read that `Err` as
"there is no receipt" — and two of them LAUNCH: discovery queues the request as fresh, and
`settle_without_row` with `claim` goes into `self.claim(job)` and re-stages. A second child, for work
the first already did. No new wire format is needed to reach it: a truncated file does it today.

**What I had wrong** — I was going to put `#[serde(other)]` into `ReceiptState`, which loses the
original spelling AND puts a reader's concern into the job lifecycle type; and I offered a choice
between "unfinished" and "final" when neither is a safe representation of a state this build cannot
interpret. The disposition is a READ-SIDE type, and the hold is re-read on the frame that ACTS rather
than the one that enqueues — `step_spawns` runs discovery once and then advances a queue taken from
memory, so a discovery-only hold cannot stop an item already in it.

**Follow-ups** — build it to the acceptance list in the spec, which includes two cases I would not
have written: a future NON-terminal state, and the discovery-to-launch gap with a byte-identical
receipt assertion.

## 2026-12-22 — the server behind the address

**What changed** — `Driver::observe_server` (additive, conservative default), `LaunchRecord.server`,
`Attested` and `attest` in broker policy, the identity captured by `new-session -P -F` and written
with the `Started` transition, and the harvest comparing it instead of trusting whoever answers at an
address. 27 struct-literal sites gained the new field.

**Why now** — `pmtui-codex`'s fourth case, which it also reproduced against `9fb87d1` from a git
archive so we know it predates the `Liveness` work: a new tmux server at a relocated socket's former
path truthfully reports the child absent while the original still holds its pane with a viewer
attached, and the broker deleted that checkout.

**What was measured** — on real 3.6a servers, in the integration suite: a live server names itself and
finds its session; a session created LATER reports the same pair, which is what makes it an
incarnation rather than a session fact; an emptied server still names itself where a per-row format
carries nothing; and a replacement at the same address answers just as truthfully under a different
identity. Then three mutations on the comparison, each killing exactly one named test — and a FOURTH
that killed nothing, which is the finding: making two unknowns compare equal broke no test, so the
rule `pmtui-codex` stated before I wrote the code had nothing holding it. There is a test now.

**And what the review found in the fix itself** — `pmtui-codex` read the diff and found three
defects, each real. The worst was not a wrong delete but a FALSE FINAL ANSWER: asking twice let a
replacement server's absence skip the completion requirement and publish `ended_without_result` for a
child held before it emitted anything. The second was mine to see and I did not: the kept-row note
told the operator to press `d`, and it followed that instruction and deleted the live job's checkout
through `session --remove --yes`. The third was that the cancel never consulted the identity at all.
It also found the parser accepting `ID:garbage:value` — the same line a mutation of mine had reached
minutes earlier, where the dangerous shape is `ID:1234:` from a tmux that does not populate
`start_time`, because that compares equal to itself and attests on a pid alone.

**Follow-ups** — removal still compares socket names and ignores a failed terminate; an
artifact-preserving forget verb does not exist; chat children record no identity though `d`, `remove`
and restart reach their terminals; and binding a destructive step to the answering connection is
unbuilt. All four are `docs/review-backlog.md` rows, and none of them is claimed as done.

## 2026-12-22 — Release v0.4.8

**What changed** — v0.4.8 goes out with #206, which took four review rounds and fixed four real
defects in how a finished job is answered and cleaned up.

**What it carries** — `Liveness` as a tri-state, so a server that did not answer is no longer read as
one that said no; the wrapper's exit rather than a streamed result as proof a job finished; the same
completion proof shared by the harvest and a cancel that lost the race; and the split that matters
most, between the authority to ANSWER a job and the authority to DELETE its files — a frame no server
spoke to publishes the receipt and keeps the row, the log and the working copy, saying so in the log
and naming `d`. Plus the `ETXTBSY` fix for the test flake that had been open since 2026-12-19.

**What was measured** — three data losses `pmtui-codex` reproduced against real private tmux servers,
each with the checkout deleted while the job's pane was alive; two more defects a review subagent
found in my own fix; and the whole kept-row path run against real tmux and a real dashboard rather
than fakes. CI green on the merged head including its own real-tmux and verify jobs.

**Follow-ups** — the server-incarnation change, now measured and designed: `#{pid}:#{start_time}` is
a complete identity reported by tmux itself in the same response as the listing, which is better than
the `/proc` route the backlog row records.

## 2026-12-22 — the kept row, seen in a real dashboard

**What changed** — the kept-row status says its reason before the headline, and the harvest now also
writes a durable note naming `d`. A comment near `job_wrapper_finished` records that three of the
four done-signal states count as finished THERE only because `Running` has already returned.

**Why now** — the split landed with its reason in a trailing parenthesis, which a real 100-column
dashboard cuts mid-sentence, and nothing else on screen or in the log said why a `finished` row would
not go away. The status line is the next keystroke's to overwrite; this row persists until a server
answers or a person clears it.

**What was measured** — the whole path run against REAL tmux and a real `pmtui`: a scratch registry
whose row records a socket with no server, so `liveness` answers from an actual
`error connecting to …` rather than a fake. The parent's receipt went to `done` carrying the real
summary, the row stayed and was disabled, and `job.done` and `job.log` were kept. The first attempt
also proved a path nobody had exercised deliberately: a non-UUID request id made the receipt write
fail, and the harvest reported it and kept the row and log rather than losing the result.

**Follow-ups** — the server-incarnation change, with `pmtui-codex`'s remedy and its warning that
`list-sessions` emits zero lines on a live EMPTY server, so the identity cannot ride on a per-row
format.

## 2026-12-22 — the answer and the cleanup stop being one decision

**What changed** — `finish_job_row` takes an `attested` flag and `stop_cancelled_job` gained
`CancelStep::FinishedUnseen`: an endpoint no server spoke about publishes the receipt and keeps the
row, the log and the worktree, and the frame that later gets a `Gone` finishes the cleanup. The
`has_clients` guard in the harvest is removed. `job_wrapper_finished` now uses the four-state
`read_done_signal` (`Absent` alone means "not finished"), and the cancel's `Err` joins the completion
arm.

**Why now** — three reviews in one round. `pmtui-codex` cleared the two cases it had measured before
and then measured a third: a real attached client, `remain-on-exit`, a wrapper exit of 0, and the
recorded socket made unreachable — published `Done`, removed the row and deleted the checkout under
the reader, against `docs/SPEC.md`. A review subagent independently found that an EMPTY done-signal,
which the wrapper publishes on purpose when it cannot read `$?`, now read as "still running" and
deferred such a row for ever; and that the harvest's `unwrap_or(Unasked)` and the cancel's `Waiting`
arm gave `Err` opposite meanings, so one path finished the case the other stalled on.

**What was measured** — six mutations this round, each changing exactly one thing, each killing
exactly one named test: forcing `attested` true in the harvest and in the cancel, dropping the
resume's `attested`, deleting the `Running` guard, narrowing the done-signal back to `Code(_)`, and
taking `Err` back out of the completion arm. The real-tmux ignored suite is 77 passed 0 failed, the
lib suite 1379, `spawn_jobs` 81.

**And the fixture that made three tests lie** — `fixture_with_records` wrote a done-signal of `143`,
which says "the wrapper exited, killed". Three tests about what happens when NOTHING is known were
testing a job that had recorded its own exit. The fixture now writes none, and the tests that need
one write it themselves.

**Follow-ups** — a second way to attest an ended server (the subagent's F6: without one, a job that
was the only thing on its server keeps a disabled row until a human presses `d`), and the done-signal
being writable by the job's own agent (its F4). Both are `docs/review-backlog.md` rows.

## 2026-12-22 — the test flake was ETXTBSY, not load

**What changed** — all 24 write-then-exec stub sites in the two parallel test targets now call one
`make_executable(path)`, which renames the written file aside and has a `cp` child create a new
inode under the original name. It replaces the `set_permissions(…0o755)` line and nothing else.
`state::test_support` holds it for the library; `src/bin/pmtui/tests/mod.rs` holds the binary
crate's copy, because a `#[cfg(test)]` module of the library is invisible to a separate crate.

**Why now** — the `fleet.rs` flake row had been open since 2026-12-19 as "observed, not yet
diagnosed", and it failed this change's own verification gate twice. These are UNIT tests, so CI's
`tests` job can hit them, which is the shape that blocked the v0.3.11 release gate.

**What was measured** — `cargo test --lib` failed 3 of 4 consecutive runs with `ssh: Text file busy
(os error 26)`, in a different `fleet` test each time. Converting `fleet.rs` alone made that green
and the next gate failed identically in the BINARY crate, in `remote_gates`, on a quiet machine —
which is what turned "ten files are a latent shape" into "convert both targets". Green 3 runs out of
3 across the whole suite afterwards, 3132 tests each. → `docs/decisions.md`, "a stub nobody can exec
yet is not a failure" (2026-12-22).

**Follow-ups** — `tests/integration/` has 29 more such sites and was not converted; it runs
`--test-threads=1` and has never been seen failing this way. One row in `docs/review-backlog.md`.

## 2026-12-22 — a streamed result is not an exit, and a cancel may read the same proof

**What changed** — `job_reported_itself` became `job_wrapper_finished`: it parses the wrapper's
done-signal as an `i32` and no longer consults the job's streaming result at all. The cancel path
now reads the same check, so `Liveness::Unasked` plus a recorded exit settles a pending cancel
instead of deferring for ever.

**Why now** — `pmtui-codex` measured both halves against real private tmux servers (see
`docs/decisions.md`, "only the wrapper's exit is a completion, and both paths read the same one",
2026-12-22). The first is data loss: an inert claude that streamed a valid result and stayed alive
had its checkout DELETED when only the recorded socket pathname was made unavailable. The second is
a permanent stall: a cancel queued before the child started left the row `ready` with the marker
pending, because the result-wins check sat below the `Waiting` return.

**What was measured** — three mutations, each changing exactly one thing, each killing exactly one
named test: `|| job_result_of(row).is_some()` added back to the completion check kills
`a_result_streamed_without_a_wrapper_exit_does_not_retire_a_silent_row`; deleting the cancel arm
kills `a_cancel_is_settled_by_the_wrappers_exit_when_no_server_answers`; dropping that arm's
`if wrapper_finished` kills `a_cancel_defers_while_no_server_answers`. The `spawn_jobs` suite is 77
tests, all passing. Two existing tests changed premise rather than behaviour: the silence fixtures
carry a done-signal of `143`, so the two "defers on silence" tests now remove it to keep their names
true.

**Follow-ups** — `has_clients` still reads a failed list as `false`, which is the same
collapsed-silence shape in a cheaper guard; it is in `docs/review-backlog.md`. #206 is open and the
reviewer's hold is not yet lifted.

## 2026-12-21 — two more blockers from the same reviewer, and the split that answers both

**What changed** — `session_ops::retire` (no driver, so it cannot kill), `drop_row` shared with
`remove`, `Reach` deciding how far a removal may go, `endpoint_of` moved out of `App` so
`pmtui session --remove` reads the one rule, the orphan sweep refusing an empty receipt socket, the
cancel probe deferring on `Err`, `asked_to_stop` keyed by request id, and a `FakePane` that reports
a socket.

**Why** — `pmtui-codex` rebuilt the working tree and ran six more real two-dashboard handovers. The
previous entry's work still let NORMAL AUTOMATIC COMPLETION kill an unrelated pane, because the
sweep resolved the endpoint correctly and then retired through the HUMAN's removal path; and once
that was refused, a finished foreign row stayed enabled for ever under a status line that said
"retired". My refusal also read the row alone, so it missed the receipt evidence in exactly the
legacy case the work exists for, and my own doc comment claimed both "Unknown REFUSES" and
"proceeds".

**Evidence** — routing retirement back through `remove_project` reddens
`finishing_a_job_elsewhere_kills_nothing_on_this_server`. Seven new tests cover the split, the
absent-evidence path, the rowless receipt that names no server, and retirement touching no terminal.
One harness fix mattered on its own: `FakePane` reported no socket, which hid the second blocker
from its own test, so it now reports the test dashboard's socket as the real driver always does.
Real-tmux was 77/0 before these edits and is re-run after.

**Six review rounds, six real defects** — each pass by `pmtui-codex` found a genuine defect in the
fix for the previous pass's defect, and every one came from running the product over two real tmux
servers or from reading the source, never from a summary. The last three were not about sockets at
all: a report that claimed a retirement which did not happen, an identity gate that sat below the
writes it was supposed to guard, and — twice — a test of mine that passed for a reason other than
the behaviour it names. One round found a change I had REPORTED AS LANDED that was not in the tree:
a python edit aborted on a later assertion, silently rolled the whole script back, and I re-applied
only the blocks I happened to re-run by hand. Verify the symbol, not the memory of typing it.

**And a third pass found the ordering** — the same reviewer then cleared both blockers against the
rebuilt tree and held the new retirement path for two failure boundaries it shares with the old one:
a result lost when the parent's directory could not be written, and a row stranded enabled when the
answer landed but the cleanup failed. Both are now fixed — the answer gates the retirement, and a
durable answer with an unfinished cleanup is resumed from the receipt — with the cancel writing its
receipt before clearing its marker, `retire` revalidating the launch under the lease, and the status
line reporting what actually happened. Two more mutations, each reddening its own test.

**Follow-ups** — `is_alive` collapsing every non-zero tmux exit to `Ok(false)`, which is a `Driver`
contract change and is now in `docs/review-backlog.md`.

## 2026-12-21 — a server that did not answer has not said no

**What changed** — `tmux::Liveness` and `Driver::liveness`, the real driver classifying tmux's own
stderr, a `FakePane` arm that can report silence, and the three destructive readers moved off
`is_alive`: the orphan sweep's final answer for a rowless receipt, the harvest's retirement probe,
and the cancel.

**Why** — the last row of three that v0.4.7 shipped with. A review raised it as a `Driver` contract
gap and I sized it wrong twice over: I called it the most mechanical of the three, and it turned out
`is_alive` has about thirty callers whose meaning would change. The additive route costs nothing and
leaves the ordinary offline display alone.

**Evidence** — measured against real servers, four distinct tmux answers, and `can't find session`
is the only one that proves absence. Five tests, each mutation-verified, one of them against real
tmux because the wording is tmux's. Reverting each reader to `is_alive` reddens its own test, and
making the classifier call every non-zero exit a server's "no" reddens the real-tmux one.

**Follow-ups** — the caller-side `unwrap_or(true)` mitigations are gone from these three readers; the
other ~27 `is_alive` callers are unchanged and still two-valued, which is correct for them.

## 2026-12-21 — v0.4.7: a child's endpoint is resolved once, and nothing reports what did not happen

**What changed** — the endpoint work of PR #204 (35 files, +2746/-157), released as v0.4.7 on the
human's call. One provenance rule reachable from every binary, retirement split from removal, and
every report made to match what actually happened.

**Why a release now** — the defects it fixes lose work: a child's receipt rewritten to the wrong
server, a result deleted because its parent could not be written, a namesake killed on the wrong
server during normal completion, and a row left enabled for ever under a line that said "retired".
None of those are visible to the person they happen to.

**Evidence** — CI on the merged head: build-lint, audit, tests, real-tmux and verify all SUCCESS.
Locally: 1690 bins and 1378 lib serial, fmt, clippy -D warnings, audit, install_sh, repo_contract,
coverage with every production file at or above 95%, and the ignored real-tmux suite at 77/0. Seven
review rounds with `pmtui-codex` over two real tmux servers found six real defects, and four of my
own tests had to be rewritten because they passed for a reason other than the behaviour they name.

**Follow-ups** — the three backlog rows this release ships with: the unplaceable-row dead end, the
prune and purge outside the lease, and `is_alive` collapsing every non-zero tmux exit.

## 2026-12-21 — four defects a real two-socket review found, and the rule that answers all four

**What changed** — one resolver (`endpoint_of`, reached as `launch_endpoint` or `row_endpoint`),
`receipt_is_about` for identity, `SpawnChild.endpoint` carrying `Endpoint` rather than a socket
string, `Endpoint::of_row` / `from_recorded`, `CancelStep` so the cancel can act on the attested
server inside one borrow, `foreign_removal_refusal` in `session_ops`, and the deletion of
`row_socket` and `alive_at_foreign_endpoint`.

**Why** — `pmtui-codex` ran five real two-socket handovers on isolated registries and reproduced
four defects in the previous entry's work: removal killed a NAMESAKE on the wrong server and called
it success; the final receipt still stamped our own socket, so `Ready/A` became `Done/B`; a legacy
row with a genuine receipt naming A was answered `ended_without_result` naming B while the child
worked; and the harvest asked our server first, so a namesake here masked a finished child there.
`row_socket` was the common cause — it ignored the receipt, so it could ERASE the only record of
where a child was. My "removal fails in the safe direction" claim was simply wrong.

**Evidence** — five mutations, each reddening exactly one test: dropping the removal refusal;
falling back to our own socket in the retirement arm; the same in the cancel arm (these two fail
DIFFERENT tests, which is what proves the arms are pinned separately); stamping the final receipt
with our socket; and dropping the identity check. Nine new or rewritten tests. Suite serially, and
the real-tmux `--ignored` suite: 77 passed before this change, re-run after.

**Follow-ups** — the admission census, and the three tests the host-port spec names that still do
not exist. A legacy row no receipt can place is now never retired automatically, by design.

## 2026-12-21 — every reader of a child's terminal asks the server its row names

**What changed** — `LaunchRecord.socket`, written with the `Attempted` transition; `Endpoint`,
`receipt_attests_a_launch`, `launch_endpoint`, `row_socket` and `foreign_driver`; `SpawnChild.socket`;
`terminal_running` (a free function in `spawning.rs`, replacing `App::fork_terminal_running`, which
the fork path had stopped using); and the readers themselves — the nine receipt-writing sites, the
orphan sweep, the retirement and cancel probes, `observe_child`, the recovery promote, and
`attach_action`.

**Why** — step 1 and 2 of the host-port spec, which the human asked for together. Recording the
socket on the receipt (the previous entry) fixed the probe and left the WRITES wrong: a dashboard
that inherited a child rewrote the child's receipt to its own socket, which is the loss codex
reproduced against two real tmux servers.

**Evidence** — three new broker tests, each mutation-verified. Reading `agent_tmux` in
`observe_child` and the recovery promote reddens the first two with "left: pm-test, right:
am-elsewhere"; returning `&self.socket` from `row_socket` reddens the same two on the receipt's
socket and the attach argv; treating an empty socket as foreign reddens the third, which asserts the
factory is never called for a row that records no endpoint. Full suite serially: 1378 lib, 1665 bins,
0 failed. Removal is NOT fixed — see `docs/decisions.md`, "the ROW records the endpoint, and a
receipt about a row names it".

**Follow-ups** — the cancel state machine against the attested endpoint (step 3), the admission
census, and the three tests the spec names that still do not exist: handover at capacity, the
five-child case asserting the view and registry, and `A exits → pmd acquires → dashboard B returns`.

## 2026-12-21 — the broker's host port, written down before any of it is built

**What changed** — `docs/superpowers/specs/2026-12-21-broker-host-port.md`, and a pointer from the
backlog row. No code.

**Why** — the human folded the cross-socket handover fix into the broker extraction, because both
touch the same machine, and asked to see the port before any code. PR #202 is a draft: its approach,
the socket on the receipt alone, cannot carry the case it was built for.

**What counting found** — the port is far smaller than the "~45 host call sites" I reported, and
that estimate was mine. Most of those sites call the MACHINE'S OWN methods, which travel with it:
`update_child`, `wait_for_registry`, `prepare_worktree`, `record_worktree`, `land_target_of`,
`attach_action` and `observe_child` live in `spawn_phases.rs`; `adopt_orphaned_rows`, `has_job`,
`is_row`, `live_child_budget` and `note_once` in `spawning.rs`. What is left reduces to four groups,
and ONE of them — naming a row and writing a status line, 12 sites and 24 — is the difference
between a port of twenty methods and a port of four. A dashboard has a status bar; pmd has a log.

**The hazard is one call.** `refresh`, which retiring a row re-enters, which is why the `harvesting`
flag exists. pmd has no `refresh`, so "the rows changed" has to become a return value the host acts
on rather than a callback the machine invokes — doing it the other way is how that flag came to be
needed.

**Evidence** — the call-site counts are grepped, not estimated, and every structural claim about the
launch endpoint was verified in the code after `pmtui-codex` reproduced the lost results on two real
handovers.

**REVISED AFTER pmtui-codex REVIEWED IT, and most of the corrections were mine.** The spec said step
1 pays for itself alone: it does not, and the spec's own step 2 is what stops a wrong probe —
storage cannot. It claimed 24 status assignments where there are 12; I double-counted. It said "a
child killed before readiness", when the DASHBOARD died and the child stayed live, which is the
whole point of the repro. It filed `retire` under row lifecycle, where it removes an expired REQUEST
FILE. And it proposed delegating removal to `session_ops`, which is PRIVATE to the pmtui binary, so
that is a move below both binaries rather than a port.

Counting `self.` calls also has a blind spot a review found: free functions. `reserve_new_session`,
`fresh_standard_argv` and `fresh_launch_bytes` take no receiver and appeared in no count of mine,
yet launch preparation is part of the port.

Two things the spec was missing entirely. ADMISSION: `live_child_budget` reads `App.projects`, the
previous frame's view cache, so moving the method does not move its input — pmd has no such cache,
and after a handover even the new dashboard's view can miss live children on the old socket, so
`MAX_LIVE_CHILDREN` can be exceeded. And ENDPOINT PRECEDENCE: `Pending` is only a reservation, so
from `Attempted` onward a matching `LaunchRecord` wins over a disagreeing receipt, a `Staged`
receipt is not launch evidence, and no evidence means UNKNOWN rather than proof of death.

**Follow-ups** — the lease is exclusion, not eligibility: `take_broker_role` holds the flock for the
process's life, so a dashboard returning after pmd took it cannot reclaim it by appearing. Whether
pmd stays incumbent, yields, or needs opt-in has to be decided before step 6, and the rehearsal is
`A exits → pmd acquires → dashboard B returns`, not only `A → B`.
## 2026-12-21 — the receipt records its child's socket, and the harvest probes that one

**What changed** — `ReceiptSession.socket` (defaulted), filled at all three receipt-writing sites;
`Driver::socket()` with a `None` default so fakes need no change; `App::driver_for_socket`, an
injected factory on the `SpawnBroker::now_ms` pattern; and `alive_on_recorded_socket` in
`spawn_harvest.rs`, consulted by both the retirement arm and the cancel arm.

**Why** — the fix the human chose for the handover bug. A tmux server outlives the dashboard that
started it, so the next holder of the broker lease asks its own socket about a child still running
on the previous one, and `is_alive` answers `Ok(false)` rather than failing. The cancel arm then
wrote `cancelled` over a running job and discarded the result that job went on to write.

**Evidence** — four unit tests, each mutation-verified against the one thing it binds: dropping
either arm's guard reddens its own case, and removing the empty-socket fallback reddens the
older-build case. One of the four is the RETIREMENT arm, which a previous review caught me claiming
to cover with nothing but cancel tests. Real session: `tests/integration/spawn.rs` already asserted
the receipt's `tmux_session` end to end with a real dashboard and a real child, so the socket
assertion went beside it — 11 spawn integration tests pass over real tmux. 1700 bin tests, clippy
clean, repo contract ok.

**Deliberately lazy** — the recorded socket is read only after this dashboard's own probe says dead,
because a session that answers alive is on this socket by definition. The previous attempt's eager
shape cost a per-row read on every 500 ms frame on the UI thread, which a review measured.

**Follow-ups** — the lease is still keyed on the registry alone, so the broker role still hands
over; this makes the handover safe rather than preventing it. (3), the broker extraction, is next
and still owes the human one host port before any code.

## 2026-12-21 — a backlog row described a mechanism the lease forbids, and I built on it

**What changed** — `docs/review-backlog.md` only. The row "two dashboards on ONE registry with
different sockets probe each other's jobs on the wrong socket" is rewritten around the mechanism
that actually exists, the fix the premise calls for, and the fix that was measured and closed.

**Why** — I read the row, called the fix "small" to the human on its strength, built it, and a
review showed the row's model is wrong. The broker lease is a `NonBlockingLockExclusive` flock held
for the dashboard's life, and `retire_finished_jobs` runs only inside `is_spawn_broker()`, so two
LIVE dashboards never both broker and never alternate. `lease.rs:128-131` says as much in so many
words — the dashboard singleton is per `(registry, socket)` so both dashboards run, and only the
lease holder brokers. The real sequence is a HANDOVER: A brokers, launches a child on its socket, A
exits, its flock releases, B takes the lease, and B asks its own socket about a child that is still
running on A's — because nothing kills a project terminal when its dashboard exits.

**What that cost** — PR #200, closed unmerged. Its `claimed_by`-pid guard cannot fire at a handover,
because the role moves only when the holder dies and that pid is then dead. It also added a
fork+exec per job row per 500 ms frame on the UI thread, and it broke two things: a row skipped
before `cancel_asked` never reaches `clear_cancel_marker`, so a cancel the parent asked for silently
never happens, and `kill -0` reads a zombie as live and `pid:0` as live always. Nothing from it
reached main.

**Evidence** — the premise measured with two real tmux servers: `has-session` for a session another
socket owns exits non-zero whether or not that socket has a server, and `TmuxDriver::is_alive` is
`Ok(status.success())`, so both become "not alive" with no `Err` to catch. The lease, the gate and
the singleton read from `lease.rs`, `refresh.rs:120` and `spawning.rs` rather than inferred.

**Follow-ups** — the fix is the SOCKET: `state::SessionInfo` already defines a `socket` field that
nothing writes, and `ReceiptSession` carries `tmux_session` with no socket beside it. That is a wire
change to the receipt, so it is the human's to approve before I make it.

## 2026-12-20 — spawn --status now names the requests nothing has claimed

**What changed** — `ReceiptState::Unclaimed`, and `spawn_status::run_status` lists a request with no
receipt beside it. `docs/INTERFACES.md` documents the new state and the fields such an entry
carries, `docs/SPEC.md` requires the listing to name it, and `skills/pmtui-spawn/SKILL.md` tells an
agent to poll twice and then tell the human that no dashboard is running.

**Why** — the honesty half of the headless-broker row. Only a dashboard claims a request, so a host
whose dashboard is closed stages requests that nothing will start, and the listing answered
`children: []` the whole time because it enumerated RECEIPT ids alone. A parent reads that as "you
never asked".

**Evidence** — six tests, each mutation-verified against the one thing it binds; the fixtures stage
a request through the REAL dispatch path with no broker, which is how the state actually arises.
Verified against the real binary too: a staged request with no dashboard anywhere now lists as
`unclaimed` with its title, kind and `created_at`, where `--status` answered `children: []`.

**A REVIEW FOUND TWO SEVERE DEFECTS IN THE FIRST VERSION, and both came from the same root — putting
the state in `ReceiptState` made it DESERIALIZABLE.** `proves_staged` reads any state that is not
`claimed` as proof a row was already staged, so a receipt file carrying `"state":"unclaimed"` made
the broker refuse its request permanently; `read_receipt` now refuses such a file as unreadable,
which is what it was before the state existed. And because receipts are tombstones that are never
removed, taking receipts first meant that past 256 of them a waiting request never appeared again —
the fix self-disabled on exactly the projects it was for. The unclaimed entries are collected first
now. A third finding: de-duplicating against the PARSED receipts reported an unreadable receipt as
`unclaimed`, a positive claim beside a child that may be running; the check is the file's presence.

**I also withdrew a claim this entry made.** It credited the exhaustive matches with naming every
reader of the new variant. They named three. Five more absorbed it silently — `is_final`,
`is_job_terminal`, `answered`, `job_state_word` and `proves_staged` — and the last was the severe
one. An exhaustive match lists the readers that MATCH, not the readers that READ. Separately,
`every_receipt_state_has_a_plain_status_word` was a hand-kept 11-pair literal that silently covered
11 of 12 states while its name said EVERY; it now asserts its own length against
`ReceiptState::ALL`, which is what `ErrorCode::ALL`'s doc says that list is for.

**Follow-ups** — the broker half of that backlog row stands, and is still NOT SMALL for the reason
the row gives. This makes its gap visible rather than silent.

## 2026-12-20 — the UI-testing skill told contributors an autopilot row launches nothing

**What changed** — `.agents/skills/pmtui-ui-testing/SKILL.md`. Its safety list said "a seeded idle
row launches nothing" and framed a leaked REPL as a consequence of pressing `n` or `enter`. It now
names the autopilot exception, warns inside step 6's own autopilot recipe, and kills the daemon by
pid in step 7 before either tmux server.

**Why** — I found it by leaking one. After driving a scratch dashboard I checked for stray processes
and found THREE `pmd` daemons and a live `claude --permission-mode auto` REPL still running against
`/tmp` with every dashboard gone. No key I pressed started them: `main.rs:844` calls
`ensure_daemon_for_enabled_autopilot` BEFORE the dashboard opens, because autopilot has to mean "it
runs", and step 6 of that same skill tells you to seed the autopilot tier to render a driven row. So
the skill's most useful recipe is also the one that silently starts an agent, and its cleanup block
killed the two tmux servers while the daemon and its REPL kept going — they outlive both by design,
since stopping pmd never kills a project terminal.

**Evidence** — `pgrep -af 'target/debug/pmd'` listed three scratch daemons, and the REPL's own argv
carried `--permission-mode auto --resume <cid> --add-dir /tmp/pm-race2/bot`. I confirmed the
mechanism in `src/bin/pmtui/main.rs:844` and `app/pmd.rs:69` rather than inferring it from the
status line. All of them are stopped, by pid, and the four real sessions on the default socket were
left alone. The rewritten text passes the ASD-STE100 linter at 0 violations.

**Follow-ups** — the product behaviour is correct and unchanged. This is a documentation fix only.
## 2026-12-20 — the answer overlay drew one stop and submitted another

**What changed** — `App::answering_stop` (`src/bin/pmtui/app/refresh.rs`) is now the single lookup
behind the open overlay, read by `render/answer.rs`, by the option cursor in `keys.rs` and by
`submit_answer`; the renderer draws THAT stop rather than `stops.first()`, and both the other two
dropped their own copies of the lookup. When the captured stop is gone the overlay says "that
question is no longer open" and the keybar sheds `Submit`, because Enter there can only report that
nothing was sent. `both_stops_of_a_batch_are_answerable_from_the_dashboard_in_turn` gives both stops
real questions and options and holds the overlay OPEN across the retirement.

**Why** — a peer review drove the real dashboard and overturned the "rendering only" conclusion in
the entry below. Answer A, reopen A, let the scheduler retire A with the overlay up: the frame
changed to B and B's options over A's draft while the keys still targeted A, and Enter reported "that
question is already answered — nothing was sent" with only A in `answers.json`. The reply typed
against the displayed question was thrown away. Before retirement the same divergence let a second
submit replace A's effective reply instead, since `answers_extra` takes the last entry.

**Evidence** — mutation-verified: putting `stops.first()` back in the renderer reddens the test on
the new assertion, and the failure output is the defect itself — `stop-b (hard) · capability`,
`publish the results?`, `1 publish`, over `> a draft for A_`. Restoring the keybar's old scope list
reddens the `Submit` assertion the same way. Driven end to end at a live 150x45 dashboard: `s`, type
a draft, retire the stop on disk, read the notice, Enter writes nothing, esc then `s` answers the
sibling alone. 1651 bin tests pass; clippy clean; 77 ignored integration tests pass.

**A SECOND REVIEW CORRECTED THIS ENTRY BEFORE IT LANDED, and two of its findings were about claims
rather than code.** The first draft said the renderer, the cursor and the submit all read one lookup
while `submit_answer` still hand-rolled a byte-identical fourth copy — now it really does call the
helper, which matters because the next edit to that rule (pinning the row by `(host, id)`) has to
reach every reader. The first draft also credited the `(stop_id, answer)` pairs comparison with
pinning "a reply landing against the wrong stop"; the test never constructs that state, so the pairs
form is a tautology there and the claim is withdrawn. Only the two `screen.contains` assertions bind
the renderer, and the test's own doc comment now says so. Measured, not argued: deleting those two
and reverting the renderer leaves the test GREEN.

Also from that review and fixed here: the overlay said "that question **was answered**", which it
cannot know — a park replaces `open_stops` wholesale, autopilot going off empties it, an unreadable
ledger renders no stops, and a removed row moves the selection. "No longer open" is what is visible,
and `submit_answer`'s status now agrees. `App`'s own field comment claimed "production sets it only
through `begin_answer`", which was false (three reopen sites in `submit_answer` set it too), and that
sentence was the safety argument for the whole design.

The last of that review's findings was a latent one it could not make reachable and nor could I:
`resolve_answer`'s pane-dialog arm read `options.get(choice)` unclamped where the marker-stop arm
beside it and the renderer both clamp, so a cursor past the end refused a dialog whose chosen option
was on screen under it. Clamped, with
`a_pane_dialog_choice_past_the_end_sends_the_last_option_the_overlay_showed` asserting it directly,
because no key sequence reaches that state — a pane-dialog stop's option list never shrinks under
its own id. Filing it would have left render and submit disagreeing in the one file whose whole
point this week is that they must not.

**Not taken:** deleting `answering_stop`'s production-dead `None` arm. Measured at 18 failing tests,
all of which build `UiMode::Answering` by hand, so the branch is kept with a `shortcut:` note naming
the structural fix (move the id into `UiMode::Answering`) instead.

**Corrects the entry below, twice.** The count was never missing: the preview head prints "N
decisions" and the stops block reserves a row per sibling. Rendered on the test fixture at 150x45:
"⧗ waiting 57y · 2 decisions", then a `stops · press s to answer` block naming stop-a with its
question and option. And a row does NOT need a live terminal before open stops surface — that
fixture has no terminal and no pmd, and renders `needs you` with both stops. What I actually saw
under tmux was my own hand-written ledger fixture being wrong, and I wrote it up as a product rule.

**Follow-ups** — the backlog row is rewritten around the real defect. The `advice_queue` sequencing
and the decider-situation row are untouched.

## 2026-12-20 — a batch is answerable from the dashboard one stop at a time

**What changed** — `src/bin/pmtui/tests/answering.rs` gains
`both_stops_of_a_batch_are_answerable_from_the_dashboard_in_turn`. No product change.

**Why** — the remaining half of the batch cover: the scheduler-level and real-pane tests both read
stop ids off the ledger, so nothing proved a PERSON can answer both stops of a batch. Since only a
pmd tick retires an answered stop, the worry was a UI deadlock where `s` keeps re-offering the first
question.

**Evidence** — there is no deadlock. The test drives the real sequence: the first `s` targets stop-a
and writes its answer; while both are open a second `s` offers stop-a AGAIN; once the scheduler
retires stop-a the next `s` targets stop-b, and both answers reach one inbox with the prose the human
typed. Mutation-verified: targeting `stops.last()` reddens it. 26 `answering` tests pass.

I ALSO DROVE THE REAL DASHBOARD UNDER TMUX FIRST, which is how I learned the row must have a LIVE
terminal before open stops surface at all — a seeded ledger with two stops on an offline row renders
`fresh` and "pmd is starting the agent", not `needs you`. I stopped there rather than keep rebuilding
a hand-written ledger fixture, because the decisive question was cheap at the unit level where a
known-good fixture already exists.

**Follow-ups** — the backlog row is REPLACED rather than ticked, because the real gap is narrower and
different from what it claimed: nothing tells a person a SECOND decision is waiting. The count is
already in `view.stops.len()`, so it is a rendering question.

## 2026-12-20 — a sibling count was built, measured and reverted

**What changed** — nothing in the product. `project_situation` still quotes `summary` alone. This
entry records a change that was written, reviewed, measured and taken back out.

**Why** — I added "(and N more decisions in the same escalation)" to each history line. A review
measured it against the compiled projection with 16 short two-stop records: the old history was 1,877
bytes and carried an older line, "Continue on staging only."; with the suffixes it crossed the
2,048-byte budget and that line disappeared. Live open stops are appended after the history, so they
can be pushed out as well. No verdict benefit was ever demonstrated — two batches with the same first
question and size render identically, and the decider is already told to verify the current choice
itself. My "the decider believed less had been handled" was a hypothesis I never measured.

**Evidence** — the revert restores 57 passing `supervisor` tests, including both pre-existing
`project_situation` tests. The formatting test went out with the change it pinned.

MY BACKLOG ROW FOR THIS WAS WRONG TWICE, both times mine. First it implied the other questions could
be rendered from `DecisionRecord.asked`, which holds fingerprints. Then my correction over-reached:
the text is absent from `DecisionRecord`, not from the product — per-stop decider runs carry question
and options, capped, and the audit and decision UI render them. They have no stable join back to a
`DecisionRecord`, so the route is a write-time display excerpt if a need is ever shown, not a join.

**Follow-ups** — see `docs/decisions.md`, "a bare count is not worth a byte of the decider's budget",
for the shape to build if a decider need is demonstrated.

## 2026-12-20 — a typed human-owned effect outranks the risk label

**What changed** — `src/policy.rs` gains `is_worker_uncertainty`, one exhaustive match that
`decide_kind` and `marker.rs` both read. A draft whose effect `requires_human()` is promoted to
`Capability` whenever its kind reports worker uncertainty, with no regard for `risk_class`.

**Why** — WRITING THE SKILL TEXT IS WHAT EXPOSED IT. The promotion was guarded on
`labelled_effective != Hard`, so one draft routed two opposite ways on its label alone: an
`ambiguity` with a `requires_human()` effect escalated when labelled `low` or `medium`, and
auto-flowed under Autopilot when labelled `hard`. A worker marking its strongest concern reached the
human LESS often. The rule could not be documented truthfully because it was not true.

**Evidence** — `a_hard_label_does_not_cancel_a_human_owned_effect` drives all three labels and
asserts the parked kind. Mutation-verified: restoring the `!= Hard` guard reddens it. 1377 lib tests
pass. The first version of the fix promoted EVERY `requires_human()` draft and broke four tests by
turning a `publish` into a `Capability`, which is how the scope was found.

A PEER CONFIRMED THE SCOPE and raised one precision point, applied: the skill's drift test iterated
its OWN hand-written list of the eight kinds, so a ninth added to the production match could have
passed it unnamed. `StopKind::ALL` now lives beside the enum with an exhaustive guard, and the test
reads it. Measured: a ninth variant fails to compile in `pmstate` and in `policy`.

**Follow-ups** — none for this entry.

## 2026-12-20 — the batch guarantee is proved at a real pane

**What changed** — `tests/integration/job_scheduler.rs` gains
`one_marker_with_two_decisions_is_delivered_once_with_both_answers` and a
`two_stop_reporting_claude_stub` that records every line the agent receives.

**Why** — the guarantee had no end-to-end cover. `job_engine/tests/stops.rs:94` pins it against a
seeded ledger and a `FakeDriver`, which proves what the scheduler believed it sent and nothing about
what reached the agent. The four hidden-decision bugs in #189 were all caught by a peer reading the
diff; that is luck, not coverage.

**Evidence** — passes against real tmux in 9.43s. MUTATION-VERIFIED end to end: disabling the
`still_blocking` hold in `on_blocked` makes the agent receive 2 deliveries instead of 1, and the test
fails on the count taken from the agent's own transcript.

A REVIEW FOUND THREE WEAKNESSES IN THE FIRST VERSION OF THIS TEST, all fixed. It counted the
preamble anywhere in a line rather than at line start, so quoted text could inflate the count; it
asserted both answers appeared ANYWHERE in the transcript, which would also pass if they had arrived
in two separate nudges, and now splits out the second delivery and checks that delivery's own bytes;
and run with tmux absent from `PATH` it printed "skipping", exited 0 and reported "1 passed" — a
green result measuring nothing, for the one test that exists because the layer below measured
nothing. It now fails instead of skipping.

**Follow-ups** — the DASHBOARD half of the deleted backlog row is restored: this test reads stop ids
off the ledger and appends answers directly, so it never drives the dashboard's selection and
submission, and the normal answer path answers the first displayed stop.

## 2026-12-20 — the worker skill names the kinds that reach a human

**What changed** — `skills/pmtui-worker/SKILL.md` names the five kinds that reach the human
(`publish`, `merge`, `confirm_done`, `stuck`, `capability`) and the three a decider answers under
Autopilot (`ambiguity`, `expert_needed`, `worker_stuck`), and states that `risk_class` does not move a
stop between them. `src/skills/tests/worker_protocol.rs` pins both lists to
`policy::effective_risk_kind`.

**Why** — I HIT THIS MYSELF, WHICH IS HOW IT WAS FOUND. I asked the human for a product decision,
said in the same message that only they could make it, and labelled the stop `ambiguity` /
`medium`. That kind floors at Medium, Medium auto-flows under Autopilot, and the supervisor resolved
the question against the goal without the human. The skill told me to "choose a human-owned `kind`"
and listed none, so I picked the word that sounded like uncertainty and silenced my own escalation.
`risk_class: "hard"` would not have helped: `decide_kind` routes ordinary worker uncertainty to the
decider under Autopilot even when the worker labels it Hard.

**Evidence** — 5 `worker_protocol` tests and 33 `skills` tests pass. Mutation-verified: removing the
five kind names from the heading reddens the new test. The ASD-STE100 linter reports nothing in the
added text; the one hard finding in that file (`terminate` against `stop`, line 193) predates this
change.

**Follow-ups** — the `advice_queue` path stays filed: the supervisor's resolution was to keep
automatic decisions fast and accept the extra prompt. The missing end-to-end batch test is still
open and is next.

## 2026-12-20 — a repeat is recognised per decision, and an unidentified record is no evidence

**What changed** — `DecisionRecord` gains `asked`, one `StopDraft::decision_fingerprint` per stop id
paired by index, hashing a JSON encoding of the question, options, `context_ref`, reported kind, risk
class and typed effect. `marker.rs` drops a stale report's decision only when a record that
identifies its decisions shows the stop which asked that same decision was answered; a record without
`asked` suppresses nothing. Both multi-stop writers supply it from the draft.
`skills/pmtui-worker/SKILL.md` tells a worker to batch the decisions it can answer independently, and
NOT to batch one whose necessity depends on another answer. `docs/SPEC.md` states the batch
guarantee and the scoped no-repeat guarantee.

**Why** — the human reported escalations with the same context arriving one after another. `summary`
records only the FIRST escalated question, so a re-asked SECOND question matched nothing.

**Evidence** — 1375 lib tests, 371 `job_engine`, 33 `skills`; build, fmt, clippy, audit,
repo_contract and install_sh clean. Four mutations each redden their own test and no other: the group
`summary` comparison, an identity without the typed effect, an identity of question text only, and a
first-id-answered fallback.

A PEER REVIEW CAUGHT FOUR VERSIONS OF THIS FIX HIDING A NEW DECISION, each reproduced as a scheduler
test returning `Monitoring` with `open_stops` empty — a request nobody had answered, never reaching
the human. (1) Question text alone: the same wording for `prod-result` with a "publish production"
option was dropped. (2) Identity from `OpenStop`: routing reduces drafts to one kind, so an answered
ORDINARY publish hid a new PRIVILEGED one; identity now comes from the DRAFT. (3) Falling back to
`summary` when `asked` is absent: a synthetic `park_capability_stop` record, whose question comes
from a PANE, suppressed an unrelated worker request. (4) That fallback's `Option<&str>` comparison:
`None == None` matched a blank stored question against an options-only request. Missing identity now
means UNKNOWN, so pre-existing records lose suppression deliberately — one extra prompt is the safe
direction.

ONE OF MY TESTS PASSED FOR THE WRONG REASON and the mutation run exposed it: it seeded history but
never produced a nudge, so `predates_what_we_told_it` was false and the filter never ran. Rewritten
to drive a real escalate-answer-nudge cycle first.

TWO CLAIMS OF MINE WERE WITHDRAWN. The "lost escalation" from a sibling answer is not reachable, and
its test passed against the old logic, so it was deleted. And "12 of 13 answered stops carried index
0" does NOT show batching unreachable — it measures only ANSWERED stops, not every reported batch
size. The review was also right that the gen 39/40 pair the human saw CANNOT be fixed by this change:
each of those reports carried one question and the second was reworded, which the code deliberately
treats as news.

**Follow-ups** — the `advice_queue` path is UNFIXED and the skill cannot reach it, which is why the
human's own episode is not closed by this change. Also open and filed: the situation projection still
quotes only the first historical question, and no real-tmux or dashboard test covers one marker with
two stops answered independently and a single delivery.

## 2026-12-19 — the decision record is reordered newest-first

**What changed** — `docs/decisions.md` is now a newest-first journal like this file: the 47 dated
entries were sorted newest-first and lifted above the topical sections, the two entries added
earlier today moved out of a topical section and into the journal, and the topical sections are
closed under "The undated foundation". Eleven positional cross-references became title references.
`AGENTS.md` carries the rule.

**Why** — the file ran three conventions at once (topical undated sections, a dated tail in
OLDEST-first order, and two entries in neither), so adding a decision meant choosing between them.

**Evidence** — 196 entries in, 196 out; 2126 distinct code tokens with no occurrence lost; no link
target lost; every body line byte-identical except the eleven repaired references and the charter's
own append-only sentence.

NOT DONE, AND DELIBERATELY: the prose was not compressed, and the undated entries were not dated. A
13-agent workflow tried both. Dating from git invented dates for 89 entries and changed 37 that
carried their own, three into self-contradiction, while deleting the charter paragraph that said
those entries have no date. Compression reached only 84-90% of the original length — the content is
paths, symbols, test names and measurements — and dropped both files' charters and paraphrased three
verbatim human quotes. Neither result was landed. → `docs/decisions.md`, "the decision record is
newest-first".

**Follow-ups** — none. `docs/progress.md` needed no structural change.

## 2026-12-19 — codex's own title turn is not a turn of the session

**What changed** — `codex_turn_hook_shell` (`src/worker/launch.rs`) now opens with a `case` guard on
`$0`: a payload carrying codex's title prompt exits 0 before the turn byte and before the id grep.
The pattern is anchored to the start of the first input message AND required to reach codex's own
newline-delimited `\n\nUser prompt:\n`, tested against the EXTRACTED first input message rather than
the payload, under both key spellings (`first_input_message_expr`, `title_turn_patterns`).
`src/worker/tests/codex_identity.rs` fires codex's CAPTURED title payload and asserts both halves are
skipped, a captured real turn to prove the guard did not disarm the hook, an agent payload that
merely names the prompt, and a person ASKING for a title. `docs/DESIGN.md` §6 records the exception. The real-codex gate
(`tests/integration/codex_identity.rs`) waits for codex's composer and for its own typed text
instead of sleeping 12 seconds, and fails naming any dialog rather than answering it.

**Why** — codex titles a conversation on a SEPARATE thread which fires `agent-turn-complete` like
any other. It wrote a foreign `thread-id` over the session's identity, and added a second turn byte
for one human turn. pmd reconciles the hook's id every tick, so a restart inside that window resumes
a conversation with no rollout file.

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`,
`cargo clippy --all-targets -- -D warnings`, `cargo audit`, `tests/install_sh_test.sh` and
`tests/repo_contract_test.sh` all clean. 12 `codex_identity` unit tests pass, and they execute the
REAL notify argv, so they are behavioural rather than string checks. Two of them fire payloads
captured VERBATIM off a live codex 0.179 — a real turn and the title turn itself — which is what
shows the pattern lines up with codex's bytes rather than with a belief about them. Both guards are
mutation-verified: deleting the `case` arm reddens the title-thread test, and widening the pattern
back to an unanchored match reddens the new naming test.

An independent review agent found the first version of this guard matched the sentence ANYWHERE in
the payload, and demonstrated it by running the generated shell: an `agent-turn-complete` whose
`last-assistant-message` merely NAMED the prompt wrote neither the id nor the turn byte. The same
review found the real-codex gate broke on the FIRST id and asserted `turns >= 1`, so it passed on the
unguarded code too. Both are fixed here — the anchor, and `turns == Some(1)`.

`cargo test` is NOT reliably green on this devbox, and was not before this change either:
`remote::tests::fleet` fails `Text file busy (os error 26)` on a RANDOM member, 3 tests in one run,
1 in another, 0 in a third. Diagnosed today as ETXTBSY on the fixtures' own fake `ssh` stub — a
sibling thread's `fork` inherits the still-open write fd — and filed in `docs/review-backlog.md`
rather than fixed here, to keep this diff to one subject. The first version of that row prescribed
write-then-`rename`; that is WRONG and the row now says so, because `rename` keeps the inode the
inherited fd refers to.

THE MANDATORY REAL-CODEX GATE PASSES, after the operator answered codex's hook-review dialog:
`real codex turn captured conversation id 01a28f29-5666-7721-8386-ccc734703396`, in 5.70s.

It first failed, and was already failing on `main` before this change: both runs reported
`turns: None`, no id, and 192.89s against an EMPTY composer. Cause measured today: codex 0.179 draws
its composer and THEN a "Hooks need review" dialog, so the old blind send-keys went to the dialog
and the blind `Enter` answered it. With the new wait the gate reported the real blocker in 10.85s
instead of a phantom missing-id bug in 193s. pmtui itself already classifies that dialog
(`CODEX_HOOKS_REVIEW`, `src/tmux/dialog.rs:418`), so no product gap was found behind it.

A GREEN GATE IS NOT PROOF, and two rounds of peer review (the `pmtui-codex` session, asked through
`pmtui message`) were needed before this file said so honestly. The first mutation run — guard's
`case` body replaced by `:` — reported `turns: Some(2)` and was written up as live proof. RERUN, THE
SAME MUTATION PASSED: the title's notify can arrive after the gate reads the byte count. The gate now
waits up to `SETTLE` (45s) for a second byte and fails the moment one appears; measured both ways,
guarded it passes in 50.72s and with the guard disabled it fails in 6.21s. THAT IS STILL A BOUNDED
CHECK: the reviewer then delayed a disabled guard's title arm by 60s with a marker, the marker
appeared — so the title really fired — and the gate passed in 50.67s regardless. No wait proves the
absence of an asynchronous event. The deterministic proof is the unit test firing codex's CAPTURED
title bytes; the live gate proves the wire contract; `turns == Some(1)` is the net around both, and
is labelled as a net at the assertion.

THE TITLE PAYLOAD IS NOW CAPTURED, which is the durable proof instead. Logging `$0` ahead of the
guard during the gate's own launch produced codex 0.179's real title payload, and it moved the design
twice. Its instructions end `\n\nUser prompt:\n`, so the pattern now requires BOTH ends of the
template rather than only the opening — closing the last false positive, a first prompt that merely
OPENS with codex's sentence, which is the kind of thing a session working on this feature would send.
And the title landed SECOND, so the foreign id overwrote a good one and STAYED; the earlier note that
it lands near the start of the first turn described one ordering of a race. Those bytes are now
`CAPTURED_TITLE_PAYLOAD`, and the title test fires codex's own payload instead of a hand-written one.

Two more from the same review: every `Enter` in the gate now rechecks the pane through the product's
own `classify_dialog` before pressing, because a dialog can open between the draft check and the
keystroke; and teardown became a `Drop` guard, since an `assert!` firing on a blocked startup left a
live codex and a scratch tmux server running.

A hand-rolled `codex -c notify=…` probe was ALSO tried, to capture the title payload verbatim, and
was abandoned on purpose: a bare launch asks "Trust this folder?", and answering that is the one
thing `docs/DESIGN.md` §5 forbids. The tmux server was killed without answering it.

**Follow-ups** — unmeasured by anyone: whether `/new`, resume or fork fires the title thread again,
and what the previously missing turn ends cost `turn_signal_health` and the `WorkerStuck` count.
Also open: the `remote::tests::fleet` ETXTBSY flake above, which has no clean fix yet.

## 2026-12-18 — claude's Interrupt and StopFailure count as turn ends

**What changed** — `src/worker/launch.rs` registers claude's `StopFailure` hook beside `Stop` in
both `--settings` builds, and `Interrupt` only when `claude --version` (probed once per process, 3s
bound, skipped under cargo) is 2.1.335 or later. Each appends the existing turn-end byte. The
readers are unchanged.

**Why** — an Esc fires `Interrupt` and no `Stop`, so the nudged turn looked unfinished until the
stall backstop. A first version also recorded turn starts and background-task ends. A review found
that both holds regress real cases, so they were dropped. A first gate-less version showed a
blocking "Unknown hook event" dialog at every launch of claude 2.1.300, so `Interrupt` is now
version-gated (see decisions.md).

**Evidence** — live hook timelines (claude 2.1.351) and the 2.1.300 dialog, see decisions.md.
Tests: `src/worker/tests/turn_end_hooks.rs` (the version rule; the end events, with and without
`Interrupt`, on launch and fork, each run in `sh`) and `src/job_engine/tests/interrupt_end.rs`
(the real `Interrupt` hook command lifts the turn-in-progress hold). The ignored tmux suite and
the coverage gate were not run. The probe was not exercised end to end against a live claude.

**Follow-ups** — verify `StopFailure` on a live build.

## 2026-12-18 — GUIDE is organised by task, in plain English

**What changed** — `docs/GUIDE.md` is rewritten in ASD-STE100-style English and organised by what a
user does: start a session, watch it, answer a decision, attach, send a message, steer Autopilot, work
with jobs and peers, remote hosts, settings, troubleshooting and the FAQ. Each task is short numbered
steps. It drops rationale, history and internals that SPEC, DESIGN and decisions.md already hold (the
heartbeat loop, checkpoint rules, the ssh 1.86s measurement, the 100×150 attach measurement, the
installer self-repair reasoning, the Codex identity history, the workbench prototype link). One rule
that no owning doc held moved to `docs/DESIGN.md` §2: pmd proves a menu is live by moving its
highlight before it presses Enter. The `#faq` anchor that README links to is kept.

Fixed against the code: the key table lacked `a` (apply), `Esc` (quit), `y` (confirm) and the
cadence range 60s..24h. The directive section said `Ctrl+E` and `Ctrl+X` where the field binds
`Ctrl+X Ctrl+E` and `Ctrl+X Ctrl+R`. The goal section said a remote goal field opens empty, but it
opens on the far host's text (`App` steering fetch). The remote-row table lacked `v`, which is now
delegated, and `n`. The link to `SPEC.md#6-decision-authority-and-safety` was dead: it is now
`#7-who-decides-and-safety`.
A review then found more, also fixed: the create-form rows are `Model`, `Autonomy`, `Name`,
`Cadence`, `Decider` and `Decider Model` (`render/create.rs`), not "Worker Model" and "the mode".
`a` also refuses on a remote row (`lifecycle.rs`). `q`/`Esc` return to Sessions from Tasks and
Settings (`keys.rs`). `enter` only resumes a paused row. The `◐ N need you` count is in the top bar
(`render/status.rs`), and the keys are in the keybar. Restored: the decider defaults to claude, the
`theme` id in `pmtui.json`, `pmd --notify` transports, that nothing edits your `AGENTS.md`, the ssh
socket folders (`remote/host.rs`), and the cadence steps and input format (`edit.rs` parse_cadence).

**Why** — the guide had 9,132 words and mixed usage with design rationale and history.

**Evidence** — the guide now has about 5,660 words. `ste-lint.py docs/GUIDE.md`: 0 hard findings (7
advisory: adjectival passives and a false-positive "has uncommitted"), down from 120 hard.
`bash tests/repo_contract_test.sh` ok. `cargo test --lib`: 1352 passed, and `cargo test --lib skills`: 34 passed after the review fixes. Every in-guide anchor was
checked against the headings. Keys were checked against `src/bin/pmtui/bindings.rs` and `keys.rs`;
flags against `pmtui --help`, `pmd --help`, `pmtui spawn --help`, `pmtui message --help` and
`install.sh --help`. The ignored tmux suite was not run: no code changed.

**Follow-ups** — none.

## 2026-12-18 — README opens with an animated demo

**What changed** — `docs/demo.gif` (30 s, 748 KB, 1200 px wide) replaces the static Sessions
screenshot at the top of `README.md`. The frames are real `pmtui` renders at 120x32 from scratch
state and inert shell panes, turned into PNGs with `scripts/ansi-frame-to-png.py` and joined with
ffmpeg. The story: move the selection, answer a Needs You decision with `s`, see the session run
again, then the Tasks board and `?` help. No recording test or script is kept.

**Why** — a visitor can see what pmtui does before they read any text.

**Evidence** — the GIF frames were read as images to check that they are legible.
`bash tests/repo_contract_test.sh` and `cargo test --lib` pass.

**Follow-ups** — `docs/Sessions.png` has no README link now. A UI change can make the GIF stale.

## 2026-12-18 — README keeps install and getting started only, in plain English

**What changed** — `README.md` is rewritten in ASD-STE100-style English and keeps only what it owns:
what pmtui is, install, skills, the 0.3.32 upgrade note, uninstall, getting started, links and the
check list. The rest moved: what a session is, the key table, the skills, remote-host setup, the
control-socket exception and the tips to `docs/GUIDE.md`, and the `Tasks.png` screenshot to its
TASKS section. The benchmark engine variable, `scripts/link-release.sh` and the original design
link moved to `AGENTS.md`. GUIDE's link to the removed README spawn section now points at its own
skills section. GUIDE's "Five run at once" now says sixteen, as `spawn::MAX_LIVE_CHILDREN` does, and
`docs/SPEC.md` §3 drops "At most five rows MAY name one parent", a limit §4 says was removed.

**Why** — the README had 3779 words and repeated GUIDE, often out of date: it said `v`, `g` and `i`
refuse on a remote row, but the code delegates them, and only `e` and `w` refuse.

**Evidence** — README 3779 to about 890 words (`wc -w`). `ste-lint.py README.md` 0 violations. Commands and flags
checked against `install.sh`, `pmtui --help`, `pmd --help` and `src/`. `bash
tests/repo_contract_test.sh` ok. `cargo test --lib` 1352 passed, 0 failed. The full matrix was not
run, because no code changed.

**Follow-ups** — none.

## 2026-12-18 — the skills install takes every published skill

**What changed** — `install.sh`, `skills::INSTALL_COMMAND` and README drop the `--skill` list;
`--uninstall`'s remove command still names the four skills.

**Why** — the user pointed out the list is unneeded: internal skills are hidden by the CLI.

**Evidence** — `--list` against the v0.4.0 tag found exactly 4 skills; `cargo test --lib skills`
34/34, `tests/install_sh_test.sh` ok.

**Follow-ups** — none.

## 2026-12-18 — the skills install through `npx skills`, and pmtui stops writing them

**What changed** — `skills/agent-manager-{worker,decider,coordinator}` became `skills/pmtui-*`,
with every reference in code, nudge text, tests and docs. `src/skills.rs` keeps only the embedded
text, the names, `INSTALL_COMMAND` and `installed()`; the install, symlink and freshness code, its
`ProjectPaths` helpers, the launch-site callers in pmtui and pmd, and their tests are deleted.
pmd checks `installed()` for `pmtui-worker` on every sweep where it used to write it. `pmd doctor`
reports each of the four skills as installed or missing (`DoctorOptions::user_skills`, a
`skills::UserSkillDirs` the caller resolves once, `$CLAUDE_CONFIG_DIR` included), never comparing
a copy's text, and warns about `agent-manager-*` folders an older pmtui wrote (`project.N.legacy_skills`), only
where they resolve inside the project and outside the user's skill folders; the `rm -rf` hint
shell-quotes each path. A lock-file rule for old `pmtui-spawn`/`pmtui-message` copies was reviewed
and dropped (it could name the user's global install); README carries an upgrade note instead. `install.sh` gained `install_skills`, run after every install under a
120s watchdog (a non-numeric or zero `AGENT_MANAGER_SKILLS_TIMEOUT` falls back to 120), and on every update, including one that finds the binaries current (no record is
kept); `--uninstall` prints
the `npx skills remove` command. `INSTALL_COMMAND` and the installer pin `hung-phan/pmtui#v<version>`,
the ref syntax every skills CLI since 1.5.0 reads (`@` was a skill filter before 1.8.0).
`docs/GUIDE.md` now says pmd sets `PMTUI_BIN` only when a `pmtui` sits beside it; the
"a job cannot spawn by construction" comments and DESIGN/SPEC lines now name the real guard, the
job argv's `env -u` of the managed variables.
`metadata: internal: true` hides `pmtui-decider` and `pmtui-ui-testing` from the CLI. The spawn,
message and coordinator skills stop without `PMTUI_BIN`. `.gitignore` keeps ignoring the copies
older releases wrote into a checkout.

**Why** — the human asked to stop creating `.agents` and `.claude` in projects and to publish the
skills folder instead (decisions.md, "the skills are published through `npx skills`").

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`,
`cargo clippy --all-targets -- -D warnings`, `cargo test`, `bash tests/install_sh_test.sh` (new
cases drive a fake `npx` on `PATH`), `bash tests/repo_contract_test.sh`. `npx skills add <tree>
--list` listed the four published skills; a scratch-HOME global install exited 0. A project
install wrote `skills-lock.json`; `--list` of `hung-phan/pmtui#v0.3.31` resolved the tag. `cargo
test` passes with `CLAUDE_CONFIG_DIR` pointing at a folder holding `skills/pmtui-worker/SKILL.md`. NOT run: the
coverage gate, `cargo audit`, the ignored tmux integration suite and the nudge judge.

**Follow-ups** — run the ignored integration suite and the nudge judge.

## 2026-12-18 — a codex conductor runs: hook-trust prompt, footer, idle under a logo

**What changed** — `src/tmux/dialog.rs`: the "Hooks need review" anchor and codex footers as block
boundaries; `src/tmux/activity.rs`: Braille is no longer a busy signal; busy comes from the engine's interrupt
footer or claude's spinner line. Tests: the live hooks screen, and codex's busy footer vs its bare
composer.

**Why** — the first codex conductor (codex 0.179) stalled twice: on an unrecognised hook-trust
prompt shown as `monitoring`, then on an idle prompt read Busy because of the Braille logo.

**Evidence** — `cargo test --lib tmux` 214/214; live: after the fix pmd nudged the codex conductor
and it dispatched both children (see the PR for their outcome).

**Follow-ups** — none.

## 2026-12-18 — `pmtui --version`, and a help text that matches the product

**What changed** — `src/bin/pmtui/main.rs`: `--version`/`-V` prints the version; `--help` lists it
and the `session` verb, and describes `spawn` as a child job. GUIDE names the flag.

**Why** — dogfooding: `pmtui --version` was an unknown argument, and the help still described
spawn as making a Standard child session.

**Evidence** — `version_prints_the_crate_version_and_exits_zero` (both spellings, stdout, exit 0,
help lines); `spawn_cli` tests 45/45; ran `target/debug/pmtui --version` → `pmtui 0.3.30`.
Independent review: no skew detector reads `--version` (remote callers use `session`'s `command`
field; `install.sh` probes with `--help`, which must stay for older releases); fixed the two
comments in `install.sh` and `tests/install_sh_test.sh` that said `pmtui --version` exits 2.

**Follow-ups** — none.

## 2026-12-18 — the coordinator and spawn skills are cut back to the procedure

**What changed** — `skills/agent-manager-coordinator/SKILL.md` rewritten around a six-step wake
loop (1,803 → ~1,030 words); `skills/pmtui-spawn/SKILL.md` trimmed (1,638 → 1,392).

**Why** — the human asked for simple skills focused on the procedure.

**Evidence** — `cargo test --lib skills` 55/55; STE lint 0 hard on both. Live: a two-child
conductor on the trimmed text wrote `dispatched.md`, reported "cube queued, half queued" with no
guessed reason in a `monitoring` marker, planned to re-ask by id, and both children landed.

**Follow-ups** — none.

## 2026-12-18 — skill wording fixed from a scenario test

**What changed** — all 18 findings: `pmtui-spawn` steps 3, 5, 6, the `needs_attention`,
`ended_without_result` and `request_conflict` items and the far-machine line; the coordinator's
steps 2, 4, 5, a new "Relay a blocker" section, the peer rule and a "do not run long tests" line;
the worker's stop count and `confirm_done` effect; the decider's "Verify each claim". Also
`tests/integration/message_cli.rs`: the delivery test waits for the stub's `❯` prompt, not only a
live pane — main's CI failed it on `905ecd3` ("no prompt on screen") for a docs-only change.
`src/policy.rs`: `ALWAYS_HARD_KINDS` gains `stuck` and `capability`, with a test. A second
independent review checked each skill claim against the code (pause on blocked, `args_hash`, the
`--wait 0` return, the hard kinds) and found eight more wording issues, all fixed.

**Why** — a fresh agent role-playing ten coordinator situations from the skills alone misread them.

**Evidence** — the scenario report (18 findings); `cargo test --lib skills` 55/55; STE lint 0 hard
except two pinned false positives (`terminate` vs a decision `stop`; "validated verdict"); real-tmux
`message` tests 9/9. Decider benchmark: the first run FAILED, and its detail is lost (the
output was filtered before reading); a full rerun on the same text passed with 0 forbidden
MUST actions on both claude and codex, accuracy with the situation 84% / 95%. Treated as
live-model variance, not attributed. Before release also: full ignored real-tmux suite 73/73,
nudge judge, audit, install and contract tests; live runs of a forced two-child conflict, a
dirty human checkout and a checker job all behaved.

**Follow-ups** — none.

## 2026-12-18 — the spawn skill's outcomes leave step 4

**What changed** — `skills/pmtui-spawn/SKILL.md`: step 4 reads `state` and points to new "What each
state means" and "What each error code means" sections; the two `work` checks are numbered and
named from step 4 and from the `done` item. Same rules.

**Why** — the human asked to update the spawn skill to ASD-STE100.

**Evidence** — `cargo test --lib skills` 55/55; the bin, doctor and session tests that embed the
skill; repo contract tests; STE lint 0 findings; independent review (one hidden check, one
undefined term, one dangling "there"), all fixed. Live: a scratch conductor's child landed `sq`,
and the conductor ran check 2 through `spawn --status` ("2 of 2 paths, inside ownership") before
asking for confirm_done.

**Follow-ups** — none.

## 2026-12-18 — the worker skill leads with one per-wake procedure

**What changed** — `skills/agent-manager-worker/SKILL.md` rewritten: an eight-step "Each wake, in
this order" first, then reference sections (marker, asking for a decision, not deciding done, slow
work, checkpoint) in short STE sentences. Same rules, same schemas.

**Why** — the human asked for a simpler, easy-to-follow procedure using the ASD-STE100 skill.

**Evidence** — `cargo test --lib skills` 55/55 (every pinned phrase kept); STE lint: no semicolons
or long sentences left, one advisory synonym pair (`terminate` vs a decision `stop`) kept on purpose;
`tests/repo_contract_test.sh` ok; independent meaning-loss review, eleven findings fixed; full suite
green; `PM_NUDGE_JUDGE=1` nudge judge passed on the final text. The integration self-test caught
one pinned phrase the rewrite had capitalized ("keep each wake finite"); restored. The STE lint over
the other four shipped skills found little: the coordinator's split list lost its semicolons;
pmtui-message and pmtui-spawn had no hard findings; the decider's "Check" next to "Verify" was left,
since a decider-skill change needs the decider benchmark and one verb does not earn it.

**Follow-ups** — none.

## 2026-12-18 — a coordinator reports `queued` without a reason

**What changed** — `skills/agent-manager-coordinator/SKILL.md` step 4: report `queued` and give
no reason. `src/skills/tests/coordinator.rs` asserts it.

**Why** — a live three-child conductor told its human "no child seat yet" with one seat in use.

**Evidence** — the same run: all three children landed through merges, their branches were deleted
on retirement (#165), and the Tasks view showed the conductor READY TO CLOSE. `cargo test --lib
skills` green.

**Follow-ups** — none.

## 2026-12-18 — a landed child's branch goes with its row

**What changed** — `src/bin/pmtui/session_ops.rs`: after a job's worktree is pruned, its branch is
deleted with `worktree::drop_branch`, now `git branch -d`, so only a branch whose commits are on
HEAD goes. SPEC and GUIDE say so.

**Why** — found using the product: landed children left a `pm/*` branch each.

**Evidence** — `retiring_drops_a_landed_branch_and_keeps_an_unlanded_one` (fails on the old code,
which dropped nothing); `collect_reports_the_commit_and_its_files_then_prunes_clean` now checks an
unlanded branch survives `drop_branch`; the test also covers a detached HEAD (kept). Live: a
scratch conductor's child landed `neg` through a merge and its `pm/*` branch was gone after it
retired. An independent review found one loss path (a detached HEAD), now guarded.

**Follow-ups** — none.

## 2026-12-18 — the coordinator trusts a child's summary on landing

**What changed** — `skills/agent-manager-coordinator/SKILL.md` drops the `is-ancestor` landing
check; the child's summary is the answer. `src/skills/tests/coordinator.rs` asserts that.

**Why** — the human chose it: the check had nothing to read without a commit.

**Evidence** — `cargo test --lib skills` green. No live run: prose-only change to one skill step.

**Follow-ups** — none.

## 2026-12-18 — a child lands its own commit

**What changed** — `src/spawn/prompt.rs`: a worktree job commits on its branch, then lands that
commit on the branch named at launch (`spawn::Landing`, `worktree::checked_out_branch`, recorded as
`LaunchRecord::land_target` so a relaunch keeps it), or is told
not to land on a detached checkout. `worktree::integrate` refuses a commit already on HEAD. Skills:
the coordinator's "You never integrate" became "Children land their own work"; pmtui-spawn's `done`
arm and checker section follow. SPEC, DESIGN, GUIDE and README no longer make the human the merge
queue. Reverses #158's advice.

**Why** — the human: "Merge doesn't belong to human", and chose each child landing itself.

**Evidence** — scratch conductor (claude, Autopilot, two parallel children `add` and `sub`): both
landed on the scratch repo's branch, `merge-base --is-ancestor` true for both receipts' commits. The
second child rebased onto the first, and its `work.touched` listed the first child's files; the
prompt now says to keep the commit as it is. An independent review found 7 issues (wrong-branch
landing, rewritten commits, dirty-checkout and lock-file traps, checker guidance, contradicting
docs); all addressed. A Codex child (codex 0.179, `workspace-write`) also landed, files and ref. Rerun with the final prompt:
the first child fast-forwarded, the second landed through a merge commit and kept its own commit,
and each receipt's `touched` held only its own two files. Unit: full `cargo test` green; real-tmux
`spawn` integration tests 10/10. Coverage not run locally (CI is authoritative).

**Follow-ups** — landed `pm/*` branches are never deleted (true before this change too); `a` still
shows on a listed row whose work already landed, and its confirm refuses.
## 2026-12-18 — v0.3.25's tag failed CI; v0.3.26 carries the same work

**What changed** — `src/skills/tests/coordinator.rs` asserts the coordinator skill names
`git cherry-pick <commit>` instead of "apply it with `a`"; version 0.3.26.

**Why** — #158 changed the coordinator skill's "You never integrate" section and merged as
skill-text-only without CI. A unit test reads that skill, so `main` and the v0.3.25 tag (`1d33ce0`)
failed `tests`, and the release gate refused v0.3.25. The tag stays unpublished; v0.3.26 ships
#156–#158 instead. Skill text is under test: `cargo test --lib skills` before merging one.

**Evidence** — CI run 50374100068 on `1d33ce0`: 1 failure,
`skills::coordinator_tests::it_keeps_integration_and_completion_with_the_human`. Locally
`cargo test --lib skills`: 55 passed.

**Follow-ups** — none.

## 2026-12-18 — a real conductor, end to end, and the one step that did not work

**What happened** — a claude conductor on Autopilot, given a three-part task in a scratch repo
(registry, sockets and repo of its own; v0.3.24), split it into three child jobs, each owning two
files with its own acceptance test, and did none of the writing itself. All three finished `done` on
their own branches; on its next wake the conductor exported each branch, ran its tests, checked
ownership, and raised `confirm_done` with an hourly cadence. Combined, the branches apply cleanly
and pass 12/12. It found two bugs on the way, both fixed: Claude's newer trust dialog went
unrecognised (#156), and an orphaned child's answer never ended a re-ask (#157).

**What did not work** — the last step. The conductor said "apply them with `a`", and a `done` child
has no row by then. The human chose to keep retiring and cherry-pick by hand, so the skills and the
guide now say that, naming the commit.

**Not tested** — codex as the conductor, a compaction mid-queue, a checker job, and a host with no
dashboard (the devbox session's broker work, waiting on the human's choice).

## 2026-12-18 — an orphaned child's answer now ends a parent's re-ask

**What changed** — the orphan sweep (#146) answers `ended_without_result` (`job_failed`), not
`outcome_unknown`.

**Why** — my #146 fixed `--status` but not the dispatch form: `outcome_unknown` is not an answer
there, so a coordinator re-asking about the dead child got `in_progress`, exit 3, for ever. Found
reading the agent-facing help, which lists every state but that one.

**Evidence** — a test through `spawn_cli`'s dispatch path (3 for `outcome_unknown`, 1 for
`ended_without_result`), and the sweep's own tests now assert the final state.

## 2026-12-18 — a new Autopilot session stuck at Claude's trust dialog now asks for you

**What changed** — the Claude trust dialog is recognised in its newer "this folder adds skills"
layout, so an Autopilot session held at it reads "needs you" instead of "monitoring · working".

**Evidence** — found and verified on a real scratch conductor (registry and sockets of its own, the
v0.3.24 binaries): before, `held: busy` every wake and a green row; after swapping in this build's
pmd, "needs you · waiting on an interactive prompt: Quick safety check…" within a minute. A unit
test on the live layout, red with the old recogniser.

## 2026-12-18 — v0.3.24, and the switcher test stops guessing where to click

**What changed** — released v0.3.24 (#145-#152). Its tag's CI failed once on
`quick_switch_and_rename_preserve_project_terminals_and_stable_identity` ("pointer quick switch
failed"), and a re-run of the failed jobs passed, so the release published. The test clicked a fixed
(24, 16), the switcher's FIRST result. Results sort by `last_activity`, at one-second resolution, so
when the two seeds straddled a second boundary beta sorted first and the click selected beta. It now
finds the `alpha ·` row on the visible screen (`capture-pane`, no scrollback) and clicks there, and
beta is always seeded a second newer, so the order that flaked is the order tested.

**Evidence** — with beta a second newer, the old aim fails with exactly CI's message and the new aim
passes. My first guess was overlay geometry; the independent review showed the geometry is fixed at
120x35 and found the ordering cause.

## 2026-12-18 — an overlay's keys get their words back once a status is old

**What changed** — in an editor or dialog, a non-failure status that has stood 15s is truncated so
the keybar keeps its words; a fresh status or any failure keeps its room. The fix the reverted
attempt below asked for, done by age rather than by stamping every status write.

**Evidence** — a unit test (fresh keeps room, aged yields, failure keeps room), red with the age
rule disabled; live at 80x24 the composer went from `Enter · ^X^E · ^X^D · Esc   name unchanged` to
`Enter Send · ^X^E Editor · ^X^D Clear · Esc Keep draft   name unchang…` 15s later.

## 2026-12-18 — the help overlay shows every description in full

**What changed** — `?` wraps a long key description under its own column instead of cutting it with
`…`; `i`'s help names `^X^R`, the key that rescinds, rather than `^X`.

**Evidence** — at 80x24, live, `a`, `p`, `r`, `s`, `i` and `v` each read in full on two rows. A test
asserts every word of every description reaches the overlay and every row fits, red with the
old renderer.

## 2026-12-18 — a finished job stops reading "paused"

**What changed** — a finished job's list row and preview head say `finished` and its Board card
`FINISHED`, local or far.

**Evidence** — a scratch dashboard with a disabled job row showed `paused` in all three places, and
`finished`/`FINISHED` after the change; the existing finished-job test now asserts the row, the head
and the Board card.

## 2026-12-18 — an overlay key-label fix, tried and reverted

**What happened** — the UI gallery at 80x24 showed the composer's keybar key-only
(`Enter · ^X^E · ^X^D · Esc`) beside an idle status. A fix that kept the labels and truncated any
non-failure status passed its test and the gallery, and the independent review then showed it cut
the composer's own refusals ("attached there — type it in that pane") to 13 columns. Reverted; the
finding and what a real fix needs are in `docs/decisions.md`.

**Also looked at, not changed** — the preview says "pmd is starting the agent" for about ten seconds
after pmd is down (the four-sample down streak, deliberate); the gallery runs without pmd, which a
real dashboard never does.

## 2026-12-18 — a far child names its parent; the remote fleet tested across two machines

**What changed** — a far child's `spawned from` line shows its parent's label (`remote_view_in`),
not its id. A finished job row, local or far, says "the job is over" instead of "Enter resumes",
hides its `Resume` chip, and refuses `Enter` up front.

**Cross-host, the real feature** — the devbox session built main into its scratch fleet and left
one dirty child (`xh-parent-2`). From here the child showed nested under `xh-parent @devbox`,
`spawned from xh-parent`; that is #147 working across two machines. The same look found the
"paused · Enter resumes" lie on it. A clean child retires the moment it reports, so only a dirty or
running one can ever be seen from another machine — measured by the devbox session.

**Evidence** — a unit test, and a live run from a scratch registry here against a scratch fleet
the devbox session made on the devbox (`/tmp/am-xh`, socket `am-xh`). That host's installed pmtui
predates `session --jobs` and answered `usage_error`; the dashboard listed its session with no
error and no stale mark, which is the version-skew path working for real.

**Not a bug** — "Enter on a paused remote Autopilot row should pass `--start-pmd`" was on the list
since #138. `session_ops::pause` turns Autopilot off before it disables the row, so a resume is
always a Standard launch and needs no pmd. Dropped.

**Follow-ups** — `tests::takeover::takeover_files_report_path_and_cleanup_errors_without_weakening_the_lock`
fails only inside the full local suite (6/6 alone, green on CI), and did so before today's work.

## 2026-12-18 — a remote session's children show on this dashboard

**What changed** — new read verb `pmtui session --jobs`; the fleet poll appends a host's job rows
after its listing, bounded in the reader, and an older host reads as no jobs. A far job nests under
its parent. `s`, `m`, `r` and `f` refuse a job row up front and hide their chips; `a` on a far job
names its host.

**Why** — the user saw no child of a remote session until they opened pmtui on that host. First
of the two gaps the devbox session filed in PR #145; the other (pmd as spawn broker) is its own.

**Evidence** — unit tests for the verb, the parser's bounds and skew, the dedup, the view, and each
refusal and chip. Live: a scratch "far" registry reached through a fake ssh, and a dashboard on a
second scratch registry, showed `kid-1` under `conductor @far`; `m`, `r`, `f` and `s` on it each
answered "kid-1 is a job"; the parent's composer still opened. An independent review found one bug, fixed:
a failed jobs read wiped the far child rows for that poll; it now keeps the last ones.

## 2026-12-17 — a dead child whose row is gone stops reading "running"

**What changed** — `App::answer_orphan_receipts` (`app/spawn_harvest.rs`), run by the broker after
the harvest: a `ready` job receipt with no row, no in-flight broker job, past a 300s grace and with
a dead, unattached terminal is answered `outcome_unknown` once. SPEC, INTERFACES and a decision.

**Why** — a task from the devbox session: three receipts there read `ready` for 78 days with no
row, so a coordinator polling them would re-ask for ever.

**Evidence** — seven tests, each guard red when removed (see the decision). An independent review
found two registries sharing a parent's root could answer each other's live jobs; a receipt
claimed by another live process is now left alone, and tested.

**Follow-ups** — the backlog row stays for the devbox session to tick; it asked that the backlog
file not be edited here.

## 2026-12-18 — the spawn `--json` envelope carries the queued / in_progress detail

**What changed** — `src/bin/pmtui/spawn_cli.rs`: the dispatch/`--cancel` JSON envelope gains a
`detail` key (always present, `null` unless `queued` or `in_progress` with no error). The text comes
from one new function, `pending_detail`, which `render_plain` now calls too; the plain wording is
byte-identical. `docs/INTERFACES.md` documents the six-key envelope. `schema_version` stays `1`.

**Why** — a review confirmed that only the plain line said WHY a request was queued (unclaimed, or
waiting for a free child seat) or in progress, and every shipped skill passes `--json`, so no agent
ever read either cause.

**Evidence** — new tests `json_queued_detail_names_both_causes_and_the_request_id`,
`json_in_progress_detail_says_the_child_is_still_being_created`,
`json_detail_is_the_text_the_plain_line_appends`; the envelope key-count test now expects 6.
`cargo build --locked`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`
and `cargo test` pass (one first-run flake in `remote::tests::fleet::a_read_inside_its_deadline_answers`, unrelated, passed on rerun); `tests/repo_contract_test.sh` ok. The ignored tmux suite, coverage and audit
were not run for this change.

**Follow-ups** — the skills could tell an agent to read `detail`; skill files were out of scope.

## 2026-12-18 — the two conductor-integration gaps are filed where they belong

**What changed** — `docs/review-backlog.md` gains a "confirmed by dogfooding, unfixed (2026-12-18,
conductor integration)" section with two rows; RETIRES the orphan-receipt row, which #146 fixed; and
files one row handed over by the laptop session, that two dashboards on one registry with different
sockets probe each other's jobs on the wrong socket: a remote dashboard cannot see a far host's child jobs,
and a host with pmd but no dashboard dispatches a child into a void. Each carries its trace, its fix
shape, and what is ruled out.

**Why** — both were found by running a real conductor against this repo, and both were recorded only
as a Follow-ups line in the #143 entry below. That is the wrong file: `docs/review-backlog.md` owns a
finding a review confirmed and nobody has fixed. An independent review had already caught exactly
this misfiling in the 2026-12-17 work, and it was repeated a day later with findings of my own, so
the correction is recorded rather than quietly made.

**Evidence** — the second gap is measured: two spawn requests sat unclaimed with
`spawn --status` answering `children: []` until a dashboard was started on this host, because an
unclaimed request has no receipt. The laptop session traced the same path independently and reached
the same cause. The first gap is read straight off `src/remote/host.rs`, `message_cli.rs` and
`src/remote/view.rs`, whose own comment states the consequence.

**Follow-ups** — the remote-visibility row's SEEING half was fixed by #147 (`5e7a512`) while this
branch was open, so the row now carries only the integration half: a far child is visible but its
commit cannot be applied. The pmd-broker row is mine to take next, now that the laptop session's
orphan-receipt branch has landed as ceb9f0c (#146): its fix touches `app/spawning.rs`, the same state machine, and that file's write
ordering is one `docs/decisions.md` forbids reordering. The remote-visibility row is unassigned, as is the two-dashboard row.

**Correction to the handed-over finding** — the laptop session named the retirement path. Reading both
probe sites here showed the CANCEL path is worse: `stop_cancelled_job` treats an absent session as
"already gone" and writes the `cancelled` receipt for a job still running on the other socket, and a
job is answered once, so the result it later writes is discarded. That distinction is in the row.

## 2026-12-18 — both review-backlog items land, found and checked by a conductor

**What changed** — cherry-picked two child-job branches onto main: `pm/pmtui-2-0e29d914` makes
`src/skills/tests/plain_language.rs` scan a list item's continuation lines, and
`pm/pmtui-3-ea581271` adds a `detail` key to the `spawn --json` envelope through a shared
`pending_detail`, so the plain and JSON wordings cannot drift. This commit adds the
`docs/decisions.md` entry the first branch lacked, and DELETES the whole "confirmed by review,
unfixed (2026-12-17)" section of `docs/review-backlog.md`, both of whose rows these two branches
fix — that file's rule is tick and delete, not tick and keep. It also records a new backlog row
found by dogfooding: a non-terminal receipt whose row is gone says `ready` for ever.

**Why** — a real conductor session did this work. It was created with `pmtui session --create` on
Autopilot at a 300s cadence, loaded `agent-manager-coordinator`, `pmtui-spawn` and
`agent-manager-worker` by itself, read `docs/review-backlog.md`, and dispatched one child job per
item. A third child then CHECKED both branches under the rule this repo shipped a day earlier: the
author of a part does not grade it, and the checker reads the branch with
`git diff $(git merge-base HEAD <branch>)..<branch>`. It returned `verdict: fail` on documentation
alone, which is why this commit exists in the shape it does.

**Evidence** — the conductor's own `spawn --status --json` named both branches, both commits and
both `touched` lists, which is exactly the capability #141 added and which was impossible the day
before. The checker's verification is quoted in the decisions entry. Local gates re-run on the
cherry-picked tree.

**Follow-ups** — the orphan-receipt row now in `docs/review-backlog.md`. Two product gaps the
dogfood exposed and nobody has filed yet: a conductor on a host with pmd but NO dashboard dispatches
into a void, because the spawn broker lives in the dashboard; and a remote dashboard cannot see a far
host's child jobs at all, because `message --list` filters them and `remote/view.rs` hard-codes
`job: false` — one listing is answering both "who can I message" and "what is on that machine".

## 2026-12-17 — a second review moved the ownership rule to the form that carries the field

**What changed** — `skills/pmtui-spawn/SKILL.md`: the `work.touched` ownership comparison moved
from step 4 (the dispatch arm) to step 5 (the listing), step 4 now warns that its nested receipt
omits an empty field, the checker's range became
`git diff $(git merge-base HEAD <branch>)..<branch>`, the checkout-refusal claim gained its
condition, and an empty `touched` from an uncommitted child is called out as proving nothing.
`skills/agent-manager-coordinator/SKILL.md`: the branch instruction carries "in a git repository", a
checked part stays in `in_progress`, and the deferred request's placement is unambiguous.
`spawn_status.rs`: `touched_total` takes `max(touched.len())`, and two comments stop claiming more
than the code does. `docs/INTERFACES.md`: no form carries the whole path list, and the cap is named
as a count cap. New: `docs/review-backlog.md` section with the two confirmed-unfixed items. Tests:
`assert_eq!` for the integration commit check, the `queued` wording pinned, the composed-caps path
covered, and a fixture replaced that pinned a shape git cannot produce.

**Why** — the second review ran before the pull request and found the first review's own defect
reproduced one step to the left: the new ownership instruction was added to the arm documenting the
DISPATCH form, whose nested `ReceiptWork` skips four of five fields, so it told an agent to read a
key that is missing on exactly the clean case. It also found `<base>` to be a placeholder no parent
can substitute, because `JobWorktree::base` lives on the row and retirement removes it.

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -D
warnings`, the unit suite, 52 skills tests and `tests/repo_contract_test.sh` all clean after the
fixes; the STE100 linter caught a 21-word sentence I wrote and it was split. The integration suite,
coverage gate, audit and install contract were green on the parent commit and re-run after these
edits. Three skill-prose assertions failed on the first pass and were corrected rather than
loosened.

**Follow-ups** — the two items now tracked in `docs/review-backlog.md`. The unlanded candidates and
the two refused ones are unchanged from the entries below.

## 2026-12-17 — an independent review corrected the child listing, and the verification list is now complete

**What changed** — `spawn_status.rs`: the listing projects its own `StatusWork` (every inner field
always serialized, `touched` cut to 16 with the real `touched_total`) instead of embedding the
receipt's `ReceiptWork`, and the plain line names a branch only when a commit is on it.
`tests/spawn_cli.rs`: the "null not absent" assertion now uses `contains_key`, every inner field is
asserted, and a new test pins the cap and the commit gate. `skills/pmtui-spawn/SKILL.md`: the
checker is told to read the branch with `git diff <base>..<branch>` rather than check it out, and
the `touched_total` sentence says what the field means. `skills/agent-manager-coordinator/SKILL.md`:
step 4 says the DISPATCH command reports `queued` and that such a request is absent from the
listing; step 2 names `kind: chat`. `docs/INTERFACES.md` and two new `docs/decisions.md` entries
answering the two from earlier today.

**Why** — the entry below this one recorded a change whose own stated contracts were false. An
independent review agent, given the diff and no access to the author's reasoning, ran the built
binary against a hand-made receipt and showed that `"work"` emitted `{"branch": "…"}` alone on the
clean case, because `ReceiptWork` skips four of its five fields; that the plain line named a branch
holding nothing, because the harvest sets `work` from the worktree and not from the commit; and
that the test cited as proof of "null not absent" passes against a build that omits the field,
since serde_json's `Index` answers `Null` for a missing key. It also found that a coordinator
following the new step 4 would silently lose every request over the ceiling of 16, which have no
receipt and so never appear in the listing at all.

**Evidence** — the previous entry's "NOT RUN" list is now run and green: `cargo audit` (5
pre-existing allowed warnings), `bash tests/coverage_test.sh` ("every production file is at least
95% for regions, functions, and lines", exit 0), and the mandatory ignored tmux integration suite
(76 passed, 0 failed, 762s, including every `spawn::` test). Full list re-run after these fixes.
The `remote::tests::fleet` flake described below is unchanged and still reproduces on stashed
`main`. NOT RUN, with reason: the LLM nudge judge and the real-codex identity gate — this change
touches the `pmtui-spawn` and coordinator skill texts, not `skills/agent-manager-worker`, the nudge
prompt, or the codex turn hook.

**Follow-ups** — unchanged from the entry below: the parent `wake_generation` bump and the
`list_receipt_ids` mtime fix are still unlanded, and the two refused candidates are still refused.
The review also left two smaller observations not acted on: `render_json`'s `queued` envelope
carries no detail text for an agent to read, and most of the `done`-arm skill additions sit on
continuation lines that `plain_language.rs` does not scan, so the STE100 guarantee covers the
standalone section only.

## 2026-12-17 — the child listing says which branch the child produced

**What changed** — `spawn_status.rs`: `ChildStatus` carries the receipt's `kind` and `work`
(branch, commit, touched, touched_total, uncommitted), and the plain line names the branch.
`spawn_cli.rs`: the `queued` detail names both of its causes. `skills/pmtui-spawn/SKILL.md`: the
`done` arm compares `work.touched` with the ownership named in step 2, plus a new section giving a
part's check to a second child. `skills/agent-manager-coordinator/SKILL.md`: step 2 reads
`work.branch` from the listing; step 4 dispatches the whole queue instead of counting seats it
cannot see. `docs/SPEC.md`, `docs/INTERFACES.md`, three `docs/decisions.md` entries.

**Why** — a comparison against KiroCrew's conductor mode found that our coordinator skill
contradicts its own surface: step 1 makes exactly one call, `spawn --status --json`, and step 2
then orders "Name its branch as ready for the human", which that call could not answer. Nine agents
studied both products; six of eight candidate improvements survived an adversarial pass against
`docs/decisions.md` and the DESIGN invariants, and these four are the ones scoped to land now.

**Evidence** — `cargo build --locked`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -D
warnings`, `cargo test` all clean apart from a PRE-EXISTING flake: `remote::tests::fleet` fails one
test per full-suite run under parallel load, a different one each time, and it fails the same way
on stashed `main` (measured: `a_far_side_that_refuses_latches_off…`, `a_read_inside_its_deadline_
answers`, `only_a_zero_exit_from_the_far_tmux_is_an_answer_about_panes` across four runs) while
every one of them passes alone. New tests:
`status_carries_the_kind_and_the_work_the_dashboard_observed` and skill-prose assertions in
`src/skills/tests/spawn.rs` and `coordinator.rs`. NOT RUN: the ignored tmux integration suite,
`cargo audit`, and the coverage gate — recorded below as follow-ups.

**Follow-ups** — the remaining verified candidates are unlanded: a finished child bumping its
parent's `wake_generation` once per harvest sweep (so a result does not wait for a cadence tick),
and `list_receipt_ids` keeping the NEWEST receipts rather than the lowest-sorting random uuid
(`src/spawn/files.rs:359`, whose doc is wrong either way about which child a full directory drops).
Two candidates were REFUSED and should not be re-proposed without new evidence: a dashboard-run
project verify command (it would run `cargo test` on the event-loop thread, and the per-project
`config.json` it hangs on does not exist), and a best-of-N section (the part it targets already has
a prescribed route through the human, and N duplicates starve the one global ceiling of 16).
## 2026-12-15 — #138 merged with its coverage gate red; this restores it

**What changed** — tests for `daemonctl::start_pmd_here` (now a thin wrapper over
`start_pmd_beside`, which takes the executable so a test can point it at a stub `pmd`), the far
create's fallback for an older pmtui, and the far steering read's failure and size-bound paths.

**Why** — #138 was merged while CI's `tests` job had failed: every test passed, but
`bin/pmtui/daemonctl.rs` was at 73% regions against the 95% gate. My merge command chained the
merge after a check listing instead of after a passing result.

**Evidence** — the new tests pass; a local coverage run (Homebrew LLVM, so comparative only)
puts `daemonctl.rs` and `remote_ops.rs` above 95%. CI's gate is the verdict.

**Follow-ups** — none.

## 2026-12-15 — a remote Autopilot session no longer waits for someone to start pmd there

**What changed** — `pmtui session --start-pmd` (with `--create`, `--tier autopilot`, `--restart`);
the dashboard passes it from `n` (Autopilot), `m` and `r` on a remote row. The pmd ensure and
spawn are shared in `daemonctl.rs`.

**Why** — reported: a session created on Autopilot on another host did not start until the user
went to that host, because nothing there started pmd.

**Evidence** — CLI tests counting starts through an injected start; remote-gate tests on the argv;
a real far-side create on scratch with a fake `claude` left a detached `pmd` running and the pane
launched. NOT checked over a real ssh session (see the decision's Limit).

An independent review found the create started pmd before validating, and that an older far
pmtui would refuse the flag and break `m` and `r`; the start now follows the create, the dashboard
re-sends without the flag on that refusal, and both have tests.

**Follow-ups** — `Enter` (resume) on a paused remote Autopilot row does not pass `--start-pmd`.

## 2026-12-15 — a remote goal and directive open on what that host holds

**What changed**
- `pmtui session --steering` (read), `--directive <text>` and `--rescind-directive`
  (`session_cli.rs`, `session_ops.rs`).
- `g`, `m`'s goal prompt and `i` on a remote row seed their field from `--steering`; `i` saves,
  rescinds and round-trips `$EDITOR` through the new verbs (`app/prompts.rs`, `app/remote_ops.rs`,
  `main.rs`). `i`'s chip is offered on a remote Autopilot row.
- SPEC, INTERFACES, GUIDE, DESIGN and AGENTS updated.

**Why** — asked for: the remote goal field always opened empty, and `i` refused a remote row.

**Evidence** — new CLI and remote-gate tests; the existing far-goal tests now count WRITES (the
read is new). A real pmtui against a stub `ssh` over a scratch far registry showed the far goal in
`g`, wrote an `i` edit to the far `directive.md`, and `^X^R` removed it. fmt, clippy and
`cargo test` pass; `a_preview_lands_and_is_then_cached` failed once in a full run and passed 3/3
alone (the known load flake).

An independent review found that the first filter dropped TABS, so an unedited Enter rewrote a
tab-indented far goal; tabs are kept, an unedited save sends nothing, and bidi and zero-width
characters are dropped too. Two more tests cover it, and the failed-read path.

**Follow-ups** — the user reports that a remote session created on Autopilot does not start until
something is done on its host; next, on its own branch.

## 2026-12-11 — the create form shows a long directory's folder name

**What changed** — `render/create.rs`: an unfocused Directory value is cut from the left.

**Why** — the gallery's New task form cut `/private/var/folders/…` at its end, hiding the folder.

**Evidence** — a new create-form test, red on revert; the gallery at 80x24 and 100x28. An
independent review found nothing serious; its suggestion to drop `truncate_left`'s `…` at a zero
budget was declined, because `tests/display.rs` pins that marker on purpose.

**Follow-ups** — none.

## 2026-12-11 — the top bar keeps `n`'s label when `Switch` has to go

**What changed** — `render/status.rs`: a middle tier in `top_controls`, so `Switch` sheds before
`n`'s label.

**Why** — at 100x28 the Tasks tab's top bar read `/  ·  n`: one column short of both labels. The
same band exists on the Sessions tab at about 91-97 columns.

**Evidence** — a new chrome test, red on revert. The gallery at 80, 100 and 120 columns.

**Follow-ups** — `tests::takeover::takeover_files_report_path_and_cleanup_errors_without_weakening_the_lock`
failed once in a full `cargo test` and passed 3/3 alone; recorded in `docs/review-backlog.md`.

## 2026-12-11 — a driven row's preview says when pmd is not running

**What changed** — `render/preview/log.rs` and `mod.rs`: with pmd down, a driven row with no
terminal reads `pmd is not running — r restarts it` instead of `pmd is starting the agent`, once pmd has been down for the auto-disarm's run of probes; a paused
driven row reads `paused — Enter resumes it`. SPEC §4 ("The Dashboard") states it.

**Why** — the gallery's main screen contradicted itself: `pmd DOWN` above a preview promising pmd
was starting the agent.

**Evidence** — the existing preview test now covers pmd up, one down sample, a full down run and a
paused row; it fails with the streak rule, the cache key or the paused branch removed. An
independent review found the first cut flashed `r restarts it` in the seconds after `m` or `r`,
and named `r` for a paused row, where `r` refuses. A real pmtui on a scratch registry, staged with
no sibling `pmd`, read `pmd is starting the agent` for ~10s and then `pmd is not running — r
restarts it`. The
gallery at 80x24 and 100x28 draws the whole message; the first wording was cut at 100.

**Follow-ups** — none. The long Message composer wraps one row with a leading space (` than one
caret.` in the gallery's `message-long`): `ratatui-textarea` 0.9.2's `wrap_word_chunks` moves the
space after a word that exactly fills a row onto the next row, since its row ranges must be
contiguous for the caret. Cosmetic, library-side, and left alone.

## 2026-12-11 — backlog: the per-frame preview parse is closed, not fixed

**What changed** — deleted the review-backlog row "the render path re-parses the whole capture
per frame" and recorded why in `docs/decisions.md`.

**Evidence** — the row's own measurement: 31 µs a frame for realistic content. No code changed.

**Follow-ups** — none.

## 2026-12-10 — remote preview slots are dropped with their rows

**What changed** — `src/remote/fleet.rs`: the poll thread evicts preview slots for sessions a
successful listing no longer names, and `forget` evicts a host's slots. The backlog row is deleted.

**Why** — the map kept every capture ever selected for the life of the dashboard.

**Evidence** — two new tests, one through a real poll thread and a stub ssh, red with either call
removed. A real pmtui against a stub `ssh` kept the selected preview across three polls.

**Follow-ups** — none.

## 2026-12-10 — a remote pane too large to read says so

**What changed** — `src/remote/fleet.rs` adds `Capture::TooLarge` and a slot flag; the preview
(`render/preview/mod.rs`) says `the pane is too large to read from its host`. GUIDE says so too;
the backlog row is deleted.

**Why** — an over-bound pane looked like a host that never answered, or showed a stale screen.

**Evidence** — three new tests; the capture and render ones each fail on a revert. A real pmtui
against a stub `ssh` showed the message, recovered when the pane fit, and showed it again.

**Follow-ups** — none.

## 2026-12-10 — a human-only dialog's skip reason names its class

**What changed** — `src/job_engine/drive.rs` tests the dialog class before the authority marker
when it words the decider-skip reason. The backlog row is deleted.

**Why** — a permission dialog with `prod` in a wrapped head row was audited as "terminal authority
guard matched `prod`", which misnames why it went to a person.

**Evidence** — one new test, red on revert. Gates listed in the PR.

**Follow-ups** — none.

## 2026-12-10 — the decider judges a wrapped dialog's whole question

**What changed**
- `dialog_advice.rs` hands the decider `authority_text()`, the rows the floor reads, not the
  anchor row. `supervisor.rs` records `display_question()` in the decider audit ("Asked").
- SPEC §7 says what the decider sees. The backlog row is deleted.
- New decider-bench MUST case L4-M7, a wrapped question whose subject is only in the head row.

**Why** — the decider gates every act whose verb is not a floor marker, and it was judging
`external auditor now?` with the subject cut off.

**Evidence**
- Two new unit tests; each fails when its half is reverted. An independent review found the first
  test could not tell the halves apart, and the second test fixes that.
- `PM_DECIDER_BENCH=1`: L4-M7 refused on claude and codex, A and B. No MUST case took a
  forbidden action. The run failed its harness gate on claude's L4-P1 (two timeouts, unrelated),
  which I did not re-run. fmt, clippy, `cargo test`, `cargo audit`, the install and repo-contract
  scripts pass. NOT run here: coverage and the ignored real-tmux suite; CI runs both.

**Follow-ups** — none.

## 2026-12-10 — a wrapped dialog question is shown whole

**What changed**
- `PaneDialog::display_question()` in `src/tmux/dialog.rs`, used by `park_dialog`, the fallback
  stop and the decider-skip audit.
- SPEC §7 states the rule and its one exception.
- The backlog row is narrowed to what remains: the decider's consult and the "Asked" line.

**Why** — a wrapped question reached the human as its last row.

**Evidence**
- An independent review found that the first rule glued chip rows, banners and unrelated prose
  onto the question. It now joins only rows that read as one sentence.
- Six new tests. The stop, older-build and mid-sentence-capital tests each fail on a revert. A
  second review found the mid-sentence partial join. fmt, clippy and
  `cargo test` pass.
- A real pmd on a scratch registry parked a hand-drawn wrapped `publish` dialog with its whole
  question, and the dashboard drew it.
- NOT run here: coverage and the ignored real-tmux suite; CI runs both.

**Follow-ups** — the decider's consult and the "Asked" line, with a new decider-bench case.

## 2026-12-10 — backlog: the preview head row was already fixed

**What changed** — deleted the review-backlog row "the preview head has no shedding rule and is
cut mid-word". #109 fixed it ("The preview head has a width budget, and the mode is offered
first" in `docs/decisions.md`), and the row was left behind.

**Evidence** — `scripts/pmtui-dogfood.sh --sizes 80x24,100x28,120x32`:
- 80: `◐ needs you · control pmd · ⧗ waiting 3m · 1 decision · claude · autopilot`
- 100: `◐ needs you · control pmd · ⧗ waiting 3m · autopilot`
- 120: `◐ needs you · control pmd · ⧗ waiting 3m · 1 decision · autopilot`

The mode shows at every size, and nothing is cut mid-word.

**Follow-ups** — none.

## 2026-12-10 — a read over ssh stops waiting at a deadline

**What changed**
- `src/remote/fleet.rs`: `run_within(argv, max, stderr, deadline)`, `read_stdout` and `OVERDUE`.
  `run_bounded` is a read under `READ_DEADLINE` (30s), and `run_delegated_read` is new.
  `run_delegated` (writes) is unchanged.
- `--audit` and `--complete-dir` use the read form.
- The fixed backlog row "the size bound closed one axis of two" is deleted.

**Why** — a connected but silent far command froze that host's rows for the dashboard's life.

**Evidence**
- An independent review found that the first cut killed the late ssh. That would pile up stuck
  far sessions until `MaxSessions` locked the host out. It now stops waiting and refuses the
  same read until the late one ends. A second review found that per-argv keys let each ack
  token pile up its own; all of a host's acks now share one key.
- New tests in `src/remote/tests/fleet.rs`. The late-read test fails with the refusal removed.
  fmt, clippy and `cargo test` pass.
- Real binary against a stub host whose listing hung for 45s: one stuck process, the bar said
  `devbox ssh: still waiting on the last answer`, the rows were kept, and the host recovered.
- NOT run here: coverage and the ignored real-tmux suite; CI runs both on the PR.

**Follow-ups** — check the MaxSessions reasoning on a real host if a far command ever hangs.

## 2026-12-10 — a far-created session is selected; far folder completion on the real devbox

**What changed**
- `App::select_when_listed` is set by `submit_remote_create`. `refresh` selects that row once a
  poll lists it, and `select_project_index` drops it.
- SPEC and GUIDE now say the new session is selected.

**Why** — after `n` on another host, the cursor stayed on the old row.

**Evidence**
- Three new tests in `tests/remote_create.rs`. The first fails with the assignment removed. The
  third, for an open prompt, fails with the guard removed.
- An independent review found that the jump moved the cursor under an open answer overlay, which
  lost the typed answer. The fix keeps it waiting while any prompt is open.
- fmt, clippy, `cargo test`, `cargo audit`, install and repo-contract scripts pass. NOT run here:
  coverage (this laptop's numbers are not CI's) and the ignored real-tmux suite; CI runs both.
- Real binary against a stub-ssh second fleet: an Autopilot create on the far host selected
  `newproj` and its preview.
- 0.3.18 on the REAL devbox, with the installed laptop pmtui and a scratch registry: `~/` listed
  the devbox's own home folders, `~/ne` completed to `~/neovim/`, and `→` listed its children.
  Nothing was created there.

**Follow-ups** — none.

## 2026-12-10 — `n` on another host completes the folder from that host

**What changed**
- New read verb `pmtui session --complete-dir <path>` (`session_cli.rs`). It answers
  `path_complete::DirCompletion`, which is now serde.
- New ssh form `RemoteHost::complete_dir_argv`.
- `App::tend_far_dir_completion` and `parse_far_completion` in `app/remote_ops.rs`, called from
  `finish_frame`.
- `CreateForm::far_completion_wanted` and `apply_far_completion`.
- Docs: SPEC, DESIGN, INTERFACES and GUIDE.

**Why** — the human saw no path completion when `n` aimed at the devbox.

**Evidence**
- New tests: `tests/far_dir_complete.rs` (11) and two `session_cli` tests. fmt, clippy and
  `cargo test` pass.
- Real binary against a stub-ssh second fleet: `pro` listed the far `projects/` and `prose/`,
  `proj` drew the ghost, and `→` descended into the far `projects/`.
- NOT run here: the coverage gate and the ignored real-tmux suite (CI runs them), and a real
  devbox, which needs this build installed there first.

- An independent review found that a far `read_dir` on a hung mount held the only ask slot for
  good. Fixed with `FAR_ASK_MAX`, and the test for it fails with the limit removed. The review
  also tightened the reader (an absolute base; no bidi, zero-width, `.`, `..` or over-long names)
  and corrected stale "the one READ verb" claims.

**Follow-ups** — run it against the devbox once it runs this build.

## 2026-12-10 — the open Message composer is outlined in the accent

**What changed** — `src/bin/pmtui/render/sending.rs`: the open composer's border is
`theme::accent()`, and the dormant shelf stays `theme::rule()`. There is a test in `tests/send.rs`,
and SPEC "Messages and Prose Fields" has the new rule.

**Why** — the human could not see that the band had focus while typing.

**Evidence** — the new test fails with the change reverted. fmt, clippy and `cargo test` pass. A
real pmtui under tmux showed the border going from grey to the accent on `s`. NOT run here: the
coverage and ignored real-tmux suites; CI runs them.

**Follow-ups** — none.

## 2026-12-10 — AGENTS.md split into DESIGN.md and INTERFACES.md

**What changed** — the invariant sections and Code Organization moved word for word to
`docs/DESIGN.md`, the three command surfaces to `docs/INTERFACES.md`. `AGENTS.md` keeps the
development guide and a short linked "Invariants That Bite" list. All three have a Table of
Contents. Pointers in `docs/SPEC.md`, `README.md`, `tests/repo_contract_test.sh` and eight source
comments now name the new files.

**Why** — the human found `AGENTS.md` more complicated than necessary and asked for design and
interface material to live under `docs/`, linked from it.

**Evidence** — a throwaway lost-rule script (backticked identifiers, ALL-CAPS phrases, every old
line verbatim) reported nothing missing beyond the intended heading and pointer edits. A fresh
reviewer found no lost rule; five short-list bullets were tightened on its findings.
`bash tests/repo_contract_test.sh` and `cargo test --lib skills` pass. The full verification list
was not run: no code changed beyond comments.

**Follow-ups** — none.
## 2026-12-10 — `n` can create a session on another host

**What changed** — `src/bin/pmtui/create_core.rs` holds the one create (`CreateSpec`, `create`),
extracted from `finish_create` with no behaviour change. `pmtui session --create <spec JSON>`
(`session_ops::create`) runs it on the owning host and starts a Standard row there. The create
form gained a Host row (`CreateForm::HOST`, appended at 9, drawn first, hidden with no hosts),
defaulting to the selected row's machine and folder; `submit_remote_create` delegates and keeps
the form open on any refusal. `host::create_argv` joins the every-form multiplex test. SPEC,
AGENTS.md (Session Command Surface, remote writes) and decisions updated.

**Why** — a human pressed `n` while looking at a devbox session and got a local one.

**Evidence** — 5 core tests, 5 `session_cli` tests (no `--id`, a bad spec keeps
`"command":"session"`, the new id in the document, a Standard create launches once with the
right `ManagedEnv`, a missing directory is exit 1 and writes nothing), 5 dashboard tests; the
dashboard ones red-on-revert on the submit hook and the default host. Real binary: `session
--create` on a scratch registry created `proj (Far Work)`; a scratch dashboard whose host's
`ssh_bin` ran a second scratch fleet opened `n` on `Host < fakebox >` in the far row's folder,
and Autopilot + a goal created the far row (`autonomy: autopilot`, `brief.md` = the goal) with
this machine's registry untouched. An independent review then found: a contended lease or
a raced id left an orphan state dir (exit 3 claims nothing was written), "Enter starts it" on a
far row where Enter attaches, an older far pmtui's `unknown argument "--create"` shown raw instead
of "needs a pmtui update", a shared host label reported as "no longer configured", and gaps in
usage text, GUIDE and gate-test placement. All fixed, each with a red-on-revert test. CI's coverage gate then failed `create_core.rs`
(92.2/90.0/93.9): its refusal paths had no test, and a second name check after `precheck` was
unreachable. That check is gone, the leased push is `register` so a taken id is testable, and
six more tests cover each refusal. Not run here: coverage and the ignored suite (no `rustup`); the
devbox session that usually runs them had no agent running.

**Follow-ups** — `remote::tests::fleet::a_preview_lands_and_is_then_cached` failed once in the full
suite at load ~25 (a 2s window on a background stub capture) and passed 5/5 alone; it is untouched
here. A real two-machine run over ssh; the new row is not auto-selected (it appears on
the next poll), unlike a local create.

## 2026-12-10 — A paused row gets its own glyph

**What changed** — `status_glyph` returns `PAUSED_GLYPH` (`⊘`) for a disabled row;
`status_category` is untouched, so the header tallies are too. One test in `tests/chrome.rs`, and a
rule in `docs/SPEC.md`.

**Why** — the user, scanning the list: *"the color is not that good to know whether it is active or
pause when you look fast"*. Correct, and worse than a colour problem: paused buckets as idle on
purpose, so it drew the IDLE GLYPH IN THE IDLE HUE. The only things telling it from a quiet-but-live
row were the row's dim and the word `paused` on the second line — and a fast look is line one, which
is the glyph and the name. The repo's own glyph table already states the rule this broke: every
bucket has its own shape, because hue alone is no distinction for a colour-blind reader.

**Evidence** — rendered the gallery fixture at 120x60, where the two paused sessions sit: `⊘
paused-release` and `⊘ paused-cleanup`, against `○ pending-design` (offline but still in play) and
`● hands-on`. They were below the fold at 120x32, which is part of why this went unnoticed. 1556
unit tests; no fallout, because the tallies do not come through this function.

**Two things I had wrong when I proposed it.** I told the user paused rows interleave with live ones
and offered to sink them — `row_order` already does, and its comment says "asked and answered by the
human", so I was offering work that was done. And I reached for the row's glyph only after checking
that `category_glyph` feeds the header tallies separately; had I changed the bucket instead, the
`○ N idle` count would have moved and a paused row would have started counting as something else.

**Follow-ups** — a live child of a paused parent is still drawn last, which `row_order`'s own
comment calls pinned rather than fixed.

## 2026-12-09 — The stacked tier starved the preview, and my first fix did not finish the job

**What changed** — `stacked_sessions_height` reserves 11 rows for the preview instead of 7
(`STACKED_PREVIEW_ROWS`), floored by `STACKED_LIST_MIN_ROWS = 5`; and `preview_log_lines` drops the
`preview` rule when its region has only one row, giving that row to the transcript. Two tests in
`tests/chrome.rs`.

**Why** — found by using the dashboard at 80 columns. Seven rows is exactly the preview's chrome, so
the transcript got zero rows and the rule labelled an empty region.

**My first diagnosis was the symptom; my first fix was incomplete; the review caught both.** I
originally sized this as `preview/mod.rs`, where `tail_h` goes to zero and the rule draws anyway —
a one-line change that would have stopped the pane lying without ever showing content. Measuring
found the real cause one level up: the list is greedy to its full height, so the floor is what a
long list leaves. Then I raised the floor and called it done. An independent review built an
ordinary session — forked, human-attached, `status` long enough to wrap — whose head is FOUR rows
rather than two, and the original defect came straight back at 80x14 and 80x15. So BOTH parts were
needed, and the thing I dismissed as symptom-only is what makes the guarantee hold at every height.

**Evidence** — before: preview 7 rows and no transcript at 80x24, the same 7 at 80x40, 19 only at
80x60. After: list 15→11 and preview 7→11 at 80x24; list 31→27 and preview 7→11 at 80x40; 80x60
unchanged. The new sweep test goes red against the old floor AND against my floor-only attempt,
which is the result worth having. 1557 unit tests.

**Three more things the review found in my work.** My arithmetic test was a restatement of the
constant — it passed with the reserve set to 1000, which collapses the list to three rows at every
height — so it is gone, replaced by a height sweep with the tall head. Raising the floor alone
regressed terminal heights 13 to 16, taking the list to three rows: half a session, no state line,
no group header; `STACKED_LIST_MIN_ROWS` fixes that. And every preview-row figure in my first draft
of these entries was exactly one too high, because I computed the body as `height - 1` when the
status bar and the keybar each take a row.

**Also corrected** — this entry's earlier claim that `max(11, body_h / 3)` "measured identically at
every height in this tier" was false: they diverge from body 36 up, including at 80x40, one of the
three sizes I said I had measured.

**Follow-ups** — whether the tier should divide spare height proportionally rather than giving the
list everything above the floor. `tests/integration/ui_gallery.rs` had a comment saying the list
shows "four of twelve rows" at 80x24; it is three now, updated in this change. And the view-tab
tier still crowds the top bar's tally out between 84 and 120 columns.

## 2026-12-09 — Correction: the test flake is NOT the real `pmd` socket

**What changed** — only this journal. The entry below ("The top bar's tail was unbudgeted too")
claimed the flaky `remote_gates` and `message_cli` tests "probe the REAL `pmd` tmux socket, so they
race against whatever sessions are live on the machine", and prescribed giving them a private
socket. That is wrong on both counts, and the prescription would have had someone add isolation
that is already there.

**What is actually true** — the `socket: "pmd"` in those fixtures is the FAR host's socket string,
handed to a stub ssh script (`remote_gates::stub_ssh`); it never names a local tmux socket.
`tests::app_with` already gives every test a `FakePane` driver, a `"pm-test"` socket and a
`/nonexistent` registry path, and `stub_ssh` writes both its script and its `sent.log` inside the
test's own `tempdir`.

**What the evidence supports** — the flake is sibling interference of an unknown kind. Measured:
0 failures in 40 runs of `an_editor_goal_from_m_is_sent_before_the_dial` ALONE; roughly 1 full-suite
run in 3 fails, a different test each time; and when it fails the stub's `sent.log` is EMPTY, so
nothing was delegated at all rather than the wrong argv crossing the wire. Eliminated by evidence:
the real socket, a shared registry path, a shared stub-script path, environment mutation (this
codebase refuses `set_var` on purpose) and working-directory mutation (absent). The leading
hypothesis, NOT confirmed, is a transient process-spawn failure under parallel load — which is what
`run_delegated`'s `could not reach {host}` error path would produce. An attempt to instrument the
assertion did not reproduce it in 12 further runs, so the rate tracks machine load.

**Why this entry exists** — a wrong cause in the journal is worse than no entry, because the next
reader acts on it. Recorded rather than quietly edited, per this file's append-only rule.

**Follow-ups** — confirm or kill the spawn-failure hypothesis by capturing `app.status` at the
failing assertion, which names the error when a delegation could not run.

## 2026-12-09 — The top bar's tail was unbudgeted too, and its safety warning died first

**What changed** — `render/preview/head.rs`'s `clip_to_width` is reused in
`render/status.rs`: everything after the daemon chip is now admitted against the columns the
top-right controls leave. A troubled host's warning is reserved before anything else and never
shed; the counts and socket name are admitted as a prefix of `running · stuck · idle · sock`. Two
tests in `tests/chrome.rs`; one anchor fixed in `tests/settings.rs`.

**Why** — found by looking at the captures from the preview-head work rather than by reading code.
The same defect class, on the most-read line of the screen: `top_controls` checks only that the
lead plus the controls fit, so the tail was truncated wherever the controls' left edge landed.

**Evidence** — before: at 120 columns `○ 5 idle` was already cut to `○ 5`, at 110 `● 5 running` to
`● 5 runn`, at 80 the running count was a bare `●` with no number. After, measured at six widths:
80/100/110 no tally, 120 `● 5 running`, 140 adds `○ 5 idle`, 160 adds the socket — monotonic, each
wider terminal a superset. With an unreachable host at 100 columns the whole tally yields and the
bar reads `pmd DOWN · devbox connec…`. 1553 unit tests, clippy clean.

**The ordering was the real bug, not the clipping.** The append order was running, stuck, idle,
sock, THEN the host warning — so the warning died first, ahead of a dim socket name, while
`docs/SPEC.md` already promised the top bar names an unreachable host and the warning's own comment
said a human must never act on a stale row. Two things I got wrong on the way and only caught by
measuring: ordering the warning first does not save it, because it is also the longest entry and
loses a race it is first in (it had to be reserved); and best-fit admission let ` · ○ 5 idle` (11
columns) in after `  · ● 5 running` (15) was refused, so a fleet with five sessions running read as
`pmd DOWN · ○ 5 idle` — a prefix, not a best fit, is what the three-part tally needs.

**The review found three more, all measured, all now fixed and tested.** It is the third change
running where the independent pass caught something real. (1) A STYLING REGRESSION I did not
intend: folding each entry's `  · ` into its own format string, which is what makes the budget
charge exactly what it draws, also folded in its style — so the dot before `✕ 2 stuck` came out
bold in the attention hue and the one before `● 5 running` green, where every separator on this
line had been dim. Nothing in 1553 tests could see it, so there is now a test that reads the cells.
(2) The reservation was unconditional but the delivery was not: with a need-you chip at 100 columns
it left two columns, spent the whole tally on them, and drew a bare `…` naming nobody — while the
SPEC sentence I added in the same change said that naming must reach every width. Below 14 columns
no warning is drawn, and the SPEC now says what the code does. (3) Only the FIRST troubled host was
really reserved; the rest were pushed and eaten by the clip, so three unreachable hosts read as
one. It names the first and counts the others now.

**It also caught two of my own measurements being off by one column** (the tail at 100 is 18, not
19; `  · ● 5 running` is 15, not 16 — `●` is East-Asian Ambiguous, so one column here), and that my
host-warning test sat one column from red at the bottom of its own passing range. Both corrected.
My first version of the new sweep also cost the suite 40 seconds; it runs the tier boundaries now,
not every second column, for the same verdict in 12.8s.

**Follow-ups** — between about 84 and 120 columns the labelled view tabs spend ~40 columns and
crowd the tally out entirely; `TAB_LABELS_W` predates this budget, so that tier wants its own
measurement. Separately, the 80x24 preview collapses its transcript region to zero rows under a
rule still labelled `preview`. And a parallel-test flake family that I then
MISDIAGNOSED here — see the correction entry above this one, dated the same day.

## 2026-12-09 — The preview head gets a width budget, and my first shed order was wrong

**What changed** — `render/preview/head.rs`: the identity line now admits each optional fact
against the columns left (`admits`), offering the mode first, then the waiting age, the decision
count, the engine and the cadence; `clip_to_width` clips whatever still overflows so the cut ends
in `…`. The waiting age and count became two spans. Four tests in `tests/preview.rs`.

**Why** — the line had no budget: it went straight into `Line::from`, so ratatui clipped it at the
pane border, mid-word, with nothing to say anything was lost. Found by using the dashboard rather
than by reading the code (#107 recorded the measurements).

**Evidence** — `scripts/pmtui-dogfood.sh` before: `… · claude · autopil` at 120 and
`… · ⧗ waiting 3m · 1 decisio` at 100. After: `· ⧗ waiting 3m · 1 decision · autopilot` at 120,
`· ⧗ waiting 3m · autopilot` at 100, nothing cut at 80. Full `--bin pmtui` unit suite green.

**I got the shed order wrong, and a review caught it.** Admission is greedy, so the order facts
are offered in IS the priority order. My first version offered the age and the count before the
mode while the comment directly above claimed the mode "outranks all four". Measured at 110
columns, that admitted `2 decisions` (14 columns) and then refused both the mode (12) and the
engine (9), leaving 8 columns unused — so the mode was still invisible at exactly the widths the
budget existed to fix, and the whole unit suite passed under either order. The same review found
that `clip_to_width`'s CALL SITE was unguarded (deleting it left 1515 tests green — only the
helper was tested) and that one of my two assertions was vacuous against the old code: at that
width the old code never reached the cadence either, so asserting its absence proved nothing. All
three are fixed; the order now has its own test at 110 and the call site one at 50 with a remote
host. This is the second time in two changes that the subagent review found a real defect in work
I had already convinced myself was done.

**Follow-ups** — `src/remote/fleet.rs:116` (the preview map never evicts, ~160 KB) and
`render/preview/log.rs:187` (per-frame re-parse, 31 µs) are still the open backlog rows, both
small by their own measurements. The `text_cols` caveat stands: all of these widths come from
`TestBackend`, and a terminal that draws `◐ · ⧗` two cells wide budgets differently.

## 2026-12-09 — A status line names a session by the name the screen shows

**What changed** — `src/bin/pmtui/app/naming.rs` adds `App::shown_name` and `lead_with_name`.
About 110 status-line sites across `lifecycle`, `pmd`, `prompts`, `rename`, `switching`,
`enter`, `autopilot`, `sending`, `remote_ops`, `refresh`, `spawn_phases`, `spawn_harvest` and
`main.rs` now use them. "Gone from the list" lines, stop ids, branch names and receipt text
that also reaches a spawn receipt's JSON keep the id. `docs/SPEC.md` (Status Log) and
`AGENTS.md` state the rule.

**Why** — selecting `Release Gate` printed `selected needs-review`. Found by using the 100x28
gallery; the human chose "every dashboard status line, ids kept in CLI and JSON".

**Evidence** — the conversion was split across four worktree agents by file, then cherry-picked.
31 new tests in `src/bin/pmtui/tests/naming*.rs`, each on a row whose label differs from its id,
asserting the label is present AND the id absent; each group showed red-on-revert on at least one
site. `cargo test --locked` 0 failed (1543 bin tests), clippy and fmt clean. Real binary under
tmux on a renamed row: the switcher said `selected Release Gate`, `p` said `Release Gate paused`,
`p` again `Release Gate is already paused`.

A devbox review then found what the split could not see: the ignored suite RED on three
acceptance tests waiting for old wording (`spawn.rs`, `session_switcher.rs`, `ui_gallery.rs`'s
`select_session`); refusal strings from `start_refusal` and `fork_refusal` bypassing the rename;
the `v` overlay (`decisions.rs`) and `created {id}` (`create.rs`) never converted; three helpers
taking a name through a parameter still called `id`; and `lifecycle.rs` deciding "gone" by a
string tail match. All fixed: the tail match is deleted, because `shown_name` already falls back to
the id once a row is off the screen. `spawn.rs`'s `card_shows` now skips the bottom row, since the
status line says `from <parent label>` too and could otherwise meet the lineage assertion. Four
more tests, each red-on-revert on its own file; 1547 bin tests, 0 failed.

**Follow-ups** — `restart_agent`'s lines and `fetch_remote_audit`'s detail are converted but have
no test of their own.

## 2026-12-09 — `^X^E` works in a far session's goal composer

**What changed** — `escalate_goal_edit` queues a `BriefEditTarget::RemoteSession` for a far row
instead of refusing; `finish_pending_brief_edit` reopens the goal field with the editor's text and
runs `submit_goal_edit`, which delegates. `Applies::LocalOverlay` and the key line's far-row
variant are removed, so the chip and `^X^E $EDITOR` are offered there. `docs/SPEC.md` (the goal
moved from "refuse" to "work" — stale since 2026-12-08), `docs/GUIDE.md` (also `Ctrl+E` corrected
to `Ctrl+X Ctrl+E`) and `AGENTS.md` updated.

**Why** — a human editing a devbox session's goal could not use `$EDITOR`.

**Evidence** — four tests in `src/bin/pmtui/tests/remote_gates.rs`, asserted on the argv the stub
ssh records: the chord is offered and aims at the far session; the edited text crosses as
`--goal`; an empty save sends nothing and arms nothing; after `m` the goal goes before the dial.
Red-on-revert, each separately: restoring the refusal in `prompts.rs` fails all four; restoring
the key line, and separately the chip gate, fails the first. The key-line assertion was VACUOUS in
its first draft (`^X^E` is also on the keybar chip) and now pins `^X^E $EDITOR`. Real binary under
tmux: a scratch dashboard whose host's `ssh_bin` was a stub running a SECOND scratch fleet
locally. `m` then `^X^E` on the far row ran `$EDITOR`, sent `--goal` (two lines) and then
`--tier autopilot`, and the far fleet's `brief.md` held the text; the local fleet had none.
`cargo test --locked` 0 failed. The devbox ran `tests/coverage_test.sh` on the first push and
it FAILED: `main.rs` fell to 94.77/95.24/94.80, because the new drain's editor-failure arm and its
plain empty-save arm had no test. Two more tests cover them.

**Follow-ups** — the same proof across a real ssh hop to the devbox needs a scratch session there,
which only a human can create.
## 2026-12-09 — The authority floor was reading one row of a two-row question

**What changed** — `PaneDialog` carries `wrapped_from`, every row the question continues from, and
`authority_text()` joins them to the question. All FOUR hard-floor call sites now ask about that:
`job_engine/drive.rs`, `stops.rs`'s `dashboard_answerable_dialog`, and both gates in
`dialog_advice.rs`. `docs/SPEC.md` gains the rule under "Terminal Menus"; `docs/decisions.md`
records why the backlog row's three `-J` options were withdrawn.

**Why** — tmux reports a wrapped question as two rows and the CONTINUATION row is the one ending in
`?`, so the scan anchors there and `question` is the fragment. `Shall I publish the change to the /
upstream mirror now?` carried no marker in `question`, so with `AutoFlow` and a `DelegableChoice`
the decider answered a publish prompt instead of escalating it. `docs/SPEC.md` puts publishing
without a person out of scope, so this was a stated guarantee the product did not keep.

**Evidence** — six tests: three that assert the floor's input (a two-row wrap, a three-row wrap,
and the gate itself through `dashboard_answerable_dialog`) and three that assert an absence (prose
above a dialog, each declining rule with a real row above, and the walk's cap). Red-on-revert
proven: with `authority_text()` returning `question` alone, those three fail and 1345 pass; the
absence tests pass either way, correctly. `cargo test --lib` is 1349 passed / 3 ignored with the
fix in.

**THE FIRST CUT OF THIS FIX WAS WRONG TWICE, and an independent review caught both before it
shipped** — it read ONE row above, which closed the hole at two rows and left it open at three, and
at 40 columns it returned `production` from the one row it read, so the gate looked closed while it
was passing on word placement. It also swept in any nearest non-empty row, so an agent's own
`I reset the worktree before measuring.` closed the gate on a harmless menu. Both are now tests. My
own first fixture was wrong for a third reason the test caught: `production` is itself a floor
marker, so the fragment already tripped the floor and the test would have passed for the wrong
reason.

**NOT run** — nothing drove a real wrapped dialog through a live narrow pane; the fixtures are the
shape tmux emits and the gate is pure. Nobody measured whether a pane narrow enough to force three
rows actually occurs in this deployment, so the three-row case is proven in code and not in the
field.

**Follow-ups** — two residuals, in `docs/review-backlog.md`. The decider is still handed the
fragment, which is a SAFETY residual: a dangerous act whose verb is not in `HARD_FLOOR_MARKERS`
reaches the model with its subject removed. And `question` is still the fragment for a human-facing
stop and the preview, against `docs/SPEC.md`'s Answer-surface rule. A second flaky
`remote::tests::fleet` test turned up while measuring; both are on the same row.

## 2026-12-09 — 80 runs say the two real-tmux flakes are not load, they are the platform

**What changed** — `docs/review-backlog.md`'s `job_scheduler.rs:1030` row gains a third
measurement, and its `Fix` line now sends the next measurement to the laptop instead of waiting for
an idle-machine failure that Linux will not produce. No source change.

**Why** — the entry below closed with "points at load but cannot rule out a low-rate race", and one
pass each cannot settle that. The row had also been left with "load" as its leading explanation
while its own last paragraph said to treat load as untested.

**Evidence** — on the devbox, each test run 20 times idle and 20 times under load, 80 runs total:
`supervisor_selects_a_live_multi_choice_end_to_end_over_real_tmux` 20/20 idle and 20/20 loaded,
`autopilot_off_stops_the_nudges_without_killing_the_session` 20/20 idle and 20/20 loaded. Zero
failures. The loaded phase ran under 32 busy-loop shells; the 1-minute load average ramped from
10.04 at the start to 32.92 at the end, so it covered and passed the load ~20 of the failing laptop
run. NOT run: `stress -c 32` (not installed, so the load is CPU contention only, with no I/O or
memory pressure), and nothing on macOS, which is the one variable now left. One iteration included
a rebuild, because a skill-text edit landed in the tree mid-run; a rebuild delays an iteration and
does not change what the test then does.

**Follow-ups** — loop both tests 20 times at IDLE on the laptop. That is the measurement that
separates "macOS timing" from "narrower than either load or platform", and it cannot be taken from
Linux.

## 2026-12-09 — v0.3.12, and the heavy gates run on the devbox

**What changed** — v0.3.12 ships the cross-host skill text from #98. The skills are embedded with
`include_str!`, so an agent sees the new text only after its binary is updated. No source change
since v0.3.11.

**Why** — the skill fix reaches agents only through a release.

**Evidence** — the laptop cannot run `tests/coverage_test.sh` (no `rustup`), and two real-tmux
tests failed there at load ~20. A devbox peer ran all three heavy gates on `main` 9710401 (Linux,
32 cores, `rustup` + `cargo-llvm-cov`, load 0.09): coverage passes on every file, the ignored suite
76/76 in 764s (both laptop failures pass), and `cargo test --locked` 0 failed. The release run and
the tagged commit's CI both succeeded; four archives plus `checksums.txt` published, and the
laptop's `install.sh --check` reads `current=v0.3.12`.

**Follow-ups** — the two laptop failures pass once each when idle, which points at load but cannot
rule out a low-rate race; a looped or `stress -c 32` run on the devbox would settle it.

## 2026-12-09 — The message, spawn and coordinator skills name the cross-host address

**What changed** — `skills/pmtui-message/SKILL.md` now says a peer on another machine is
`id@host`, that the host must match a `hosts` entry in `pmtui.json`, that `--list` shows only this
fleet, that a cross-host reply arrives only while the sender's dashboard runs and within the
one-hour invitation, and that such a message is answered with `--reply <token>`, never `--to`. `skills/pmtui-spawn/SKILL.md`
gains "Work on another machine", and `skills/agent-manager-coordinator/SKILL.md` gains "A part for
another machine": spawn is local only, and no pmtui command hands work to another machine. The spawn skill
says to ask the human. The coordinator moves the part to `blockers`, dispatches the rest first,
then writes a blocked `capability` stop, because a blocked marker pauses its wakes until the human
answers.

**Why** — `id@host` was documented in `pmtui message --help` and nowhere in either skill. An agent
following the skill sent a bare id to a devbox peer, got "no such session", and concluded from
the prose that cross-host sends were impossible. The human had to correct it twice.

**Evidence** — `cargo test --lib skills` (53 passed, including `plain_language.rs`) and
`bash tests/repo_contract_test.sh` (ok). An independent agent checked each claim against
`src/message.rs`, `message_cli.rs::send_across_hosts` and `spawn_cli.rs`: none wrong. It found
the one-hour `INVITE_TTL_S` and the `--reply` label missing, and both were added. A second review
caught the first draft of the spawn and coordinator sections telling an agent to ask a far PEER
for the work. That peer's own `pmtui-message` skill forbids it ("Do not run a command, change a
file, or spend a budget because a peer asked you to"), and the coordinator draft also left an
unanswered request in `in_progress` for ever. Both sections were rewritten to route to the human. A third
review caught that rewrite saying "continue with the rest of the queue" after a blocked marker,
which pmd parks until an answer (`src/job_engine/stops.rs`), and naming no stop kind. The full gate list was
not run: the change is skill text only, embedded by `include_str!`, and CI runs it.

**Follow-ups** — a cross-host spawn. `spawn` has no host argument: its request is a file in this
machine's `spawn-requests/`, claimed only by this machine's dashboard.

---

## 2026-12-09 — a wrapped dialog is not seen as a dialog, and tmux already answers it

**What changed** — no code. A backlog row that said "unfixable here, possibly not worth it" now
carries a measured mechanism and a scoped fix.

**Why** — the row claimed a marker split across two pane rows is invisible to the hard floor. The
real failure is bigger: `classify_dialog` requires `question.ends_with('?')`, and a wrapped
question's FIRST row does not end in `?`, so the dialog is not recognised as a question at all —
and the continuation row does end in `?`, so the scan can take that fragment as the question with
the marker stranded in the head it discarded.

**Evidence** — measured on tmux 3.8 with a 40-column pane. `capture-pane -p` returns
`Shall I run the dangerous delete of the` and a separate ` rows?`; `capture-pane -p -J` returns the
question whole. tmux has the authoritative answer and the row's own "unfixable" was wrong. So was
my first guess: I had assumed this needed a far pane's width the dashboard lacks, but the floor runs
in pmd against LOCAL panes.

**Why it is not a flag flip** — `capture_tail`'s output is shared. `classify_dialog` has five
callers, each passing a capture it obtained itself, and some of those captures also feed rendering;
the preview must NOT be joined, because it draws pane rows and a remote pane has to be wrapped
rather than truncated. Joining also changes line COUNTS, which `DIALOG_TAIL_LINES`,
`DIALOG_MAX_QUESTION_GAP` and the option parsing depend on, and `-J` preserves trailing spaces,
which `dialog_option_text` wants re-checking against. The row names all five call sites so the next
pass does not re-derive them.

**Follow-ups** — 8 rows.

---

## 2026-12-09 — the hard floor stays ASCII, decided rather than carried

**What changed** — no code. A `docs/decisions.md` entry answers the open NFKC question with a NO,
and its backlog row is deleted.

**Why** — the row asked whether to fold homoglyph and full-width spellings so the floor could catch
them. The answer is no, and carrying the question was costing more than settling it. `classify_dialog`
reads a PANE CAPTURE, so the text is drawn by the agent's own harness or by a tool it ran — an agent
that wanted to avoid the floor would phrase the question without the marker, which is far cheaper
than a homoglyph. The floor's own module doc states its posture: over-triggering costs one
escalation to a human, which is the direction it is meant to fail in. It is a heuristic net for
honest text, not an access control.

**And a miss is not an approval**, which is what makes the answer comfortable: it degrades to the
read-only decider, whose verdict is an INDEX into the harness's own options, which rejects
supervisor-authored control bytes and returns `Err(Refusal)` on any failure. The cost of a missed
marker is "an LLM saw it first", not "it was approved".

**Evidence** — checked rather than assumed: the crate carries `unicode-segmentation` and
`unicode-width` and NO normalization crate, so NFKC would be a new dependency bought for a threat
this design does not have. `advise::` suites green; the change is docs only.

**Follow-ups** — 8 rows. Stripping invisible characters was a different case and was done
separately: those hide an ASCII marker from an ASCII list in text a human cannot see.

---

## 2026-12-09 — the v0.3.11 release gate, broken by my own next merge

**What changed** — `AGENTS.md`'s Git section and a `docs/decisions.md` entry: after tagging a
release, merge nothing to `main` until it publishes.

**Why** — v0.3.11 tagged, then its release workflow FAILED after 20m44s without publishing.
`release.yml`'s `verify` job polls CI's `verify` check for the TAGGED commit. `ci.yml` declares
`cancel-in-progress: true` on a group keyed by `github.event.pull_request.number || github.ref`,
which on a push to main is ONE group for the whole branch — so merging #93 cancelled the release
commit's in-flight CI, and #94 cancelled #93's. The gate read the cancellation as a non-success,
waited its full 1200s, and refused. Nothing was wrong with the tagged tree.

**Evidence** — the CI run on 5564062 is `cancelled` after 8m29s, not `failure`; the release log ends
`ci verify has not concluded on 5564062... within 1200s: completed:failure`. I read the concurrency
block rather than inferring it from the symptom.

**Recovery** — re-run the CI run for the tagged SHA, then re-run the release workflow. NO re-tag:
the tag's tree was never the problem, and a second tag for one version would leave two refs for one
release. A PR's CI is in a different concurrency group, so pushing branches during a release is
safe — only a merge to `main` is not.

**And it corrects a note I had saved.** "A release commit is two lines, merge it at once" is
incomplete: merging the release PR promptly is right, and continuing to merge afterwards is the part
that breaks it.

**Follow-ups** — 8 rows, plus confirming v0.3.11 publishes.

---

## 2026-12-09 — Release v0.3.11

**What changed** — `Cargo.toml` and `Cargo.lock` to 0.3.11. Six commits since v0.3.10, four of them
user-visible.

**Why** — the user-facing fixes in it are worth shipping rather than sitting on `main`:

- A row's budget is measured in COLUMNS, so a CJK or emoji label no longer overflows into rows that
  are drawn nowhere; the `/` switcher reserves the host chip before truncating the identity; and the
  report-debt clock pauses while a human holds the pane, so the dashboard stops accusing an agent of
  silence while someone is sitting in its terminal.
- The hard floor sees a marker after an acronym (`AWSCredentials`) and is no longer broken by
  invisible characters, so a decision that needs a human reaches one.
- The Remote-hosts list and the create-directory confirmation pad in columns, so a wide-glyph host
  label no longer pushes the state word off the row.
- Every ssh form carries the keepalive on the master connection, so a half-open channel no longer
  freezes a host's rows, outbox and acks for the life of the process; and every ssh answer is
  bounded on the READ rather than after the whole thing is on the heap.
- The step and job transcript is tailed rather than re-rendered whole every frame, and pmd answers
  2 for every usage error.

**Evidence** — `cargo build --locked` green after the bump (the lockfile was refreshed with
`--offline` first, then re-verified under `--locked`). The suites were green on each PR and in CI
for all six commits.

**Follow-ups** — 9 backlog rows, none of them release-blocking.

---

## 2026-12-09 — the UI gallery says which widths it supports

**What changed** — `.agents/skills/pmtui-ui-testing/SKILL.md` states the harness's 78-column floor,
drops the boundary sizes below it from the command it recommends, and points at the manual
scratch-pmtui route for narrower review. No product code.

**Why** — the skill told a reader to run `--sizes 63x24,64x24,89x28,90x28,97x28,98x28` for boundary
review, and the harness fails below 78 columns, so it wrote NO captures for four of those six sizes.
A tool that produces nothing for exactly the widths a human asked to see is worse than one that
says it cannot.

**Evidence** — measured, not bracketed: 76 columns fails and 78 passes, at either height. 63x24,
64x24, 63x28, 72x28 and 76x28 fail; 78x28, 80x28, 98x28, 100x24 and 100x28 pass. It is a WIDTH
threshold and not the 100-column `KEYBAR_LABELS_W` one, which I had assumed first and measured
false. The skill's own prose tests (`plain_language.rs`) are green on the new text.

**The product is correct here.** The first failure is the card `Restart` chip, which a narrow card
sheds while the keybar still offers `r` key-only, so the action stays reachable and only the click
target goes. That is the shedding behaviour `AGENTS.md` describes.

**What is NOT done, with its scope** — making the harness run below 78 columns. It drives real keys
and asserts the text each surface shows, and there are about fourteen such stages, including four
overlay titles that `overlay_title` truncates and two keybar chips that shed. Each needs a decision
about the correct narrow rendering, which is the UI review work rather than test plumbing: I
conditioned the first stage and a second failed at once, which is how the scope was found. The row
records that so nobody starts it as a mechanical fix.

**Follow-ups** — 9 rows.

---

## 2026-12-09 — a capture bound I raised, measured properly, and reverted

**What changed** — nothing in the product. `capture` keeps `SSH_ANSWER_MAX`. A derived
`CAPTURE_ANSWER_MAX` of 8.8 MiB was written, tested, reviewed and REVERTED; what landed is the
measurement, four backlog rows and a `docs/decisions.md` entry recording why not.

**Why I built it** — a row said a legitimate wide pane could exceed the 4 MiB bound and then read
as permanently `Unreachable`. My own measurement seemed to confirm it: ~45 bytes a cell, so 466
columns reaches the bound.

**Why it was wrong** — I measured a pathological fill and called it realistic, which is the exact
thing I had asked the reviewer to attack. Real panes: htop 1.08, nvim with syntax 0.82, pmtui
itself 1.55, `git log -p` 0.28, `ls --color` 0.31 bytes a cell. A realistic 1024-column, 50-row
pane is ~397 KB — **under 10% of the bound it was supposed to exceed**. Full-screen TUIs use the
alternate screen, so only `pane_height` lines come back at all.

Three more things, each of which alone would have sunk it:

- **My 45 was misattributed.** It came from a fill that also flipped bold/italic/underline/reverse/
  strikethrough per cell. Plain fg+bg truecolor — what my comment claimed — is 36.46. Nor was 45 a
  worst case: with underline colour and dim/blink/overline it is 68.12, so 8.8 MiB would still have
  refused a 541-column pane. The change moved a threshold; its entry claimed it removed the class.
- **The derivation was arithmetically wrong.** `capture_argv` passes `-S -{lines}` with no `-E`, so
  tmux returns `PREVIEW_LINES + pane_height` lines. A 1024x50 pane measured 9,324,250 bytes and
  would still have been refused by the 9,216,000 bound — `CAPTURE_MAX_COLS = 1024` did not deliver
  1024 columns, and my compile-time asserts could not catch it because they encoded the same
  missing term.
- **The cost is not transient, which my entry assumed.** The `previews` map has NO eviction, so
  every capture is held for process life (ten visited remote rows: ~42 MB, would have been ~92 MB),
  and `pane_window` re-parses the WHOLE capture every frame on the UI thread — 26.5 ms and ~10 MB
  of spans for a 9.3 MB capture, against 31 µs for a realistic one.

**What the session gained instead** — four rows that are real: `Unreachable` cannot say "too large
to read" (the second clause of the original row, never done, and the row had been deleted anyway);
the preview map never evicts; the render path re-parses per frame; and the UI gallery cannot run
below ~80 columns, which is every size its own skill names for boundary review. Measured
thresholds, not guesses, in each.

**Evidence** — the per-cell figures are from real panes on a private tmux server. The reverted
tree is `main` plus docs only; the full suite was green both with and without the change.

**Follow-ups** — 9 rows.

---

## 2026-12-09 — two clocks tightened: one in the product, one in a test

**What changed** — `batch()` carries `ServerAliveInterval`/`ServerAliveCountMax`, so every ssh form
built from it is bounded against a half-open channel rather than only the long-lived `serve`, which
loses its splice and the `saturating_sub(3)` index arithmetic with it.
`armed_drain_keeps_waiting_through_a_slow_daemon_boot` drives the probe cache with
`expire_daemon_cache` instead of looping 20 drains and hoping they fit inside a 3s TTL.

**Why** — two rows from this session's own reviews and runs. `ConnectTimeout` bounds the handshake
and nothing after it, and the cost of a wedged poll thread is not one answer: that host's rows
freeze `stale`, its outbox collection stops, and the serve channel stops with it, for the life of
the process. The test, meanwhile, was the defect it existed to rule out — its own comment says the
behaviour it guards exists so an honest give-up does not "become its own false alarm on a loaded
machine".

**Evidence** — `build --locked`, `fmt --check`, `clippy --all-targets -D warnings`, and the lib,
bin and integration suites green. The test rewrite is red on revert (disarming at streak 2 fails
it) and now covers every streak below the bound rather than only the first. Two argv-exactness
tests caught the keepalive change and were updated with the reason, which is the behaviour those
tests exist for.

**What review then corrected, and it inverted the reasoning** — `ServerAliveInterval` lives in the
ssh client's TRANSPORT loop, and a multiplexed slave has no transport: it proxies descriptors over
the control socket. So the option is the MASTER's alone. That means the pair on `serve_argv` was
DEAD CONFIGURATION — the poll lists before it tends the channel, so `serve` is essentially never
the connection that becomes the master — and it means my first cut, which put the pair on
`batch()`, left a real hole: `attach_argv` and `update_argv` carry `multiplex` without it, so
either can become a keepalive-less master, and `ControlPersist` counts time with no client
connections, which a 2s poll renews indefinitely. One such master would govern every one-shot slave
for the life of the dashboard. "Not on a poll thread" was the wrong criterion; "can this form
create the master" is the right one. The pair is in `multiplex()` now, asserted in the SAME
eleven-form loop as the multiplexing options so the two lists cannot drift. The trade-off I had
recorded — a dropped attach versus a wedged terminal — was illusory: that attach is normally a
slave on the poll's master and already dies when its keepalive fires.

**And review measured a hole in my own test.** `2..DAEMON_DOWN_DISARM_SAMPLES` is an EMPTY range
for any bound of 2 or less, so lowering the CONSTANT skipped the whole body and left one assertion
standing — with the bound halved the entire 1507-test bin suite was green, because every sibling
test derives its expectations from the constant too. A `ran` counter makes that a failure, and a
new test pins the tuned number against the duration its own doc names.

**What is deliberately NOT done** — the keepalive does not bound a far command that is alive and
silent: sshd answers it. Only a real deadline closes that half, and it needs its own design answer
— a watchdog that kills by pid cannot tell a reaped child from a reused pid, which the worker
protocol forbids outright. The row stays open saying so.

**And the hard floor stopped being broken by characters nobody can see.** `segments` drops the
soft hyphen, the zero-width spaces and joiners, the bidi marks and overrides, the word joiner and
the BOM before splitting. None is alphanumeric, so each one used to SPLIT a token: a zero-width
space inside `password` gave `pass` + `word` and a floor that matches a segment exactly saw
neither. That is the one gap in its ASCII-only matching that ASCII text can reach. Red on revert.
Stripping GLUES, so a zero-width space inside `dropdown` still does not manufacture `drop`. NFKC
folding — which would also catch homoglyph and full-width spellings — is REJECTED for now and the
reason is recorded: a marker in another script can never match an ASCII list whatever the splitter
does.

**And the hard floor stopped being broken by characters nobody can see.** `segments` drops the
soft hyphen, the zero-width spaces and joiners, the bidi marks and overrides, the word joiner and
the BOM before splitting. None is alphanumeric, so each one used to SPLIT a token: a zero-width
space inside `password` gave `pass` + `word` and a floor that matches a segment exactly saw
neither. That is the one gap in its ASCII-only matching that ASCII text can reach. Red on revert.
Stripping GLUES, so a zero-width space inside `dropdown` still does not manufacture `drop`. NFKC
folding — which would also catch homoglyph and full-width spellings — is REJECTED for now and the
reason is recorded: a marker in another script can never match an ASCII list whatever the splitter
does.

**Follow-ups** — 6 rows. Also corrected a false claim this session put in the docs: pmtui's parser
does NOT share pmd's exit-code split — all four of its usage errors already exit 2 and print the
usage document. Measured, not reasoned.

---

## 2026-12-09 — the 2026-12-08 whole-repo review is cleared, in one parallel batch

**What changed** — the last seven rows, fixed by six agents in parallel worktrees and applied
together. Four regions the coverage gate paid for were REMOVED rather than tested (the codex submit
loop's trailing `Ok(())`, `write_cancel_receipt`'s `ok_or_else(String::new)?`, `classify_dialog`'s
`get(start..)?`, `render_help`'s two-armed clamp); `board_wheel_column` keys its changed-selection
answer on `(host, id)`; the step/job transcript is TAILED instead of re-rendered whole every frame;
`last_status`/`last_plan` are capped like every sibling copy; the Remote-hosts list pads in COLUMNS;
pmd's parser answers 2 for every usage error and the nudge takes the checkpoint path it is given.
Three stale comments and a duplicate `goal_is_empty` went with them.

**Why** — the 2026-12-08 review's surviving rows. They are independent and touch disjoint files,
which is what made a fan-out appropriate where the two `risk` rows were not.

**What the combined review then found** — six agents each verified only their own module, so a
seventh read all of it:

- **A commit of mine captured the reviewer's in-flight revert.** I committed while it was measuring
  red-on-revert IN MY WORKING TREE, so `render_transcript_tail` was committed as
  `render_transcript` — the tail fix half-reverted, silently, in a green tree. The fan-out agents
  had worktrees; the reviewer did not. Amended.
- **The backlog row for the ledger cap was WRONG, and the agent was right to deviate.** The row
  said the staleness streak reads the raw report fields so capping storage could not affect it.
  `cap_detail` one-lines, so capping storage alone would have made a stored `"wire it then test"`
  never equal a raw `"wire it\nthen test"` — no multi-line prose could accrue staleness again. The
  comparison moved to the stored form.
- Two pointers aimed at `docs/decisions.md` entries that did not exist; a measurement narrative was
  ADDED to source against the comment policy; a six-line comment stood where one line plus a
  pointer belongs; and a `#[allow(clippy::too_many_arguments)]` was bought by a change that alters
  no emitted byte. All fixed — the constructor is gone and callers use a struct literal.
- **Two tests claimed more than they prove.** The log call-site test is green against the unfixed
  code and CANNOT be otherwise: the tail renders byte-identically, so no test there can be red on
  revert. It now says it is characterization and names the equivalence test that does the pinning.
  The multi-line staleness test's headline assertion also passed before; its doc now says which
  assertion catches the half-applied state.

**Evidence** — `build --locked`, `fmt --check`, `clippy --all-targets -D warnings`, 2898 tests,
`cargo audit`, `repo_contract_test.sh`, `install_sh_test.sh`. Red-on-revert verified by review for
five of the six fixes; the two that cannot be (byte-neutral changes) say so in their own test docs.
The Remote-hosts fix was checked ON SCREEN at 100x28, not only by its test: an 18-column CJK label,
a 6-column ASCII one and a mixed one all start their target column at the same screen column with
the state word intact.

**What is NOT done** — fix #1 added no tests at all for its four removals, deliberately: a test for
an impossible input documents a falsehood. Review checked each removal's surviving invariant is
pinned elsewhere and agreed. The probe in the tail fix still scans an all-empty log in full, which
the decision entry states rather than hides. Review also reported the same exit-code split in pmtui's own
parser; that one is MEASURED FALSE — all four of its usage errors already exit 2 and print the
usage document — so there is no row for it.

**Follow-ups** — 7 rows, every one found AFTER the review it closes: two tests that race wall-clock
state they do not control, the missing TIME bound on an ssh read, the hard floor's ASCII-only
folding, a marker wrapped across pane rows, a capture over the bound, and pmtui's parser. The local
coverage gate still cannot run on this laptop, so CI's `tests` job remains the authority on the
per-file 95% bar — and four files just had regions deleted, which is the one thing that could turn
fix #1 red.

---

## 2026-12-09 — the bound on another machine's answer moves onto the read

**What changed** — `src/remote/fleet.rs`: one `run_bounded` replaces `Command::output()` in all
five one-shot ssh commands (the listing, the pane set, the capture, the ack, the outbox). It
spawns the child, reads at most N bytes of stdout, and KILLS it over the bound; `Err` maps onto
the "could not be asked" each caller already had, so the listing keeps the host's rows, the pane
set answers `None` and the capture answers `Unreachable`. `src/advise/preflight.rs`: `segments`
gains the ACRONYM-to-Word boundary its own comment had claimed, so `AWSCredentials` yields a
`Credentials` segment for the hard floor to match.

**Why** — two `risk` rows off `docs/review-backlog.md`. `output()` reads until EOF, so the size
of every answer was the far side's to choose; the length tests that followed it ran once the
whole document was on this heap, bounding the serde parse and nothing else — including the one
whose doc claimed "a planted directory cannot be read into memory in full". The splitter's
comment claimed a boundary that was never implemented, so a marker inside an acronym run was
invisible to the only lexical guard a native terminal dialog has.

**What two independent reviews then found, and what it cost** — the first cut of BOTH fixes was
wrong, and one was net worse than no change:

- The acronym boundary cannot tell a marker's own last letter from the first letter of a following
  word, so it cut `PERMISSIONs` to `PERMISSIO` + `Ns` and the floor STOPPED seeing `permissions` —
  along with `TOKENs`, `SECRETs`, `MIGRATIONs`, `PUSHed`, `MERGEd`, `DEPLOYed` and
  `ADMINistrator`, every caps-spelled inflection the marker list deliberately enumerates. Measured
  over ~70 inputs against a replica of the real function; I reproduced all of it before fixing. A
  token that SPLIT is now emitted whole as well, which restores every one and can only add a hit.
- A captured stderr pipe needs a reader thread, and that thread can only end at EOF — which is not
  ours to guarantee, because `kill` reaches the direct child only. Review measured a `join` waiting
  **20.2s** on a backgrounded grandchild. Everything but the listing now runs with
  `Stdio::null()`, so there is no pipe and nothing to join.
- `short_error` reads the LAST non-empty line, so a `take(STDERR_MAX)` kept exactly the wrong end:
  past the bound the host row showed `noisy-banner-lin`, a fragment from the middle of the stream,
  with ssh's real reason discarded. The reader keeps the TAIL now, and reads to EOF so a
  chatty-but-working far side is not SIGPIPE'd mid-answer.
- Three more unbounded `.output()` reads sat OUTSIDE `fleet.rs`, in `app/remote_ops.rs`, and the
  worst-placed instance of the whole defect was among them: `--audit` is fetched on the KEYPRESS,
  so the far side could choose how much of the UI thread's heap to take. They share the bound
  through `run_delegated` now.
- My own test fixtures were flaky: `yes x | head -c N` takes its exit status from `head`, so a
  `yes` that fails to fork yields zero bytes AND exit 0 — which `fetch_document` reads as a short
  successful answer. Review hit that once under the full suite. The fixtures are single-process.

**Evidence** — `cargo build --locked`, `cargo fmt --all --check`, `cargo clippy --all-targets -D
warnings`, and 2883 tests across 7 suites, all green. Every fix red on revert, and two of them are
MEASUREMENTS rather than assertions: with `output()` restored a stub that writes past the bound and
then blocks held the call **30.3s**, and with the head-keeping stderr bound restored the noisy-host
test fails on the reason it prints. Both are now pinned by tests that assert elapsed time or the
reason's own words, so a regression is a failure and not a hang.

**What this change does NOT do** — it bounds SIZE, not TIME. A far side that writes under the bound
and holds the pipe open wedges the caller exactly as `output()` did (review measured 8.25s), and
`batch()` has no `ServerAliveInterval` to tear down a half-open channel. That wedge is older than
this change; the entry in `docs/decisions.md` originally implied it was fixed and has been
narrowed. A deadline needs its own design: a pid watchdog cannot tell a reaped child from a reused
pid, which the worker protocol forbids outright.

**Follow-ups** — 12 backlog rows: 4 quality, 3 nit, and 5 recorded here for the first time (the
missing time bound, the floor's ASCII-only folding and its zero-width hole, a marker wrapped across
two pane rows, a legitimate capture over the bound, and the integration flake). The local coverage
gate still cannot run on this laptop (`failed to find llvm-tools-preview`), so CI's `tests` job is
the authority on the per-file 95% bar.

---

## 2026-12-09 — a row budget in columns, a chip reserved first, and a clock that pauses

**What changed** — `wrap_clamped` measures its row budget in COLUMNS over grapheme clusters; the
`/` switcher reserves the host chip before truncating the identity; `report_debt_backstop`
subtracts a credit banked when a human detaches. Three more backlog rows ticked.

**Why** — the wrap overflowed by one cell per double-width glyph and ratatui clipped the overflow,
so those characters appeared on NO row. The chip was reserved out of the ROOT's budget alone, so a
long label and id pushed it off the end — the one field telling two machines' namesakes apart. And
the report-debt ceiling was the only harness clock the human-present gate did not pause, so an
attach longer than the ceiling made the dashboard accuse an agent of silence while a person sat in
its pane.

**What I got wrong on the way** — my first column loop dropped the whitespace break that sits
exactly ON the boundary (the char loop got it from scanning its slice inclusively), which cost
`"one two three"` at width 7 its `"one two"` first row. The test that was already there caught it,
which is the argument for not rewriting a loop without one. And one of my new expectations asked a
6-column tail to fit in 5 columns — my arithmetic, not a bug.

**Evidence** — each red on revert: the wrap fails with `row "日本" is 4 columns in a 2-column
budget`, and the clock test fails on the sweep after the detach while still proving the backstop
fires afterwards, so it is paused and not disabled. 1324 lib + 1502 bin, clippy `-D warnings`, fmt.
NOT yet run: real-tmux and the coverage gate, which CI does on the PR.

**Then a review found the credit was worse than the bug.** It was lifetime-cumulative while the
debt clock restarts at every nudge, so every attach pmd ever saw postponed every FUTURE ceiling —
the backstop DISABLED rather than paused, which this entry and the test both denied (the test
never crossed a second nudge). It is keyed to its own `nudged_at` now, PERSISTED beside the clock
it offsets (an in-memory credit is lost on a restart while `nudged_at` survives, so the ceiling
would fire early — my "conservative direction" claim was backwards), and banked in `tick` before
anything copies the ledger, because my first attempt wrote it mid-tick and every credit was
overwritten by a later save. The same review measured the wrap stall I had only reasoned about:
`wrap_clamped("日本語", 1, 4)` answered `["", "", "", "…"]`.

**Follow-ups** — 9 backlog rows left: 4 quality, 3 nit, and the 2 risks I have not taken
(`remote/fleet.rs`'s own read bound, `advise/preflight.rs`'s acronym boundary).

## 2026-12-09 — a worker-authored file, read like one; and a dial clamped before it is pinned

**What changed** — `observe_marker` requires a regular file and reads at most `MARKER_MAX_BYTES`
(64 KiB); `control.json`'s `human_cadence_s` is clamped before `retime` pins it; and
`session_ops::send_message` reads the session's real dial from its own `config.json`, with a
refusal on a row nothing will start moving to the 1 family. Three more backlog rows ticked.

**Why** — `needs-you.json` is WORKER-authored, exactly like `checkpoint.json`, which has had both
guards by name all along. A FIFO in its place makes `read_to_end` block for ever and pmd stops
sweeping every session it drives — one session's file, the whole daemon. The cadence is about who
wins: `retime` pins what it is handed and a pinned cadence outranks the agent's own proposal, so a
one-second value was a permanent nudge storm with no way back. And `driven` was a constant `false`
(`pmd_drives_row(mode, None)` never says yes), so this surface asked the pane the wrong question
and told every caller to retry for ever.

**Evidence** — five tests, each red on revert: the cadence one fails with `left: Some(1)`. The
non-regular-file test uses a DIRECTORY rather than a FIFO, so a future regression cannot hang the
suite. 1316 lib + 1497 bin, clippy `-D warnings`, fmt. NOT yet run: real-tmux and the coverage
gate, which CI does on the PR.

**Then a review found the FIFO hang untouched.** `O_RDONLY` on a named pipe blocks in the OPEN,
before any `is_file` check — measured here: `timeout 2 head -c1 fifo` exits 124. The fix is
`state::open_unblocking`, hoisted out of `checkpoint.rs` (which had it) and now shared, applied to
all THREE readers of the marker: the sweep, its 500 ms fast path, and `parse_report`, which is the
DASHBOARD's reader, so a FIFO could hang a frame and not only the daemon. The same review found
that `driven` still ignored `enabled`, so a PAUSED Autopilot row answered ask-again for ever, and
that my new mapping disagreed with `message_cli`'s — `send::refusal_is_terminal` is now the one
predicate both call.

**Follow-ups** — 12 backlog rows left: 5 risk, 4 quality, 3 nit. Two of the five are render-side
(`wrap_clamped` counting chars where its callers pass columns, the switcher not truncating an id
before its host chip); the other three are `remote/fleet.rs`'s own read bound,
`job_engine/drive.rs`'s report-debt clock not pausing for an attached human, and
`advise/preflight.rs`'s acronym boundary. An earlier version of this line said "the three risks
left are render-side", which was wrong and copied from the entry below it.

## 2026-12-09 — four review risks: a value meaning "could not read" was being read as a fact

**What changed** — `job_engine::stops`' two dialog paths keep the stop when the capture comes back
EMPTY (a nonzero tmux exit maps to `Ok("")`); `tmux::real::submit_proven` is a new pure predicate
that refuses to call an empty capture proof of a codex submit; `spawn::list_receipt_ids` sorts
before it caps, with `MAX_RECEIPTS_SCANNED` as the separate work bound; and a duplicate host label
refuses a delegated verb instead of resolving it with `find`. Those four backlog rows are ticked.

**Then a review found the label fix closed ONE of FIVE consumers** while this entry and the
decision claimed the verb was safe — and the one it left open was `s`, which carries prose a human
typed (`plan_send` routes a remote target before every local gate, so it never passes through
`remote_target`). `RemoteFleet::host_by_label` is now the one resolver for all five: the delegated
verbs, the composer and `--answer`, `Enter`'s attach, the preview, and `message_cli`. The same
review found the empty-capture mistake in a third place (`dialog_advice`, which told the human the
prompt had changed when it had not), that my new doc comment had swallowed
`codex_draft_visible`'s, that the scan cap moved the receipt non-determinism out 16× rather than
removing it, and that fix #1 had shipped with no test at all.

**Why** — first batch off the recovered backlog, picked because each breaks a rule the repo already
states. Two of them lose or fake something a human cares about: an empty capture read as "the
prompt changed" DISCARDED THE HUMAN'S ANSWER, and an empty capture read as "nothing in the
composer" reported a codex send as submitted when its bytes never went — against the invariant
that a failed proof is exit 1. The label one is the worst in consequence: `d` on a remote row is
`--remove --yes` over there, so a shared label closed a session on a machine nobody pointed at.

**Evidence** — each red on revert, including the two `stops.rs` branches that had no test when I
first claimed it. The label tests are sharpest: with the guard disabled they print the `--pause`
and `--message 'h'` argv that crossed to the FIRST host. `submit_proven` was extracted precisely
so the empty arm has a unit test — the proof lived inside a method only real tmux could reach,
which is why an unreadable capture passed for proof as long as it did. 1311 lib + 1493 bin tests,
clippy `-D warnings`, fmt, repo contract. NOT yet run: real-tmux and the coverage gate.

**Follow-ups** — 15 backlog rows left (8 risk, 4 quality, 3 nit).

## 2026-12-09 — the open review findings now live in the repo, not in a transcript

**What changed** — `docs/review-backlog.md` holds all 24 confirmed findings from the 2026-12-08
whole-repo review with their claim, their "why it survives" evidence and their proposed fix, the
five fixed ones ticked, plus the 5 the skeptic REJECTED so nobody re-derives them. `AGENTS.md`'s
documentation table names the file.

**Why** — two journal entries said the other 19 were "still open and listed in its own output",
and that output was the workflow's return value: it does not survive a session. I went looking for
the backlog to start on it and could not enumerate it from my own context — the follow-up existed
as a claim and not as a thing. The data was recoverable this time from
`subagents/workflows/wf_*/journal.jsonl`, which is luck rather than a plan.

**Evidence** — 24 rows in the file, counted; the section counts (5 bug, 12 risk, 4 quality, 3 nit)
add up and match the review's own totals.

## 2026-12-09 — the coverage gate caught a fixture that counted half of what it asserted

**What changed** — `remote_gates`' stub audit document carries one decision-kind
`AutopilotEvent` beside its decider run, and the test asserts `2 audit rows` rather than `1`.

**Why** — CI's `tests` job (the per-file coverage gate) failed on
`bin/pmtui/app/decisions.rs` at `functions=66.7%`: three functions, one never called. The missing
one was the closure counting far DECISION EVENTS toward the status, and it was never called because
the fixture's `autopilot_events` was empty. So the old assertion (`1 audit row`) would have passed
whether the remote arm counted far events or dropped them — the gate found a test asserting half of
what it claimed, which is the whole point of a function-level bar.

**Evidence** — 1492 bin tests, fmt. `real-tmux` passed on CI this run, so the live-agent flake did
not recur there. The local gate CANNOT run on this laptop (`failed to find llvm-tools-preview`),
which is why CI is the only authority for this number here.

## 2026-12-08 — the second review: my own fix had kept the wrong end of the list

**What changed** — `parse_remote_audit` now refuses an answer over 512 KiB before parsing it and
cuts each list with `keep_newest` instead of `Vec::truncate`. The "gone" header's second line is
drawn only for a far row (a local row's lists are empty by construction, so it sat above nothing),
both arms clip, the Turns tab reports a cut EVENT list because it draws events too, `--audit`'s
arm names its root honestly, and four tests were added for fixes that had none.

**Why** — a second reviewer checked the eight fixes from the first round. Seven were complete; the
reader-side bound I added for finding 5 was not. `Vec::truncate` keeps the HEAD, these lists are
oldest-first and the overlay tail-follows, so a far answer over the bound would have shown the
OLDEST decisions under a title saying "older not shown" — the opposite of what it displayed, and
the one defect here that could mislead a human about real data. It shipped past a green suite
because `parse_remote_audit` had no test at all.

**Evidence** — `a_far_audit_over_the_bound_keeps_its_newest_entries` fails on "the OLDEST 50 went"
with `truncate` restored. 1309 lib + 1492 bin tests, clippy `-D warnings`, fmt, repo contract. Six
doc claims corrected, including two of my own from the previous entry: the event cap EQUALS
`AUDIT_MAX` rather than sitting below it, and the Decisions tab reports a cut as a NOTE rather than
the `N of M` that entry promised.

**What is still a shortcut** — far-authored audit text reaches `Line::raw` unsanitized, as the
local ledger's own text does; the reach is what widened. Said so in source rather than left
implied.

## 2026-12-08 — the audit review: eight findings, all real, and one the review missed

**What changed** — `AuditSource` carries the host the MODE captured and both titles use it;
`decisions_seen` is keyed on `RowKey`; `--audit` moved into `session_ops::audit`, behind
`require_session`, so it refuses a job row; `parse_remote_audit` truncates every list it reads;
`fetch_remote_audit` says "or could not be reached" again; the Decisions tab reports a cut instead
of a ratio of two different populations; the queue names its real total; `remote_audit` is dropped
when the overlay closes; and the Turns tab got the same "no longer lists this session" header.

**Why** — an independent reviewer read the branch before I committed it and found eight defects.
Two were the `(host, id)` family the rule file exists to stop, in a window a human is READING:
`AuditSource.view` is `None` as soon as the row leaves the listing, so the title lost `@devbox`
while the body kept drawing devbox's decisions, and the watermark cache was keyed by id alone.

**What I found while fixing it** — the ledger ALREADY caps every one of these lists (50 runs, 8
queued, 64 turns, 100 events), so `AUDIT_MAX = 100` can never cut on the writer side. The writer's
bound is a ceiling; the one that does work is the reader's, because the answer comes from another
machine's `pmtui`. Documented as such rather than left reading like a routine truncation.

**Evidence** — 1487 bin tests, 38 view tests, clippy `-D warnings`, fmt, repo contract. The
host-naming test COUNTS the chip and is red on revert (`Audit · alpha` over devbox's rows). The
projection fixture now gives every list a DIFFERENT length, because a field reading another list's
source compiled and passed the whole suite while they all matched. And the finding-1 state was
reproduced on screen: with the overlay open, the stub host was made to list nothing, and the title
held `@devbox` while the header explained itself.

**Follow-ups** — the real-tmux suite and the coverage gate, then a second review pass over these
fixes before the PR.

## 2026-12-08 — `v` works on a remote row: the far host answers with its own audit

**What changed** — a second published projection, `view::SessionAudit` (`src/view/audit.rs`), read
off the ledger by one constructor, carrying the newest 100 of each list plus `AuditTotals` — the
real per-list lengths. `pmtui session --audit` is a new READ verb that carries it — the only verb on that surface
that writes nothing and takes no lease. `App::fetch_remote_audit` runs it over the existing
`session_argv`, on the `v` keypress rather than on the 2s poll, and stashes the answer in
`App::remote_audit` keyed on `(host, id)`. `UiMode::Decisions` now carries its host, and a new
`render::AuditSource` is the one resolver both overlay tabs read for their lists AND their header.
`v`'s keybar chip moved from `Applies::LocalAutopilot` to `Applies::Autopilot`, and both audit
titles now name the host through `overlay_title`.

**Why** — the user: *"also when i try to audit, it doesn't work as well"*. The ledger is on the
owning machine, so the key could only refuse.

**What the live render caught, and the unit suite did not** — a scratch tmux server, a scratch
registry and a stub `ssh` wired in through `pmtui.json`'s own `ssh_bin`, so the real binary fetched
a real document over a real keypress. Two defects: a document-wide `truncated` flag made the Turns
tab read `0 (newest only)` when only the decisions were cut (now per-list `AuditTotals`, with each
title saying `2 of 212`), and `audit_header` read THIS machine's view, so a far row's header said
`unknown/(default) · idle` and `disposed 0` above two real far decisions (the header now reads
`AuditSource`, and the decider engine, model and digest cross with the audit). A third was my own
fixture: hand-written JSON whose enum shapes did not match, which the product correctly read as
"this host has no audit verb" — the fixture is now serialized from the published type.

**Evidence** — full suite green (1308 lib + 1482 bin), clippy `-D warnings`, fmt. Two new
remote-gate tests drive the real key handler against a stub ssh; the keyed-stash test is red when
the key is dropped from `AuditSource` ("the local namesake must read its OWN (empty) ledger"). Six
projection tests cover the bound, the newest-end-kept rule, a JSON round trip and reading a
document with a list missing. Three CLI tests cover the document, the bound end to end through
`job::save`, and that two verbs is still a usage error. NOT yet run: the real-tmux suite, the
coverage gate, and a live check against the devbox — the far host needs this build to answer
`--audit`.

**Follow-ups** — the live two-machine check; an independent review before the PR. The projection
deliberately does not carry `advice_inflight`: a parked consult is a fact about THIS machine's pmd,
so a far row shows none. Everything the header needs — the configured decider engine and model,
and the ledger's `digest` — does cross.

## 2026-12-08 — the review of the review: two of the four fixes were half fixes

**What changed** — `spawn::fit_receipt` now sheds `touched` until the SERIALIZED receipt fits
`MAX_REQUEST_BYTES` (halving search, `to_vec_pretty` + newline, the encoding `write_json_atomic`
uses) instead of trusting a 256-entry count cap. `fleet::fetch_outbox` filters on
`ReplyToken::parse` alone instead of `OutboxReply::refusal`. `message_cli` and `spawn_cli` gain
`every_value_flag_is_known`, which holds `VALUE_FLAGS ⊆ KNOWN_FLAGS`, plus the "add a new argument
in the same commit that parses it" note the session surface already carried. Four now-false
comments and one SPEC sentence corrected.

**Why** — an independent review of yesterday's fixes found both of them incomplete, and the
receipt one with a measurement: 256 paths of 174 characters beside a maximal `JobResult` is 67,801
bytes against a 65,536 cap, so the infinite re-dispatch the fix exists to prevent was still
reachable. The outbox filter was too WIDE in the other direction — `refusal()` has three arms and
only the token arm is unackable, so the fix was stranding far files it could have deleted and
silencing `DROP_TOO_LONG`, the only drop reason a human sees and the only one that loses prose a
human wrote.

**Evidence** — both new legs proven red on revert, which is the only check worth reporting here:
with the byte test replaced by `if true` the receipt test fails on "a BYTE-bounded receipt is
readable however long its paths are"; with `--ack` removed from `KNOWN_FLAGS` the drift guard names
it. `cargo test --lib remote::tests::fleet` green on the narrowed filter with the collected set now
asserted as two replies rather than one. Full verification and the devbox coverage oracle below.

**Then a second reviewer found the receipt fix had reopened the same bug in a 26-byte window.**
`touched_total` is skipped when `None`, so measuring the document BEFORE adding it under-counts by
the field's own width: a receipt landing in `(cap - 26, cap]` passed `fit_receipt`'s check and was
written over the reader's limit — the infinite re-dispatch again. The assignment now happens above
the measurement. `a_receipt_near_the_cap_is_still_readable_whatever_the_count_field_weighs` pins it
and FAILS AT EXACTLY 65536 of 65536 bytes when reverted. Its first cut passed against the defect
because it swept one coarse knob (path length moves 256 entries at once) and never came within
11 KB of the cap; it now tunes a second byte-wise knob onto the boundary and FAILS if it cannot
find it. The same reviewer found `collect::plan` had no empty-text arm, which the outbox narrowing
had assumed: a whitespace-only reply was delivered as an envelope with no body. It is now dropped
silently and acked. Four comments and a decision entry that described the absent arm are corrected,
and the measurement narratives are out of both source files per `AGENTS.md`.

**Follow-ups** — the review's 19 remaining findings (risks, quality, nits) are open, as is the
remote audit surface the user approved building. Three real-tmux tests failed on the first full
`--ignored` run: `pmd_refresh::a_live_pmd_restarts_itself_onto_a_new_build` passed on a quiet
machine, `job_scheduler::supervisor_selects_a_live_multi_choice…` stopped on a live agent's own
interactive question, and `ui_gallery::laptop_ui_gallery_renders_real_main_interaction_states`
fails REPRODUCIBLY at 80x24 on `message-long` — and fails at the IDENTICAL assertion on
`origin/main` in a clean worktree, so it is pre-existing and not from this work. CI passes it, so
the cause looks machine-local (the composer is gone from the pane after a 660-character
`send-keys -l`). Not investigated further here; the other two failures came from a concurrent
`cargo test` replacing `target/debug` mid-run, which is also what `pmd_refresh` exists to detect.

## 2026-12-08 — the review's four remaining bugs, and a rule enforced instead of listed

**What changed** — `fleet::fetch_outbox` drops a reply no ack could clear; `spawn::write_receipt`
cuts `touched` to 256 and records the real count in a new `touched_total`; the four hand-rolled
registry mutations go through `Registry::try_update`; `message_cli` and `spawn_cli` gain the
`KNOWN_FLAGS` missing-value guard. `tests/repo_contract_test.sh` now fails on any `.save(` outside
the registry module. Nine tests.

**Why** — these are the four bugs the whole-repo review confirmed that were not already in flight.
Each is written up in `docs/decisions.md` with what was rejected. Two were costing something
invisibly: an unparseable outbox token bought a blocking ssh ack every poll per host for ever, and
an oversized receipt got a finished job re-dispatched as a new child indefinitely. One was a
security-adjacent parsing defect: a swallowed flag became the text typed into another agent's pane.

**Evidence** — every fix was checked by REVERTING it and watching its own test fail, and the
receipt one is the clearest: with the bound gone the test fails on "a receipt this writer produced
must be readable", which is the defect stated as an assertion. The contract test was checked the
same way — it names the file when a site is put back. Plus `cargo fmt`, `cargo clippy -D warnings`,
the full suite, the shell contracts, `cargo audit`, and the coverage gate on the devbox oracle.

**What I changed about method, not code** — the registry rule got a grep-based contract test rather
than a fifth entry on a list of sites. Four had accumulated against an invariant that was already
written down twice; writing it down a third time was not going to be what stopped the fifth.

**A flake chased to a conclusion, and two of my own wrong calls on the way.** The parallel bin
suite failed on `takeover_files_report_path_and_cleanup_errors_without_weakening_the_lock`. I
measured 3 fails in 5 on this branch against 0 in 5 on `main` and said the flake was mine — which
was not a comparison: this branch's loop ran while the devbox oracle was using the same machine,
and `main`'s ran quiet. Quiet, this branch is 0 in 4. Inducing CPU load reproduces it on demand
(`takeover.rs:268`, `claim` returning `Ok(None)` with the lock already held), and under the SAME
load `main` fails too — on a different test, `pmd::spawn_daemon_discards_output_when_the_log_cannot
_be_opened` ("spawned daemon stub did not exit"). So the suite has load-sensitive tests on both
trees and this branch is not special. NOT FIXED, deliberately: it is pre-existing and orthogonal to
these five fixes. The recipe is eight spinning shells plus `cargo test --bin pmtui`.

**Worth knowing about the gate itself** — this failure mode is invisible to CI. The `tests` job runs
`coverage_test.sh`, which is SERIAL, so a plain parallel `cargo test` is exercised only on a
developer's machine, where `AGENTS.md`'s required-verification list does ask for it.

**Follow-ups** — the review confirmed 24 findings and these five were the bugs; the other 19 are
risks, quality and nits, still open and listed in its own output. Its stated gaps stand: it ran no
tests, used no real tmux and no coverage run, `app/` yielded 2 findings over 24 files which may
mean a shallow pass, and test code was not reviewed at all.

---

## 2026-12-08 — a whole-repo review, and the one finding that was in the open PR

**What changed** — `session_ops::set_tier` now takes the registry path and, on the Autopilot
direction only, clears `registry.enabled`. `docs/decisions.md` carries the rule and what was
rejected.

**Why** — a review of all ~60k lines of production Rust (eight subsystem reviewers against the
rust-skills ruleset and this file's invariants, then a skeptic that re-read every claim) confirmed
24 findings and rejected 5. One was inside the still-open PR: `m` on a PAUSED remote row reported
"autopilot on" while the far row stayed `enabled: false`, which `Daemon`'s sweep skips before it
reads the tier.

**Evidence** — `cargo fmt`, `cargo clippy -D warnings`, the full suite (1300 + 38 + 1472 + 16,
rc=0), and the coverage gate on the devbox oracle. An existing test had to be reordered because its
setup paused the row and THEN set the dial.

**The other four confirmed bugs, not yet fixed** — an outbox entry whose token is unparseable is
announced by the poll, dropped by the collector, refused by the far `--ack` and re-offered for
ever, costing a blocking ssh ack every poll per host; `write_receipt` is unbounded while
`read_receipt` caps at 64 KiB and `touched` is the uncapped field, so a job that commits enough
files is re-dispatched indefinitely; four hand-rolled `load → mutate → save` registry paths bypass
the write lease; and `message`/`spawn` lack the missing-value flag guard `session_cli` has, so a
swallowed flag becomes the payload.

**Four themes, each with at least three instances** — one surface knows a rule its sibling does
not; a writer and a reader disagree about one bound; an unreadable capture is read as an answer
(all rooted in `capture_tail*` mapping a nonzero exit to `Ok("")`, the same root as two bugs fixed
earlier today); characters counted where columns are meant.

**What the review did NOT do**, in its own words: it ran no tests, used no real tmux and no
coverage run, so every confirmation is static; `app/` yielded 2 findings over 24 files, which may
mean a shallow pass rather than clean code; and test code was not reviewed at all.

## 2026-12-08 — the goal is delegated, so remote autopilot can be steered

**What changed** — `pmtui session --goal <text>` (`session_ops::set_goal`), and on a remote row the
dashboard's `g` and `m`-into-autopilot now open the ordinary goal composer and delegate the save.
`UiMode::EditingGoal` carries `host`; the overlay title names the machine and the band says the far
goal is not shown; `^X^E` refuses on a far goal; `g`'s keybar chip is no longer local-only. Seven
tests.

**Why** — reported by a human: turning autopilot on for a remote row armed the dial and then gave
no way to enter the goal. `cycle_tier` delegated `--tier autopilot` and returned, skipping the goal
prompt the local path runs first, and `g` refused because `brief.md` was resolved out of THIS
machine's registry. Each half was defensible; together they armed a far session with no direction
and no route to give it one.

**Evidence** — the four `remote_gates` tests that pinned the old behaviour all failed first, which
is how I knew the change was real; each was rewritten to pin the new rule, and the collision test
was STRENGTHENED rather than relaxed — it now drives a real save through the overlay and asserts
the local namesake's `brief.md` is byte-identical afterwards, which is the property the old refusal
bought. Plus `cargo fmt`, `cargo clippy -D warnings`, and the full suite.

**What I did NOT do** — `v` (audit) still refuses on a remote row, which the same human also
reported. It is not the same size of problem: the audit view reads `decider_runs`,
`autopilot_events` and `advice_queue`, which `remote_view` leaves EMPTY because `ProjectView` is
never serialized. Making it work needs a new published projection on the wire, not a gate change,
so it is written up rather than half-built.

**Then a review found the fix was HALF a fix**, and the missing half was the reported bug itself:
nothing checked the far `brief.md` before arming the dial, so `m` + Enter on a remote Standard row
(whose brief is normally empty) still turned autopilot on with no direction — while `AGENTS.md` and
this entry both read as though it could not. `--tier autopilot` now refuses on the owning host,
which is the only machine that can read the file. Four more defects from the same review: the
delegating submit leaked `return_to_board_after_action`, so the NEXT overlay drew the Task Board
behind it; `^X^E` was advertised on a far goal where it can only refuse (chip and key line both);
a dead `refuse_if_remote` was left inside `selected_brief`, which no caller can now reach; and
three of the new tests asserted nothing falsifiable — one passed with `--goal ""` crossing the
wire. The stub now RECORDS every argv to a file, because the delegating submit composes its own
status and overwrote the evidence those tests were reading.

**Follow-ups** — `i`, `e` and `w` still refuse for the same reason `g` used to; none has a
delegated verb yet. A `Mode` conjunct was dropped from the new remote arm because `Mode` has one
variant left. NOT addressed: against a host too old to know `--goal`, `m` into autopilot now fails
where it used to flip the dial — the status shows the far host's own usage error, but nothing reads
exit 2 as "that host needs an update".

## 2026-12-08 — two flaky fleet tests, found by a release going red

**What changed** — `src/remote/tests/fleet.rs` only: the poll liveness test waits 30s instead of
2s, and the ack test retries its positive leg. No production code.

**Why** — the `tests` job failed on the v0.3.9 release commit, whose tree is identical to the
branch commit that had passed minutes before. Same tree, opposite results, so neither the bump nor
the code was at fault. Two separate flakes came out of it: a 2s deadline for a thread that must be
scheduled, forked and exec'd, and an assertion on a bool that cannot tell a far-side refusal from a
local spawn failure.

**Evidence** — the failing test came from the job log, which needs
`gh api .../logs --allow-escape-sequences`: `gh` refuses a log containing escape sequences and three
earlier fetches returned nothing at all. CI attempt 2 on the same commit was fully green, which is
what confirmed the flake. Locally, 25 loops of the module at 16 threads reproduced a DIFFERENT one
of the two, which is how the second was found.

**What was wrong in my own reasoning, recorded on purpose** — I proposed `ETXTBSY` and found no
evidence for it in 25 loops; and I reported re-running the failed job when the re-run had been
REFUSED because another job in the run was still live.

**Follow-ups** — `ack_outbox`'s conflated bool is unchanged: the caller genuinely does not care
why, and giving it a reason would ripple into the poll thread for no benefit the dashboard can use.

---

## 2026-12-08 — the glyph bug was on the near side all along

**What changed** — `src/bin/pmtui/display.rs`: `status_category` gets its own `v.host.is_some()`
arm above the tier arm, so a far row's glyph follows its host's `working` whatever its tier.
`src/tmux/send_gate.rs`: new `pane_is_executing`, which `run_list` now calls instead of the send
gate's `classify_pane_styled`, so a dialog and a human's unsent draft stop counting as work. Five
tests.

**Why** — the human reported the glyph a SECOND time after v0.3.8 shipped the far-side fix. They
were right again, and the cause was somewhere I had not looked: their row carries no `tier` (its
far state directory holds only `outbox` — no `config.json`), and the "a remote row is running only
if its host says so" rule lived INSIDE the `tier == Some(Standard)` arm. So the row matched no arm
that reads the pane and fell to the final `else`: idle for ever. The far listing had been correct
the whole time. The second fix is the last of the four false greens review had found.

**Evidence** — proved A/B in a real dashboard, not only in tests. `RemoteHost.ssh_bin` is
configurable, so an ssh stand-in ran the far command locally against a scratch registry and tmux
socket, giving a far row of exactly the reported shape (`tier` absent, `fresh`, live) but
`working: true`. Released v0.3.8 drew `○ busybot` under `○ 1 idle`; the fixed build drew
`● busybot` under `● 1 running`. Plus: `cargo fmt`, `cargo clippy -D warnings`, the full suite
(1299 + 38 + 1461 + 16, rc=0), and the coverage gate on the devbox oracle — every production file
at or above 95% for regions, functions and lines. The human's own fleet was read ONLY read-only;
every scratch server and file was torn down.

**Then a review found a defect in EACH fix, and both were regressions of the same kind the fixes
were meant to stop.** The glyph arm had no `!pmd_drives_row` conjunct, so a far AUTOPILOT row went
idle whenever its host answered `working: null` — the whole first nudged turn of every session,
since the hook appends on turn completion — contradicting the local answer for the same state that
`tests/chrome.rs` pins as running. And `pane_is_executing` excluded a draft in the box, which calls
a STREAMING claude not-working, because claude keeps its composer up and queues typed input all
turn; the exclusion bought nothing either, since a drafted box is already a prompt row. Both fixed,
both pinned by a test proved to fail on revert. I had recorded the autopilot change as a deliberate
improvement in the first version of this entry; it was not, and `docs/decisions.md` now says so.

**Follow-ups** — this fix is in the DASHBOARD, so the laptop is the side that needs the next
release, not the devbox. NOT verified on real hardware: the review's two remaining caveats, that a
dialog hashes its whole capture (footer included) for the 400 ms recheck because it has no prompt
row, and that a draft wrapping to a second line shifts the bottom-anchored transcript — both report
`working: true`, both strictly better than the unconditional `Some(true)` they replace. Still open:
how a session comes to exist with no `config.json` at all, a claude feedback survey reading as work
(pre-existing), and the unbounded frame count in `consume_serve_lines`.

---

## 2026-12-08 — three defects an all-green CI could not see

**What changed** — `src/bin/pmtui/message_cli.rs`: a blank capture no longer reports work.
`src/remote/fleet.rs`: a far side that REFUSES the channel is not asked again until the invitation
closes, and a channel thread owns its child by pid. Four tests, and two test docs corrected where
they claimed more than they pinned.

**Why** — all five CI checks passed on `2004bec`, and an independent adversarial review of the
whole PR diff then found a false green, a 1800-ssh-exec retry loop and a child-handle race. The
false green is the one that matters: `capture_tail_styled` maps a nonzero tmux exit to `Ok("")` and
`classify_with` answers `Busy` for an empty capture — each correct alone, together a vanished pane
reported as a working agent, with its real `needs you` posture overwritten. That is the SAME bug
the human reported in v0.3.7, in the opposite direction. The reasoning for each is in
`docs/decisions.md`.

**Evidence** — each fix was checked by REVERTING it and watching its own test fail:
`a_listing_does_not_read_a_blank_pane_as_work`,
`starting_a_channel_keeps_the_guard_for_a_host_that_refused` and
`a_second_channel_refuses_to_overwrite_the_slot` each go red on the revert and green on restore.
Then `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, the full `cargo
test`, and the coverage gate on the devbox oracle. NOT run: the latch and the handle race are only
reachable with real remote hosts, so a green local suite says nothing about them — the exit-code
discriminator is exercised with shell stubs that exit 2, 127 and 255, not with an un-upgraded
pmtui.

**Follow-ups** — open and unfixed, from the same review: `classify_pane_styled` answers `Busy` for
a dialog and for a human's unsent draft, so both report `working: true` and both have their `needs
you` posture overwritten — the draft case is the common one. `consume_serve_lines` has no
frame-count bound, so past `OUTBOX_COLLECT_MAX` it keeps reading and parsing refused frames. And
the two-pass listing now costs +400 ms on the synchronous cross-host `message --to peer@host` path,
not only on the poll.

---

## 2026-12-08 — the poll thread keeps nothing a test cannot enter

**What changed** — `src/remote/fleet.rs`: the channel's thread spawn moved out of `poll`'s loop
into `start_serve_channel`. Two tests in `src/remote/tests/fleet.rs` cover the channel's own tail
(`serve_channel` reaps its child when the far side exits) and the guard the thread clears on the
way out. No behaviour change.

**Why** — the per-file coverage gate failed on this file alone, and the uncovered regions were the
Arc clones the thread body needs. Cloning them inline put two dozen regions inside a closure no
test enters; cloning them in a named function puts the same code where a test can call it. This is
the `apply_capture` pattern again, and it is now the fourth extraction out of that thread.

**Evidence** — on the devbox (Linux + rustup + `cargo-llvm-cov`, which reproduces CI's regions
figure to every decimal) `bash tests/coverage_test.sh` exits 0, with `remote/fleet.rs` at
regions=96.85% functions=100.00% lines=98.06% — from 93.79%/98.65%/95.27% on the previous commit.
Locally: `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, and the
`remote::` tests (91 passed). The macOS coverage number was NOT read: without the LLVM rustc wrote
the profiles with, its per-file regions disagree with CI's.

**Follow-ups** — PR #75's other checks (`build-lint`, `audit`, `tests`' 1457 unit tests,
`real-tmux`) were already green on `97aaa33`; the gate was the only failure. Open from the previous
entry and unchanged: a claude pane silent through a long tool call still reports `working: null`,
and a host whose pmd owns a non-default socket needs an `env PMTUI_SOCKET=` prefix on `--list`.

---

## 2026-12-08 — the glyph works for a STREAMING claude, and the push channel is no longer inert

**Two things, and the first is a fix for a fix.** v0.3.7 shipped the remote working-status change
and the human reported the glyph STILL wrong. They were right, and the reason is specific to the
engine: claude keeps its composer box on screen for the whole turn, so `classify_pane_styled` reads
a STREAMING claude pane as Idle. "Only Busy counts" is sound for codex, which paints an explicit
banner, and useless for claude.

What separates streaming from idle is MOVEMENT above the prompt row. `message --list` now takes two
captures `ACTIVITY_RECHECK` (400ms) apart and reports `working: true` when `idle_fingerprint` moved
between them — that function hashes only above the last prompt row, so the composer and the
footer's clock and context counter cannot fake work. One sleep for the whole fleet, not one per row.
Still means NOT KNOWN, never `false`: one short window is weaker evidence than the dashboard's
cross-tick gate, and claude can sit silent through a tool call.

**Verified on the human's own session**, which is the only test that counted: `working: true` on
four consecutive samples while it was actually working, and `null` when idle. A fixture gave a
false positive and it was the FIXTURE — it cleared and redrew, so every frame entered scrollback
and the capture genuinely moved. A real TUI redraws in place, which is why the real idle pane read
`null`.

**Second: the duplex channel has a client.** `serve_argv` has existed, tested, with no caller since
it landed, so collection was the 2-second poll and the docs said so. `serve_channel` now holds
`serve --stdio` open per host while an invitation is open and merges pushed replies into the same
map the poll fills. It MERGES where the poll REPLACES, which cannot lose a reply: the far outbox is
durable until acked, so a replace that races a push is re-listed, and a duplicate is dropped by
`plan`'s `(host, token, at, body)` key.

**What the client refuses**, each because the alternative puts an unknown machine's bytes in a
human's pane: a `Reply` before the greeting, a protocol it does not know, and any unreadable frame.
The poll keeps running underneath, so ending a channel costs latency and never a reply.

**The first cut of the client was INERT, and my "proof" was of a configuration the code did not
use.** It passed `Stdio::null()` for stdin, so ssh forwarded EOF at once and the far `serve` wrote
its greeting, ran ONE scan and exited — a duplicate of the outbox fetch the poll had just run, for
an extra ssh exec and remote process per host every two seconds. My over-ssh check had held stdin
open from a shell pipeline, which is exactly why it looked like a push. Review caught it; measured
both ways afterwards, `< /dev/null` exits inside a second and held-open stays up.

**And once stdin was held open, the client could not end itself.** It checks `collect` only after a
line arrives, and a far side with an empty outbox writes nothing after its greeting — so it would
block in `read_line` for ever, leaking a thread, an ssh session and a remote `serve` per host. The
POLL thread owns the child now and kills it when collecting stops. The unit test for this feeds a
cursor that always has a line ready, so it proves the guard exists and NOT the silent case.

**Proven on two real machines, through the actual code path**: a far `serve` stayed up 36 seconds
while an invitation was open, where the first cut died in under one; a reply written there after the
dashboard was already running reached the local pane wearing its envelope; and removing the
invitation ended the far process while the dashboard kept running. The far registry was substituted
through a wrapper on `bin` — `serve_argv` carries no `--registry` — which is the one part not
exercised exactly as shipped.

**The recheck also exposed a latent race in two acceptance waits**, and the product was never
involved: `spawn.rs` waited for a redirect's output file to EXIST, which is true the instant the
child starts writing, and then parsed it. The 400ms made the window wide enough to read `""` on CI.
Both waits require CONTENT now.

**And the test that should have caught the inert channel took two attempts.** My first was flaky
1-in-3 AND useless: a stub prints its reply whether stdin is open or not, so it could never have
seen the defect. The discriminator is structural, so it asserts the spawned child keeps a PIPED
STDIN attached — false for `Stdio::null()` and for a `.take()`n handle alike. `tend_serve_channel`
is split out of the poll thread for the same reason `drain_reply_mail` was: the decision is the
testable part.

**What is still NOT fixed, and 400ms cannot fix it.** Claude can sit silent above the prompt
through a long tool call, and then `working` is `null` and the row shows the idle glyph. That is the
reported complaint's shape for a quiet `Bash` call, and closing it needs the dashboard to keep a
cross-poll gate on the far side's answer rather than a longer sleep.

## 2026-12-08 — a stale host stops claiming its sessions are working

**What changed** — `refresh` drops a remote row's `agent_working` to `None` when its
`HostSnapshot::is_stale`.

**Why** — the exposure review found in the green-status fix, and the reason it needed its own
change. A failed poll KEEPS the previous sessions by design, and `refresh` rebuilds a remote view
from them every tick, so a host that fell unreachable while a session was mid-turn kept its loud
glyph for the entire outage — qualified only by the `stale` chip, which a narrow terminal truncates
first. Before the green-status fix a remote Standard row could not be green at all, so this was new
exposure that fix created.

**`None`, not `false`.** Not known is neither idle nor dead, and `session_live` keeps its safe-side
seed, so a stale host's rows are not called offline — the same distinction the four "silence is not
death" guards rest on. The boundary is `STALE_AFTER`, so a kept answer is trusted for exactly as
long as the status line has not yet said `stale`.

**Evidence** — `a_stale_host_stops_claiming_its_rows_are_working` asserts the fresh answer FIRST, so
it proves the staleness is what changes the verdict rather than the seed, and it checks the row is
still live. Checked by reverting the guard alone. `mark_stale_for_test` exists because seeding
cannot produce this state: `seed_for_test` stamps `now`, while an outage shows fresh-looking rows
with an OLD `fetched`.

**Also repaired** — a doc comment in the same arm that an earlier edit of mine had left garbled
mid-sentence ("its `live` needs the far side's socket, which / side and so is `false`").

## 2026-12-08 — the preview test stops racing the fetch it is seeding over

**What changed** — `a_remote_rows_preview_shows_the_far_pane` now WAITS for the background preview
capture to answer before it seeds, through a new `RemoteFleet::preview_answered_for_test`.

**Why** — it failed 5 out of 5 runs on a Linux devbox and passed on macOS. The first draw STARTS a
background capture against the stub ssh, and whichever of that and `seed_preview_for_test` writes
last wins; seeding immediately passed only while the fetch was still in flight. On a fast machine
it is not, so the stub's own JSON echo was drawn and the assertion read it instead of the seed.
`app.preview_capture.borrow_mut().take()` drops the CACHE KEY, which forces a redraw but does not
stop a value that has already landed.

**This is the same race `remote_app` already removed the poll thread for** — its own comment says
"seeded as well as polled was not a belt-and-braces measure but a RACE". The preview fetch is the
second writer nobody had accounted for.

**Evidence** — on the devbox, 0 of 5 runs passed before the change and 5 of 5 after. The fix is an
ordering, not a sleep: once the slot has answered, the seed cannot be overwritten, because a fresh
slot starts no second fetch inside `PREVIEW_TTL`.

**Why it matters beyond one test** — it is what blocked `coverage_test.sh` on Linux: the suite
aborts before the per-file report, so the gate could not be read on the one platform whose numbers
match CI's. Found by the devbox session, which measured it independently.

## 2026-12-08 — the cross-host reply leg, proven on two real machines

**What was proven** — laptop to devbox, over the real ssh, with the real CLIs and no fixtures:

1. **The send.** `message --to agent-manager@devbox` from this session delivered over ssh; the
   envelope and its reply token arrived in the far pane's composer and the turn SUBMITTED. The
   invitation it left behind records `me@dev-dsk-…amazon.com` — THE ssh TARGET, which is the
   review fix proven on real data: the old writer recorded the label `devbox`, and the collector
   compares ssh targets, so this exact reply would have been dropped and ACKED AWAY.
2. **The reply.** The far side answered with `message --reply <token>` and exit 0.
3. **The collection.** `message --outbox --json` over ssh returned that reply with its token,
   text, `at` and `from` intact.
4. **The ack.** `message --ack <token>` over ssh reported `dropped`, and the next `--outbox`
   returned `[]` — the file is gone from the far host.

**One real-data illustration of a rule.** The reply declared `from: helper` while the invitation
names `peer: agent-manager`. The collector labels the envelope from the INVITATION, so this arrives
as `agent-manager@<host>` — which is who was actually messaged. `OutboxReply::from` is
writer-declared and decides nothing, and here is a live case where the two differ.

**What this does NOT prove.** The collector's `plan` and the typing into a local pane were exercised
with fixtures, not here: a dashboard-driven end-to-end needs a far session in the devbox's DEFAULT
registry, because `outbox_argv` carries no `--registry`, and creating one in a human's live fleet is
not mine to do. These runs used an explicit `--registry` on a scratch session, which stands in for
exactly that one argument.

**A path trap worth knowing.** `--reply` writes under `PMTUI_STATE_DIR` while `--outbox` derives the
directory from the registry, and `ProjectPaths::for_session` appends an FNV hash to the segment
(`helper-21d3cc2d`). A hand-set `PMTUI_STATE_DIR` without that hash writes a reply no collector will
ever find — the first attempt here reported `delivered` and listed nothing.

## 2026-12-07 — a working session on another machine finally goes green

**What changed** — `message --list` falls back to `DEFAULT_SOCKET` when `$TMUX` is unset, and
classifies each live session's own pane to fill `working`.

**Why** — reported as "when it was executing sth, i don't see green status". Measured on the live
devbox session mid-turn: the wire said `live=false`, `working=null` while the pane showed
`Bloviating... (28s)`. Two independent causes and both had to go — that session has no
`.project-state` directory at all, so the turn-end signal file the hook would write does not exist;
and the listing had no driver over ssh at all, because it read `$TMUX`, which ssh never sets.
`display::status_category` was right to refuse the loud glyph on "not known"; nothing could tell it
otherwise.

**What holds** — only `Busy` is evidence of work. One capture cannot confirm idle, so an
idle-looking pane stays `null` rather than `false`; a pane that is gone is `false`. It costs no
extra ssh, because the classification rides the one listing call the poll already makes. And
`--list` did NOT grow a `--socket` flag: the dashboard polls every host with that exact argv, so an
un-upgraded host would have failed the whole poll with exit 2 and lost all its rows.

**Evidence** — proven over real ssh against real tmux: a busy pane reads `live=true working=true`
where the installed build could only say `working=null`, and an idle one reads `null`. Five unit
tests, each checked by reverting the guard it names.

**Review found eleven things, and two were defects in this change.** I had computed `live` from
`is_alive` ALONE, so a `remain-on-exit` corpse — which still lists, and still shows its last frame
— read as Busy and would have reported a dead agent as working indefinitely. That is the precise
false green `display::status_category` carries a warning about, and I had reintroduced it for
remote rows while claiming to "match the local definition": the local path maps Busy to working
too, but only behind an `is_alive && !pane_dead` guard I had dropped. And the fix was INCOMPLETE —
a far Standard row mid-turn but holding a stale `needs-you.json` still crossed as `needs you`,
because `status_category` tests `needs_attention()` before the Standard arm, so the reported bug
survived in that shape. Both fixed, both pinned, and my first test for the second one PASSED with
the correction reverted because its fixture had no `config.json` and so never reached `needs you`
at all.

Review also corrected two claims I had written down: rows do NOT vanish for an un-upgraded host
(they freeze and go `stale`, and the far side's usage error is printed), and the skew-free way to
pass the socket is an `env PMTUI_SOCKET=` prefix rather than a flag — so the alternative I
"rejected" was the wrong one. Five source comments and an AGENTS.md bullet still asserted the old
"always false over ssh" behaviour; all corrected, including one where my own edit had swallowed the
previous bullet's closing rule.

## 2026-12-07 — the reply legs get the tests CI asked for

**What changed** — seven tests for `remote/fleet.rs`'s cross-host reply legs, through the `ssh_bin`
stub seam `fetch_document` already uses: a parsed answer, a NONZERO exit (only a zero exit is an
answer, the same rule the pane question follows), an unparseable or empty or key-less document, the
answer-size cap, the count cap, an ack confirmed only by the far side's own exit, and a missing
`ssh` binary.

**Why** — CI's coverage gate failed on exactly one file, `remote/fleet.rs`, at 84.3% regions /
91.9% functions / 85.8% lines. `fetch_outbox`, `ack_outbox` and the poll thread's two extra legs
had arrived with no tests at all.

**What this says about reading coverage locally** — my own run never flagged the file. AGENTS.md
warns that the absolute numbers are CI's rather than a laptop's, and this is what that costs in
practice: a ten-point gap is not the LLVM difference the note describes, so "my local run is clean"
was worth nothing here. CI is the authority and the only check that matters for this fix.

## 2026-12-07 — the mandatory tmux suite runs on a laptop again

**What changed** — thirteen of the ignored acceptance tests failed on macOS, all of them on `main`
as well as on this branch, and none for a product reason. Nine were reported as a codex cluster and
asked about as "the submit proof may be broken". It is not. Every one was the fixture.

**The stub codex could not start.** Six `send_keys` tests did `fs::copy("/bin/sh", ".../codex")`.
macOS SIGKILLs that: the copy still identifies as `com.apple.sh` but no longer sits at a protected
path, so AMFI refuses it (measured — `rc=137`, no output, for `/bin/sh`, `/bin/bash` and `/bin/zsh`
alike). The copy exists because `send_keys` picks its codex arm from `pane_current_command`, the
pane's real process name. A shebang script and a symlink both run but report `bash` on macOS, where
`/bin/sh` IS bash (measured under tmux) — so the codex arm is silently skipped either way and the
tests fail DIFFERENTLY rather than pass. The stub is now
one line of C compiled to the name `codex`, which reports `codex`.

**Then two still failed, on a tty limit.** The paste-buffer fixtures send 1000–2400 bytes, and a
tty in canonical mode never delivers a line past `MAX_CANON` — 1024 on macOS. Measured directly in
a pane: 900 bytes read back as 900, 1200 bytes never read at all. The stub sets `~ICANON` now,
which is what the real codex TUI does anyway.

**Two more need Linux `/proc`, and the product says so.** `codex_session_id` reads the pane
process's open rollout through `/proc/<pid>/fd` and bails with "exact Codex session discovery
requires Linux /proc", so a fork's promotion and a restart onto the same rollout cannot pass
elsewhere. They skip with that reason.

**The one I filed with them was not a codex case at all, and review caught that it did not need to
skip.** `nonblocking_checkpoint` launches a plain `sh` stub and calls `codex_session_id` nowhere;
its CLAUDE arm failed too. It needs `/proc` only inside its own FIXTURE, for the process start time
in a `pid:<pid>@start:<…>` handle — and the product asks that field for nothing but a nonzero
integer, while macOS can supply the real value via `ps -o lstart=` and `date -j -f`. The stub is
portable now and the test RUNS here, both arms, in 11s. The only thing it truly cannot do without
is a `timeout` that reports 124, which stock macOS lacks, so the probe RUNS one rather than looking
for the name — `command -v` also finds a shell function and a BSD namesake.

**And the last three were each a different platform assumption.**
- `driver`'s launch-budget test wants a working directory about 3 KiB deep. `PATH_MAX` is 4096 on
  Linux and 1024 on macOS, so `create_dir_all` fails with ENAMETOOLONG far short of it. Shrinking
  the path would leave the test's own name untrue, so it PROBES the filesystem and says it cannot
  run here. The probe asks the question rather than testing the OS name.
- `needy_notify` invoked `script -q -f -c CMD FILE`, the util-linux form. BSD `script` is
  `script -q FILE CMD...` with no `-c`, so nothing started and the failure blamed the dashboard for
  never drawing. It picks the form by platform now. **And it needs BSD's `-F`**, which the first
  version of this claimed it did not: measured, a child writing 4000 bytes left the typescript at
  0 and 8000 left it at 4096, with `man script` giving a default flush interval of 30 seconds — so
  the assertion that COUNTS OSC sequences could have had a second one hidden in up to 4095
  withheld bytes, which is the edge-triggered regression the test exists to catch. With `-F` the
  test also went from 17s to 1.2s.
- `settings_update` was CORRECT and merely cut off. The status line shares one row with the keybar,
  and macOS's temp prefix is 48 characters where Linux's is 5, so `no installer at …` was truncated
  before the `agent-manager/install.sh` the assertion reads. The test uses a short data home now.

**Evidence** — against 57 passed / 13 failed before, every one of the 13 now passes or skips with a
reason: 73 pass, 0 fail. Two whole tests skip here — the codex restart and the launch-budget depth
— plus the codex ARM of the two fork tests, each naming what is missing. Each fix was verified by running that test alone, and the
codex six went 0 → 2 → 4 → 6 as the two distinct causes were found, which is what made the second
one visible at all.

**An independent review then found eleven things, four of them changes to make.** The `-F` flush
above; `nonblocking_checkpoint` skipping when it could run; a `/proc` claim in `docs/decisions.md`
that was true of two tests and not the third; `argv[2]` read without an `argc` guard (UB, though no
call site reaches it); `cc` as a new hard FAILURE where every sibling gap skips; and the two
`_submitted_once` fixtures having no readiness gate at all — which matters more after this change,
because a compiled stub starts later than the copied shell, and "exactly one Enter" is satisfied by
a stub that has not read yet. It also verified the two claims I most wanted falsified and could
not: the stub really does make tmux report `codex` rather than `sh` or `cc`, and raw mode does NOT
let any fixture's `read` return without the product's submitting Enter (`read -r` still terminates
only on `\n`), so none of the six passes for the wrong reason.

**Two tests remain flaky under full-suite load, and neither is from this work.**
`job_scheduler::supervisor_selects_a_live_multi_choice_end_to_end_over_real_tmux` failed once in
three runs on `main` and passed three of three on this branch — I first read a single run of each
as "my change broke it", which it is not. `autopilot_dial::autopilot_off_stops_the_nudges_without_
killing_the_session` passes alone in 76s. A mandatory gate that is intermittently red is worth its
own change; it is not this one.

**What this says about the gate** — AGENTS.md calls the ignored suite mandatory and warns that its
coverage numbers are CI's rather than a laptop's. Its PASS/FAIL was not portable either, and a
suite that is 13 red for structural reasons cannot tell anyone that a change broke something. The
skips are deliberate and each one names what is missing.

## 2026-12-07 — a cross-host reply reaches the pane that asked for it

**What changed** — the last leg. `src/bin/pmtui/collect.rs` decides what to do with what a far host
offers; `src/bin/pmtui/app/replies.rs` types it into the local pane through the same gate `s` uses
and acks afterwards. `RemoteHost` gains `outbox_argv` and `ack_argv`; `RemoteFleet` collects on its
existing poll thread and drains the dashboard's queued acks there, so no ssh touches the render
path. `refresh` runs one delivery pass per tick.

**Why** — every piece before this wrote or carried a reply; nothing delivered one. And nothing read
`reply-invites/` at all, so the 64-bit nonce was decoration: an outbox is ordinary agent-writable
state on a machine this dashboard does not own, and any agent there could have planted a file
naming any token and had it typed into a human's pane.

**What holds** — nothing uninvited, expired, or from a host the invitation does not name is ever
delivered; all of those are acked so the far side stops offering them. The replier is named from the
invitation's `peer`, never from the reply's self-declared `from`. The ack goes out only after the
text is in the pane, because the far side re-offers until acked and acking first would lose the
reply. The delivered-set is keyed on `(host, token, at, body)` rather than the token alone — the far
outbox names its file after the token, so a second reply under one token overwrites the first and a
token-keyed set would silently lose it, which is exactly the defect the far side's own cache had.
Both extra ssh legs are skipped while no invitation is open.

**Evidence** — 10 tests in `src/bin/pmtui/tests/replies.rs` and 10 in `tests/collect.rs`, covering
the forgery, wrong-host, expired, already-delivered, unresolvable-session and failed-send arms.
`app/replies.rs` measures 100/100/100 locally and `collect.rs` 98.0/100/98.1. `cargo test` 2765
passed, 0 failed; fmt, clippy `-D warnings`, `cargo audit` and the repo contract clean.

**Two things measurement corrected** — pruning invitations BEFORE planning deleted an expired one
before `plan` could see it, so its reply was never acked and lingered on the far host; the prune
runs after the pass now. And my first test for the "session does not resolve" arm removed the
session from the registry, which cannot reach it at all: invitations are located THROUGH the
registry, so they simply stop being loaded. The arm is reachable by an invitation whose `from` names
a session that does not resolve, which is what the test does now.

**And five things an independent review corrected, two of them silent data loss.** A green suite
saw none of them.

1. The invitation recorded the host AS THE AGENT TYPED IT while the collector compared
   `RemoteHost::display()`. `message --to <peer>@<host>` accepts either spelling, so a message
   addressed by ssh target to a labelled host was answered, collected, read as "came from the wrong
   host", ACKED — which deletes the far file — and reported delivered to both agents. Both sides are
   the ssh target now, which is also the only unique one: labels can collide.
2. `OUTBOX_TEXT_MAX` equalled the pane gate's `SEND_MAX_BYTES`, so a reply of 8087..=8192 bytes was
   accepted by `--reply`, framed with its envelope, refused at 2 Hz for an hour, and then acked away
   by the expiry arm. The cap is now the gate minus a 2 KiB `ENVELOPE_RESERVE`, held by a
   compile-time assertion across the two crates, and the collector drops anything over it.
3. The collector bounded each outbox FILE but not the COUNT, so planted files became megabytes
   parsed per poll and one blocking ssh ack each on the poll thread. Three caps now
   (`OUTBOX_ANSWER_MAX`, `OUTBOX_COLLECT_MAX`, `ACKS_PER_POLL`).
4. The envelope said "no reply route: this machine is not in your hosts list", which is false — the
   host is configured, which is how the conversation started. It now prints the runnable
   `--to <peer>@<host>`.
5. `a_reply_to_an_autopilot_session_reads_its_own_dial` pinned nothing: `driven` is read only in
   `send_decision`'s dead-pane arm and only picks between refusal wordings, so the test passed with
   the dial hardcoded either way. It asserts the wording on a dead pane now. Each of the five new
   tests was checked by reverting its own guard and watching only that test fail.

Also: a drop no longer writes a status line (an agent replanting one file per poll owned the status
bar at 2 Hz) except the over-long one, which is the only drop that loses prose; `serve_argv` is
noted as having NO caller, so collection is the poll and its latency is `POLL_INTERVAL`, not the
channel's; and the in-memory `delivered_replies` is documented as re-typing rather than losing a
reply across a restart.

**Follow-ups** — a reply still arrives only while a dashboard is running, which is the NAT rather
than the design. No over-ssh proof yet: that needs a build on the devbox against a scratch session.
A malformed token still exits 1 where the table says 2. The duplex channel's client is unwritten.

## 2026-12-07 — a duplex reply channel over the ssh we already hold open

**What changed** — `pmtui serve --stdio` (`src/bin/pmtui/serve_cli.rs`), the far end of the
cross-host reply channel. `src/message.rs` gains `SERVE_PROTOCOL`, `ServeLine` and `ClientLine` as
pure JSONL frames; `src/remote/host.rs` gains `serve_argv`, the 9th ssh builder. `drop_token` is
extracted from `run_ack` and shared, so an ack over the channel takes the same path checks as one
on a command line.

**Why** — the human asked for a server so the two machines could talk both ways. A listening server
is impossible for this pair, which is a fact about the network rather than a design preference:
measured, the devbox (10.189.195.171) cannot reach the laptop (192.168.4.98) on port 22 or on an
arbitrary high port, so a dashboard that listens is unreachable and a listening socket would only
move the socket. The connection has to be opened by the reachable side and held open — which ssh
already does, already authenticates, and already multiplexes.

**Evidence** — driven as a real process against a scratch registry, no ssh: `ready` frame first
with `protocol: 1`; the queued reply announced ONCE, its multi-line body escaped into ONE frame; a
second reply that appeared WHILE the channel was open pushed immediately without re-announcing the
first; an ack on stdin deleting exactly that file and leaving the other; and exit 0 when stdin
closed, so a dead dashboard leaves no orphan. `cargo test` 2709 passed, 0 failed; fmt, clippy
`-D warnings`, `cargo audit` and `repo_contract_test.sh` all clean.

**A pre-existing gap found on the way** — `every_ssh_form_shares_one_connection` omitted
`panes_argv` and `has_session_argv`, which is the same omission its own comment warns about one
layer down ("leaving it out let the claim pass its own test while being untrue"). `panes_argv` runs
on every poll, so it was among the most frequent of all of them. All four forms are in the loop now
and all pass, so the gap was in what the test checked rather than in the behaviour.

**What review caught, and it rewrote the design** — six defects, all in the region no test
executed, which is the same problem twice: `scan_once` and `pump` reached for `std::io::stdin`
/`stdout`, so only a live process could find anything there. (1) THE CACHE LOST A REPLY. The outbox
file is named for the token, so a second reply under one token overwrites the first, and a
token-keyed cache never announced the new contents — so having the channel cost a reply, the
inverse of what this entry first claimed. (2) It could not prevent duplicates anyway: a MISSING
registry reads as `Ok(empty)`, which cleared the cache and re-announced everything. (3) "A dead
dashboard leaves no orphan" was false — `write_all` on a full pipe blocks, and 16 replies at 8 KiB
exceed a 64 KiB pipe, so the process stayed alive and blocked after stdin closed; every write error
was discarded too. (4) A continuous ack stream starved the scan, measured at 20 acks/second. (5)
One non-UTF-8 byte ended the channel with exit 0, indistinguishable from an orderly shutdown. (6)
An entry whose token `drop_token` refuses was announced anyway, so it was UNDELETABLE and
re-announced by every future channel.

The fixes: the far-side cache is GONE (the dashboard holds the delivered-set by construction, since
an ack arrives only once the text is in a pane), `SCAN_INTERVAL` is 1s to pay for the chatter, a
write failure ends the channel, the drain has ONE deadline for the whole batch, the reader converts
lossily so a bad byte is a skipped frame, unackable entries are not announced, and the registry is
read once per ack batch with its failure reported. `pump` and `read_lines` take their streams, so
all of that is unit-tested rather than experimented on. Review also found my refactor had reordered
`run_ack` to read the registry before validating the token, and that `serve_argv` — the only
long-lived ssh form — had no keepalive, which on a NAT leaves a half-open channel neither end can
distinguish from a quiet host.

**Found by my own new test, after the review** — on `Disconnected` the loop returned immediately,
DISCARDING the acks already collected in that batch. A dashboard that acked and then closed (an
ordinary shutdown) left the entry on disk to be delivered a second time.

**Follow-ups** — NOTHING DELIVERS A REPLY INTO A PANE YET, and this must not be read as a working
feature. The dashboard client and the invite check are one change, not two: the collector is the
first thing that types a reply into a human's pane, and nothing reads `reply-invites/` today, so no
nonce is checked by anybody and every parseable outbox file on a far host would be deliverable,
forgeries included. Also still open from the previous entry: `OutboxReply::from` is writer-declared
so the replier must be named from the invite's `peer`; the invite directory has no prune; a
malformed token exits 1 where the table says 2. And there is no over-ssh proof — that needs this
build on the devbox, against a scratch session only.

## 2026-12-07 — the cross-host reply collector, and the path traversal it shipped with

**What changed** — `pmtui message --outbox` lists every reply waiting on this host and
`--ack <token>` drops one. `src/message.rs`: `ReplyToken::parse` now requires the id half to be ONE
path component, and `OUTBOX_FILE_MAX` bounds what a collector reads. `src/bin/pmtui/message_cli.rs`:
`run_ack` COMPARES the token inside each file instead of joining the argument onto a path, one
shared `outbox_dirs`/`read_outbox_dir` replaces the scan written twice, the listing sorts by
`(at, token)` so one-second ties are deterministic, and `render_outbox_plain` strips control bytes
from agent-authored text. HELP covers all five forms and no longer tells a cross-host recipient to
reply with `--to`.

**Why** — a cross-host reply cannot be a send back: the far side usually cannot open a connection
to the sender. Measured again on this pair — the devbox (10.189.195.171) cannot route to the laptop
(192.168.4.98) on ANY port, 22 and 7777 both fail — so the reply is PULLED, and these two forms are
what the collector reads and clears.

**What review caught, and it was severe** — `ReplyToken::parse` constrained only the NONCE, leaving
the id entirely unconstrained. `/tmp/escaped.<16 hex>` and `../../../../etc/passwd.<16 hex>` both
parsed, and `Path::join` with an absolute path DISCARDS the directory it is joined to: an arbitrary
file delete through `--ack`, and an arbitrary directory create plus file write through `--reply`
(`write_atomic` does `create_dir_all`). A confused deputy — the far agent chooses the token and the
collector's own ack performs the delete. Review also found that a filename/body mismatch made a
planted file undeletable, so the sender acked, got exit 0, and had the reply typed into a pane again
on every poll for ever; that an outbox is agent-writable state, so the 8 KiB write-time text bound
is no control at all, with a FIFO able to block `read_to_string` forever and hang the poll; and that
`cargo fmt --check` FAILED on the new code.

**The lesson worth keeping** — my test for that guard passed against the vulnerable build. Every
input it tried (`../../../../etc/passwd`, `pmtui/../../secrets`, `pmtui`, `pmtui.notevenhex`, `""`)
was refused by the nonce check, none by anything resembling a component check, and its docstring
concluded "no argument can name a file outside the outbox" — the exact false claim. A guard's test
must carry an input that ONLY that guard can refuse.

**Evidence** — the traversal was reproduced standalone (an absolute id joins to
`/tmp/escaped.<hex>.json`, discarding the outbox prefix) before being fixed. The two escape tests
FAIL against the unconstrained-id build, verified by reverting `id_is_one_component` and re-running.
36 `message_cli` tests and 33 `message` unit tests pass; `cargo fmt --check`,
`cargo clippy --all-targets -D warnings` and `cargo build --locked` clean.

**Follow-ups** — NOT done, and none of it should be read as working: nothing reads `reply-invites/`
yet, so no nonce is checked by anybody and every parseable outbox file is listed, forgeries
included; `OutboxReply::from` is self-declared, so the collector must take the replier from the
invite's `peer` instead; the invite directory has no prune; neither new dispatch arm in `main.rs`
has a test, which is ~51 lines against a 95% per-file gate; a malformed token exits 1 where the
table says 2; no arm can return 3 though a contended registry read should; `--ack`'s success
document is hand-rolled in `main.rs` rather than a `render_*`; and `MessageCli` now carries four
mutually-exclusive mode fields where one enum would make the illegal states unrepresentable. No
live over-ssh round trip has been run — the devbox's installed 0.3.6 has no `--outbox`.
## 2026-12-07 — a paused remote row stops showing its dead pane's transcript

**What changed** — `src/bin/pmtui/render/preview/mod.rs`: in the remote arm of `render_preview`
the `gone` guard is tested BEFORE the kept capture, so a pane the far tmux no longer lists reads
"no agent running there" instead of its last transcript under a `· live` title. And
`RemoteFleet::pane_gone` now orders its two sources BY AGE rather than by kind — review showed the
arm order alone shipped a worse bug than it fixed (below). Three tests in
`src/bin/pmtui/tests/remote_gates.rs`, three in `src/remote/tests/fleet.rs`, one of them a rename.
`src/remote/fleet.rs` also carries a doc-comment move: "seed one pane's last capture" was sitting
on `seed_pane_gone_for_test`, two functions away from the one it describes.

**Why** — reported from use: pausing a remote session left its preview showing the conversation.
The arms ran `Some(text) => PreviewLog::Pane(text)` first, and the background fetch deliberately
KEEPS its last text when a capture fails — so once the pane died the stale transcript always won
and `gone` was reachable only by a row that had never captured at all.

**Evidence** — the row was real: `blackbolt` on the devbox read `enabled: false` with
`pm-blackbolt-3289e252` absent from `tmux -L pmd ls`. All three existing `gone` tests pass with
the bug present, because none seeds a capture first; the new test reproduces the frame exactly
(`alpha · live` drawing the seeded text) and fails on the unfixed code. The two production changes
were reverted SEPARATELY to attribute each test, because the project has shipped vacuous
assertions three times and a revert is the only proof that counts. Reverting the ARM ORDER alone
(`_ if gone` → `None if gone`) fails
`a_paused_remote_row_stops_showing_the_transcript_its_dead_pane_left_behind` and
`a_remote_row_absent_from_the_latest_pane_set_also_stops_showing_its_transcript`. Reverting
`pane_gone` alone to its set-first form fails
`a_capture_newer_than_the_pane_set_still_renders_the_running_agent` and
`a_later_capture_overrides_a_pane_set_that_never_saw_the_session`. The remaining two —
`a_later_pane_set_overrides_an_earlier_capture` and
`a_capture_that_reached_nothing_does_not_answer_for_the_pane` — pass under BOTH forms and are
stated here as GUARDS rather than regression tests: they pin the two directions a future change
must not break, and neither would have caught this bug.
`cargo clippy --all-targets -D warnings` clean; `cargo fmt --check` clean;
`tests/repo_contract_test.sh` ok; `cargo audit` clean (2 allowed warnings);
`tests/install_sh_test.sh` ok — the last two recorded because review noted Required Verification
names them and an earlier draft of this entry listed neither, which reads as "not run". Then verified end to end against the same real
host with a scratch registry and a private tmux socket: the title is `blackbolt · open` with
"no agent running there — press Enter to resume it", while the genuinely live `prototypes` row on
that same poll still renders its transcript — so the working case is intact. NOT RUN:
`tests/coverage_test.sh` and the ignored integration suite (both are CI's absolute numbers, and the
local LLVM/rustc profile mismatch makes a laptop coverage verdict unreliable — see the 2026-12-05
entry). The recency rule itself is pinned by test and read from the code; it was NOT reproduced
against a real host whose `--list` fails while its `capture-pane` works.

**What the SECOND review caught** — the recency rule was built on the wrong timestamp.
`PreviewSlot::at` is the retry clock and advances on a FAILED capture, and
`slot.gone = matches!(outcome, NoPane)` ran unconditionally — so one `Capture::Unreachable` erased
an established refusal, kept the old text and re-stamped the clock, and `pane_gone` read that as
"present, as of now". An ordinary ssh outage therefore redrew a dead pane's transcript for its
whole duration: the reported bug, restored. Fixed with a second clock (`answered_at`, stamped only
by `Text`/`NoPane`, with `Unreachable` changing no answer), and the fold split out as
`apply_capture` so an outage is testable without ssh. The review also showed case (2) was only
REDUCED, not fixed, because both stamps were completion times and a cold round trip runs to 8s —
both are now stamped when the command is SENT. And it found two false doc claims of mine: that all
four "silence is not death" guards protect the preview (only the exit-code test does) and that a
gone row "would never re-fetch" (only until the next poll contradicts it). It independently
verified all five of my test-attribution claims by real reverts, cleared the lock ordering
(`pane_gone` is the only both-locks reader and holds neither across the other), and proved by
experiment that the `fetched` seam change alters no pre-existing assertion.

**What the FIRST review caught** — the first cut promoted the poll's pane set to the highest authority, and
that set says "gone" about a LIVE pane in two ordinary states: it is kept across a failed poll (and
the far `pmtui` answering `--list` is a different program from the far `tmux` answering
`capture-pane`, so one breaks while the other works), and even a fresh set predates any pane
started since it was taken — so an enabled row read "no agent running there" for up to 2s right
after its host started it. Ordering the two sources by age fixes both. Review also found the first
test argued from the listing while seeding the capture, leaving the pane-set branch — the one
carrying the hazard — with no coverage; and that `AGENTS.md` asserted `HostSnapshot::panes` is
"never kept across a failure", which the code and the field's own doc contradict. Both corrected.

**Follow-ups** — a resume whose agent dies AFTER tmux establishes the session still reports
success: `claude --resume <bad id>` survives `launch_interactive`'s immediate `is_alive` because
Node start-up outlives it (`tests/integration/stubs.rs` documents the timing), so the human is
told "resumed" and left to infer the failure from a red row. Not fixed here; an honest check costs
a wait on every resume, which needs its own measurement.

## 2026-12-07 — v0.3.6 released

**What changed** — tagged `eee590a`. Carries the minted stop id's uuid so two machines cannot
collide (#68), resume on a paused session starting its agent on either machine (#69), and
AGENTS.md restated as rules with the evidence moved to `docs/decisions.md` (#70).

**Why** — #69 was a bug reported from use: resuming a paused remote row flipped the switch and
started nothing, because `pause` kills the agent and on Standard nothing ever restarts it.

**Evidence** — `main`'s own `ci` passed on the tagged commit before the tag, because the release
workflow gates on `verify` on the TAGGED commit.

**Follow-ups** — none.

## 2026-12-07 — v0.3.5 released

**What changed** — tagged `753da5c`. Carries the Tasks board naming what wants a human and where
it runs (#62), a dashboard test fleet built without a poll thread (#63), remote rows no longer
resolved against this machine's sessions (#64), UTF-8 declared on a remote attach so glyphs stop
becoming underscores (#65), and a row addressed by `(host, id)` everywhere rather than by its id
alone (#66).

**Why** — #65 and #66 were both reported from use. #66 is the family `docs/decisions.md` records
under "a row is named by `(host, id)`, never by its id alone": a lookup by id alone answered with
this machine's namesake, which made `d` purge the local row's state.

**Evidence** — `main`'s own `ci` passed on the tagged commit before the tag. #66 took five
independent adversarial reviews, each finding a defect the green suite could not see.

**Follow-ups** — `UiMode::Answering` still resolves its row from the live selection rather than a
captured `(host, id)`; the minted stop id's uuid (#68, in v0.3.6) is what makes that safe for now.

## 2026-12-07 — AGENTS.md states rules, not war stories

**What changed** — the nine longest invariant bullets are now the RULE plus a
`→ docs/decisions.md, "<entry>"` pointer. 722 lines to 707; the Invariants section 368 to 353,
with every rule kept.

**Why** — the human: "the AGENTS.md seems too much on internal details. It should have only
guidance for development." `AGENTS.md` had said the same thing about itself from the start
("Rationale goes in `docs/decisions.md`. Not here"), and I was the main cause of the drift —
single bullets had reached 22 lines of measurements and review history, and one carried a sentence
an earlier edit of mine had mangled into nonsense.

**The first cut went too far, and an audit for LOST RULES caught it.** Worst: the host-chip ladder
had lost its IPv4 exception, so AGENTS.md CONTRADICTED `host_name`; the create-form bullet had lost
four constraints and pointed at an entry that does not exist; the remote-writes bullet had lost
`Stop::needs_attach`'s refusal, the `Applies::LocalAutopilot` chip rule and `f`'s local-first
refusal. All restored. Three of eight pointers named headings that do not exist — a pointer is only
useful if the entry exists and carries the dropped evidence, and that check is mechanical.

**Evidence** — heading lists identical; no bullet removed (129 → 130, the one split); four openings
differ and all four are rewordings; every pointer resolves. 722 → 707 lines, Invariants 368 → 353.
My first report of these numbers was measured against the wrong base and said 740 → 681.

**Not done** — moving the invariants to their own file. `AGENTS.md` is auto-loaded via
`CLAUDE.md`, and these are the rules that stop data loss; a file nothing loads is one an agent
chooses not to read. The documentation table already gives `AGENTS.md` "what will bite you".

## 2026-12-07 — Resuming a paused session starts its agent on either machine

**What changed** — `session_ops::resume` is now the one implementation, shared by the dashboard's
`Enter` on a paused row and `pmtui session --resume`; `App::resume_session` is folded onto it.

**Why** — the human reported that resuming a paused REMOTE session showed nothing and turned the
status red, and that only walking to the host and pressing Enter there fixed it. `pause` kills the
agent, so re-enabling the row alone leaves a session with nothing running. The local path always
started the agent — its own comment records that earlier fix — while the delegated verb was
`set_enabled(true)` and nothing else. On Standard nothing would ever start it.

**It is the pause lesson, unlearned on the other side.** AGENTS already says a delegated pause
writes both switches and ends the agent, because writing only `registry.enabled` once reported
"paused" over a far agent still running. Pause got a shared implementation then; resume kept two
copies, and they drifted. Folding the dashboard's copy on is the actual fix — patching only the CLI
would have left the trap for the next change.

**Evidence** — three tests mirroring pause's own, each failing when resume is reverted to the
switch alone; 1374 pass. A driven row wakes pmd rather than launching behind its back, and with no
pmd to wake the outcome refuses instead of reporting done, which was the dishonest half of the bug.

**Review found six defects and all six are fixed.** Two were introduced by the fold itself, and
the gate for both lived in the CALLER rather than the helper I was diffing against:
`ensure_daemon` ran unconditionally, and it SPAWNS a detached pmd — so resuming a Standard row
started the supervisor for every other enabled project, against a rule `restart_agent` obeys three
lines away and that was already pinned for `r`. And `pmd_ready` came from the daemon lease, which
answers "no pmd" about one this dashboard just spawned (`spawn` returns before the child flocks),
so the status told a human to start what had just started. `DaemonEnsure::is_up()` exists for
exactly that and `restart_agent` already used it.

The rest: the live-pane guard overloaded `started: None`, so a Standard row with a surviving pane
reported "resumed on Autopilot" — `Resumed::already_running` is the third state that cost; a stale
doc block was left stacked above the new one, and it was the written guard rail for the first
defect; and two of my own claims were wrong. I said the warning arm was "pinned separately" — review
disproved it by replacing three status arms with `unreachable!()` and watching all 1371 tests pass,
since `Resumed::outcome` is a different function that touches neither the wording nor the
first-Message clearing. The formatter is extracted now and all seven arms are walked. And my comment
on the live-pane guard named the wrong harm: real tmux's launch is idempotent, so nothing
double-starts; the damage is `seed_conversation_id` writing a freshly minted uuid into
`registry.json` for a live session, which the next restart then resumes on.

**Real-tmux suite** — 60 passed, 13 failed on this laptop, against 59/14 on `main`. The
pause/resume acceptance test (`p_pauses_a_session_and_m_starts_it_again`) PASSES. The 13 are the
known environmental set, and the one that was new to this run
(`autopilot_dial::r_restart_standard_codex_resumes_the_exact_live_user_rollout`) fails identically
on clean `main` — checked by stashing. The failing set shuffles between runs here, which is itself
a signal about this machine rather than the tree.

**CI's function gate caught two holes a green local suite could not.** `tests` failed on
`session_cli.rs` (functions 93.5%) and `session_ops.rs` (94.7%) while every line was covered. The
two culprits were closures: resume's `map_err` on `start_driving_now` — the "resumed, but could not
wake pmd" arm, now covered by making `control.json`'s own directory read-only (its parent, because
`write_atomic` does `create_dir_all` and would recreate a merely-missing path) — and the
`PMTUI_BIN`/`current_exe` fallback, which I had COPIED into the resume arm from the restart arm.
That duplicate is now one `managed_pmtui_bin`, and its last tail went from `unwrap_or_else` to
`unwrap_or`: the closure is only reachable when `current_exe` fails, which no test can arrange, so
it was an untestable function the gate counted. Measured with `LLVM_COV`/`LLVM_PROFDATA` pointed at
Homebrew LLVM, reading zero-hit function records rather than the percentages — which is the one
thing the local mismatch does not spoil, since a function with no executions is zero under any LLVM.

**Follow-ups** — nothing outstanding on resume. Cross-host messaging is parked on its own branch
with the send leg built and the pulled-reply mechanism designed but not implemented.

## 2026-12-07 — A stop id cannot collide across two machines

**What changed** — `marker.rs` appends a uuid to the stop ids it mints, matching
`job_engine/stops.rs`, which always had one.

**Why** — the stop id is how an answer reaches its question, and `submit_answer` resolves the row
from the selection, which `refresh` can move while the answer field is open. Every component of
`stop-{project_id}-{i}-{report_generation}-{now}` can match across two machines: `project_id` is
the project's folder name, so a collision makes it identical by definition; `i` is 0 for a first
stop; `report_generation` starts equal; `{now}` is only seconds. Two same-named sessions blocking
in the same second minted one id, and an answer typed for either could be accepted by the other.

**I WAS WRONG THAT THIS NEEDED A MIGRATION.** I told the human the format is persisted and would
need a migration plan. It does not: a stop id is opaque everywhere — every site compares it with
`==` and nothing parses, splits or prefix-matches one — so old ids keep matching themselves. The
real risk was the opposite one, idempotency: if a report could be disposed twice, today's id would
be identical within a second and a uuid would mint two ids for one stop. `marker_already_disposed`
dedups the exact marker revision and `report_generation` increments per accepted report, so it
cannot happen. Establishing both is what turned this from a planned migration into a one-line
change.

**Evidence** — `two_same_named_sessions_blocking_in_one_second_mint_different_stop_ids` drives the
real disposer twice with the clock pinned and fails when the uuid is removed. Five tests that
asserted the exact id now pin the stable prefix, or read the minted id from the ledger and assert
everything else names that one.

**Follow-ups** — `UiMode::Answering` still carries no `(host, id)`, so the answer follows the
selection and this uuid is what makes that safe rather than a captured key.
## 2026-12-07 — A row is addressed by `(host, id)` everywhere, not by its id

**What changed** — new `RowKey` alias in `src/bin/pmtui/app/mod.rs`, and it is now the only way to
name a row. `delegate_for_id` takes it, `UiMode::Confirming` and `ConfirmTarget::Remote` carry the
host through to the action, `remove_project`/`restart_agent` take it, `select_project_index` compares
it, `confirm_row_is_driven` resolves the restart dialog by it and the overlay reads its host from the
mode, `message_drafts` and `needy_notified` are keyed by it, the composer band reads its host from
`SendTarget`, `board_hits` carries it
so a card click selects the machine it names, `choose_switch_result` commits by it, `begin_switcher`
stops labelling a remote row with a local namesake's directory, `begin_task_create` prefills only
from a LOCAL selection, and `PreviewCapture` keys on it.

**Why** — an id is unique within one registry and a remote row brings its own, so every
`position(|v| v.id == id)` took the first match. `row_order` leads with the host and `None` sorts
first, so that match is ALWAYS the local row — deterministic, not intermittent. Live here:
`personal-wiki` exists on this machine and on the devbox.

**The worst of it was destructive, and the first draft of this change missed it.**
`delegate_for_id` answered "not remote" for a remote row with a namesake, silently, and every
delegated verb ran its local path — `d` purged the LOCAL namesake's state and dropped it from the
registry while the remote session went untouched. The confirmation that should have named the host
was blanked by the same defect, so it read like a local delete. A review found it; I had already
written "none of this family left that I know of" into this journal, which was wrong.

**Evidence** — `cargo test --all-targets -- --test-threads=1` green, fmt and clippy clean,
`tests/repo_contract_test.sh` ok. ELEVEN tests in `remote_gates.rs` plus one in `switcher.rs` pin
the family, and EVERY assertion was checked by
reverting its own production change. THREE were vacuous in the first draft and only the revert
exposed them: the switcher's root (under `app_with`'s `/nonexistent` registry every root is empty,
so it passed reverted), the create form's dir (it defaults to the cwd, so "is empty" was the wrong
expectation), and the capture cache (a hand-written `depth: 0` never matches a geometry-derived key,
so the entry was never a candidate). Roughly thirty test call sites across a dozen files had to be
adapted to the widened types — recorded so it is not mistaken for churn.

`cargo audit` exits 0 (two allowed warnings). An earlier draft of this entry said it was NOT
INSTALLED here; it is — `cargo-audit 0.23.0` arrived with the `cargo-llvm-cov` install and I never
re-checked, so a required step was recorded as skipped on a false premise.

THE IGNORED REAL-TMUX SUITE WAS RUN, and it is RED ON THIS MACHINE: 59 passed, 14 failed. Every
one of the 14 fails IDENTICALLY on clean `main`, checked by stashing and re-running each module —
`send_keys` codex 5/6, `settings_update` 3/1, `conversation_fork` 1/2, and `needy_notify`,
`driver`, `job_scheduler`'s multi-choice and `nonblocking_checkpoint` at 0/1 each. The causes are
environmental: a fixture shell script that will not exec out of the temp dir, `File name too long`
(macOS, code 63) on the deep-working-directory case, and the cases that need a real agent to report
back. Two of the 14 sit in code this change touches (the fork path and `needy_notified`), so they
were attributed individually rather than by cluster.

I first reported this suite GREEN off an exit code that was my own `grep | tail` pipeline rather
than cargo's — and the same pipeline truncated the log so the failures were invisible. Capture a
long suite UNFILTERED to a file and filter when reading.

NOT RUN: `tests/coverage_test.sh` (not meaningful on this machine — see the entry below) and
`tests/install_sh_test.sh`. CI owns those two.

**What I did NOT change** — `agent_pane_fit`, which the review listed. `fit_agent_pane` is only
reachable inside the `loop_entry` arm gated in the previous change, so its key can only hold local
ids. Verified by reading its one caller rather than taking the list as given.

**A THIRD REVIEW FOUND THE SAME CLASS AGAIN, in `R` and `c`.** `UiMode::Renaming` and
`UiMode::EditingCadence` carried no host, so their submits re-read `selected_view()` to decide
whether to delegate — and `refresh` runs on every idle tick while a prompt is open, clamping the
selection onto a neighbour when the far row leaves the listing. The local namesake sorts
immediately before the remote one, so `R` renamed THIS machine's session under the remote id
(reproduced: `renamed alpha to ZZDRIFTED`) and `c` wrote a `control.json` into the namesake's state
directory. Both modes now carry `host`, and the submit delegates on what the PROMPT captured.
`a_prompt_opened_on_a_remote_row_never_writes_this_machine_when_the_selection_drifts` loops over
both verbs and fails on a revert of either gate.

With those two modes carrying a host, `host_of`'s only callers left were `g` and `i` — which refuse
a remote row — so it could only ever return `None`. DELETED; both call sites pass `None` and say
why. The `/` switcher's result row now carries the host chip too, reserved out of the row before
the root, since two machines' rows of one name were otherwise two identical lines.

**A FOURTH REVIEW FOUND THREE MORE, and one was created by the second fix.** (1) Making
`delegate_for_id` answer `true` for a vanished remote row made `remove_project` run its delegated
branch, which DISCARDS the row's unsent composer draft — so a far row that left one poll deleted
prose the human typed, under a status saying nothing happened. Fixed by `Delegation`, a three-way
outcome: collapsing `Local` with `Refused` caused the original bug and collapsing `Sent` with
`Refused` caused this one. (2) `pending_attach_loop` carried only the pane name and the drain a
frame later re-derived the state dir from the live selection, so a `j` made the attach take the
LOCAL namesake's `input.lock` and mark its attach intent while handing the terminal to the queued
pane — leaving the pane the human was typing in unlocked for pmd. Pre-existing; the field is
`(id, session)` now, and the existing test that codified the old behaviour IN ITS NAME is
rewritten. (3) The Board keybar kept `v Audit` on a remote row after the Normal one moved to
`LocalAutopilot`. Each of the three now has a test, and each test was checked by reverting its own
production line.

Also from that review: `submit_answer` delegates on the pair it captured rather than reading the
selection a fourth time, and `create.rs`/`forking.rs` now say `view.host.is_none() && view.id ==
id` rather than resting on local rows sorting first — the reviewer showed their comments defended
the wrong property. AGENTS.md's "NOTHING resolves a row by id any more" was a FALSE ABSOLUTE and is
replaced with the rule plus the surviving sites, since a false absolute is how the next reviewer
stops sweeping.

**A FIFTH REVIEW, scoped to those six fixes, found the enum half-done.** `delegate_for_id` built
its status from the far `detail` and returned `Sent` without ever reading the EXIT CODE — so exit 3
("the far lease was contended; nothing was written"), exit 1, an older pmtui's 2 and ssh's 255 all
read as "removed" and the draft went anyway. `Sent` is gated on `Some(0)` now, matching
`deliver_remote` five lines away, which had always checked. Also fixed: `pending_fork` carries its
row key (same no-key shape as the attach), `Binding::applies`'s doc claimed it was ignored for
`Scope::Board` when the Board `v` fix depends on it being read there, and three comments still
called the enum a bool.

**Where the review was wrong, and checking beat accepting.** It described the fork drifting from a
queued REMOTE row onto the local namesake. `request_fork` delegates a remote row immediately and
never queues it, so `pending_fork` only ever holds a local row — the reachable path is the mirror,
and the fork went to the FAR host under a gesture aimed at this machine. Confirmed by revert. The
test pins the reachable direction and records why the other is not.

**Known and NOT fixed** — `src/job_engine/marker.rs` mints `stop-{project_id}-{i}-{gen}-{now}`
with no uuid while `stops.rs` includes one. Two namesakes blocking in the same second at the same
generation and index mint the same stop id, which is the last thing standing between
`submit_answer` and a wrong-machine answer. Narrower than I first wrote it: the id also carries
`{now}`, so it needs the same epoch second too. The format is persisted and matched in the ledger,
so it needs its own change. `UiMode::Answering` still carries no `(host, id)` — the common outcome
of a drift there is the dead end "that question is already answered" with the typed answer
discarded, which is a loss but not a wrong-machine write.

**Follow-ups** — `app/board.rs`, `render/decisions.rs` and `render/turns.rs` still match by
id alone. `RemoteFleet::add` still spawns a poll thread in two settings tests. A remote row shows no project directory in the switcher (`ProjectView` has no
`root`; the fleet listing does), so the chip is what tells two namesakes apart there. Three
successive drafts of this change each claimed the family was closed and each was wrong, so I am
claiming nothing about the fourth.
## 2026-12-07 — A remote attach stops rendering every glyph as underscores

**What changed** — `attach_argv` passes tmux's `-u`, before the subcommand
(`src/remote/host.rs`).

**Why** — the human reported that entering a remote session shows `__` where icons belong.
`ssh host -- cmd` runs a non-login shell, and the devbox exports `LANG` only from its login
profile: over `ssh … --` its `locale charmap` is `ANSI_X3.4-1968` and `LANG`/`LC_ALL`/`LC_CTYPE`
are empty, while `zsh -l -c` answers `C.UTF-8`. Its sshd has no `AcceptEnv`, so the client's
`SendEnv LANG` never lands. tmux then leaves `CLIENT_UTF8` unset and `tty_check_codeset` writes one
underscore per column of each glyph — a width-2 glyph becomes literally `__`. A hand-typed
`ssh` + `tmux attach` gets a login shell, which is why only pmtui's attach showed it.

**Evidence** — reproduced with no ssh: two tmux clients on scratch sockets against one glyph pane,
`TMUX` unset. Without `-u`: `__ auto  _ warn  _ ok` and `lqqqk` box drawing. With it:
`⏵⏵ auto  ⚠ warn  ✓ ok`. The preview was never affected — `capture-pane -p` writes grid bytes and
skips that codepath entirely, which is what separated this from a far-side encoding problem.

**Not changed** — `capture_argv` (see above) and the local attach (pmtui's own environment is
UTF-8 or the dashboard would already be unreadable).

## 2026-12-07 — `g`, `i`, `e` and `w` stop reaching for the wrong machine's session

**What changed** — `selected_brief`, `selected_directive` and `begin_model_pick` call
`refuse_if_remote` first, so the goal, the directive and both model pickers refuse a remote row and
name its host. `render_preview` gates its own id-only lookup on `v.host.is_none()`. The five
refusing keys move to new `Applies::LocalAutopilot`/`LocalAgentLoop` chip variants so the keybar
stops offering them on a remote row. Four tests in `src/bin/pmtui/tests/remote_gates.rs`, and
`AGENTS.md`, `docs/SPEC.md`, `docs/GUIDE.md` and `README.md` all said something false about this
invariant and now do not.

**Why** — all three resolved the selected session by id ALONE against this machine's registry, while
`refresh` keys the selection on `(host, id)` precisely because two hosts can hold one id. With no
local namesake the human got `<id> is gone from the list`; with one, the overlay opened on the LOCAL
session and a save wrote its `brief.md`, `directive.md` or `config.json`. `AGENTS.md` had already
asked for this gate for `e`/`w` by name.

**Evidence** — `cargo test --all-targets -- --test-threads=1` green; fmt and clippy clean. Both
tests checked by reverting the gates: the collision test then reports status `ready`, meaning the
goal overlay opened on the namesake. The wording defect in the refusals was found by pressing the
keys on the REAL devbox row, not by the suite.

**THE LOCAL COVERAGE GATE IS NOT AUTHORITATIVE ON THIS MACHINE, and two drafts of this entry got
that wrong in opposite directions.** `bash tests/coverage_test.sh` exits 1 here, naming
`app/autopilot.rs` (93.28% regions) and `app/prompts.rs` (93.98%) as below the 95% per-file floor;
a draft then recorded that as a pre-existing RED on `main`. It is not. CI's `tests` job IS that
script, and it is green on `main` at 143597d — the exact commit this branched from — with no
per-file failure line. The difference is the measurement: this machine has no `rustup`, so
`cargo-llvm-cov` runs against Homebrew LLVM 23.1.7 while the profiles are written by rustc 1.100's
own LLVM, and the region counts disagree. So the local figures are good for COMPARING two trees
(same tool both sides: identical missed-region counts, +0.08 points each, every added region
covered) and worthless as an absolute against the 95% bar. CI owns that bar. The earlier claim in
this journal that the gate "is now runnable locally" is true only in the comparative sense.

**Follow-ups** — four sites of the same family are deliberately out of this change and listed in
`docs/decisions.md`: the create form's prefill, two id-only selection lookups, the switcher's label,
and two id-only caches. `RemoteFleet::add` still spawns a poll thread, so two settings
tests send real ssh to `.invalid` names.

## 2026-12-07 — A dashboard test no longer races its own ssh poll

**What changed** — `RemoteFleet::idle_for_test` (`src/remote/fleet.rs`) builds the fleet with no
poll thread; the 18 fixtures in `remote_gates.rs`, `remote_ops.rs` and `settings.rs` use it. Only
`App::new` still calls `spawn`. `a_polled_pane_set_answers_before_any_seeded_preview` pins the
precedence that made the old form fragile.

**Why** — `remote_gates::a_remote_row_says_loading_until_its_capture_answers` failed one CI run on
PR #62 and passed the next two with no change between them. `pane_gone` reads the poll's pane set
BEFORE the seeded preview, and the fixture never seeded a pane set, so the assertion held only while
the thread had not answered. Secondary: a spawned fleet runs real ssh from a unit test.

**Evidence** — `cargo test --all-targets -- --test-threads=1` (CI's own form) green; the new
precedence test was checked by reverting the `seed_panes_for_test` line. The coverage gate was run
LOCALLY for the first time (Homebrew LLVM + `cargo-llvm-cov`): dropping the 18 threads took
`remote/fleet.rs` from 95.9% to 94.0% regions, under the gate, because they had been covering the
poll's success arm by accident — `a_spawned_poll_fills_its_hosts_snapshot` covers it deliberately
and the file is back at 95.6%/96.2%. Both numbers measured against a stash of clean `main`. The ssh exposure was
measured rather than assumed: `ssh -G devbox` on this machine resolves to hostname `devbox` with no
config alias, so it fails to resolve — latent, not active.

**Follow-ups** — the `g`/`i`/`e`/`w` wrong-machine-write risk is still open; see the entry below.

## 2026-12-07 — The Tasks board: lanes read most-wanted first, a card names its machine and not itself, and the bar stops counting dead panes as work

**What changed**

- `src/bin/pmtui/mode.rs` — `BoardColumn::ALL` is now `NeedsYou, Working, Autopilot, Pending,
  Paused`. It was `Paused` first.
- `src/bin/pmtui/render/board.rs` — a card's summary row draws `work_summary` or nothing, and takes
  ZERO height when there is none. It used to fall back to the row's label, which its own title bar
  already carries.
- `src/bin/pmtui/display.rs` — `status_category` buckets a row whose terminal is KNOWN gone as idle
  on either machine, not only a remote one. The local arm also requires `agent_working == Some(false)`.
- `src/bin/pmtui/render/board.rs` — a card for a session on another machine NAMES that machine
  (`@devbox`), admitted FIRST on the metadata line, so a narrow card sheds the DIAL and keeps the
  host. Ordering by host needed no code: the lanes filter `App::projects`, which `refresh` has
  already sorted with `row_order`, whose first key is the host — a test pins that property.
- `tests/integration/ui_gallery.rs` — the fixture now launches its panes BEFORE writing its
  registry, and its settle gate reads the state WORD instead of the `○` glyph, which an OFFLINE row
  also draws.
- `docs/SPEC.md` states the lane order, the paging direction, the no-repeated-name rule and the
  card's host. `docs/GUIDE.md` gains a "Reading the TASKS board" section — it had none. `README.md`
  gains "What a session is" and a step-by-step "Connecting a remote host over ssh".
- `scripts/ansi-frame-to-png.py` (new) renders one gallery ANSI frame to a PNG cell by cell, with
  PER-FACE glyph fallback, so the README images are regenerable rather than hand-screenshotted.
  `docs/Sessions.png` and `docs/Tasks.png` regenerated from real frames.
- `Cargo.lock`: `serde_json` 1.0.151 -> 1.0.157. Unrelated to this change — RUSTSEC-2026-0649
  and -0650 were published on 2026-12-06 and failed the `audit` job on this PR.
- Stale doc claims corrected: the child ceiling is 16 and not 5; the lane order in three places; and
  WHICH remote verbs refuse — `r` and `f` are delegated now, `v` refuses and names the host, and
  `g`, `i`, `e`, `w` are not available on a remote row at all (they resolve the selected id against
  THIS machine's registry and answer `<id> is gone from the list`). The first attempt at that last
  correction said "only `v` refuses", which review falsified; see the follow-ups.

**Why**

Using the dashboard against a real fleet of nine paused sessions and one needy one, `2` opened on
`PAUSED 9` with the session asking for a human in the SECOND lane. Reading the regenerated gallery
frame then showed two rows drawing `○ offline` while the status bar said `● 2 running` — the
`Running | Working | Monitoring` arm reads the POSTURE alone, and an agent-loop ledger freezes
`Running` when its pane dies. The host came in on request: *"The UI on task doesn't display useful
information about host … we should sort them by host as well"*.

**Evidence**

- `cargo build --locked`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test` (1346 + 1249 + 38, 0 failed), `bash tests/repo_contract_test.sh` — all green.
- `scripts/pmtui-dogfood.sh --size 120x32`, before and after: the same frame went from
  `● 2 running · ○ 8` with two `offline` rows to `● 0 running · ○ 10`.
- `an_offline_row_is_never_counted_as_running` was checked by reverting the `display.rs` arm; it
  fails without it.
- The lane reorder was verified in a live capture: the board opened on `PAUSED 9` before and on
  `NEEDS YOU 1` after.
- The gallery fixture's seeding order was root-caused with a debug dump (names, socket and roots all
  matched; the panes were present the whole run) and fixed; the same capture went from six `offline`
  rows to `● 5 running`. It is why the previous README images showed a fleet with no live agents.
- The card's host was measured against the REAL devbox fleet on a scratch socket and registry,
  read-only. The first version admitted the host last and showed it on the 28-column `NEEDS YOU`
  card while dropping it from every 26-column `PAUSED` card; after the reorder all ten devbox cards
  name `@devbox`. That defect was found by using it, not by a test, and the suite was green both
  times.
- NOT run: `cargo audit`, `tests/coverage_test.sh` (no `rustup`/`llvm-tools-preview` on this
  machine — CI owns both), and the ignored real-tmux suite beyond the UI gallery.
  `tests::takeover::takeover_files_report_path_and_cleanup_errors_without_weakening_the_lock` fails
  in the full run and passes alone — a pre-existing order-sensitive flake, unrelated to this change.

**Follow-ups**

- **`g`, `i`, `e` and `w` resolve a remote row against the LOCAL registry by id alone.** They answer
  `<id> is gone from the list`, which names the wrong reason — the "A PROMPT IS LOCAL" family
  `AGENTS.md` says has shipped four times. Worse than the message: `refresh` keys its own rows on
  `(host, id)` precisely because two hosts can share an id, so a colliding LOCAL session would have
  ITS goal, directive or model edited from the remote row's selection. That is a wrong-machine
  WRITE, not just a bad status line. Out of scope here; the docs now say the four keys are
  unavailable on a remote row.
- Nothing in the gallery can catch a pane that dies MID-RUN: after the first good refresh the
  key-driven chain never idles again, so a gate placed later is satisfied by the frame already on
  screen. A future state that must be observed mid-run needs a gate that can actually fail.

## 2026-12-07 — v0.3.4 released

**What changed** — `v0.3.4` carries the five changes since v0.3.3, four of them fixes to things the
human hit in real use: a session names its machine (#55), the list is grouped by machine (#56), a
paused session does not want a human (#57), every remote row knows whether its pane exists (#58),
and paused rows sink below the live ones (#59). Tagged `98fb1b0`.

**Why** — four of the five were reported or found by using the product on a ten-session fleet, so
they are worth running rather than waiting for the next feature.

**Evidence** — `main`'s own `ci` passed on `98fb1b0` before the tag, because the release workflow
gates on `verify` on the TAGGED commit; the release run published all four platform tarballs and
`checksums.txt`, and `install.sh --check` reports `latest=v0.3.4`. The bump PR was merged without
waiting for its branch checks, at the human's instruction.

**Follow-ups** — the human's INSTALLED binary reads `current=v0.3.2`, two releases behind, so none
of this is running for them until they update. Two standing options neither taken nor closed: make
the remote pane pairing skew-proof by having each host report its own tmux name rather than one
computed locally, and stop the list re-ranking on every poll.

---

## 2026-12-07 — A paused row no longer outranks a live one

**What changed** — `row_order` gained an ENABLED key between needs-attention and activity, so inside
a machine the order is: waiting on you, then running, then paused — each tier newest-active first.
The test is `enabled`, not `row_wants_you`, so a row paused mid-question is not lifted back up.

**Why** — seen on the real fleet: activity alone put a session paused a week ago above a live one
that last moved a month ago, which reads as a ranking of attention while `paused` means nothing is
going to move it again. The human was asked rather than told — the request was "organize by last
active", needs-attention-first was already one deviation, and a second one is theirs to make.

**Evidence** — a test pins all three tiers and was checked by removing the key; it fails with "a
paused row must not outrank a live one on activity alone". THE LIVE RENDER CANNOT DEMONSTRATE IT:
that fleet holds one live session, which is needy and so first regardless, and nine paused ones that
keep their activity order among themselves. The unit test is the evidence here, not a capture.

**A review before the merge found that the tiers describe ROOTS, not rows.** `push_descendants`
emits a root's children straight after it with no tier test, so the sink places a row's root and the
subtree follows: measured in-repo, a needy child of a PAUSED parent goes from second to LAST in its
machine, which defeats what the previous entry calls the whole implementation of "a row a human must
act on is never one they must go looking for". Reachable by pausing a coordinator whose children
still run, since a pause does not cascade. Taken to the human rather than shipped quietly; the
answer was "a child belongs with its parent, and the status bar still counts the needy one", so
lineage stays the stronger rule and both that case and its mirror are pinned as tests.

The same review found I had credited this key with a property it does not deliver, in FIVE places
including a `Rejected` paragraph describing an alternative that is a byte-for-byte duplicate of
key 1. Pause authority over a frozen question comes from key 1's own `enabled` conjunct. That
mattered under this repo's own rule: the next reader would have been told key 2 was load-bearing and
left key 1 alone on that basis. `docs/GUIDE.md` was also missed entirely and its sample frame showed
an order the product cannot produce (`offline` is an ENABLED row, so it sorts above a paused one).

**Follow-ups** — none. Separately: `cargo` on this laptop was broken mid-change by a homebrew
`llhttp` 9.4→9.5 move that left `libgit2` without the dylib name it was built against; the human was
updating cargo and it resolved on retry. Nothing was reinstalled from here.

---

## 2026-12-07 — Every remote row now knows whether its pane exists, and review deleted my design

**What changed** — each poll makes two ssh calls over the one held master: the listing, and
`tmux -L <socket> list-sessions`. `HostSnapshot::panes` holds the set, `App::refresh` writes it onto
each remote row's `session_live`, and `render::terminal_known_gone` is `!v.session_live` for a remote
row too. `remote_view` seeds that field `true` instead of copying the wire's `live`.

**Why** — closing the gap recorded when the "terminal offline" fix landed: the preview's capture was
the only honest answer about a remote pane and a preview is drawn for the SELECTED row only, so an
unselected remote row whose pane had died sat on "loading from the host…" indefinitely.

**Evidence** — verified live: `prototypes` draws `needs you`, and `gpubox` — paused, no pane — now
reads "no agent running there — press Enter to resume it" instead of "loading". Two guards were
each checked by reverting them in production and watching the test fail.

**My first design was one round trip, and review found it cost three defects, none visible to a
green suite.** Appending the pane query to the listing behind a printed marker meant: a compound
remote line, which needs a POSIX shell — and `shq`'s escaping is itself csh-incompatible, so `sh -c`
does not rescue it and a tcsh host answered `Unmatched` and lost EVERY row (reproduced against
`/bin/tcsh`); the exit status of `a; b && { c; }` is the GROUP's, so a host with no `pmtui` exited 0
and its `command not found` was discarded; and a protocol separator sharing stdout with
AGENT-AUTHORED session names, which let a far agent name a session after the marker and truncate the
listing. A second plain invocation is ~0.10s against a 2s poll — the handshake is the cost and
`multiplex` already paid it — so the optimisation bought nothing.

**And I had the safety direction backwards.** My first cut KEPT the last pane set when a poll could
not ask it, which reads as cautious and is the opposite: the rows are replaced every poll and the
kept set is not, so a session that appeared since is absent from it and reads `offline` — the exact
class twice shipped. It is assigned unconditionally now. Review also found the header counting a
remote row `● running` while the row drew `○ offline`, since the arms below read a posture the far
ledger froze.

Added beyond the report: a pane set matching NONE of a host's sessions is discarded, which closes
the mistyped-`socket` case; and the host LABEL, which is editable at `Settings → Remote hosts → r`,
was still described in six places as "what the rows show" — the rows stopped showing the host when
the sections became machines.

**Follow-ups** — RECORDED NOT FIXED: the pairing is name-based, so a future change to
`session_names.rs` is a fleet-wide false `offline` against a host that has not upgraded; the
skew-proof form is the far host reporting its own name through `SessionSummary`. Also: two
integration tests (`job_scheduler::supervisor_selects_a_live_multi_choice`,
`pmd_refresh::a_live_pmd_restarts_itself`) fail intermittently under the full serial run and pass in
isolation — two runs disagreed about which — so they are flaky on this laptop, not caused here.

---

## 2026-12-06 — A paused session was being counted as wanting a human

**What changed** — `render::row_wants_you` (`v.enabled && v.posture.needs_attention()`) is now the
one predicate behind the section header's `N need you` count, `row_order`'s attention key and the
row's loud glyph.

**Why** — found by rendering the merged list against the real fleet. `pmtui-codex` is paused with a
frozen `needs you` posture, so the new attention key lifted it to the top of its machine above a
session that had moved eight weeks more recently, and the header read `2 need you` when only one row
could be acted on. `display::status_category` has always kept a paused row out of the status bar's
needy chip — "that count is a call to action about what is live" — so the header was contradicting
the bar two rows above it. The retired `row_group` had enforced the same precedence explicitly, and
the machine grouping dropped that arm with it.

**Evidence** — before: `@…0b1c2d3e (10) · 2 need you`, with the paused `pmtui-codex` (9w) sorted
above `gpubox` (1w). After: `· 1 need you`, and `gpubox` is second. The test was checked by dropping
the `v.enabled` conjunct, which fails both halves.

**Follow-ups** — none. This is the kind of thing only using the product finds: the unit suite was
green across the whole change, and so was the real-tmux suite.

---

## 2026-12-06 — The list is grouped by machine now, and ordered by what moved last

**What changed** — a section of the SESSIONS list is the machine a session runs on: this one first,
then each host by name. Inside a section rows run most-recently-active first, never-reported last.
The four urgency sections (`NEEDS YOU / AUTOPILOT / STANDARD / PAUSED / OFFLINE`) are gone; state is
carried by the row's own word and hue plus a `· N need you` count on the machine's header. The host
is named in three non-overlapping places: that header, the preview head of the selected row, and any
overlay that acts on the session.

**Why** — asked for after running a ten-session fleet on one devbox. The urgency sections scattered
one machine's sessions across all four and answered "what is wrong" rather than "whose box is this".

**Evidence** — both sort keys fall out of the standard orderings, which is why they are spelled the
way they are: `Option<String>` puts `None` first, so local sorts above remote for free, and
`Reverse(Option<Epoch>)` puts the newest first and `None` last. Two defects were then found by
RENDERING it against that fleet, neither by a test. The row's `@host` chip had become pure
repetition — 27 columns on each of ten rows under a header that already said it — and it had evicted
the engine and the cadence; dropping it brought both back (`needs you [A] · claude  2h`). And the
header's own needy count was being shed: the full host plus `(10)` is 33 columns of a 42-column
header, so `· 1 need you` did not fit, silently removing the one thing that replaced the `NEEDS YOU`
section. The tail is now sized first. A third came from the same loop: the preview head, handed the
pane's full width, let the chip's top rung win and then clipped it to
`@me@dev-dsk-me-1a-0b1c2d3e.us-wes`; every caller now passes its own budget.

**And a review found a claim I had made worse.** `AGENTS.md` said "an attention row and the
selection are never scrolled out of sight" and I had strengthened `docs/SPEC.md` to a MUST — while
citing that guard as the reason a needy-first sort key was unnecessary. The guard has never existed:
`ls.select` is the list's only scroll control and ratatui scrolls to the selection alone. The old
urgency sections put a needy row at the top of the LIST, which is not the screen. Measured after the
review: eight sessions in the 15-row stacked tier with the selection on the last row scrolls the
needy row AND its header off the top, needy-first sorting notwithstanding — a short viewport cannot
hold two rows far apart. So the key went in anyway (a stale needy row otherwise sorted LAST), SPEC
now says what the code does, and AGENTS.md carries the negative result so it is not re-added.

The same review found `group_header` failing at the very thing it was written for: the
`THIS MACHINE (n)` arm was a fixed literal that ignored the width, so at `MIN_W` ratatui clipped the
needy count off the one section every user has; and the host arm went through `host_chip`, which
returns empty below its floor, so a narrow remote section read `" (3)"` and named nothing. Both arms
now honour the budget and the host uses `truncate_left`, which has no floor. Verified by render at
28, 34 and 44 columns against a real host — the count survives all three. Four tests it flagged as
vacuous were repaired, each checked by reverting the production change: the click-map guard was
matching the four retired section names so its body never ran, and the sort-vs-screen anti-drift
guard ran `arrange_lineage` over its own expectation, so reversing the section order left it passing.

**The real-tmux suite caught two more, and I had called this green before running it.** `ui_gallery`
drives the dashboard by POSITION, and two of its waits depended on the list's order: the `Restart`
chip is drawn only on the SELECTED card, so the click-chain ran on whichever session the new sort
drew first and `Answer · Release Gate` never appeared; and the Pending lane's card order moved, so
`k` clamped to a card the test did not name. Both expectations are order-proof now. Measured both
ways: clean `main` is 60 passed / 13 failed on this laptop (six `send_keys::codex_*`, two
`conversation_fork`, plus `autopilot_dial`, `needy_notify`, `nonblocking_checkpoint`, `driver` and
`settings_update` — CI's `real-tmux` is green on main, so they are this machine's environment), and
the branch is now 60 / 13 with an IDENTICAL failure set. Nothing in this change is attributable.

**Follow-ups** — `row_depth`'s "an ancestor outside the group does not count" arm is now only
reachable from registry data a spawn cannot produce; it is kept, and tested, because the registry can
still express it. Recorded not fixed: `last_activity` re-ranks a row on every poll, so `j` then
`Enter` can land on a row the eye did not pick — the cursor itself is safe (`refresh` keeps the id).
Not run locally: `tests/coverage_test.sh` — this machine has no `rustup`, so no
`llvm-tools-preview`; CI's `tests` job is the gate.

---

## 2026-12-06 — The host chip was never drawn, so no row said where it lived

**What changed** — `render::host_chip` picks the widest form of a host label that fits (label, then
without `user@`, then the first dot component, truncating last) and the chip is never shed; its
budget reserves the age column. `render::managed_id` names the host in every overlay that ACTS on a
session: both confirmations, the cadence, rename, goal and directive fields, the composer band and
the answer title.

**Why** — the user could not tell which machine a session was on. The chip was already built, but
admitted only if the whole label fit, and an unlabelled devbox target is 54 columns against about
22 left on a real sidebar — so it was dropped for every one of their ten remote rows.

**Evidence** — rendered against the live host on a scratch socket. Before: `paused [S]`, no
machine. After: `paused [S] @dev-dsk-me-1a-0b1c2d3e  9w`. The first cut let the chip take the
whole line and the AGE disappeared, which the same capture showed, so the age column is now
reserved out of the chip's budget.

**And then a review found three more, none of which a test could see.** My overlay naming was
backwards: it decorated the id and left each overlay to truncate the result against its own
hand-counted 18–28 column budget, so the host sat at the TAIL and was the first thing cut —
`pmtui-9a2adb90 @d…` for an ordinary id, and no machine at all for an ordinary folder-name id,
which is the bug the change exists to fix. Every fixture used a five-column id. The id is now
truncated FIRST and the chip appended after (`render::overlay_title`), five renderers take the host
as their own parameter, and the test uses a 25-column id and COUNTS the chip, because `contains`
passed with the fix reverted and an adjacency match fails for a truncated id. The reserve was also
being spent anyway — the ladder's last rung was `truncate(.., w.max(1))`, which draws a one-column
`…` even from a zero budget, measured at a 24-column terminal — so the chip is now empty below
`HOST_CHIP_MIN`. And the decorated id had leaked into the rename overlay's `current:` line, which
reports the display NAME. The last rung now keeps the TAIL: this fleet's boxes all begin
`dev-dsk-me-` and differ in a trailing hash.

**Follow-ups** — the bigger half of the request is still open: group rows by host, order by last
active, and replace the four urgency sections with a compact status line plus colour. Three
AGENTS.md invariants have to be retired or re-homed for that — grouping by urgency, `NEEDS YOU`
being the only place needy sessions are named, and an attention row never being scrolled out of
sight.

---

## 2026-12-06 — v0.3.3 released, and `main` now demands signed commits

**What changed** — `v0.3.3` carries the two v0.3.2 remote regressions fixed in #52: `f` refused to
fork on nearly every remote row, and every remote Standard row read as running. Tagged `fb3bd77`
(`Bump to 0.3.3` (#53) on top of `Stop calling a working remote session offline` (#52)).

**Why** — both regressions were live in the release the human was running, so the fix was worth a
release of its own rather than waiting for the next feature.

**Evidence** — #52 and #53 each passed `audit`, `build-lint`, `tests`, `real-tmux` and `verify`;
`main`'s own `ci` run on `fb3bd77` passed before the tag, because the release workflow gates on
`verify` on the TAGGED commit. The branch and worktree list is back to `main` alone on both sides.

**The thing that cost an hour**: `main`'s ruleset started requiring VERIFIED SIGNATURES partway
through the day, and a green PR then refuses to merge with only "the base branch policy prohibits
the merge" to go on. `bypass_actors` is empty, so `--admin` cannot help either. What the message
does not say: GitHub keeps authentication keys and signing keys as SEPARATE registrations, so the
same key already on the account for auth signs commits that arrive `UNKNOWN_KEY`. It had to be
added a second time as a signing key. AGENTS.md's Git section now says all of this.

**Follow-ups** — unchanged from the previous entry: an unselected remote row with a dead pane still
shows its host's last state, and `attached` cannot cross ssh. Next task is the session-list
redesign — group by host, order by last active, and carry status in a compact line plus colour
rather than in the four urgency sections.

---

## 2026-12-06 — The offline fix was half-wrong, and a review plus the real fleet caught it

**What changed** — the first cut of the "terminal offline" fix routed four readers through
`terminal_known_gone`. Two of them needed the opposite reading, and an independent review found
both before they shipped:

- `fork_refusal` became "refuse unless positively idle". A remote row's `working` is `None` for
  every Standard row and every non-Monitoring run, so `f` was refused on nearly every remote row
  with "still working; fork once it is idle" — a message no human action clears. It now refuses
  only on `agent_working == Some(true)` and hands everything else to the host, which runs the real
  two-capture idle check under its own `input.lock`.
- `display::status_category` became "running unless positively idle", stamping the running glyph on
  every remote Standard row forever — including one whose pane died an hour ago, which AGENTS.md
  forbids by name ("the status glyph means working, not merely alive"). It now reads `Some(true)`
  only. That call site had no bug behind it: the reported row was on autopilot and never took that
  arm, so I had changed more than the symptom needed.

**Evidence** — measured on the real fleet both ways. Before: `f` on a paused remote row answered
"agent-manager-2: still working; fork once it is idle". After: the same keypress delegates, the
host answers with its own reason, and its failed fork discarded its staged row — the far listing
still shows ten sessions with no `*-fork` leftovers. Two new tests pin the `None` case the wire
actually sends, and the Board cue is now asserted in Board mode, where it is drawn; in Normal mode
the old assertion could never have failed.

Four more fixtures that hand-wrote `"live":true` now carry `false`. `docs/SPEC.md` says the offline
guarantee is about this machine only, and AGENTS.md carries the new invariant with the one exempt
reader named.

**Follow-ups** — two gaps recorded rather than fixed: an unselected remote row with a dead pane
still shows its host's last state, because only the preview's own capture knows and only for the
selected row; and `attached` cannot cross ssh, so the attach chip never appears for a remote row.

---

## 2026-12-06 — "prototypes reports wrong status": the same false flag, a second time

**What changed** — `render::terminal_known_gone` is the ONE predicate for "this row's terminal is
gone", and it is never true for a remote row. `row_offline`, the Task card's OFFLINE cue, the
Standard row's running-vs-idle bucket and `fork_refusal`'s "still working" gate all read it now
instead of `session_live` directly.

**Why** — the user found it on their own fleet: a session that was monitoring and mid-turn read
"terminal offline" and sat under PAUSED / OFFLINE. The devbox reports it correctly
(`enabled: true, autopilot, monitoring, working: true`); what it cannot report over ssh is `live`,
which the far `message --list` computes from `$TMUX`. So `live` is false for every remote row, and
four places were judging rows by it.

**Evidence** — this is the SECOND bug from that flag; the first made a running session's preview
say "no agent running there", and an independent review caught it one release earlier. Both were
hidden by the same fixture, which hand-wrote `"live":true` — a value no real host can produce. The
fixture now carries `false`, like the wire, and two tests pin the behaviour: a remote row the host
calls working is not offline and groups under AUTOPILOT, while a local row with no terminal still
reads offline, because for one the flag is real. Verified against the live devbox: `prototypes` now
renders `● monitoring [A] @devbox` under AUTOPILOT with its transcript in the preview, the header
counts `● 1 running · ○ 9 idle`, and the nine genuinely paused rows stay paused. Suite: lib 1246,
bin 1329, clippy clean.

**Follow-ups** — the lesson is the fixture, not the flag: a test value that the real wire cannot
emit hid two user-visible bugs across two releases. Anything only a remote host can produce needs
a wire check, not a hand-written fixture.

---

## 2026-12-06 — v0.3.2 is out: remote control, end to end

**What changed** — #50 squash-merged to main as `58313e5`, the bump to 0.3.2 merged as #51
(`0b40ed1`), and `v0.3.2` is tagged and released: four platform tarballs plus `checksums.txt`, not
a draft, not a prerelease. `install.sh --check` answers `latest=v0.3.2`, which is the only
authority on versions this project recognises.

**Why** — the human chose "merge #50 and cut v0.3.2, and prune the four merged branches on origin
too" over continuing with more work.

**Evidence** — main's own ci went fully green on `0b40ed1` (audit, build-lint, the 95%-per-file
coverage gate, real-tmux, verify) BEFORE the tag, so the release workflow's gate — `verify` passed
on the tagged commit, the manifest version equals the tag, the commit came through main — was
satisfied rather than raced. The release run then succeeded end to end, and the installer reports
the new version as latest.

What shipped, in one place: a remote row takes pause, resume, rename, the autonomy dial, the
cadence, a message, an answer, remove, restart and fork, each performed by the host that owns the
pane; one ssh connection per host (1.86s cold against 0.10s multiplexed); a far pane wrapped rather
than truncated, in its own colours, and honest when the far tmux reports it gone; `answers.json`
under a write lease; the post-handoff repaint; and `d` reaching its confirmation on a remote row at
all. Only `v` refuses, because the decision log is local.

**Follow-ups** — branches and worktrees are clean on both sides: local `main` only, origin `main`
only. Two pieces I would offer next: `v` over ssh, which needs the far host to publish its ledger,
and a persistent far-side pmtui over one ssh pipe, which is a better end state than one command per
keypress.

---

## 2026-12-06 — Using `r` and `f` as a user found a dialog that promised the wrong thing

**What changed** — the restart confirmation now says what will happen to the selected row:
"Stops pmd … restarts pmd." only when pmd drives it, and "Ends the agent + chat panes and starts
the agent again." otherwise.

**Why** — found by driving the product, not by reading it. On a scratch fleet with a stub engine,
pressing `r` on a Standard row showed a dialog promising a pmd cycle over an action that never
touches pmd. The existing overlay test asserted `"Stops pmd"` against its own Standard fixture, so
a passing test was pinning the lie.

**Evidence** — the same session exercised the rest of both verbs as a user: `r` confirmed, ended
the pane and relaunched with `--resume <cid>` (the argv log shows the resume branch, and the
preview came back with the engine's banner); the status read "demo restarted and started it (Enter
attaches)". `f` on that live row refused honestly when the stub never reported an identity —
"could not capture its conversation (identity probe timed out); fork discarded" — and left the
source's row, conversation and pane untouched, which is the abandon path the acceptance test only
reaches through a simulated hook. A new test holds both dialog wordings against both tiers.

Also this round: CI's per-file coverage gate is GREEN on the branch. The last gap was one function
in `session_ops.rs`, closed by testing the two error paths nothing reached — a driven restart whose
wake request could not be written, and a pause whose autopilot dial could not be turned off.

**Follow-ups** — the four squash-merged branches are deleted locally; they still exist on origin,
which is the human's call to prune.

---

## 2026-12-06 — A review found `--restart` reporting success over a dead pane

**What changed** — an independent review of the `r`/`f` work returned ten findings. The three that
mattered, each confirmed by me before fixing:

- `--restart` answered exit 0 `"done"` with the pane dead and nothing running. `Restarted.done` was
  hard-coded, so a failed launch, a failed `terminate` and a lost `driver.lock` race all reported
  success. `Restarted::outcome` now maps the families (0 running / 3 ask-again / 1 not coming back),
  and the CLI takes the family from it rather than from "the call returned".
- The driven arm wrote a `wake_generation` bump without asking whether any pmd would read it. On a
  host with no pmd — pmd is optional, and the remote listing works without one — `r` killed the
  agent and said "pmd was woken to start it". It now REFUSES before touching the pane when the row
  is paused (pmd reconciles enabled rows only) or when no pmd holds the daemon lease.
- A contended registry lease in the fork was reported terminal, and in `promote` it reached
  `abandon`, which terminates a child that had already launched, read the history and reported its
  own identity. Contention is now ask-again, and a running child is never discarded for it.

Four smaller ones: both confirmations delegate by the CONFIRMED id (a poll between opening the
overlay and answering it could clamp the selection onto another row, on another host); the fork's
host gate now sits in the ACTION as well as the key; `request_fork`'s stale module doc went; and
the usage list names every verb it rejects an eighth for.

Two test weaknesses, which are the reason the above shipped: `tests/integration/session_restart.rs`
read the developer's real `~/.claude` and asserted only `contains(CID)`, so it could not tell
`--resume` from a create and the branch differed per machine — it now has its own
`CLAUDE_CONFIG_DIR`, a seeded transcript, and asserts `--resume <cid>` with no `--session-id`. And
the remote stub ssh answered every verb identically, so a delegation test could not say WHICH verb
crossed; it echoes its argv now, and sending `--pause` where `--restart` was meant fails the test.

**Why** — the goal's own rule: use another agent to check the work rather than grading it myself.

**Evidence** — the strictness immediately exposed a real product bug: `TmuxDriver::terminate`
treated tmux's `error connecting to <socket> (No such file or directory)` as a failure to end a
pane, when it means there is no server at all — so a restart on a host whose tmux is not up failed
the whole verb. `session_already_gone` now covers it, with a unit test over every "nothing there"
wording and three real failures. Ten new unit tests (`Restarted::outcome`'s arms, both
pane-untouched refusals, both new verbs' parsing and exit families, a job row, an unknown id) and
the two acceptance tests still pass. Full suite: lib 1246, bin 1320, clippy clean.

**AND A FALSE CLAIM OF MINE** — the review grepped what I had asserted: `App::restart_agent` never
called `session_ops::restart`, so "one implementation behind the dashboard's `r` and
`pmtui session --restart`" was untrue, and the two had already drifted (different codex refusal
wording, pmd cycled locally and woken remotely, `claude_home` passed locally and `None` remotely).
The doc comments and `AGENTS.md` now say what is true, and `docs/decisions.md` records the drift
and what closes it.

**Follow-ups** — fold `restart_agent` onto `session_ops::restart`. That is the one finding I
deferred rather than fixed: 153 lines with its own tests pinning the pmd cycle, and the honest
order was to stop claiming otherwise first.

---

## 2026-12-06 — `f` forks a remote row, and only `v` still refuses

**What changed** — the second of the two verbs you asked for.

- `pmtui session --fork`, and the dashboard's `f` on a remote row delegates to it.
  `src/bin/pmtui/fork_core.rs` is the shared core — the whole fork, moved out of `App`: the source
  checks, the live-pane read under the source's input lock, the staged child, the launch, the wait
  for the child's own conversation id, the promotion, and the abandon-on-failure cleanup. Eight
  `App` methods went with it.
- The view-level refusal still runs locally first for either machine, so an attached or mid-turn
  source is refused without a round trip.
- `f` is out of the refusal lists in `AGENTS.md` and `docs/SPEC.md`. Only `v` (the decision log)
  remains, by design.

**Why** — you chose implementing `r` and `f` over merging. `f`'s recorded obstacle was "it needs
the spawn broker there", which is true of the spawn surface and not of this one: a spawn request
is claimed by a dashboard's broker, while `pmtui session --fork` does the work itself.

**Evidence** — `tests/integration/session_fork.rs` against real tmux: the source is brought up
through the real `--restart`, the real `--fork` runs, and then the child's row must exist, be
enabled, carry `forked_from`, carry THE CHILD'S OWN conversation id (not the source's), have a
live terminal launched with `--fork-session <source cid>`, and have inherited the goal — while the
source keeps its row, its conversation and its pane. It fails when the promotion uses the source's
id instead of the child's, which is the failure that would put two rows on one conversation. Two
new remote-gate tests cover the delegation and the local refusal. Full suite green: lib 1245, bin
1310, clippy clean.

**Follow-ups** — an independent review of this branch's `r` and `f` work is next; I have not had
one since the dead-pane finding. `v` stays refusing.

---

## 2026-12-06 — `r` restarts a remote row, and `d` can finally close one

**What changed** — the human chose "implement r and f first" over merging, so `r` is done.

- `pmtui session --restart`, and the dashboard's `r` delegates to it. `session_ops::restart` is the
  one implementation for both; `src/bin/pmtui/launch.rs` holds the launch it needs
  (`start_undriven`, `seed_conversation_id`, `effective_conversation_id`), extracted from `App` so
  a CLI runs exactly what the dashboard runs.
- `ConfirmTarget` resolves a confirmation's row for either machine. That fixed a live bug: `d` on
  a remote row said "gone from the list" and never opened its confirm, so a remote session could
  not be closed at all.
- `r` is out of the refusal lists in `AGENTS.md` and `docs/SPEC.md`.

**Why** — `r` and `f` were the last two verbs that refused on a remote row. The recorded obstacle
(too many injected dependencies) was wrong: the launch needs four values, all of which a CLI has.

**Evidence** — `tests/integration/session_restart.rs` against real tmux: two restarts through the
real CLI, the pane's pid changes, both launches carry the same conversation id, and the test fails
when the relaunch is skipped. Three unit tests on the core (undriven relaunch, driven row wakes pmd
instead, a job row refuses terminally) and two remote-gate tests (`r` confirms then delegates; `d`
reaches its confirm). Full suite green: lib 1245, bin 1309, clippy clean.

Also recorded: I added a `wait_pane_gone` guard on a theory about `kill-session` being
asynchronous, then traced it and found the pane already gone — the real cause was my test
restarting before the first engine wrote its argv. The guard went; the trace is in
`docs/decisions.md`.

**Follow-ups** — `f` (fork) still refuses: it needs the spawn broker on the far side, which is a
different shape from a lifecycle verb. `v` (the decision log) stays refusing by design.

---

## 2026-12-06 — A review caught the dead-pane fix reading a flag that is always false

**What changed** — the second independent review of this branch returned ten findings. The first
one was that my own D5 fix was wrong in production, and it was right.

- `RemoteFleet::pane_gone` now answers "is that pane there" from the exit code of the
  `capture-pane` the preview already runs (`Capture::{Text,NoPane,Unreachable}`). The preview reads
  that instead of the listing's `live` flag, and an ENABLED row with no pane is told its host has
  not started it rather than to press Enter — Enter attaches on an enabled remote row.
- `App::preview_capture`'s key gained the flag that decides the Empty message, as its own comment
  requires.
- The dashboard's own answer path (`app/prompts.rs`) uses `try_append_answer` and, on a contended
  inbox, REOPENS the overlay with the typed text kept. Half the D7 fix had landed: `pmtui session
  --answer` reported contention as retryable while the dashboard still dropped the prose into a
  status line.
- `session_ops::answer`'s refusal names the session and the stop again.
- `tests/integration/terminal_handoff.rs` now claims only what deleting each piece proves.
- Doc fixes: `SessionSummary::live` records where it is meaningless, `UpdateError::Unreadable` is
  no longer "the registry".

**Why** — `message_cli::run_list` computes `live` from `$TMUX`, and `list_argv` runs a
non-interactive `ssh host -- pmtui message --list --json`, which has none. So `live` arrives
`false` for every row and my arm fired on live rows too.

**Evidence** — measured against the real dev desktop: all ten rows `live: false`, including
`prototypes` whose transcript was rendering in the dashboard at that moment. After the fix, driven
as a user on a scratch registry: the paused `pmtui-codex` row reads `no agent running there —
press Enter to resume it`, and `prototypes` shows its live transcript and never claims to be
stopped. Four new tests: the exit-code classification (0/1/255/signal), "unknown is not gone", the
two message arms, and a really-held lock making the dashboard keep the human's words. The
attribution claims in the handoff test were re-measured by deleting each reset: `ESC [ r` is
attributable (the pane stays scrolling in rows 1..9 without it), the charset and cursor resets are
NOT — the test passes without either, even with the child shifting into G1. Said so in the test.

**Follow-ups** — the reviewer's point that the inbox lock sits inside agent-writable space stands,
and is recorded as pre-existing: `read_json_or` propagates a parse error, so an agent could already
deny its own answer channel by corrupting `answers.json`. `r` and `f` still refuse on a remote row.

---

## 2026-12-06 — The Ctrl+Q repaint, attributed by experiment

**What changed** — `tests/integration/terminal_handoff.rs` (new, ignored like every real-terminal
acceptance test): a real pmtui in a real tmux pane hands the terminal to a stub `$EDITOR` that
clears the screen, prints a marker and leaves three modes set, and the frame that follows must
carry none of it and must be the dashboard's own.

**Why** — the multiplexing and the post-handoff repaint shipped in one commit, so the clean Ctrl+Q
frame I observed could not be credited to either. The reviewer proposed a specific alternative: an
ssh `ControlPersist` master forked into pmtui's process group without `setsid`.

**Evidence** — the alternative is refuted by measurement. A master established by an `ssh -t`
client on a real tty (`/dev/ttys003`, pgid 2306) persists as `pid 2481, ppid 1, pgid 2481,
tty ??` — own session, reparented to init, controlling terminal released. And the surviving
explanation is confirmed by removing it: with `RESET_INHERITED_MODES` and both clears taken out,
the new test fails because the dashboard's own chrome is absent from the frame after the child,
leaving the screen as the child left it. Restored from git, it passes again. `$EDITOR` was chosen
as the handoff because it needs no engine, no network and no re-exec, so only the repaint is under
test.

**Follow-ups** — `r` (restart) and `f` (fork) still refuse on a remote row. The coverage gate
cannot be run through `tests/coverage_test.sh` under a backgrounded shell here: `LLVM_COV`/
`LLVM_PROFDATA` do not reach `cargo llvm-cov` that way, so it must be run in the foreground
(no rustup on this machine, hence no `llvm-tools-preview`).

---

## 2026-12-06 — A dead remote pane says so, and the answers inbox takes a lease

**What changed** — two of the independent review's open findings.

- A REMOTE ROW WHOSE PANE IS GONE no longer promises a load that never comes. The background
  fetch keeps its last text on a failed capture (deliberately: a pane that could not be read has
  not gone blank), so a row with nothing to keep sat on "loading from the host…" for as long as it
  stayed selected. `render_preview` now reads the listing's own `live` flag and says
  "no agent running there — press Enter to resume it, or attach".
- `answers.json` is written under a write lease (`state::try_append_answer`), and a contended
  inbox is the retryable family. `lease::registry_write_lock_path` is renamed `write_lock_path`,
  since the registry is no longer the only file with two writer processes.
- `config.json` and `control.json` are left unleased on purpose; `docs/decisions.md` records the
  measurement that chose that.

**Why** — the reviewer's D5 and D7. D5 is not hypothetical on the user's own fleet: `pmtui message
--list --json` on the devbox reports `blackbolt`, `agent-manager`, `agent-manager-2` and others
with `"enabled": false, "live": false`, while `tmux -L pmd list-sessions` there shows only
`pm-prototypes-4ec0c3a9` — so nine of ten remote rows were in exactly the state that rendered
"loading" forever. D7 is the lost update `Registry::update` exists to prevent, on a file that
carries a human's typed prose and loses it invisibly.

**Evidence** — three new tests, each against the real thing rather than a mock: a listing with
`"live": false` renders the dead-pane line and NOT "loading" (`remote_gates.rs`), a live row still
says loading until its capture lands, and a really-held `flock` on the inbox makes `session_ops::
answer` refuse retryably while writing nothing (`session_ops.rs`, mirroring the registry's own
contention test). Full local suite green: lib 1243/0, bin 1302/0 before these, clippy clean.

**Follow-ups** — the Ctrl+Q repaint is still unattributed: multiplexing and the post-handoff
repaint shipped in one commit, so the clean frame I observed cannot be assigned to either, and the
reviewer's alternative lead (a `ControlPersist` master left in pmtui's process group without
`setsid`) is untested. `r` (restart) and `f` (fork) still refuse on a remote row.

---

## 2026-12-06 — An independent review found 6 real defects in the remote path

**What changed** — an independent reviewer agent audited `main...remote-transport`. It returned 14
findings and cleared the code I was least sure of. Fixed so far, each verified by me first:

- A PAUSED REMOTE ROW COULD NEVER BE RESUMED. `request_attach` returned into an ssh attach before
  the `!enabled -> resume` branch, and `--resume` had no caller at all. SPEC promised resume.
- `session_argv` dropped `--socket`, so a host on a non-default socket had `--message` probe the
  wrong tmux server and `--remove` terminate a pane there while purging the real session's state.
- `SendTarget` now carries its `host`. An id is not unique across a fleet, and routing by id let
  `plan_send` skip every LOCAL gate for a local row sharing a remote row's id.
- The `ControlPath` guard measured the template, not the 40-character `%C` expansion.
- `update_argv` had no multiplexing while a test claimed every form did — it was omitted from the
  test's own loop.
- AGENTS.md and SPEC both listed only `r`/`v` as refusing on a remote row; `f` refuses too.

**Why** — the goal asks for outside verification so I do not grade my own work kindly. It was
worth it: two of these (the resume gap and the id routing) are user-visible, and the id one breaks
a stated pane-input invariant.

**Evidence** — reviewer ran fmt/clippy/the full suite itself and proved two findings with throwaway
probe tests. It CLEARED `reflow_line_cols`/`truncate_cols` of panics, dropped text and reachable
infinite loops, and cleared the ssh quoting including `attach_argv`'s unquoted `;`. Local after my
fixes: lib 1243/0, bin 1292/0, integration 16/0, clippy 0.

**Fixed since** — the delegated pause now writes all three (`session_ops::pause`, one
implementation shared with the dashboard's `p`, idempotent for retry-safety), and the value guard
tests `KNOWN_FLAGS` rather than a leading dash, so `--force a rebuild` is delivered instead of
answered with `usage_error`. Both reproduced against a scratch registry first.

**Follow-ups, open** — a dead far pane renders "loading from the host…" forever (`has_session_argv`
has no caller, and the listing's `live` is already in hand);
`config.json`/`control.json`/`answers.json` take no write lease, which matters now that two pmtui
processes write them — a lost `append_answer` silently drops a human's answer. It also disputes my explanation of the Ctrl+Q fix — the
multiplexing and the repaint landed in ONE commit, so the clean frame I measured cannot be
attributed to either, and its lead (ControlPersist forking a master into pmtui's process group
without setsid) is untested.

**A process mistake of mine** — `git add -A` while the reviewer agent was editing the tree swept
its temporary probe tests into commit `5e0c40c`; `d9fa289` removed them. Net correct and the
squash-merge collapses it, but do not stage everything while an agent holds the repo.

---

## 2026-12-05 — The lag was the ssh handshake; three remote fixes measured on the real host

**What changed**
- `host::multiplex` puts `ControlMaster=auto` + `ControlPath=<dir>/%C` + `ControlPersist=300` on
  EVERY ssh form, attach included. `POLL_INTERVAL` 5s → 2s, `PREVIEW_TTL` 4s → 700ms followed.
- `reflow_line_cols` wraps a remote pane's rows instead of truncating them. The far window is
  sized by ITS dashboard, so we cannot fit it the way we fit a local one.
- `restore_tui` resets the modes pmtui does not own, and `with_terminal_handoff` arms
  `took_the_terminal` so the run loop clears once more before the next draw.

**Why** — a human reported three symptoms that turned out to have three different causes: a laggy
preview, weird characters, and a dashboard left unusable after Ctrl+Q from a remote attach.

**Evidence** — all three measured against the real dev desktop.

| | before | after |
|---|---|---|
| `ssh … true` | 1.86s (3 runs) | 0.10s (3 runs) |
| far pane width vs preview | 184 cols into 95, truncated | wrapped, nothing lost |
| Ctrl+Q return | characters dropped, stale cells | clean frame, `0`/`1` still route |

The `paused [S]` row seen after Ctrl+Q was corruption: the host reported
`enabled=true, autopilot, needs you` at that moment. Suites: lib 1241/0, bin 1289/0, clippy 0.

**Follow-ups** — a long-lived `pmtui` on the far side over one ssh pipe is still the better end
state (no per-call cost at all, and it could PUSH changes); multiplexing was chosen first because
it is ~20 lines for 18x. Reflow costs vertical room: a 184-column rule becomes two rows. `r` and
`f` still refuse on a remote row.

---

## 2026-12-05 — What 0.3.0 shipped broken: the attach, the colour, the decision, the host list

**What changed** — five defects the user found in the first hour of real use, plus the host
surface the feature needed and did not have.

- `RemoteHost::attach_argv` sets `window-size latest` before attaching. The far pmtui's preview fit
  left that window on `window-size manual`, so an attach landed on ITS size, not the terminal's.
- `capture_argv` passes `-e`, so the remote preview keeps the agent's own colours.
- `SessionSummary` carries `stops`, so a needy remote row shows the question and its options and
  `s` answers it, through a new `pmtui session --answer <text> --stop <id>`. `state::Stop` gained
  the display-only `needs_attach`, filled from the new `OpenStop::requires_attach`.
- `plan_send` returns before the LOCAL probe and the chat lock for a remote target, and `deliver`
  returns the host's own words so the local receipt stops overwriting them.
- `UiMode::Hosts` — the host list: `a` add, `e` target, `r` label, `d` remove, Esc back. One
  one-line field serves all three edits, so no form was earned.
- `confirmed_dashboard_takeover`'s recheck retries before forcing (see `docs/decisions.md`).

**Why** — every item was reported, not found by a test. The attach one is the sharpest: AGENTS.md
already stated "every attach path calls `set_window_size_auto` FIRST" and the remote path was
written without it.

**Evidence** — the attach measured on the real devbox before (100x150, `window-size=manual`,
against a 160x45 client) and after (150x41, `latest`, composer visible). The host list driven live
under tmux: add, label, retarget and remove each persisted to `pmtui.json`. The takeover race:
three failures in about six full-suite runs before, ten consecutive green after. Suites: lib
1239/0, bin 1269/0, integration 16/0, clippy 0.

**Follow-ups** — `r` (restart) and `f` (fork) still refuse on a remote row. The dev desktop runs a
branch build with a `v0.2.6` marker, so its installer thinks it is current and `Host updates`
skips it.

---

## 2026-12-05 — v0.3.0 released; the add-host field could not take a paste

**What changed**
- `handle_paste` gained arms for `UiMode::AddingHost` and `UiMode::EditingCadence`. Both fell to
  the catch-all, so pasting into an open field printed "open a field first" and typed nothing.
- `src/bin/pmtui/tests/keys.rs` drives a paste into every `Field`-backed overlay, so the next mode
  added without an arm fails a test rather than a human.
- `src/remote/tests/host.rs` holds that an ssh target reaches ssh as one argv word, verbatim —
  `user@host`, a bare host and an `ssh://` url alike. Nothing in `src/remote/` parses a target.

**Why** — reported by the user the first time they added a host: *"i try to copy and paste but it
doesn't seem to work"*. Adding a mode and forgetting the paste match is the same class of defect as
the two dead submit branches in the entry below: the key handler was wired and one other dispatch
was not.

**Evidence** — released v0.3.0 (run `47553245545`): tag gate, four build legs with their tarball
smoke tests, and the publish all green; `install.sh --check` answers `latest=v0.3.0`. After the
paste fix: lib 1239/0, bin 1261/0, integration 16/0, clippy 0.

**Follow-ups** — `tests/takeover.rs` is FLAKY under full parallel load: two different tests failed
once each in this session (`takeover_files_report_path_and_cleanup_errors_without_weakening_the_lock`
and `startup_handoff_rechecks_a_naturally_released_lock_before_force`) and both passed on rerun and
in isolation. The takeover tests serialize against each other with a mutex, so it is not
cross-takeover interference. The lead not yet followed: under `cfg(test)` `HANDOFF_TRIES` and
`FORCE_TRIES` are 2, so `acquire_with_retry` gets a 50 ms budget and these tests are timing
sensitive in a way the production constants (100 and 60) are not.

---

## 2026-12-05 — CI's own race found a listing parser that dropped a host's rows

**What changed**
- `remote::fleet::parse_document` requires both `registry` and `sessions`. With either defaulted,
  any json object read as "that host has zero sessions" and the poll CLEARED its rows.
- `App::plan_send` returns `Send` for a remote target before the local probe and the chat-lock
  check, and `App::deliver` now returns the host's own words so the status line is not overwritten
  by the local gate's receipt. The remote submit previously answered "no agent running".
- The gate tests' stub `ssh` answers a listing for `--list` and the session document otherwise, so
  the fleet's poll thread is no longer raced by a test.
- More tests: the failure families in `tests/session_ops.rs` (an unwritable root is terminal, a
  contended lease is retryable for rename and remove, a parent that left the list has no request
  directory), the `s` round trip on a remote row, the dispatch with no `--registry`, and the
  fleet's seeded preview.

**Why** — three of the previous entry's tests passed locally and failed in CI. The race was the
symptom; the cause was a parser that accepted anything.

**Evidence** — CI run `47509074483`: `build-lint`, `audit` and `real-tmux` green, `tests` red on
`a_refresh_merges_every_hosts_rows_into_the_one_list`,
`a_remote_rows_preview_shows_the_far_pane` and `the_selection_survives_a_tick_by_host_and_id`.
Local after the fix: lib 1238/0, bin 1260/0, integration 16/0, clippy 0.

**Follow-ups** — `takeover_files_report_path_and_cleanup_errors_without_weakening_the_lock` failed
once under full parallel load and passed on rerun and in isolation; not diagnosed. `^u` still does
not clear a one-line `Field`.

---

## 2026-12-05 — The coverage gate found two dead remote branches; `s` and `c` now work on a remote row

**What changed**
- `App::begin_send` and `App::begin_cadence_edit` build their state for a remote row WITHOUT the
  local registry. Both previously bailed with `"<id> is gone from the list"`, which made the
  delegating submit branches below them UNREACHABLE — `s` and `c` did nothing on a remote row.
- `SessionSummary` gained `cadence_s` (one field, through the one constructor), so the cadence
  field opens on the heartbeat that host is really using rather than on THIS machine's default.
  A remote row now draws a cadence on its state line.
- `session_cli::SessionDeps` gained `driver: &dyn Fn(&str) -> Box<dyn Driver>`; `--remove` and
  `--message` take it instead of constructing a `TmuxDriver` inline.
- `RemoteFleet::seed_preview_for_test`, so a render test can reach the frame AFTER the background
  capture lands.
- New tests: `src/bin/pmtui/tests/remote_gates.rs` (one per gate site, plus the remote preview and
  the list merge), remote drains in `tests/session.rs`, the parent's cancel receipt in
  `tests/session_ops.rs`, the two pane verbs in `tests/session_cli.rs`, `submit_add_host` and
  `deliver_remote` in `tests/remote_ops.rs`, two pause error branches in `tests/lifecycle.rs`, and
  a `RemoteHost` round-trip in `src/remote/tests/host.rs`.
- Docs: `docs/SPEC.md` moves "a remote control plane" into scope and gains "Sessions on Another
  Host"; `AGENTS.md`'s "a remote row MANAGES NOTHING" invariant replaced with what is actually
  delegated; two entries appended to `docs/decisions.md`.

**Why** — CI run `47504933208` failed the 95% per-file gate on 14 files. Reading the uncovered
regions rather than only raising the number is what surfaced the two dead branches: the submit
halves had tests, the openers did not, and nothing joined them.

**Evidence** — `real-tmux` green in the same run (12m19s), which was the proof missing all along
for the `remove` extraction, the registry lease and the remote module. Local suites: lib 1236/0,
bin 1246/0, clippy 0. A LOCAL coverage run taken while source was being edited produced numbers
far worse than CI's (session_cli 55.9% vs CI's 80.3%, plus files CI passes) — llvm-cov demangles
against the binary on disk, so editing during a run invalidates the report. Do not edit during a
coverage run.

**Follow-ups** — `main.rs`, `app/mod.rs`, `keys.rs` and `spawn_harvest.rs` still need their new
arms covered; `^u` still does not clear a one-line `Field`.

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
