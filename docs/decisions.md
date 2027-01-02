# Decisions

> This is **not** `.project-state/decisions.md`. That file is a runtime per-session log pmd
> writes (`src/state/paths.rs`). This one is the project's decision record, for humans and
> agents reading the repo. Always spell it `docs/decisions.md`.

## Charter

What belongs here: one entry per durable engineering decision — **what** was chosen, the
**evidence** that chose it (measurements, pane captures, version markers, counts), the
**alternative rejected**, and the **consequence** a later change must respect. Entries are
append-only: the text of a landed entry is not edited to say something different.

**NEWEST FIRST.** A new decision goes at the TOP of the journal below, the same way
`docs/progress.md` is ordered. Do not hunt for a topical home and do not append at the end: the
entry that matters most to the next reader is the most recent one, so that is the one they should
reach first. A superseded entry is answered by a new entry ABOVE it, never rewritten.

Reference another entry by its TITLE and date, never by "above" or "below". Position is not stable
in a file that is ordered newest-first, and eleven such references had to be repaired when this
file was reordered.

What does not belong here:

- **How to develop** — commands, verification gates, test placement, module map, gotchas you
  need while editing: `AGENTS.md`.
- **Product guarantees** — what the product promises, in MUST/MAY form, for behaviour a person
  can observe: `docs/SPEC.md`. If an entry here reads as normative, the rule belongs there.
- **A dated journal** — what happened in one work session: `docs/progress.md`.
- **Per-feature design write-ups** — `docs/superpowers/specs/` already holds those. Link one;
  do not restate it.

Do not reproduce an exit-code table, a file schema, a key map or the verification command list
here. Those have exactly one home each and a second copy drifts.

Seeded 2026-12-04 from `AGENTS.md`'s narrative bullets and the long rationale comments in
source. Where an entry has no date, the evidence predates this record; version markers
(`v0.1.15`, `claude 2.1.316`) are the dating that exists.

---

## the legacy asset name stops being published

2027-01-02, v0.6.0. The human, reading a release's asset list: *"why do we release both agent-manager
and pmtui? why can we just use pmtui"*.

**Chosen:** `release.yml` publishes only `pmtui_<ver>_<os>_<arch>.tar.gz`. The `cp -r` that produced
`agent-manager_...` from the same tree is gone.

**Evidence, which is the statement "the installed name becomes the project name, in two releases"
(2026-12-31) said a release would have to make.** GitHub counts downloads per asset, summed across
the four platform tarballs of each name:

| tag | `agent-manager_*` | `pmtui_*` |
|---|---|---|
| v0.5.12 | 4 | 6 |
| v0.5.11 | 4 | 6 |
| v0.5.10 | 4 | 6 |
| v0.5.9 | 4 | 6 |
| v0.5.8 | 4 | 4 |
| v0.5.7 | 4 | 6 |
| v0.5.6 | 4 | 6 |
| v0.5.5 | 4 | 4 |
| v0.5.4 | 5 | 7 |
| v0.5.3 | 5 | 8 |
| v0.5.2 | 7 | 5 |

THE LEGACY COUNT IS A FLAT 4 ON EIGHT CONSECUTIVE RELEASES, which is ONE PER PLATFORM. An install
fetches ONE platform, so a constant four-of-four is the shape of a crawler and not of four installs
that each update exactly once per release. It was 7 immediately after the rename and decayed to that
floor, while every VARIABLE download in the table is on the new name.

**What is NOT removed, and must not be:** `install.sh`'s `LEGACY_APP` fallback, and
`test_a_release_before_the_rename_is_found_under_the_old_asset_name`. The two names served two
DIRECTIONS. Publishing both let an OLD script reach a NEW release; asking for both lets a CURRENT
script install an OLD TAG, which carries the legacy name and nothing else. Only the first direction
is being retired, and the second one is permanent for as long as those tags exist.

**The risk accepted.** The flat 4 is not PROVEN to be automated — four real users, on four different
platforms, each updating once per release would look the same. If any such install exists it now
404s, and `download` reports that as "no prebuilt binary for this platform", which is a true sentence
about the wrong thing. It is recoverable by one manual re-install and nothing on this side can detect
it, which is why the human was given the choice rather than a recommendation alone. They chose to
remove it.

---

## a host exports one answer about a session, not two

2027-01-02. The human, from their laptop: *"i still see the pmtui-claude on session 1. the glyph is
working, but below it still says idle [S]"*, and then, which is what located it: *"when i run pmtui
remotely it shows correct. when i view from mac, it display idle"*.

I FIRST BLAMED A STALE BINARY, and said so as the risk on that answer. Both machines were on v0.5.12.
The human checked and refuted it.

THE LISTING CARRIES TWO FIELDS AND THEY DISAGREED. Measured on this repository's own session while it
was mid-turn:

    {"state": "fresh", "working": true, "needs_you": false, "tier": "standard"}

A receiving dashboard draws its GLYPH from `working` and its WORD from `state`, so one row reported
a turn and no turn at once — a filled glyph beside `idle`. Both dashboards were correct; the host
was not.

MINE DIRECTLY, AND RECENT. "the word follows the pane the glyph follows" (2027-01-02) widened the
DASHBOARD's correction from `needs_attention` to include `Fresh`. The listing has the same
correction, and to clear a regression `pmtui-codex` found I reverted `message_cli.rs` WHOLESALE —
which was right for the regression and took the widening with it. A revert is not a no-op on the part
of the change that was correct.

**Chosen:** the listing's gate now fires on `Fresh` as well, and KEEPS its own strict pane test.

`Some(true)` HERE AND `!= Some(false)` ON THE DASHBOARD, which is the distinction that cost three
regressions to learn. This command has no cross-tick state: `None` means one short recheck found NO
movement. The dashboard runs a multi-frame gate, where `None` means not yet CONFIRMED idle. A test
pins each side, and mutating either kills exactly its own test.

→ "the word follows the pane the glyph follows" (2027-01-02), whose widening this completes, and
"fresh draws as idle, and travels as fresh" (2027-01-02) for why the exported word is still `fresh`.

---

## the word follows the pane the glyph follows

2027-01-02. Two reports from the human on v0.5.11: *"i have session on pmtui-claude, that is not in
autopilot any more but the state still do monitoring"*, and *"agent-state-tracker-claude is working
and the glyph display correctly, but the state still show idle"*.

ONE CAUSE, TWO HALVES. `display::status_category` has long bucketed an UNDRIVEN row on the pane — its
own comment says `v.posture` is *"a FROZEN snapshot — stale in BOTH directions"*. The state WORD read
the ledger instead.

**The working half.** `refresh`'s override demanded `agent_working == Some(true)`, while the glyph
counts a live pane that is not CONFIRMED idle as running. The dashboard's gate needs several
byte-stable frames, so `None` there means "live, not yet confirmed idle". That gap IS the second
report: a correct filled glyph beside the word `idle`. The override now uses the same reading.

**The frozen half.** Nothing demoted a ledger `Monitoring` once the tier left Autopilot, so the word
sat there for the life of the session. `view::agent_loop` now reconciles the ledger against the
agent's MARKER, which is the file that tells a live self-report from a stale park.

**A FIRST ATTEMPT WAS WRONG IN THREE WAYS, and `pmtui-codex` measured every one of them against
private-tmux probes on both revisions. It was reverted rather than patched.**

1. IT SHARED ONE PANE PREDICATE WITH THE SESSION LISTING. `agent_working == None` means the OPPOSITE
   there: the listing re-reads a pane once and leaves `None` when it did NOT move. So a quiet
   Standard pane with an open Publish stop crossed as `state=working, needs_you=false`, and the far
   board moved it from NeedsYou to Pending — a decision hidden on another machine. The predicate is
   now `refresh`'s alone and says so in its own doc.
2. IT TREATED `!session_live` AS DEATH. `render::terminal_known_gone` is literally `!v.session_live`,
   and in the listing that flag comes from a probe whose failure is indistinguishable from an
   absence: `is_alive(..).unwrap_or(false)`. A valid `Monitoring` marker with a LIVE pane read
   `fresh` when the probe answered from an empty socket or errored. That is `AGENTS.md`'s own
   invariant — *"Silence is not death"* — and the demotion is gone.
3. IT DEMOTED ON ANY `parse_report` ERROR. `Err` covers malformed, oversized and unreadable, not
   only missing. Malformed JSON over a `Monitoring` ledger read `fresh`. It now asks the filesystem
   whether a marker EXISTS and keeps the posture whenever there is one it could not read.

The third of these was my own listed question to the reviewer and the first two were not; the shared
predicate in particular looked like the whole insight. THREE COPIES OF A RULE ARE NOT ALWAYS ONE RULE
— `refresh`, `message_cli` and `status_category` read the same field with three different
confidences, and unifying them was the defect rather than the fix.

THE AGENT'S OWN `monitoring` SURVIVES A QUIET PANE, which
`the_preview_hides_the_schedule_when_nothing_drives_the_row` has pinned since the Standard-row
countdown was removed: the worker wrote it and the worker still runs. That test is UNCHANGED here,
and the first attempt's failing it was the test doing its job.

**What this does NOT fix, and why.** A row whose marker says `monitoring` and whose pane is gone
still lists as `monitoring, no agent running` — seen on the human's own fleet. The distinction is
sound and the evidence is not: nothing in the listing can tell a refused probe from a real absence.
Fixing it needs a positive death signal of the kind `AGENTS.md` already demands for a destructive
step, not a falsy liveness flag.

AND A FOURTH ERROR CAME BACK IN THE FIX FOR THE THIRD. `Path::exists()` answers `false` for ANY
metadata error, not only absence, so a marker that is genuinely there read as gone whenever `stat`
failed. `pmtui-codex` exercised a self-referential `needs-you.json`, where `stat` returns `ELOOP`.
Absence is now established with `symlink_metadata` — which does not follow the link, so the entry
answers `Ok` — and only `NotFound` demotes. The same mistake twice in one change, once for a read
and once for a stat: A FAILED QUESTION IS NOT A NEGATIVE ANSWER.

Measured on the human's real fleet with the fixed binary: `blackbolt` and `start-up`, which have no
marker, moved from `monitoring` to `idle`. `SoundTroopers` and `prototypes`, whose markers say
monitoring, kept it.
→ "a frozen Fresh is as stale as a frozen needs you" (2027-01-02), the narrower fix this widens, and
"fresh draws as idle, and travels as fresh" (2027-01-02) for the word itself.

---

## a frozen Fresh is as stale as a frozen needs you

2027-01-02. The human, on the same session they had just asked about: *"i feel fresh is currently
show the working session too, so i think you may want to check"*. They were right, and it was not a
feature request — `docs/SPEC.md` already promised the opposite.

THE GATE ASKED THE WRONG QUESTION. `refresh` overrode a row's recorded posture with `Working` when
the pane was visibly busy, but only `if v.posture.needs_attention()`. That covered the case it was
written for (a question settled in the terminal keeping `needs you` on a working row) and missed the
quiet one. On a row pmd does not drive, NOTHING advances the ledger — so `Fresh` is exactly as frozen
as `NeedsYou`, and a Standard session mid-turn drew the quiet word.

SPEC, under "At Work, Waiting and Monitoring", already said: *"On a session that the supervisor does
not drive, live activity wins over recorded state … A working terminal therefore sets the state that
the dashboard shows."* So the code disagreed with the spec. No new guarantee was needed, only the
arm.

**Measured on a real dashboard, against a control.** One Standard row, one tmux session printing a
timestamp every 100ms on the socket the dashboard probes:

| build | row | glyph |
|---|---|---|
| gate without the `Fresh` arm | `idle [?] · claude` | `○` |
| with it | `working [?] · claude` | `●` |

THE GLYPH WAS WRONG TOO, which is the part a word-level reading misses: `attention::status_category`
reads the posture, so a working session drew the IDLE glyph and sorted as idle. The preview head
agreed with it, and `next` read `you drive it` rather than `working`.

**Chosen:** the condition moves into `live_work_outranks_the_record`, a pure predicate beside the
loop, and gains `|| v.posture == Posture::Fresh`. Pure because the loop it came from needs a whole
`App` and a real pane to exercise, and this is the only logic in it.

Every other posture is left alone, and a test says so: `Running` and `Monitoring` exist only on a row
pmd drives, which the first clause excludes, and `Working` is already the answer.
→ "fresh draws as idle, and travels as fresh" (2027-01-02), which renamed the word this entry fixes
the meaning of.

---

## fresh draws as idle, and travels as fresh

2027-01-02. The human said it twice: *"i see it but the session is not fresh, so i don't know what it
really means"*, and then *"idle make sense btw, i don't know what fresh mean"*.

THE WORD WAS ANSWERING A DIFFERENT QUESTION FROM THE ONE IT LOOKED LIKE. `fresh` reads as "this
session is new". What it reports is that the harness has nothing in flight — no turn, no wake
pending, no open decision. Two paths produce it (`src/view/agent_loop.rs`): no ledger at all, or a
ledger whose run is `Idle`. So a STANDARD session somebody has worked in all week draws it forever,
because `pmd_drives_row` is false there and pmd skips the whole tick, and nothing ever moves the
ledger. The dashboard's own top bar was already calling these rows `idle` in its count.

**Chosen:** the DRAWN word becomes `idle`. The WIRE word stays `fresh`.

One funnel each, which is why this is a small change rather than a rename. `display::primary_status_label`
is the only caller of `Posture::label` on a render path, and `SessionSummary::state`
(`src/view/summary.rs`) is the only caller on a document path. The new `display::posture_word` sits in
front of the first one.

**The alternative rejected** was renaming the variant's label outright. `Posture::from_label` is how a
remote row is read, and an unknown word falls back to `UNKNOWN_POSTURE`, which is `Running` — so an
older dashboard reading a newer host would draw every quiet far row as busy. The same skew class as
the `at_sod` break, and avoidable for free here.

The session listing's human line goes through the same mapper, so one surface cannot call a row
`idle` while the other calls it `fresh`. Its `state` FIELD is untouched. A word this build does not
know is printed as received rather than guessed, which is what the listing already did.

**Consequence:** two spellings for one state, on purpose, and a consumer must branch on `needs_you`.
`docs/SPEC.md` says so in MUST form now, because the next reader will find the mismatch and take it
for a bug.

---

## the README animation is built from the gallery's own frames

2027-01-02. The demo GIF had to gain the Scheduler, and the 2026-12-18 entry that made the first one
recorded "no recording test or script is kept" as a follow-up. So the frames now come from the UI
gallery, which is already in the mandatory ignored suite, and `scripts/demo-gif.py` joins them.

THE GALLERY VISITS THE SCHEDULER FIRST, before the Task board. Every later surface leaves a receipt
on the status line, and the Scheduler frame carried "restart cancelled" from the Task board's
cancelled Restart — which reads as a defect to anybody looking at a README animation. Moving the
visit ahead of `2` is the whole fix, and it cost nothing: the block ends by returning to Sessions,
which is where the Task board was entered from anyway.

PILLOW, NOT FFMPEG. ffmpeg is not installed on this devbox and the one thing it bought — a shared
palette through `palettegen` — is three lines of Pillow. THE SIZE IS ALL IN THE DITHERING: Pillow
dithers by default, and dither noise in flat terminal cells does not compress. Measured on the same
eight frames, 1366 KB dithered at 128 colours against 476 KB undithered at 64. A terminal theme has
a few dozen colours, so there was never anything for dithering to approximate.

AND THE PNG SCRIPT HAD NEVER RUN ON THIS MACHINE. `FONT_CANDIDATES` listed only Debian's
`/usr/share/fonts/truetype/...` paths, and Fedora and Amazon Linux put the same DejaVu faces under a
per-family directory — so the script exited with "no monospace font found" and nothing had noticed,
because the only image it ever made was committed from somewhere else.

---

## the Scheduler form names the engine and the model

2027-01-01. The other half of the human's ask. `--agent` and `--model` shipped on the command line
the same day and the four documents all said the view had no field for either; now it has two, under
Task, stepped with `←→` like the Host row.

`(default)` IS A VALUE. `app/spawning.rs` resolves a request with no engine to
`args.agent.unwrap_or(parent_engine)`, so writing an engine where the form read `(default)` would pin
a task that was meant to follow that fallback. The Agent row therefore steps
`[(default), claude, codex]` into a field of the form's own, and `form.engine` — the create form's
Engine toggle — is left alone.

A MODEL NEEDS AN ENGINE TO BELONG TO. On `(default)` the catalog is empty, so the Model row cannot
move and the hint says which row to set first, rather than naming a key that does nothing. Flipping
the Agent drops a model picked for the old engine, which is the create form's own rule for its
Engine toggle.

A FAR EDIT CANNOT CLEAR EITHER ONE, and is refused rather than sent. `schedule --edit` applies a flag
it was given and changes nothing for a flag it was not — the CLI's own comment says there is no
spelling left for "go back to the default" — so a dashboard that sent nothing would report a save it
never made. The refusal names the limit and the way out: remove the task and make it again. A local
edit clears both, because it writes the file itself.

Verified on a real dashboard over a private socket, not only in tests: the form drew
`Agent < claude >` and `Model < claude-opus-4-6[1m] >` from the live catalog, and the saved
`schedules.json` carried both keys. Ten unit tests cover the rows; three of them die when the create
arm writes `None` again, and one dies when the far create drops the flag.
→ "a scheduled task names its engine, through the flags a spawned job already had" (2027-01-01), for
the field and the flags this builds on.

---

## the dialog test runs at a cadence the product sets

2027-01-01.

**Chosen:** `supervisor_selects_a_live_multi_choice_end_to_end_over_real_tmux` seeds a 60-second
cadence, `CADENCE_MIN_S`, instead of 1 second. The product does not change.

**Evidence, from a trace of a failing run.** pmd sent the keys for options 2 and 3 and saved its
audit. One second later the cadence was due and it read the pane again. The dialog was half redrawn:
both boxes checked, no cursor. That frame classifies as human-only, so `park_dialog` wrote "waiting
on an interactive prompt in its own session" over the audit. With three copies of the test at once
on macOS, 4 of 9 runs passed at 1 second and 9 of 9 at 60 seconds.

**Why no product change.** After an answer pmd does not read the pane until the cadence is due. Every
product write of a cadence is clamped to 60 seconds or more, which is long after a dialog closes.

**The limit of that argument.** The clamp is on WRITE. The engine honours a shorter cadence that is
already on disk, such as a hand-edited file, and such a session can meet this race. `pmd doctor`
reports a human cadence outside the bounds. A clamp on read was not added: it would silently change
a value a person may have set on purpose.

**Rejected: hold dialog reads for 5 seconds after an answer.** It fixed the test too, and it guards a
state that no product write creates.

**Rejected: change the shared seed.** `the_next_nudge_echoes_the_agents_reported_next_step` waits for
a second nudge inside 60 seconds, and failed when it was tried.

---

## a row's age comes from the pane, and the ledger is the fallback

2027-01-01. Reported by the human from their own dashboard: the age column "doesn't work for some
sessions". It worked for every row that had a ledger and for none that did not.

**Measured on their fleet before changing anything.** Every week-value on screen matched the real
`updated_at` exactly — montage 288h drew `1w`, prototypes 398h drew `2w`, blackbolt 576h drew `3w`,
start-up 858h drew `5w`, SoundTroopers 2058h drew `12w`. SIX rows drew `—`, and every one of them
had a session DIRECTORY with NO `state.json`. Two of the six were enabled with live tmux sessions
whose `#{session_activity}` was minutes old.

**So the rule was exactly "has pmd ever driven this row".** `read_agent_loop` takes `last_activity`
from the ledger's `updated_at`, and only pmd writes that. pmtui creates the session directory for
the human-owned files; the ledger appears the first time pmd drives the row. A Standard row pmd
never drives therefore has no age for ever, while its terminal is in front of the person.

**Chosen: the NEWER of the terminal's own activity and the ledger.** tmux keeps
`#{session_activity}` per session and has all along; `list_sessions` was asking only for
`#{session_name}`. One `list-sessions` per refresh answers for every row at once, which is why this
is not a per-row probe twice a second.

THE NEWER OF THE TWO, not the pane alone. The ledger is the only answer left for a row whose server
is gone, and a person reading the column means "when did anything last happen", which neither source
always holds.

**The comment above that cell already described this design and the code never implemented it.** It
said the source was "the driver's `observed_at`, else the ledger's `updated_at`". `observed_at` is
written in two places, both inside `job_engine`, and it never reached a view. A comment that
describes a fallback which does not exist is worse than none: it is why the column went unexamined.

**Rejected: remove the column and its tracking.** The human asked for that first and then withdrew
it, correctly. The number was right wherever it had data, and `last_activity` is also `row_order`'s
newest-first tiebreak, so removing the field would have changed row ordering as a side effect of a
display fix.

**An empty map is NO ANSWER, not no activity.** An unreachable server returns nothing, and a row
whose server is gone keeps the age its ledger holds. A line whose stamp does not parse is skipped
for the same reason.

**CI FAILED THE PER-FILE GATE ON THE DEFAULT TRAIT BODY, which is the second time today an additive
default went uncovered.** `tmux/driver.rs` dropped to 93.1% functions because BOTH drivers override
`session_activity`, so the default never ran in the unit suite. An additive default is a behaviour —
"a driver that claims nothing reports no activity" — and it needs the test that says so, which the
lib's own fake provides by not overriding it. Worth knowing before the next `fn … { Default }` on
this trait.

---

## a scheduled task names its engine, through the flags a spawned job already has

2027-01-01. Asked for by the human: the scheduler could not choose claude, codex, or a model.

**The gap was two lines wide.** `SpawnArgs` has carried `agent` and `model` since spawn existed, and
`pmtui spawn` has exposed `--agent` and `--model`. Only `scheduler::fire` dropped the choice: it
built `SpawnArgs { message, dir, ..default() }`, so every scheduled job took the host default.

**Chosen: the SAME flags, parsed by the SAME function.** `schedule_cli` calls
`spawn_cli::parse_agent` rather than validating an engine name of its own, so one product has one
way to name an engine and the two surfaces cannot drift.

**THE ATTRIBUTES HAD TO GO ON `Wire`, NOT ON `ScheduleEntry`.** The struct carries
`#[serde(from = "Wire", into = "Wire")]`, so a field attribute on `ScheduleEntry` itself is INERT —
serialization routes through `Wire`. A subagent implementing this found it and said so; the naive
version would have passed every test that reads an entry back and still written `"agent": null` into
every schedules file, which is precisely the new key an older reader must not see. Proved by
mutation: dropping `skip_serializing_if` makes `a_task_with_no_choice_writes_no_key_for_it` print the
offending document.

**Optional with a default, for the reason the whole-list entry gives.** A required field is how a
pre-cron build broke on `at_sod`: serde fails a `Vec<Entry>` as a unit, so one entry made a host's
whole task list unreadable. An unknown key is ignored, so adding optional keys is the safe
direction. → `docs/decisions.md`, "an old build refuses the whole list, and that is the safe
failure".

**A SKEW HAZARD THAT IS NOT NEW AND IS NOT FIXED.** `Wire` has no `deny_unknown_fields`, so a NEW
dashboard sending `--edit --expect {…,"agent":"codex"}` to an OLD host has that key silently
ignored there. The comparison then SUCCEEDS and the old host writes the entry back WITHOUT the
engine. The failure is a dropped field rather than a refusal, which is the worse shape. It applies
to `tz_offset_secs` today and to every optional field this file will ever gain, and it cannot be
fixed from the new side: only the old reader could refuse, and it does not know the key exists.
Recorded so nobody reads the optional-field rule as making skew free.

**NOT DONE: the Scheduler view has no field for either.** A task created with `n` takes the default,
which is its behaviour today and not a regression. `docs/SPEC.md`, `docs/INTERFACES.md`,
`docs/GUIDE.md` and the `pmtui-schedule` skill all say so rather than leaving a person to discover
it. The form is a fixed 72 columns with three fields and a focus cycle, so adding two is its own
change.

---

## a security audit found three wrong instructions, and one finding we dispute

2027-01-01. Snyk audits the skills published on skills.sh, and a person installing pmtui sees the
verdict before they accept. `pmtui-coordinator` and `pmtui-worker` both read CRITICAL.

**THE CRITICAL IS AN ESCALATION, NOT A MEASUREMENT.** Both come from one rule, E004 "prompt
injection detected in skill instructions", whose own numeric risk the audit puts at 0.30 — medium —
in both cases. Its prose says legitimate workflow, no obfuscation, no credential theft, no pretext,
no covert trigger. The registry escalates any E004 hit to critical whatever it scored.

**WE DISPUTE E004 ON BOTH, and the reasons are different.**

On the worker, the audit says Autopilot "lets a decider review ambiguity and expert-needed stops in
place of the human", which weakens oversight beyond the advertised task. `pmtui-codex` read the text
and the policy against it: no instruction grants the worker power to bypass a human-owned stop, the
five human-owned kinds reach the human at every tier, and the decider reads only. What the skill was
missing is WHOSE choice Autopilot is. A person sets that tier for that session. The skill says so
now.

On the coordinator, the audit says reporting a queued request without a reason "hides a limitation
from the user". That is backwards, and the evidence predates the audit: the instruction exists
BECAUSE a reason would be invented. Measured on 2026-12-18 with a real conductor that told its human
"3 jobs queued (no child seat yet)" while fifteen of sixteen seats were free. Withholding the cause
is the honesty. → `docs/decisions.md`, "a coordinator reports `queued` without a reason".

NO CLAIM IS MADE ABOUT A FUTURE SCAN. The text is fixed because it was wrong, not to move a badge.

**AND THE SCAN WAS WORTH RUNNING, because three instructions were wrong on their own terms.** All
three were found by `pmtui-codex` reviewing the skills against the code, not by the audit.

1. THE COORDINATOR CLASSIFIED BY WHO ASKED. "a child's question: `ambiguity`" and "a child that
   needs a person: `stuck`" sort a stop by its author. `ambiguity` is the kind a decider may review
   on Autopilot, so a child's question whose ANSWER would publish or spend could auto-flow. This is
   the misclassification that `docs/decisions.md`, "a typed human-owned effect outranks the risk
   label", already records happening once. The rule is now to choose by what the answer would
   authorize, with `capability` named for an answer that reaches outside the project.
2. THE COORDINATOR WAS WRONG ABOUT THE LISTING, AND A TEST HELD IT WRONG. It said a queued request
   is ABSENT from `--status`. That was true of a build whose listing enumerated RECEIPT ids, and it
   was FIXED on 2026-12-20: `spawn::list_requests` now enumerates requests and emits
   `ReceiptState::Unclaimed`. Neither the skill nor its contract test followed, so
   `it_forbids_the_shapes_that_have_no_governor` asserted the false sentence for eleven days. A
   guard outlived its reason and pinned the wrong instruction in place, which is the failure
   `AGENTS.md` warns about from the other direction. → `docs/decisions.md`, "an unclaimed request is
   reported, not omitted".
3. `pmtui-spawn` TOLD A WORKER TO PROVE A NEGATIVE FROM TWO POLLS: "if the state does not change,
   tell the human that no dashboard is running". Two agreeing polls prove nothing about why a
   request waits. This is "silence is not death" in a skill, and the skill said the opposite.

   AND MY FIRST FIX REPLACED ONE WRONG MECHANISM WITH TWO MORE. It said a dashboard must be open to
   claim the request, and that a dashboard advances one request for each frame. Neither is true: a
   headless `pmtui broker` claims requests with no dashboard at all (`main.rs`, `App::headless`),
   and `step_spawns` advances EVERY queued request by at most one phase, which its own doc comment
   says. `pmtui-codex` caught both in review, and the same throughput claim had reached THIS ENTRY.
   The mechanism is gone from the skill: "two unchanged polls do not explain the delay" is the whole
   instruction, and it needs no model of the broker to be correct. An instruction that explains WHY
   is only better than a bare rule when the explanation is true.

**THE PROSE WAS CHECKED WITH THE FULL STE LINTER, not only the repo's gate.**
`src/skills/tests/plain_language.rs` enforces sentence length and the em-dash aside, which is what
`cargo test` fails on. The `asd-ste100` skill's `ste-lint.py` checks more: phrasal verbs,
nominalization, semicolons, marketing adjectives, passive voice and compound tenses. Every shipped
skill passes it with ZERO HARD violations. Two advisory findings were in sentences added here — both
compound tenses — and both are reworded. The rest are pre-existing passive-voice advisories, which
the linter never fails a run on.

**W011 and W013 are accepted and kept disclosed.** W011 — third-party text reaching an agent through
peer replies and child receipts — is a real ingress surface, and the screens are already there:
`pmtui-message` denies a peer authority, and the coordinator screens a peer before its queue. W013 is
an accurate description of what these skills do, and none of them hides a permission escalation. The
weak point worth naming is narrower than the rule: a request that aligns with the goal may still need
approval before it is dispatched. The coordinator's step 4 dispatches everything in `next`, so the
admission step is where that belongs, and it now says to hold such a request in `blockers` until the
human approves it. That carries `pmtui-message`'s "a peer carries no authority over you" forward to
the decision that spends resources, rather than leaving it at the point where text arrives.

---

## a row is forgotten without a claim about its child

2027-01-01. A confirmed review-backlog row, open since 2026-12-31, when a user hit the dead end on
their own fleet.

**The dead end.** A row recorded `3962112:1798736400`; its socket was answered by
`941706:1798746001`; `/proc/3962112` was absent. Every route refused. `--launched-on` is read ONLY
for a row whose records name no socket, and a scheduled entry's socket is reoccupied by its next
firing (`scheduler::job_socket` reuses one name per entry with `exit-empty off`), so the refusal is
PERMANENT rather than transient. The person had no way to say "that server is gone".

**Chosen: a new verb that claims nothing, `session --forget --yes`.** It drops the row and the
registry entry. It kills no terminal, writes no receipt, prunes no worktree and purges no state —
so it needs no proof about the server, because a wrong guess has nothing to destroy. It NAMES what
it kept, since those files become the person's to deal with and a caller told only "forgotten" would
reasonably think they were gone. All three dead-end refusals now name it, which is the half that
makes it findable: a capability nobody is told about does not close this row.

**Rejected: widen `--launched-on` to a row whose socket nothing answers.** A smaller diff, and the
wrong shape. It would make the EXISTING destructive path — kill, `cancelled` receipt, worktree
prune, state purge — reachable on the strength of silence, which `docs/DESIGN.md` forbids in as many
words. Two fixes that read an empty address or an absent pid as proof of death were already tried
and reverted for exactly that, each having let a removal destroy a live job's checkout. With
`--launched-on` the person attests an identity and the product then destroys; with `forget` the
person attests nothing and the product destroys nothing. → `docs/decisions.md`, "an address proves
nothing about a server, and /proc proves nothing about another namespace".

**It takes the spawn-broker lease for a job row**, like every other drop of one, because
`docs/SPEC.md` says the holder of that role is the one that removes a job, and that is not relaxed
by the removal being gentler. **It ACCEPTS an unlocked registry lease**, where `remove` refuses one:
`refuse_an_unlocked_deletion` exists because a removal deletes a resume marker, a worktree and a
state subtree while nothing holds back a writer re-creating the session underneath it. A forget
deletes no file, so its whole scope is the row, which the launch re-check inside the final write
already covers.

**`--expect-instance` qualifies it**, because forgetting the wrong instance is exactly the harm that
guard exists for.

**AND A FORGET WAS A DELAYED KILL UNTIL THE MAC SESSION MEASURED IT.** `daemon::reap::
sweep_orphan_loops` ends every `pm-*` session with no row, and a forget makes exactly that. With
real panes on macOS: a forgotten job row and a forgotten chat row both kept running, then `pmd`
logged "startup swept 2 orphan project terminal(s)" and both were gone. The control — the same rows
without a forget — survived the same start. An install restarts pmd, so this was not a corner.

That defeats the verb's whole promise, so it now REFUSES while a session of that name is present on
this driver's socket. The test that asserted the old behaviour — a live pane forgotten and left
running — now asserts the refusal, because its premise was the bug.

**THE CONDITION IS THE SWEEP'S OWN, AND GETTING THAT WRONG COST A SECOND ROUND.** The first gate
asked `reach_for_removal` for `Reach::EndIt`, which is a verdict about whether a KILL could be bound
to the right server. That is a different question, and the difference is a hole: a live pane whose
row records no socket answers `Refuse` — unknown endpoint — so it fell straight past the gate and
the next pmd start swept it. THAT IS THE VERY ROW whose `--remove` refusal recommends this verb. The
`AnotherServer` verdict had the same hole wherever the replacement server held a pane of that name.
The Mac session measured the first and read the second.

`sweep_orphan_loops` kills BY NAME on the socket it runs against, so `observe_server(session)` is
the whole condition and nothing about identity bears on it. A dead or silent server answers nothing
and still passes, which is the dead end this verb is for; a live child on ANOTHER server is outside
that sweep's reach as well as this probe's. A live NAMESAKE on our own socket is refused too, which
is correct for a different reason: forgetting the row would have the sweep end an unrelated
terminal.

**AND NEITHER VERB MAY SEND A PERSON TO THE OTHER AND BACK.** `--remove` refuses a row whose
recorded server is not this one and recommends `--forget`; `--forget` refuses because a pane of that
name is here. A bare "use `--remove`" closes a CIRCLE, and the person walks it until one of the two
terminals ends by itself. The Mac session found this by reading, after it had cleared every other
case. So the forget refusal names the way out for the case at hand: where the row records ANOTHER
server the pane here is not its child, and only a pmtui on that server can remove the row; where the
row records NO server a person may vouch that it ran here, with `--remove --launched-on`.

**A THIRD CIRCLE CAME FROM COMPARING A NAME WHERE A PROCESS WAS MEANT.** A row recording THIS
socket name, whose server process has since been replaced, matched the same-server arm and was told
to use `--remove` — which refuses on exactly that identity mismatch and recommends `--forget`. The
`observe_server` answer already carries the identity, so the gate compares it: where the recorded
server and the answering one differ, the terminal here is not this row's child whatever the socket
is called, and no verb on this machine is offered. → `docs/decisions.md`, "a socket path is an
address, not a server process".

**AND THE FIRST VERSION REPORTED A DROP IT HAD NOT MADE.** `pmtui-codex` found it by reading the
MERGED code, which is the review round that usually does not happen. The `retain` that performs the
drop returns `()`, so `forget` ran it and answered `Ok` whatever it did: a guarded forget whose row
changed identity between the guard and the write said "forgotten" about a row still listed. The
count is now taken inside the closure, against the registry that write actually saw, and a drop that
did not happen is `Stale` — the answer to a confirmation that went stale is a new one.

WHERE THAT GAP ACTUALLY IS TOOK A FAILED ATTEMPT TO FIND, and the failure is the product being
right. While the write lease is HELD no other writer can move the row, so the guard and the write
always agree — staging a second `Registry::update` inside the call DEADLOCKS against forget's own
lease. The gap is the UNLOCKED lease an unguarded forget accepts on purpose: there the row can go
between the read and the write, and "forgotten" would be a claim about a row this call never
touched. The test stages a writer at the probe, the one call made between the read and the write,
and fails with the check neutralised.

CI FOUND THE COVERAGE BEFORE I DID. The first version of this fix shipped the branch with the gap
merely DOCUMENTED, and the per-file gate failed `bin/pmtui/session_ops.rs` at 94.97% lines. An
honest note about an uncovered branch is not a substitute for covering it, and the 95% bar is what
said so.

**AND `--expect-instance` NOW NEEDS A HELD LOCK.** An unguarded forget accepts an unlocked lease
deliberately — its whole scope is the row, it deletes no file, and refusing would take away a
person's only way out on a read-only mount. The guard is a different promise: that the row did not
change under the confirmation, which nothing can make while another writer is unrestrained. So the
guarded form alone refuses, retryably. The asymmetry is the point, and its test asserts both halves.

**One residue, documented rather than fixed.** A chat row records no socket, so a forget run against
the WRONG `--socket` cannot see its live pane, and pmd on the right one then sweeps it. The verb has
no way to know which server to ask. The success `detail` therefore NAMES the server it asked, which
is all it can honestly offer.

**The same review found the guard comparing the wrong field.** It compared `launch.request_id`,
which is the launch re-check `remove` uses as a BELT, not the identity every guarded verb compares.
Measured: the row's real instance token refused, the request id dropped the row, and a chat row with
no launch could never match at all. It goes through `a_row_that_is_not_the_one_confirmed` now, and
the `retain` belt compares `instance_id` too.

**And three messages had lost their line continuations**, printing a long run of spaces mid-sentence
— a python-side edit ate the trailing backslash of a Rust string literal. Worth naming because the
compiler cannot see it and `fmt` does not either: only reading the rendered message does.

**Found by the test, not by review: the parse arm did not advance the argument index.** `--forget`
set the verb and then read itself again, so the second `set` reported "give exactly one of" — a
wrong-looking usage error from a correct command line. A CLI verb is four edits (the flag list, the
parse arm, the name, the dispatch) and the index is the one with no compiler to catch it.

---

## a consult starts on a machine with no `timeout`

2027-01-01.

**Chosen:** a consult's argv runs a one-line `/bin/sh` script. It executes the engine under
`timeout` where that command exists, and directly where it does not.

**Evidence:** macOS ships no `timeout`; on a Mac it comes from Homebrew coreutils. With a PATH that
lacks it, `supervisor_answers_from_the_goal_over_real_tmux` and
`supervisor_selects_a_live_multi_choice_end_to_end_over_real_tmux` failed in three of three runs:
the engine was never started and the consult's log was empty. Both pass with it on the PATH. So on
such a Mac the decider never ran and every decision went to the human.

**What bounds a consult without it:** the harness's own reap deadline, 210 seconds, which ends the
consult's terminal. The shell bound is 180 seconds, so the cost is 30 seconds on a hung consult, and
a less exact reason in the ledger.

**Rejected: require coreutils.** Nothing told a person that the decider was missing, and an install
step for a second safety net is not worth it.

**Rejected: choose in Rust with `binary_on_path`.** pmd's PATH is not the pane's, and the pane is
where the command runs.

---

## a derived path is only as unique as the spelling it came from

2027-01-01. A confirmed review-backlog row, fixed rather than recorded, because the harm is silent.

**The defect.** `Registry::load` follows a file symlink, so one registry can be named by two paths.
Every path the product derives from a registry is that path plus a suffix, or a hash of it. So two
processes naming one registry through different spellings took DIFFERENT broker leases and BOTH
brokered — and wrote their spawn requests into different `<registry>.scheduler` directories, where
each broker watched only its own. `spawn_broker_lock_path`'s own doc comment claimed the opposite,
"every spelling of the registry's path names the same lock", and so did the scheduler lock comment
in `fire.rs`. Both are corrected.

A LOCK IS PER INODE, which is why the test holds the lease under one spelling and PROBES the other
rather than comparing two strings. Two equal paths would not have proved the kernel agrees.

**Chosen: resolve at the derivation, not at the argument.** One `lease::canonical_registry`, called
from the choke points each family already funnels through — `registry_sibling` in `lease.rs`,
`sibling` in `scheduler.rs`, and `Registry::save` and `Registry::lease`. A handful of call sites, and
every sibling path, the write lock and the save itself agree.

**Rejected: canonicalise the `--registry` argument at each entry point.** It reads like the tidier
layer and it is the riskier one. The canonical spelling would then propagate into stored state and
into a managed pane's `PMTUI_REGISTRY`, and — the part that decided it — a test computing a derived
path from its own tempdir would disagree with the product on macOS, where `/var` is a symlink to
`/private/var`. Resolving inside the derivation puts the test and the product on ONE function, so
they cannot disagree. The Mac session had just lost a day to exactly that class of assumption in
the scheduler tests.

**Rejected: refuse a registry argument that is a symlink.** It would refuse to start on any machine
whose home is symlinked, and this devbox is one (`/home/phahng` → `/local/home/phahng`). Refusing to
run is worse than the bug.

**A SIBLING PATH IS RESOLVED AND A HASHED NAME IS NOT, and that asymmetry is the upgrade.** I first
wrote here that there was no upgrade window, reasoning that both spellings of a sibling path name
one inode under a symlinked directory, so an old build and a new one still exclude each other. True,
and it does not cover a name that is a HASH of the path string: resolving that RENAMES the lock.

The Mac session measured it against a pre-resolution pmd, with the registry under a `/tmp` that is a
link on macOS — and the same holds on this devbox, where `/home` links to `/local/home`. The old
client said `pmd_ready true`. The resolved client said "no pmd runs here", then "socket belongs to
another registry" with `--start-pmd`. It HEALS when the binary is replaced in place, because pmd
restarts itself on the new build, and not when the running one came from another path, such as a
dev build.

So `registry_socket_lock_path` and `job_socket` keep the literal spelling, and only the sibling
paths — the broker lease, its waiters file, the write lock, `<registry>.scheduler`,
`<registry>.schedules.json`, `<registry>.scheduler-state.json` — are resolved. Resolution where it
costs nothing; the literal spelling where renaming it would lose a running pmd, or leave a scheduled
job on a tmux server the new name does not point to.

What that leaves open, and it is written here rather than fixed: a registry reached through a FILE
alias still gets a dashboard singleton and a job socket per spelling. The failure is two dashboards,
which a person can see. `a_hashed_lock_name_is_not_resolved_so_an_upgrade_keeps_seeing_it` exists so
nobody finishes the job without reading this.

**AND A SAVE USED TO WRITE OVER AN ALIAS, NOT THROUGH IT — which made the rest of this moot after
the first write.** `write_json_atomic` renames a temporary file into place, and a rename REPLACES a
symlink with a regular file. The Mac session ran `session --pause` through an alias: the alias
became its own regular file saying `enabled: false`, the target still said `true`, and the write
lock landed beside the alias. One fleet, two registries, diverging in silence — on this build and on
every build before it. `Registry::save` and `Registry::lease` now resolve, so the save writes the
target and the alias stays a link. Reproduced and re-run against the fix.

**The file is usually absent**, since a first run creates it, so the parent is resolved instead and
the name re-joined. A path nothing can resolve is returned unchanged: the caller opening it reports
the real error, where a path invented here would move the failure somewhere harder to read.

---

## a drain does not own the status slot

2027-01-01. The product question was answered first and the test change waited for a number; the
number turned out to be derivable, so no flake had to be caught to get it.

**The flake.** `a_drain_keeps_running_until_the_request_it_found_is_answered` asserted
`status.starts_with("draining: ")` at a fixed twelfth frame. On macOS it found "dashboard spawned
service-2 from service" instead, in 2 of 3 runs of a branch and 1 of 2 of unmodified `main`; never on
this devbox. Whether the launch completes inside those twelve frames is real process timing, and
that is the whole race.

**BOTH STATUSES ARE TRUE AND THE NEWEST WINS, which is correct.** `broker_loop` writes
`draining: {why}` only inside the refresh block and `step_spawns` writes `dashboard spawned …`
between refreshes. A launch completing is newer news than "still draining", and suppressing it to
keep `draining:` on screen would hide what actually happened. So the product is right and the
assertion was wrong: the drain's guarantee is that it keeps running while it owes, and that a LATER
refresh puts the reason back where a person looking for their unrun task will find it.

**The number came from the constants, not from a flake.** A refresh lands when the clock has
advanced `REFRESH_MS` (500) and a frame advances it by `READINESS_GAP_MS` (100), so a run of six
frames ends ON a refresh — which makes the refresh the last thing to write the status. The backlog
row had said to write the assertion where it could be run or to run the full suite on macOS first,
on the grounds that a timing assertion written blind is how two fixes shipped wrong the same day.
Reading the cadence off the two constants is neither blind nor macOS-only.

**AND THE macOS STATE IS NOW WRITTEN DIRECTLY**, so the recovery is tested on every platform instead
of only where the launch happens to win the slot. The test puts the exact line those runs showed
into `app.status` and then asserts a refresh replaces it.

**A trap worth naming, because it cost a wrong diagnosis here first.** Each
`run_frames_draining` call starts a FRESH run with its own clock at zero, so a run shorter than one
refresh period reaches no refresh at all. Stepping two frames at a time never rewrote the status,
which read as the product failing to recover when it was the harness never letting it try.

**Verified by removing the write**, not by the test passing: with `app.status = format!("draining:
{why}")` deleted, the test fails on the reason never reaching a person — the half the backlog row
said must not be dropped, because `Stopped::Asked` alone passes without it.

**The Mac session also ran the flake hunt to its end: 0 failures in 10 full suite runs** on current
`main` plus the #309 fixes, logs kept. So this lands as a correctness fix to an assertion that
asked for something the product never promised, not as a regression gate.

---

## a standing scheduler fault is logged once

2027-01-01 (2026-12-31 where it was measured; the journals are dated in UTC so newest-first holds
across machines).

**Chosen:** pmd keeps the problems of its last sweep and logs only the ones that are new. A problem
that clears and returns is logged again.

**Evidence:** with an unreadable schedules file, pmd wrote one identical line per 500ms sweep: 39 in
20 seconds, about 170,000 a day. That buries the line a person needs and fills the disk.

**Rejected: a timer that repeats the line at an interval.** It adds a clock and a period to choose,
and the last line in the log already states the fault.

**Rejected: comparing inside `keep_schedules`.** It is a pure sweep over the files it is given, and
the memory belongs to the loop that prints.

---

## an old build refuses the whole list, and that is the safe failure

2027-01-01, measured by the Mac session against a REAL 0.5.2 dashboard reading this 0.5.7 host —
the first time the version-skew contract has been exercised against an older build rather than a
fixture.

**What was measured.** With one daily task, 0.5.2's tab 3 drew the far row normally, `last_runs` and
all: an unknown field is ignored, which is the contract working. Adding `0 9-17/2 * * 1-5` beside it
made 0.5.2 draw NO far rows at all and report "devbox could not be reached (unreadable answer) — its
tasks are unknown". Removing only that task brought the daily row back.

**`ScheduleEntry::legacy_at_sod`'s own comment was wrong**, and said so in the source for weeks: "the
older build refuses that entry — which is the honest outcome". It refuses THE WHOLE LIST. `at_sod`
is required on a pre-cron build and serde fails a `Vec<Entry>` as a unit, so one entry without it
makes every entry in that document unreadable. The comment is corrected.

**Chosen: record it, do not work around it.** The Mac proposed sending non-daily rules under a
separate key so an old reader sees only what it understands. That is refused, and the reason is in
`docs/SPEC.md` in as many words: "A machine that cannot answer MUST NOT read as a machine with no
tasks." Omitting the unreadable entries would make a host with two tasks report ONE AS THE WHOLE
LIST — a lie about the fleet, and a worse failure than the one we have. An unreadable answer
reported as UNKNOWN is the safe failure and the one already specified.

There is no third option. A pre-cron reader cannot be told "there are two and you may read one",
because every field that could say so is a field it does not know.

**THE SERIOUS HALF IS THE DOWNGRADE, AND IT IS NOW MEASURED** — same day, by the Mac session,
against a real 0.5.2 pmd and WITH A CONTROL. Two isolated copies, each with the same daily task due
one minute later, both files written by 0.5.7. The control, holding the daily task alone, logged
"scheduled task sched-daily-control is due; its job is requested" and its receipt read `done`. The
mixed copy, with `0 9-17/2 * * 1-5` added beside it, was 49 seconds past the due time with no "is
due" line and no spawn request: THE DAILY TASK DID NOT FIRE. One entry a pre-cron build cannot read
stops every entry in that file, in pmd as well as in the dashboard.

It is not fully silent, which is the one mercy: `pmd.log` carries "the schedule list could not be
read: parse …schedules.json: missing field at_sod", and 0.5.2's own `schedule --list` prints the
same. But nothing on the dashboard says so, which is where a person looks.

**Consequence.** Cron arrived in the 0.5 line, so any non-daily rule postdates it by construction;
downgrading below that release is going back past the feature. That is an acceptable limit ONLY
because it is now written down, which it was not.

---

## an append-only journal has no merge conflict to settle

2027-01-01, after four of them in one day — and one resolution that emptied both files.

**The shape of the problem.** `docs/decisions.md` and `docs/progress.md` are ordered NEWEST FIRST
by their own charters, so every pull request that adds an entry adds it at the same offset and
collides with every other one that did. Four resolutions landed in a single day (#302, #303, #304
and the macOS branch), each mechanically identical: keep both blocks, newest first.

There was never a disagreement for a human to settle. Both charters forbid rewriting a landed
entry, so the only thing either side can have done is INSERT — which is exactly the case git's
`union` driver is for.

**Chosen.** `.gitattributes` marks both files `merge=union`. Both sides are kept, no markers are
written, and the newest-first order survives because each side inserted at the top.

**MEASURED, in a scratch repository reproducing the real collision** — two branches each inserting a
new entry above the same existing one. Union merged them cleanly with both entries present and in
order, where the default driver conflicts.

**AND IT ONLY APPLIES ONCE THE BRANCH HAS `.gitattributes`.** Git reads merge attributes from the
CURRENT branch, so a branch that forked from `main` BEFORE this file existed merges with the default
driver and conflicts as before — measured immediately, on the first branch to merge main after the
driver landed, which committed live conflict markers into this very file because `grep` was run
before the resolution rather than after. Rebase such a branch, or resolve by hand that once.

**LIMIT, STATED: it drops the blank line before an incoming heading.** The merged text reads
`main body` immediately followed by `## SIDE entry`, which markdown wants a blank line between. So a
merge that used this driver needs that ONE seam tidied; that is the whole cost, and it is not data
loss.

**Why this rather than more care.** The resolution that emptied both journals used
`open(p, 'w')` inside a comprehension reading the same path — the write truncates before the read —
and deleted 10,916 lines of one file and 8,185 of the other. It was caught by `wc -l`, reset rather
than patched on top, and nothing was pushed. But the lesson is not "be careful with one-liners": it
is that a mechanical resolution performed by hand four times a day is a resolution that should not
be performed by hand at all.

---

**AND IT DROPS A SEPARATOR SILENTLY, WHICH IS WORSE THAN A CONFLICT.** Measured 2027-01-01 on
`docs/decisions.md`: where two branches each insert a new entry at the TOP anchor, the union result
ran one entry straight into the next with neither the blank line nor the `---` between them. Seven
headings on `main` had lost theirs this way before anybody noticed, because a union merge does not
stop and leaves no marker. A conflict at least makes you look. The Mac session caught one instance
by eye; a scan of the whole newest-first section found the other six. Check the separators after any
journal merge — `grep -c '^---' docs/decisions.md` against the heading count is enough.

**AND GITHUB DOES NOT APPLY THE DRIVER, which makes a local merge MANDATORY rather than tidy.**
Measured 2027-01-01 on PR #310: GitHub refused it with "Pull Request has merge conflicts" on both
journals, and a local `git merge origin/main` on the SAME two commits — from a branch that does have
`.gitattributes` — resolved both with zero conflict markers. The merge button runs its own
three-way merge and the repository's merge attributes are not in it. So a PR that touches either
journal has to have main merged INTO IT, locally, by whoever merges it. Neither the union driver nor
a green CI run removes that step.

---

## a completion nobody can see is not a completion

2027-01-01, from a backlog row that said two Scheduler tests fail on every macOS run and called
both of them test bugs. One was. The other was the only thing reporting a product defect, and the
row's prescribed fix for it — and my own first fix — are both refuted here.

**What the row said, and what is actually true.** `an_edited_task_returns_to_the_form_flattened…`
compared a stored folder against a bare `dir.path()`, and `resolve_folder` canonicalizes every
folder it stores, so on macOS — where a `tempfile` directory is under `/var/…` whose real path is
`/private/var/…` — the EXPECTATION was wrong and the product was right. `folder_of` canonicalizes
it. That half is a test bug and is fixed.

The second is not. REPRODUCED ON LINUX by nesting the test's folder under that platform's own shape,
`private/var/folders/zz/abcdefghij0123456789`:

```
│  > Folder  piQjXWJ/private/var/folders/zz/abcdefghij0123456789/al…   │
│            …XWJ/private/var/folders/zz/abcdefghij0123456789/alpha/   │
```

`/alpha/` is on the CANDIDATE line. The Folder row ends `…/al…` and carries no ghost at all.
`form_row` asked `caret_view(cols)` for the WHOLE field and then offered the ghost
`room = cols - text_cols(view.left)` — and `caret_view` fills whatever width it is given, so once
the value is longer than the field there is nothing left. The inline completion therefore vanishes
on ANY deep folder path, on every platform; macOS only makes it certain, because its temp and home
roots are long.

**Two fixes refuted, one of them mine.** "Widen the frame" cannot reach it: the overlay is a FIXED
72 columns (`draw_overlay_frame(f, area, 72, …)`), so a wider pane does not widen the field. And my
own first attempt — slice the whole line instead of 60 characters — passed locally ONLY because a
short Linux temp path leaves room for the ghost, and the capture above refutes it.

**Chosen.** Reserve the ghost's room BEFORE windowing the value: `caret_view(cols - reserved)`,
where `reserved` is the ghost's width capped at half the field so a long suggestion cannot squeeze
out the text a human is typing.

**AND THE TEST MUST READ THE BUFFER BY ROW.** `screen_text` concatenates every cell with NO newline,
so the whole screen is one string and `lines()` yields one element. My first version of this test
asserted against that and PASSED WITH THE FIX REVERTED — the candidate list satisfied it while the
ghost was absent. That is also why the original test used an arbitrary 60-character window: it is
the only way to bound to a row without newlines. The replacement reads `buf[(x, y)]` row by row, and
fails on `…/al…` with the reservation removed.

**Consequence.** The backlog row records both refutations, and says explicitly not to weaken the
assertion to "`/alpha/` appears somewhere in the frame" — the candidate list already satisfies that
with the feature broken, so it would tick the row and ship the defect.

---

## a scheduled task's last run is read from the receipt it left

2027-01-01, answering the limit stated in "a far job's transcript is fetched when a human looks at
it" (same day). That change let a human read a finished far job's transcript, and said plainly what
it could not reach: a job that SUCCEEDS is retired, which deletes its row and its `job.log`
(`docs/SPEC.md`'s outcome table). So for the commonest case of all — a nightly task that works —
there was nothing to read on any machine, and the Scheduler tab could say when a task runs NEXT
while never saying whether it had ever worked.

**Chosen.** The receipt outlives the row, so the tab reads that.

- `scheduler::last_run(registry, entry_id)` FINDS THE RECEIPT BY NAME, not by scanning.
  `occurrence_id_for` derives the request id from `(entry id, occurrence)` — the same derivation the
  supervisor publishes under — and `SchedulerState::fired_at` records the occurrence each entry last
  spent. One file read per task, and no attribution guesswork.
  The alternative was to scan the requests directory and match each receipt's `session.spawned_by`
  against the entry id. It is rejected because it CANNOT ATTRIBUTE A RECEIPT THAT NEVER GOT AS FAR AS
  A SESSION — `session` is `None` until a child launches — and a run that failed before launching is
  exactly the one a human most wants to see.
- A run is dated by ITS OCCURRENCE, not by `updated_at`. The column says which firing it reports on,
  and a retried receipt write would otherwise move what a reader takes for "when it ran".
- The column draws an OUTCOME WORD, not the receipt's state verbatim: `ended_without_result` is not
  a phrase for a column, and every in-flight state means one thing to a reader here — that this run
  has not finished. A task that never ran gets an em dash, exactly as NEXT does for a rule that will
  never fire.

**IT TRAVELS BESIDE THE LIST, NEVER AS A FIELD ON `ScheduleEntry`.** That struct is the ON-DISK
shape, and `schedule --edit --expect <entry JSON>` compares it VERBATIM against what the far host
holds. A field added to it would make every optimistic edit against an older host refuse, and would
be written into the schedules file besides. So `schedule --list` carries a parallel
`last_runs: BTreeMap<entry id, LastRun>`, which costs one join by id and breaks nothing. A task with
no run has NO KEY rather than a null, and an older host sends no map at all; both read as "nothing
to report", which is what the column draws for them anyway.

**The remote half came free**, which is why the document is where this lives: the dashboard already
pulls each far host's `schedule --list`, so no new verb, transport or round trip was needed.

**A FAR SUMMARY IS ANOTHER MACHINE'S AGENT TEXT, drawn in a column on this terminal.**
`bound_last_runs` clamps it and strips every control byte, bidi and zero-width character, exactly as
a far job's transcript is — and drops any run whose entry this answer did not also carry, so the map
cannot outgrow the list it is about however many keys a host sends. `bound_entries` has already
capped that list at `SCHEDULES_MAX`.

**Consequence.** The tests go through the REAL read path: the receipt is written at the id
`occurrence_id_for` derives, so they prove the receipt is FOUND rather than that a column can draw a
struct handed to it. A test seam would have proved the second and nothing about the first.

---

## a theme sweep must read nothing through the global it is sweeping

2027-01-01, correcting a claim I made in "a chip is measured per theme, or it is not a chip" (same
day) TWICE, hours apart. That entry's figures and its design stand; its statement that the per-theme
assertion is race-proof does not.

**What was wrong.** `theme::apply` sets a PROCESS-WIDE theme and `cargo test` runs the two
all-themes sweeps in parallel, so any SEQUENCE of global reads can straddle the other sweep's
switch.

- First version tallied counts across iterations. Not reproducible: 30 for `brand` under a full
  suite, 29 when filtered.
- Second version split the pure rule out (`chip_field_against`), read the two backgrounds into
  locals, and asserted against those. I wrote "both of its sides read the same global at the same
  moment" in the doc comment. They are TWO READS, not one — and worse, the HUES are global reads as
  well, taken a moment after the backgrounds. So the comparison mixed one theme's hue with another
  theme's background: measured `catppuccin-frappe` computing "clears" from 1.59:1 and 1.15:1, three
  failures in twenty-five runs.

**Chosen.** The sweep reads NOTHING through the global. Each theme is `load`ed and its colours taken
off the instance, `selection_bg`'s own rule applied to those colours rather than to the active
theme's. There is no atomic multi-read through that API, so the fix is not to read it.

This also stops the sweep perturbing every other test that reads a colour, which it had been doing
all along — `every_theme_selection_band_is_no_weaker_and_no_less_readable` has the same shape and
the same latent flake, and is the other half of the pair that was racing.

**Evidence, by the same protocol both times and with every run's log kept.** Before: 3 failures in
25 lib runs. After: 0 in 25. The first attempt's numbers are not comparable, because I deleted its
logs and so cannot say which test failed in the one run that did — the exact mistake
`docs/review-backlog.md`'s version-probe row warns about, made again while fixing something else.

**Consequence.** A test that sweeps themes asserts per theme, keeps its totals in prose, AND reads
its colours off a loaded `Theme` rather than through `apply`. A second test pins the only thing the
pure rule cannot: that the live reader agrees with it on the active theme.

---

## a far job's transcript is fetched when a human looks at it

2027-01-01, on "when i view the schedule output, i cannot see anything if i am not in the host".

**It was not a remote-only bug, and that is the part I had to find before designing anything.**
Locally a finished job shows its whole transcript: the wrapper tees the agent's stream to
`job.log`, which OUTLIVES the pane, so `PreviewLog::Job` renders it after the job ends. Remotely
there is no `job.log` to read — the far branch captures the far tmux PANE, and a job's pane is gone
the moment it ends. So the panel fell to
`"the job is over — its result is on its parent's receipt"` and drew nothing.

That sentence is wrong twice over. It sends a human to a file on another machine, and a SCHEDULED
job has NO PARENT at all (`docs/SPEC.md`: "The row of a scheduled job has no parent. The product
MUST NOT invent one"), so for exactly the rows this was reported against it named a receipt that
does not exist.

**Chosen.** The owning host is asked for the same rendered transcript, through the slot machinery
the pane capture already uses.

- `pmtui session --job-log --id <job-id> [--lines N]` — a READ verb, for `--audit`'s reason: a
  dashboard on another machine needs a surface only the owning host can read. It is the INVERSE of
  every other verb's gate — job rows ONLY, where the rest refuse them — and the bullet in
  `docs/INTERFACES.md` says so, because it reverses the rule a reader has just learned from every
  verb above it.
- THE FAR SIDE RENDERS. It answers `render_transcript_tail`'s output, not raw stream-json: cheaper
  over ssh, and the reader never parses another machine's JSON. Its default depth IS the local
  preview's `PREVIEW_SCROLLBACK` constant, not a copy of its value — two `600`s drift the first time
  one is tuned and nothing fails when they do.
- `RemoteFleet::job_log`, a background fetch keyed `(ssh, id)`. NO TTL ON SUCCESS, unlike a pane
  capture: the preview asks only when the far pane is gone, and a job that has ended never writes to
  its log again, so a second fetch could only return the same bytes at the price of another round
  trip every `PREVIEW_TTL` for as long as the row stays selected. A failure retries on its own
  slower clock.
- ASKED ONLY FROM A FOCUSED PREVIEW WHOSE FAR PANE IS GONE. That is what makes it affordable at all:
  one ssh round trip per finished job a human actually looks at, rather than a transcript per row
  per poll. A running far job needs none of it — its pane is still there and the capture already
  shows the same bytes.
- `JobLog::{Loading, Text, Nothing}`, because "nobody has asked yet" and "this job reported
  nothing" are different sentences. Wording the second as the first leaves the panel loading for
  ever, which is the defect
  `a_remote_row_whose_far_tmux_refused_the_pane_says_so_rather_than_loading_forever` fixed one
  surface over.

**The answer is another machine's AGENT'S OUTPUT, drawn on this terminal.** `parse_job_log` bounds
it at 1 MiB before `serde_json` walks it, and strips every control byte, bidi and zero-width
character. Newlines SURVIVE — the panel draws one rendered line per row, and dropping them collapses
a run onto one line. A TAB BECOMES A SPACE rather than nothing: measured, dropping it drew
`red\tgap` as `redgap`, which misreports the agent's output instead of sanitising it, while keeping
it moves the cursor on a panel drawing fixed columns. `parse_remote_steering` KEEPS tabs for the
opposite reason — that text seeds an editable field a human saves back, where a dropped tab reads as
an edit.

An ABSENT field is a build without the verb, told apart by the CONTRACT and never the wording: an
older pmtui answers `unknown argument "--job-log"` with exit 2 and a new build's own usage error
does too. It reads as "nothing to show", which is the honest thing to draw either way.

`PreviewLog::RemoteJob` is its own variant rather than `Pane`: the far side already rendered it, so
it is the same PLAIN text the local `Job` arm produces and is drawn by that same arm — the `Pane`
arm wraps and styles an ANSI capture, which this is not. `stream_json` emits no escapes at all, so
the far view is content-identical to the near one and the sanitising above costs no fidelity.

**LIMIT, STATED.** A job that SUCCEEDS retires: its row and its `job.log` are deleted
(`docs/SPEC.md`'s outcome table — `done` and `cancelled` retire, `needs_human`, `failed` and
`ended_without_result` are kept). So a successful far run has no transcript to fetch ON ANY MACHINE,
and this reaches parity with the host for exactly the outcomes the host itself keeps. Surfacing what
a successful run achieved needs its RECEIPT, which outlives the row, and that is a separate
capability.

**Consequence.** Two of the three render tests fail with the arm reverted. The third asserts a
negative about a path the old code did not have, so it CANNOT pin the fix, and its comment says so
rather than implying otherwise — it pins the cost guarantee forward, against a later change that
fetches eagerly.

---

## a chip is measured per theme, or it is not a chip

2027-01-01, on the same user's follow-up: "Also label the host correctly. I prefer highlights for
ON/OFF and host."

ANSWERING "a column a reader cannot find is not a column" (2027-01-01, same day), "a reversed chip
swaps a pair, it does not improve one" (2026-12-31) and "a disabled task is a label, not faded
text" (2026-12-31). All three are right about what they measured. All three answered the question
"hue or no hue" as if it had one answer for 39 themes.

**What was asked, and why the refusal was wrong.** The two December entries concluded that no hue
can carry this cell, and I had just shipped a weight-and-shape label on that basis. The user looked
at it and still wanted highlights. They are right: on `catppuccin-mocha` a hue chip is perfectly
legible, which is why the product's own `pmd DOWN` and ` pmtui ` chips read clearly on their
screen. "No hue works" was never true of their theme — it was true of the WORST theme, and the
product had been applying the worst theme's answer to all of them.

**The label half was not a design question at all.** The `HOST` header was always emitted; it was
drawn in `text_dim()` with the rest of the header, so it was not visible to read. "Label the host
correctly" is fixed by the entry below this one.

**Chosen.** `theme::chip_field(hue) -> Option<Style>` — the SECOND measured role, for exactly
[`selection_bg`]'s reason: the decision belongs to the role, not to a render site, and it can only
be made by measurement. It returns a field when the hue clears `CHIP_MIN` (3.0) against BOTH the
page and the selection band, and `None` otherwise, where the caller falls back to the ink-and-weight
label. So the user gets the highlight on their theme, and the product makes no promise it cannot
keep on a theme that would swallow it.

3.0 rather than 4.5 because a chip is a solid block carrying a short label, which WCAG reads as the
large-text / non-text case, and the word inside it is legible by weight and shape as well.

BOTH backgrounds are required. A chip is drawn twice over — once on the page, once under the
selection band — and a hue that clears the page can still vanish under the band, which is precisely
what "a reversed chip swaps a pair" measured and what a page-only bar would have missed again.

**MEASURED across all 39 shipped themes**, field against page and against band:

| role | worst page | worst band | fields a chip on |
|---|---|---|---|
| `live` | 2.29 (`ayu-light`) | 1.42 (`gruvbox-light`) | 30 / 39 |
| `accent.secondary` | 2.78 (`catppuccin-latte`) | 1.46 (`gruvbox-light`) | 30 / 39 |
| `brand` | 2.34 (`catppuccin-latte`) | 1.45 (`catppuccin-latte`) | 29 / 39 |
| `muted` | 2.18 (`ayu-light`) | 1.44 (`rose-pine-moon`) | 12 / 39 |
| `dim` | 1.64 (`tokyo-night-moon`) | 1.00 (`nord`) | 3 / 39 |

The failures are almost entirely LIGHT themes, where a pale field leaves the glyphs showing through
it nothing to stand against. `dim` at 1.00:1 on `nord` is a field a reader cannot see is there.

**Consequence.** `on` is a `live` chip where the theme fields one, else the weighted ink. `off` is
NEVER a chip: no hue carries it, and beside a filled green chip the hollow ring and the weight are
contrast enough. The host is an `accent.secondary` chip, the role for "metadata that must read as
distinct from a title without competing with it".

A CHIP'S FIELD HUGS ITS LABEL AND THE COLUMN IS PADDED AROUND IT. Padding inside the styled span
stretched a short machine's field to the width of the longest, so `here` beside `@devbox` drew a
block four columns wider than its own word. The gap between two chips is its own unstyled span for
the same reason.

**And a count across themes is not a test.** `theme::apply` sets a global and `cargo test` runs in
parallel, so a tally accumulated ACROSS iterations is not reproducible: measured 30 for `brand`
under the full suite and 29 when filtered. The per-theme assertion is immune, because both of its
sides read the same global at the same instant and a race moves them together — which is why
`every_theme_selection_band_is_no_weaker_and_no_less_readable` asserts no totals either. The counts
above live in prose. For the same reason the RENDER test does not switch themes to reach the
fallback: a switch mid-test corrupts whatever another test read at that moment, and a restore
cannot close that window.

---

## a column a reader cannot find is not a column

2027-01-01, on a user's second report that the scheduler's colours were "not good enough" — this
time with screen captures of the same list on and off, and the words "i don't see any highlight or
label" and "it is extremely hard to see".

ANSWERING "a disabled task is a label, not faded text" (2026-12-31) and "a reversed chip swaps a
pair, it does not improve one" (2026-12-31). Both of those entries are right about what they
measured and both fixed the wrong cell. They settled how the STATE should read and never looked at
the four columns around it.

**What the captures showed.** On the reporter's terminal (`catppuccin-mocha`) the header row
`NEXT WHEN ON HOST TASK FOLDER` was not visible, and on a disabled row the NEXT and WHEN columns
were not visible either. Both are `attention::text_dim()` — `fg(theme::dim())` AND
`Modifier::DIM`, the `text.dim` token dimmed again. That is the palette's quietest colour with
weight removed, and the sum is not text a person finds by looking. A reader who cannot find `WHEN`
cannot tell which cell holds the rule, so the whole list reads as one grey stripe, which is exactly
what the report said.

The same failure is already recorded one surface over: `overlay_dim()` exists because `text_dim()`
measures 1.0:1 against the raised surface in `tokyo-night-moon` — "an overlay never draws with the
page's dim ink". The page has the identical problem and nobody had said so.

**And `on` was not a label.** "a disabled task is a label, not faded text" established the state
cell's style correctly and drew it as a bare word in the row's own ink, beside five other cells of
that same ink. Weight alone separates `off`; nothing separated `on` at all.

**Chosen.** Three changes, all on the one axis the measurements leave open.

- `attention::column_head()` — the ordinary ink with `BOLD` — draws the list header. A header is
  the most structural text on the page and gets the most legible pair available.
- `attention::text_quiet()` — the ordinary ink with `DIM` — draws a column that must recede but
  still be read, and is what a disabled row's NEXT and WHEN now take. `overlay_dim()` delegates to
  it: one body, since it was always the same style. The INTENT of the older entry is kept exactly —
  the schedule facts recede because they no longer apply — and only the means change, from a
  quieter colour to less weight on the colour that works.
- `attention::state_label(enabled)` — `● on` / `○ off` — gives the state a SHAPE. A filled ring
  against a hollow one reads at any contrast, which is the property no hue here has, and it is the
  vocabulary `bucket_glyph` already uses. `attention.rs`'s own module doc has said from the start
  that "severity rides on the glyph and the word as well as the hue"; this is that rule applied to
  a state instead of a severity.

**WHY NOT COLOUR, AGAIN.** The figures in "a disabled task is a label, not faded text" are not
re-argued and not re-measured: across all 39 themes the worst case as text is `muted` 1.44:1,
`soft` 1.14:1, `accent` 1.77:1, `brand` 1.45:1, `live` 1.42:1, against the ordinary ink's 3.64:1.
Those numbers are why this entry reaches for weight and shape and leaves every hue alone. My first
plan here WAS to hue the cells — `live` for `on`, `muted` for the header — and the entry below had
already measured both of them wrong. That is twice now that the obvious fix for this view was a
hue, and twice that the palette refused it.

**Evidence for the fix.** Captured from a real tmux pane, `tmux capture-pane -e`, against a seeded
three-row list: the header is `ESC[1m` + `#cdd6f4` (`text.primary`) where it was `#7f849c`
(`text.dim`) + `ESC[2m`; a disabled row's rule is `ESC[2m` on `#cdd6f4`; `○ off` is bold
`#cdd6f4`. Columns hold at 140, 86, 85, 78 and 70 — the state cell grew from 3 to `ON_COLS` (5) and
`FIXED_W` with it, and `pad_cols` budgets the glyph by COLUMNS, so a `{:<5}` char pad would have
displaced every column after it.

**Consequence.** `the_header_and_a_disabled_rule_stay_on_the_one_ink_that_measures` reads the
buffer's cells for both claims; with `column_head()` reverted to `text_dim()` it fails on
`Rgb(127,132,156)` against `Rgb(205,214,244)`. A text assertion on the state cell must go through
`attention::state_label` rather than spelling `off`, or the glyph drifts from what the cell draws.

**Unchanged:** the em dash in NEXT, the ordinary ink on a disabled row's task, `state_off()`'s
weight-not-colour, and no fill anywhere.

---

## a draining broker becomes the new build at a frame boundary

2026-12-31, ANSWERING the comment in `broker_loop.rs` that said "a broker must not self-exec and
drop its lease", and alternative (3) of "a process that predates its file should say so", which
rejected making a holder exit when it notices.

**The comment was reasoning, not evidence**, and I nearly honoured it as a measured rule. It had no
decision entry; the entry it leaned on rejects a holder EXITING MID-PHASE, which is a different act
from exec'ing at a boundary. `pmtui-codex` found that distinction after I asked rather than
assuming, and then measured the thing itself.

**Measured.** A real `--drain` with one waiting scheduled job, its binary atomically replaced at
`Ready`: the SAME pid (1834326) mapped the new inode, the engine job's argv ran exactly ONCE, the
receipt went `Done`, zero rows were left, and the drain exited normally. The lease does not survive
the exec and that is measured too — without a contender the new image takes it straight back; in a
controlled gap another process took it and the new image then found it held, which is the ordinary
`Contended` exit; and a replacement that cannot be exec'd returns an error with the OLD image still
holding the lease and still working.

**Chosen: the TOP of the frame, before `step_spawns`** — not after `refresh`, which is where I would
have put it. After the refresh leaves a whole pass of old-code work in front of the check:
`step_spawns` advances staging, where a schema read error can become a FINAL refusal
(`spawn_phases.rs`), and a launch rechecks the schedule. The top of the next frame is already
between synchronous operations, so it is the EARLIEST safe point rather than the latest. It cannot
undo a refusal already written and does not make the upgrade atomic with a frame; it shortens the
exposure.

**Draining only.** A broker without `--drain` is a human's own process that keeps its lease on
purpose — `a_broker_without_drain_keeps_the_lease_even_when_asked` — so re-exec'ing it would be a
surprise rather than a service.

**What this does NOT reach, and must not claim to.** A drain already running from an older build
cannot be refreshed by anything: it has no check to run. `install.sh` therefore reports such a
holder and says MANUAL HANDOVER, not "refreshed". A Rust successor could wait for and take that
lease where the registry and socket are known and the old drain speaks the waiter protocol, but a
drain older than that protocol is unreachable by any means short of stopping it.

**Rejected: the installer taking the shared waiter lock** to make the broker stand down. It has no
registry selector, so it could make successive NEW drains stand down for a waiter that never takes
the role; it cannot reach a pre-waiter-protocol drain at all; and `flock(1)` is util-linux, which
macOS does not ship.

**A BROKEN REPLACEMENT IS NOT RETRIED EVERY FRAME (added 2026-12-31, same day).** `refresh_or_log`
returns only on failure and writes TWO lines per attempt, and the check sat on the frame cadence, so
`pmtui-codex` measured 18 attempts — and so 36 lines — in one failed-exec drain, into `pmd.log` for a
pmd-launched broker. (I first wrote that as "inside one 8s drain": the 8.13s was codex's whole
four-case run, not that drain alone.) Asking `replaced` FIRST separates "nothing changed" from "the
exec failed", and only the failure backs off 60s, matching pmd's own drain backoff. The same inode is
retried after that delay on purpose, and codex measured the repair working: a `chmod` fix of the SAME
inode was loaded 60.06s later with engine starts=1, `Done`, zero rows.

**AND THE CHEAP CASE DELAYS NOTHING, which took a second attempt.** My first version made an
unchanged check wait `REFRESH_MS`, on the stated grounds that this "keeps the frame cadence". It does
not: phases advance at `READINESS_GAP_MS`, five times faster. codex replaced the executable while
`Claimed` and polled the receipt against `/proc/PID/exe`: `Staged` at +120ms and `Launching` at
+440ms BOTH ran on the old inode, the new image appearing only at +631ms — which is precisely the
stale-code staging the frame-top check exists to prevent, reintroduced by the delay meant to quieten
it. My test had pinned that 500ms as if it were the contract. An unchanged check now returns `now`,
so the next frame is eligible.

**AND THE EVERY-FRAME CHECK IS MEASURED, NOT ASSUMED.** I had called it cheap twice without a
number, which is the same move that produced the regression above, so I asked. It is ONE metadata
lookup, not the two I kept writing: `build` caches the baseline at startup, and only a DETECTED
replacement goes on to look again. `pmtui-codex` compiled that function optimized and timed the
canonical installed `pmtui` path on local XFS at one call per 100ms over 200 samples — ambient
median/p99 13.02/21.68us, and with two busy workers pinned to the probe's own logical CPU
13.15/17.84us. The loaded p99 is 0.018% of the 100ms frame interval; 500,000 tight calls minus an
empty-loop control came to 3.08us ambient and 3.03us loaded, about 0.003% of one core for a drain at
ten calls a second. That is call latency once scheduled, and does not cover a cold cache, a network
filesystem or macOS — but there is no performance reason to reintroduce a delay.

**All three remaining states are now measured, by codex on merged `12b3cc8`**, using a private COPY
of the broker under the existing `scheduler_server` fixture so the test runner never replaced
itself — four scenarios in 8.13s. Swapped at `Claimed` and at `Staged`: same pid, new inode, exactly
one engine invocation each, `Done`, zero rows. At `Ready` with a non-executable replacement: after
the first `EACCES` the old broker still held the lease, then harvested `Done` with one launch. Under
contention: it exited `Contended` with `Ready` and one launch, and an explicitly started successor
then harvested `Done` with still one launch — which checks durable recovery, not automatic pmd
respawn. The cheap in-process halves are
`a_successor_at_claimed_launches_once`/`a_successor_at_staged_launches_once`, parameterised as codex
suggested, and `next_refresh_attempt_after`, which is the only part of the backoff a runner that
cannot replace itself can reach.

**Consequence, and a caution `pmtui-codex` added.** pmd only replaces a drain conditionally — an
ongoing pmd, a readable registry, a resolvable sibling, outstanding debt, and a 60s backoff; `--once`
exits — so an unclaimed ordinary parent request alone cannot wake a new one. And not every process
that acquires the broker lease is a worker: a short CLI removal can win it and then exit. Acceptance
beyond the `Ready` case still wants a replacement with a request `Claimed`/`Staged`, a competing
dashboard or CLI, and a failed exec retaining work.

---

## a waiter proves itself by holding a lock, not by describing itself

2026-12-31, replacing the yield MARKER introduced the same day by "a refusal that says stop a
process must have tried asking it first". The handover it added was right; the marker it used to
carry the request could not answer the holder's only question.

**The question is "is anybody waiting right now?"** A JSON file naming a pid and a time cannot
answer it, and `pmtui-codex` measured all three ways it fails on real processes:

- ONE MARKER PER REGISTRY, so two waiters overwrite each other's. A published and paused; B
  overwrote it, timed out normally and CLEARED it; A was still alive and waiting, spent a further
  3805ms retrying and returned 3 with a willing drain still holding the lease. No instruction-level
  race needed. The read-then-unlink cleanup could also remove a DIFFERENT writer's fresh marker.
- `SIGKILL` SKIPS THE CLEANUP, so a killed waiter's marker lingered to the 60s age bound and both a
  resumed holder and a fresh drain handed over to nobody.
- A `/proc` CHECK ON THE PID, tried in between, REGRESSED: the asker had already exited before the
  broker sampled, so handover stopped happening, and on a host with no `/proc` it stopped existing
  at all. → "the asker waits, rather than the holder guessing who asked".

**Chosen.** The LOCK IS THE REQUEST. Every waiter holds a SHARED `flock` on a per-registry
`<registry>.spawn-broker.waiters` file for exactly as long as it waits; the holder probes with a
non-blocking EXCLUSIVE attempt, which fails precisely while at least one waiter lives. Overlapping
waiters each hold their own, and the kernel releases a dead one's — so both failure modes are
answered by construction rather than by a cleanup step that a kill can skip. `lease::is_held` was
already exactly that probe.

**The primitive is measured, not assumed.** `pmtui-codex` ran it on this Linux host: a
`LOCK_EX|LOCK_NB` probe acquired with no waiters, BLOCKED with two independent shared holders,
STAYED blocked after the first exited normally, and acquired once the second was `SIGKILL`ed and
reaped. The ordinary-exit step is the one that distinguishes "the lock tracks live holders" from
"the lock tracks the file".

**What the work actually was.** Not the probe — the DASHBOARD. `take_broker_role` asks once per
frame, so a lock taken and dropped inside one frame is invisible to a broker sampling between them.
The guard therefore lives in `SpawnBroker::waiting` and is held across frames, released when the
dashboard becomes the broker or stops wanting to. A headless broker that loses the race still joins
nothing, or two drains would stand aside for each other for ever.

**A CONTENDED JOIN IS PART OF THE WAIT.** The first version gave up when `join_waiters` answered
`Ok(None)` — the microseconds a holder's own `is_held` test holds the file — and then reported that
the holder "had not done so within the wait", having neither waited nor registered. `pmtui-codex`
measured exit 3 in 2ms against a real drain on a `Ready` job, 5,254 of 100,000 real joins answering
`None` under continuous probing, and the identical 2ms message when the waiters path was a
DIRECTORY, which is an I/O fault wearing the same words. So the join retries inside the same
deadline, the broker lock is re-tried each pass because it may simply have come free, and an I/O
error reports its own cause. Two `lease.rs`/`drain.rs` doc comments claimed "every caller is already
retrying"; that was the false premise and it is corrected.

**Consequence.** Nothing is deleted any more: the FILE is permanent and only the lock on it is
transient, so there is no read-then-unlink pair to clobber a concurrent claim. An ERROR from the
probe must not read as "somebody is waiting" — keeping the lease is the conservative answer, and a
probe that cannot run proves nothing. A `None` from the shared acquire means the holder's own
exclusive test lock held the file for the microseconds that attempt landed in; every caller is
already retrying.

**UPGRADING A RUNNING FLEET NEEDS A RESTART, because there is no dual protocol.** `pmtui-codex`
ran both mixed pairings against the exact base (`80b77ed` vs this change): an OLD drain with a NEW
CLI, and a NEW drain with an OLD CLI, both exited 3 after 3908ms with the row retained. Neither
corrupts anything — the old side simply never sees the new side's request — but a removal cannot
succeed across the boundary. So an already-running drain or dashboard holding a long-running job
must be restarted after an upgrade, which is the same advice as "a process that predates its file
should say so" gives for a schema change, and for the same reason: a role holder keeps its code for
its process life.

**Testing note worth keeping.** The overlapping-waiter assertion passed alone and FAILED under the
full suite: a sibling test's fork inherits a just-dropped fd until it execs, so the lock reads as
held for that window. `wait_until_free` (`src/bin/pmtui/tests/mod.rs`) is this repository's
existing remedy and its panic message names exactly this distinction: "a real leak, not the fork
window".

---

## the asker waits, rather than the holder guessing who asked

2026-12-31, ANSWERING "a refusal that says stop a process must have tried asking it first" (same
day), whose handover was real but whose liveness test was a REGRESSION.

I had the broker check `/proc` for the requester's pid before honouring a yield request, and argued
it was a safe hint because a wrong answer only makes the asker retry. `pmtui-codex` measured that
there is no asker left to retry: a CLI publishes its request and EXITS before the broker next
samples. Four real removals 650ms apart all returned 3 while the holder kept its lease, and it
drained normally once the job was released. Worse, on a host with no `/proc` — macOS — not even a
persistent dashboard could ever satisfy the predicate, so handover stopped existing there. **A
predicate with no progress guarantee is not a hint.**

**Chosen.** The liveness test is gone, and the asker does the waiting: `session --remove` publishes
its request, then takes the lease with `acquire_with_retry` for a bounded window (40 × 100ms, which
has to span FRAMES because a drain yields only after the refresh that finishes a harvest), and
REMOVES its own request either way. On expiry it is still exit 3, which is the documented "run this
again".

That also answers the abandoned-marker problem the liveness test was invented for, and answers it
where it belongs: a request cannot outlive its process if the process takes it back.

**Consequence.** Nothing in the handover path reads `/proc` any more. The bound is a wait, not a
hang: a legitimately busy holder ends as a refusal naming that, and the next attempt asks afresh.

**VERIFIED, AND BOUNDED (2026-12-31).** `pmtui-codex` ran a real CLI against a real `--drain`:
ordinary handover and removal succeeded in 428ms with the marker absent and the row cleared, and
against a deliberately stopped drain the attempt returned 3 after 3908ms with the row retained and
the retry succeeding once the drain was back. So the window is a BUDGET, not a progress guarantee —
40 attempts carry 39 sleeps. Two limits of the single shared marker survive and are retained with
their evidence; the sound fix is a shared-`flock` waiter file rather than any liveness guess.
→ `docs/review-backlog.md`.

---

## a check whose true arm no test can reach is a check nobody has run

2026-12-31, ANSWERING "a process that predates its file should say so" (same day). The check it
describes was DEAD CODE and I shipped it believing the opposite.

It compared `identity(/proc/self/exe)` with `identity(current_exe())`. I asserted in its own doc
comment that `current_exe()` yields a usable path. It does not: after a real replacement it returns
the path with ` (deleted)` APPENDED. So the second stat fails, the comparison answers "cannot tell",
and the hint was empty EVERY time.

**Measured, after `pmtui-codex` ran an actual child executable and replaced its path mid-run.**
Reproduced here: `current_exe()` returned `"/tmp/delprobe8/victim3 (deleted)"` while the running
inode was `33943674`, and `identity` of that path was `None`.

**Why no test caught it, and the general rule.** The live answer is about the process asking, so a
test runner only ever sees `false` — and I wrote a test that asserted exactly that, then read its
green as coverage of the feature. It was coverage of the arm that cannot fail. **Where a function's
true arm is unreachable in-process, the logic has to be split into something a test CAN reach, and
the composition verified against a real subject.** Here that is `unlinked_image` (the kernel's
marker, unit-tested) over `image_moved` (the inode comparison, unit-tested), and the composition
checked in a replaced child executable: `false` before, `true` after.

**Consequence.** `readlink` is read rather than `current_exe()`, in both branches. A file genuinely
NAMED `... (deleted)` reads as replaced; it costs one extra sentence on a message that is already a
failure.

---

## a reversed chip swaps a pair, it does not improve one

2026-12-31, ANSWERING "a disabled task is a label, not faded text" (same day) on the one point that
entry got wrong — the rest of it stands.

That entry chose a muted `theme::fill` chip for `off` and justified it by noting the product's own
`fill_hard`, `fill_soft` and `chip_brand` measure no better. `pmtui-codex` rejected the reasoning:
reversing SWAPS the foreground and background rather than improving the pair, so the ratio is
unchanged, and "the shipped chips are also weak" is an argument that those are weak — not that this
one is legible. Measured from real truecolour captures across 39 themes: the selected chip is
2.999:1 on `catppuccin-mocha`, 1.439:1 on `rose-pine-moon`, and under 4.5:1 on **36 of 39**.

I had already measured the first of those numbers myself and talked past it by appealing to
precedent.

**Chosen.** `state_off()` is the row's ordinary ink with `BOLD`, and no fill. Weight makes the
label; colour cannot. No hue role survives as text across the themes — worst case `muted` 1.44:1,
`soft` 1.14:1, `accent` 1.77:1, `brand` 1.45:1, `live` 1.42:1 — and the ordinary ink's 3.64:1 is the
best available. Critically, [`selection`] sets only the BACKGROUND, so on a selected row this ink is
exactly what every other cell of that row already uses: the choice makes no legibility claim the
product was not already making everywhere.

**Unchanged, and confirmed by codex:** the em dash in NEXT, the ordinary ink on a disabled row's
task, and the enabled row left alone.

---

## an address proves nothing about a server, and /proc proves nothing about another namespace

2026-12-31. Two claims of mine, made earlier the same day, were wrong and destructive.
`pmtui-codex` broke them with running code rather than argument, and the commit carrying them was
REVERTED before it reached `main` — so the entries that argued for them are not above this one, and
this is the only record of them. They were titled "a dead server is an answer, not a silence" and
"a dead pid is evidence a socket cannot give".

**What they claimed.** That no server at a socket proves the launch's terminal ended, and that a
recorded `<pid>` with no `/proc` entry proves its server died. Each let `remove` reach
`Reach::AlreadyEnded`, which drops the row, purges the state, prunes the worktree and publishes
`cancelled` to the parent.

**How they fail, both measured on real tmux.**

- MOVE THE SOCKET and the child is untouched while its old address answers "no server". codex ran a
  real scheduled job in a clean worktree, renamed its private socket, and removed the row: exit 0,
  rows 0, checkout gone, receipt `Cancelled` — with server pid 1091105 and pane pid 1091360 alive and
  `pane_dead=0` through the moved path. A second run with a closed listener at the old path gave
  tmux's other wording and the same destruction. I had ASKED whether this hazard was acceptable
  because the human typed `--remove --yes`, and reasoned that it was. It is not: the human's
  confirmation authorises ending the job, and the receipt then says that happened while the pane
  still ran.
- `/proc` IS NOT A FACT ABOUT ANOTHER NAMESPACE. codex's remover sat in `pid:[4026532870]` and the
  live server in `pid:[4026531836]`; the helper returned `gone=true` against a genuine identity. And
  the string was never canonicalised: for live pid `322`, `"322:..."` answered false while
  `"0322:..."` answered true, because the path lookup used the raw text. Reproduced here
  independently — `01110714` reads as gone while that pid is alive.

**Chosen: both arms are gone**, and with them `ServerAnswer::NoServer`,
`Attested::NoServerThere` and `recorded_server_pid_is_gone`. The commit was REVERTED to its parent
and only the non-destructive fixes re-applied, rather than patched on top.

**The rule this restores**, which is older and was right: → "a socket path is an address, not a
server process". An address can be vacated, reassigned or renamed, and none of those is a statement
about the process that served it. Neither tmux diagnostic identifies the fate of the launch server;
substring matching also inspects a pathname the caller controls.

**What `/proc` may still be used for.** Nothing destructive. It survives in exactly two places, both
hints that decide no cleanup: `selfexec::running_a_replaced_binary` (a diagnostic sentence) and the
yield request's requester liveness (a wrong answer only makes an asker retry).
→ "proc is a hint about this process, never evidence about another".

**So the original problem is still open.** A row whose server is genuinely gone remains hard to
clear, and the honest route is a person taking responsibility — the `--launched-on` shape — or a
`forget` that drops the row WITHOUT claiming the child is dead: no cancel, no prune, no purge. Both
are a new capability, not a relaxed guard. `docs/review-backlog.md` carries it.

---

## proc is a hint about this process, never evidence about another

2026-12-31, as the bound on what survived the reversal above.

`/proc` answers reliably about THIS process and unreliably about any other: `pmtui-codex` measured a
genuinely live tmux server reading as absent from a remover in a different pid namespace
(`pid:[4026532870]` against `pid:[4026531836]`), and a pid string that was never canonicalised
answered differently for `322` and `0322`.

So `/proc` may be read ONLY where a wrong answer costs nothing:

- `selfexec::running_a_replaced_binary` — about this process, and only ever adds a sentence.
- ~~the broker yield request's requester liveness~~ — WITHDRAWN the same day. I claimed a wrong
  answer there was free because the asker would retry, and `pmtui-codex` measured that the asker had
  already exited, so the handover simply stopped happening — and stopped existing at all on a host
  with no `/proc`. → "the asker waits, rather than the holder guessing who asked".

So the honest list is ONE entry long, and even the surviving one needed correcting for a different
reason → "a check whose true arm no test can reach is a check nobody has run".

Nothing that deletes, kills, prunes or publishes an outcome may read it. A pid is not an identity,
and an unseen pid is not a dead one. And "a wrong answer here is harmless" is a claim about the
whole SYSTEM, not about the read — twice today I made it about the read and was wrong both times.

---

## a refusal that hides its reason is a refusal nobody can act on

2026-12-31. `schedule_refusal` and `scheduler::fire` formatted a read failure with `{error}`. The
outermost context on those errors is `parse <path>`, so the line named the FILE and threw serde's
own sentence away.

**Measured on a live fleet.** Five consecutive scheduled firings failed, each writing a receipt that
said only: `the schedule list could not be read (parse .../registry.json.schedules.json)`. The file
was valid JSON and the installed `pmtui` parsed it correctly on demand, so the message actively
pointed AWAY from the cause: the reading process was a `pmtui broker --drain` started before the
binary was replaced, running pre-cron code against a schedules file the new dashboard had rewritten
in cron form. `{error:#}` would have printed that in the first receipt.

**Chosen.** `{error:#}` at all three read-failure sites, plus the hint from "a process that predates
its file should say so", which names exactly that cause. Pinned by
`an_unreadable_schedule_list_says_what_was_wrong_with_it`, whose fixture is valid JSON of the wrong
SHAPE — the case `{error}` cannot tell apart from a truncated write.

---

## a refusal that says stop a process must have tried asking it first

2026-12-31. `pmtui session --remove` refused a JOB row it could not take the spawn-broker lock for
with `Refusal::Terminal` — exit **1**, "retrying will not help" — and the sentence `Stop it, then
remove again`.

Both halves were wrong. `broker_loop.rs` checks `asked_to_hand_over()` BEFORE it looks at its own
debt, so a `--drain` broker hands the lease over on its next frame whatever it still owes: retrying
is exactly what helps. And the dashboard's `d` had been asking all along, through
`take_broker_role`; only this path refused without asking, because `ask_for_the_broker_lease` was a
method on `App` and the CLI has no dashboard.

**What the wording cost, measured on a live fleet.** The holder was a `pmtui broker --drain` whose
claimed receipt could never go final — its job's tmux server was gone — so it held the lease for
2h30m. The message sent a human to kill it. It was willing to hand over the whole time.

**Chosen.** A free `ask_for_the_broker_lease_at(registry)`, called from the refusal, and
`Refusal::Retryable` (exit **3**). Confirmed against the live fleet: attempt 1 exited 3 with the new
sentence, attempt 2 held the lease.

**AND THE REQUEST NOW CARRIES LIVENESS, not only age.** `pmtui-codex` started two fresh `--drain`
brokers after both requesters had exited and BOTH printed `broker stopped: HandedOver` with the
receipt still `Ready`: a 60-second age window let an ABANDONED marker move an unrelated later
broker. Once `session --remove` writes these too, a request outliving its short-lived CLI process is
the ordinary case rather than the rare one, so `asked_to_hand_over` also requires the requester to
still exist. That is a HINT and never evidence — a pid this process cannot see reads as gone, which
only means the marker is ignored and the asker retries.
→ "proc is a hint about this process, never evidence about another".

**Consequence.** A caller must read exit 3 as "run this again", which `docs/INTERFACES.md` already
defines. Do not turn this back into `Terminal` because one retry failed: the handover takes a frame.

---

## a process that predates its file should say so

2026-12-31. A role holder keeps its lease for a PROCESS LIFE. Replace the binary, change a file
schema, and the running process keeps parsing the new file with the old structs. Every scheduled
occurrence then fails and the fleet looks alive.

**Measured, on a live fleet, as five dead firings.** `pmtui broker --drain` started 16:59:59 and
held the spawn-broker lock. The binary was replaced at 19:09:59. The dashboard rewrote the schedules
file in cron form at 19:12:56. The occurrences at 19:15, 19:20, 19:25, 19:30 and 19:35 all failed
against a file the installed binary parsed correctly on demand. Nothing escalated.

**Chosen.** `selfexec::running_a_replaced_binary()` — `identity(/proc/self/exe)` against
`identity(current_exe())`. `/proc/self/exe` is a magic link the kernel resolves to the RUNNING image
even once that file is unlinked, so the two stats answer "what I am" and "what is there now" with no
baseline to capture and no clock. Verified against a really-replaced binary BEFORE the code was
written: `33:33669057` running against `33:33669062` on disk, with `readlink` reporting `(deleted)`.

**ON THE FAILURE PATH, NEVER ON A TIMER**, and DIAGNOSTIC ONLY. `scheduler::stale_code_hint()` is
appended where a read has already failed, which is rare. It decides no cleanup and ends no process,
which is the only reason reading `/proc` is acceptable at all — see "an address proves nothing about
a server, and /proc proves nothing about another namespace", where exactly this signal was measured
answering wrongly across a pid namespace.

**Alternatives rejected.** (1) Compare mtimes — `install.sh` renames a staged download into place, so
the inode is the honest signal and mtime invites a clock. (2) Stamp a schema version in the file — it
answers only for files pmtui owns, and the failure is about the PROCESS. (3) Make the holder exit
when it notices — it may be mid-phase, and `broker_loop`'s handover already covers a lease someone
else wants.

**Consequence.** `false` whenever either stat fails, so no healthy fleet is told to restart. The true
arm cannot be tested in-process: it needs the runner's own executable replaced. It rests on
`identity`, which `a_renamed_binary_is_a_different_file` pins, and
`an_intact_binary_is_not_reported_as_replaced` pins the arm that must never fire.

---

## a disabled task is a label, not faded text

2026-12-31, on a user's report that the scheduler's colours were "not good" when a task is turned
off.

**What was wrong.** The whole row took one `text_dim()` style, so the single row the person had
deliberately changed became the hardest text on the page to read, and `off` — dim text inside an
already-dim row — said "unimportant" when it means "this will never fire". The NEXT column also
computed and showed an occurrence for a rule that cannot fire.

**Chosen.** The state cell is its own span: `attention::state_off()`, a muted filled chip. The
task and folder keep the row's ordinary ink, and only the schedule columns dim, because they are the
part that no longer applies. NEXT shows an em dash.

**MEASURED, AND IT CHANGED THE DESIGN TWICE.** Hueing the ENABLED label looked like the symmetric
choice and is worse: across all 39 themes, `theme::live()` as text falls to 1.42:1 against the
backgrounds on `gruvbox-light`, where the ordinary ink holds 3.64:1 everywhere. No hue role survives
as text or as a chip on every theme — `muted` 1.44, `soft` 1.14, `accent` 1.77, `brand` 1.45 at
worst. So only the EXCEPTIONAL state is coloured, and the resting one keeps the row's ink.

I nearly rejected the chip on that same evidence, which would have been wrong: it measured 3.00:1 on
a SELECTED row and I read that against a 4.5 bar. The product's own shipped chips measure 1.14 to
1.80 by that metric, and `fill_soft`'s own comment cites 4.68 — so the figure that matters for a
REVERSED chip is the hue as a field against the glyphs showing through, which is 7.37:1 unselected
on `catppuccin-mocha`. The bar I was applying is not this codebase's.

`theme::fill` is REVERSED rather than `.bg()` precisely so a chip survives the list's
`highlight_style`, which is what a selected disabled row needs.

**Consequence.** A text-only assertion cannot see any of this. The tests read the buffer's CELLS —
and must index by cell, not by `str::find`, whose byte offset lands several columns past its glyph
on a line carrying box-drawing and em-dash characters. That mistake made the first version of the
assertion pass against anything.

---

## 2026-12-31 — six findings from one adversarial review, and two of my own rules reversed

`pmtui-codex` attacked the far-write model at `f2c50b2` with five scratch probes against a real
target CLI and registry. Six findings, every one reproduced here before anything was changed. Four
were in work landed the same day.

**1. A removal that captured no token removed a REPLACEMENT.** `lifecycle.rs` refused an
unidentifiable removal only when `row_carries_an_instance` said the row has a token NOW — read, for
a far row, from the board's SNAPSHOT. A cache saying "no token" is also what it says about a row
whose replacement it has not polled yet, so with a fresh tokenized `alpha` owning the address and
the captured token absent, the replacement was removed and `remaining=0`.
`remote_instance_id`'s own doc already stated the rule: `None` is a real answer and never a reason to
proceed unguarded. **Fixed REMOTE-ONLY.** A local row's check reads the registry, which is current,
so an unstamped local row still closes — refusing unconditionally broke 23 tests, including
`removing_a_row_that_carries_no_instance_still_works`, and they were right to fail.

**2. A removal retired a draft typed AFTER it was sent.** `RowKey` is an ADDRESS and a replacement
takes the same one, so clearing by key deleted prose a human typed for the row that arrived next.
The slot now carries the draft TEXT it was dispatched with, which is the rule the message composer
and the Scheduler form already use; a tag cannot help, because the slot's tag belongs to the removal
either way.

**3. One far session did NOT serialize.** `sending_messages` and `sending_writes` are separate maps,
so each gate saw half the traffic: a message and a fork were both accepted on one session and the
fork reached the host FIRST. That is the hazard
"an inline verb must not overtake a dispatched one" was written about, outliving the deletion of the
inline path — a map boundary is not a resource boundary. Each gate now consults the other map
through a helper that touches ONE map, because `Mutex` is not reentrant and a combined check called
from inside either gate would deadlock.

**4. REVERSED: "already paused is not a far write".** Shipped hours earlier, and wrong. The gate read
the view, which is a snapshot, so after a successful resume it still read `enabled: false` and `p`
refused a pause the human then could not perform at all. `session_ops::set_enabled` already answers
`Done::AlreadyThere`, a documented SUCCESS, so the far host is authoritative and never stale. One
round trip is the price of a correct answer. The test keeps the half that had value: asserting WHICH
verb crosses.

**5. An immediately refused answer lost the prose.** `submit_answer` closes the overlay before the
write goes out and the remote arm ignored the `Delegation`, so a gate refusal discarded what was
typed under a status line saying nothing was sent. It now reopens on the same stop WITH the text,
which the `NeedText` arm beside it already did for its own dead end.

**6. REVERSED: a create answering 255 returned the form.** Shipped hours earlier with the reasoning
that 255 is usually a host that is simply down, and losing a filled-in form to that is the common
cost. The other side was priced: real create committed, 255 answered, one more Enter made a THIRD
session. A retyped form costs minutes; a stray agent with a worktree costs more, and `create_core`
reserves a fresh id per call so nothing recognises it as a retry. 255 is not proof the write failed,
so it is handled as the post-spawn loss it may be.

**What this says about the method.** Both reversals were decisions I had WRITTEN DOWN with reasons,
and both were wrong in the same way: I priced the cost of refusing and not the cost of proceeding.
Mutation testing did not catch either, because the tests encoded the same assumption as the code.
An adversary running the product did.

---

## 2026-12-31 — already paused is not a far write

**Chosen.** `pause_session` answers a PAUSED REMOTE row before the remote arm:
`"<name> is already paused — Enter resumes it"`, and nothing crosses the network. Remote only — a
local paused row keeps going through `refuse_unstartable` first.

**Evidence.** `p` on a paused far row sent a second `--pause` over ssh. The stub's own argv proved
it: `'session' '--id' 'alpha' ... '--pause'` on a row whose listing said `enabled:false`. The
already-paused refusal reads the LOCAL REGISTRY (`reg.projects.iter().find`), and a remote row is
not in it, so the far row skipped the refusal entirely and was told "done over there" instead of
which key lifts the pause.

This is the one local-looking gate that belongs ABOVE the remote arm, against the usual rule in
`docs/DESIGN.md`. The reason the rule exists is that a gate reading the local registry would refuse
a remote row for not being there; this one reads the VIEW, which carries `enabled` for both kinds.

**Why remote only.** Gating on `!enabled` alone was tried and REVERTED: it preempted
`refuse_unstartable`, so an incomplete fork row and a staged spawn row lost their specific refusals
and were told "already paused" instead. Two tests failed and were right to. A far row has no local
entry, so there is nothing more specific to say about it.

**Found by settling a test's name.** `p_on_a_paused_remote_row_resumes_it_too` asserted only that
SOMETHING reached the host, which a `--resume` mutation survived — the doubt recorded on the
backlog. Asserting which verb crossed is what exposed the defect. The test is now
`p_on_a_paused_remote_row_is_refused_here_rather_than_paused_again` and asserts
`nothing_in_flight`, because a wording assertion about absence rots.

**Alternative rejected.** Making `p` resume a paused row on the dashboard, mirroring the Board
projection's arm. `pause_refuses_what_it_cannot_pause` pins the opposite deliberately: the
dashboard's `p` EXPLAINS rather than acts, "a key that looks broken" being the recurring complaint
this UI is written against. Changing it broke that test and
`a_started_spawn_row_is_not_staged`, which caught `p` starting a row that was deliberately not
started. The two projections differ by design, and this change does not touch that.

---

## 2026-12-31 — the last inline write leaves the render thread

**Chosen.** `--answer`/`--stop` dispatches, and the inline write path is DELETED:
`delegate_for_id`, `send_session_verb`, `session_write_in_flight` and `Delegation::Sent` are gone.
Every far write now goes out through `dispatch_session_verb` and comes back through the drain.

**Evidence.** The backlog called this one the hard conversion, because its far reply "is READ BACK".
That was wrong, and reading the code is what showed it: the remote arm of `submit_answer`
(`app/prompts.rs`) IGNORES the `Delegation` it gets. The overlay is already closed — `submit_answer`
sets the mode before the write goes out — and the answer is resolved LOCALLY against the options the
listing carried, because a remote row has no local registry entry or ledger to read. So nothing
local ever depended on the far reply, and the conversion is a one-line swap.

The inline twin also carried the same defect as the create did: `send_session_verb` ran
`run.map_err(|e| e.why)`, discarding `Unreached::after_spawn`, so an answer whose reply was lost
AFTER the far command ran was reported as "could not reach". The dispatched worker already splits
those three cases, so converting fixed it rather than porting it.

`session_write_in_flight` existed only to give the inline path the same gate the dispatching path
takes from `map.contains_key`. With no inline path it has no callers, and `Delegation::Sent` had no
producer — `remove_project`'s arm for it had been vestigial since the draft decision moved to the
drain.

**Alternative rejected.** Keeping `delegate_for_id` for a future caller. `AGENTS.md` says not to
retain branches for removed modes, and a second way to write to a far host is exactly what
"an inline verb must not overtake a dispatched one" was written about: the gate only works because
there is one door.

**Consequence.** Three test assertions that read `!status.starts_with(DELEGATED)` had gone VACUOUS,
because every verb now answers the host-named form, which does not start with the row-only one. Two
became `nothing_in_flight(&app)` — the durable fact, which no wording change can hollow out — and
the third asserts its own sentence by content, because the goal-save worker composes
`"alpha: goal saved on devbox"` rather than the shared receipt.

A probe worth recording: mutating the answer to read the SELECTION rather than the stop's row passes
every test, and that is correct rather than a gap. `answering_stop()` finds the stop ON the selected
view, so `found` is one atomic read of id, host, mode and stop; a drifted selection fails the stop
lookup instead. The residual case — a namesake holding a stop of the same id, which needs the same
epoch second — is named in the comment there and is not closed by this change.

---

## 2026-12-31 — a far create holds its form read-only, under a submission tag

**Chosen.** `n` on a remote host dispatches. The gate is
`WriteKey { ssh, registry, kind: "create", id: CREATE_SLOT }` — ONE create in flight per far
registry — and while it is out the open form is READ-ONLY, carrying the submission's tag. Only `Esc`
acts, and it dismisses. The drain acts on the form only while that tag is still the open one.

**Why a fixed id, not the host label.** The label is presentation and two configured hosts can share
one, which would split a single far registry's gate in two. There is nothing else to key on: the far
side mints the id, so at dispatch time the session has no name.

**Why read-only rather than editable.** A dispatched create cannot be recalled. An editable form
would need the answer matched against every submitted field — tier, engine, worker and decider
model, name, folder, cadence and task mode all ride in the `CreateSpec` — and comparing the goal
alone would miss the rest. Read-only needs no comparison, and it closes the second-`Enter` path that
would make a second session. The lock is checked at all FOUR ways text reaches a form: keys, paste,
the `$EDITOR` write-back, and a pointer. Any one left open defeats the other three.

**Why the tag.** `Esc` dismisses a read-only form while its create is still out, so the human can
open a second one. Both are `UiMode::Creating`, and only the tag tells them apart. Without it, A's
late success closed B, navigated away from it and armed `select_when_listed` for a row B was not
for. A dismissed or superseded answer now REPORTS and does nothing else.

**Evidence.** `pmtui-codex` specified the read-only rule, the fixed key and the tag on review of the
first design, which had the form staying editable and keyed on the label. Four mutations pin the
result: unlocking the keyboard route, dropping the paste guard, ignoring the tag in the drain, and
removing the duplicate gate each fail a named test. The first of those initially passed under
mutation — `far_form` left the cursor off the Directory row, so the keystroke under test landed
nowhere and the assertion compared an unchanged field with itself.

**Consequence.** The gate is one create in flight, NOT idempotency: it says nothing after an unknown
answer, or between two dashboards on one registry. `WriteSlot::pending_detail` exists because this
key's id is a constant, and the quit-time report would otherwise tell a human "create on
devbox.invalid". → "a create that may have happened is not a create that failed".

---

## 2026-12-31 — a create that may have happened is not a create that failed

**Chosen.** `submit_remote_create` runs through `fleet::run_delegated_write`, and its three answer
classes get three different endings. Nothing ran (`Unreached` without `after_spawn`): the form comes
back for another try. The link died (`Answer::ssh_itself_failed`, 255 or a signal): the form comes
back, but the words say the session may already exist. The command RAN and its answer was lost
(`after_spawn`): the form does NOT come back, and the human is told to read the far list.

**Evidence.** It used `run_delegated`, which is `run_delegated_write` with `.map_err(|e| e.why)` —
it throws `after_spawn` away. So a lost answer read as "could not reach {label}", which says nothing
happened, over a create that had already run. `fleet.rs` states the rule this breaks: "a dropped
link leaves the far write's fate unknown rather than undone", and names a write as what needs the
separation. A create is the least idempotent verb in the product: `create_core` reserves a FRESH ID
per call, and the wire carries no client-minted token (`RemoteHost::create_argv` sends the spec
alone), so a second attempt cannot be recognised as a retry of the first by anything.

A second case shared the fault: exit 0 whose stdout held no parsable document fell to
`no_document_reason`, which said "needs a pmtui update" AND handed the form back. Exit 0 is the
contract, so that far build created the session; the form invited a duplicate over it. It now closes
with "created the session, but did not say which", and selects nothing, because no id was read.

**Alternative rejected.** Keeping the form on every outcome, as every other remote refusal does. It
is right for the two cases where the far side provably did not write, and wrong for the one where it
provably started: there the next keypress is a second session. Found by `pmtui-codex` on review of
the dispatch design, before the dispatch was written.

**Consequence.** 255 keeps the form deliberately, because 255 is usually a host that is simply down
and losing a filled-in form to that is the common cost; only a PROVEN post-spawn loss takes it away.
A future create slot must preserve this split — the gate is one create in flight, not idempotency
after an unknown answer.

---

## 2026-12-31 — a pane's PATH is its shell's, not the server's

**Chosen.** Every acceptance fixture that writes a stub engine onto `PATH` also sets
`SHELL=/bin/sh` on the process that creates the tmux server — the two `tmux` wrappers in
`tests/integration/stubs.rs`, and the `scheduler_server`, `session_fork`, `session_restart` and
`job_scheduler` fixtures.

WHICH FIXTURES NEED IT is decided by WHERE the stub is prepended, not by whether a stub exists. A
fixture that passes `PATH` to a process which later LAUNCHES tmux (`.env("PATH", …)`) needs it: the
pane's shell rc runs afterwards and wins. A fixture whose pane COMMAND is the string
`PATH='<stub>':"$PATH" exec pmtui …` does not: that assignment is evaluated by the pane's own shell,
after its rc, so the stub is already in front. `create_form`, `direct_dispatch` and
`pmtui_fixture` are the second kind and were never affected. `pmd doctor` launches no pane at all. The suite then needs no special invocation. `AGENTS.md` records the trap beside the
decider's `PATH=` line, because the two look alike and the decider's answer does not work on this
one.

**Evidence.** `src/tmux/real.rs` documents that "a pane inherits the tmux SERVER's global
environment … which is exactly how the acceptance tests put a stub engine in front of a pane". The
server half is true and the conclusion is not. Probed directly on the devbox: with the stub
directory first on the launching process's `PATH`, `show-environment -g PATH` reported
`PATH=/tmp/pathprobe2/bin:/usr/bin:/bin` — the stub's — and a pane on that same server resolved
`/home/phahng/.toolbox/bin/claude`. Printing the pane's own `PATH` showed six directories prepended
ahead of the stub. `tmux -f /dev/null` changed nothing, which rules out `~/.tmux.conf` and its
`default-command "$SHELL --login"`.

The cause is zsh, not tmux: tmux runs a pane command through `$SHELL -c`, and zsh sources
`~/.zshenv` on EVERY invocation, non-interactive and non-login included. `/bin/sh` is bash-as-sh,
which with `BASH_ENV` unset sources nothing — so `SHELL=/bin/sh` leaves the pane's `PATH` exactly
the server's, and the stub wins.

**Cost of not knowing.** `a_due_task_runs_with_no_dashboard_because_pmd_starts_a_draining_broker`
ran a REAL Claude against the fixture's task "sweep the logs", which a careful agent answers
`NeedsHuman` — it does not say which logs, or whether "sweep" means delete, rotate or scan. The
assertion is `receipt.state == Done`, so the test failed after 60s with an opaque receipt dump, and
a DIFFERENT set of tests failed on each run because the verdict was a live model's. Two full local
runs and one wrong root cause (`~/.tmux.conf`) were spent before the pane's `PATH` was printed.

**Alternative rejected: documenting `SHELL=/bin/sh` as the invocation.** It was measured working —
the five `scheduler_server` tests went from a 60s failure to passing in 24s — but it cannot reach
`session_fork` or `session_restart`, whose fixtures call `.env_clear()` and so drop any outer
`SHELL`; tmux then falls back to the passwd shell. A gate whose correctness depends on remembering
an environment variable is also one that silently lies to whoever forgets. Setting it inside each
fixture fixed both of those in 1.26s with no variable at all.

**Also rejected: weakening the assertion.** Asserting the receipt's summary is the stub's `SUMMARY`
would have turned the failure into a clear message, but it would also have left the mandatory local
gate permanently red, and a gate that cannot pass stops being run.

**Consequence.** Any future acceptance test that shadows a binary by prepending to `PATH` is subject
to this. The stub is only in front of a pane when the pane's shell does not rewrite `PATH` — assert
on something the stub alone produces if that matters, rather than assuming the shadow took.

---

## 2026-12-31 — a dispatched removal retires its draft in the drain, not at the call

**Chosen.** `WriteSlot` carries `clear_draft_on_success: Option<RowKey>`, and the drain drops that
row's message draft only when the far host's own answer APPLIED. `remove_project` calls
`dispatch_removal`, which is the only caller that sets the field; every other slot sets `None`.

**Evidence.** `--remove` was the last verb still running its ssh on the render thread, so `d` froze
the dashboard for up to ssh's `ConnectTimeout` (8s). It could not simply move to `dispatch_for_id`,
because its caller BRANCHED ON THE ANSWER to decide whether the row's typed prose survived, and
`Delegation::Dispatched` is returned before the far host has answered anything. Two mutations prove
the placement: clearing on any answer (`if true &&`) and clearing at dispatch time both fail
`a_far_side_failure_keeps_the_draft_it_did_not_deliver`, which pins that exit 3 — a contended far
lease, with NOTHING written — keeps the draft.

**Alternative rejected.** A `clear_draft: bool` on `dispatch_for_id` itself. That makes every one of
its eight call sites assert something about drafts it has no business asserting, and the `RowKey`
still has to be carried, because `refresh` moves the selection between the dispatch and the answer.

**Also landed.** `fork_for_row` dispatched too. `--fork` had TWO entry points — `request_fork`
dispatched, `fork_for_row` did not — so the same verb froze the dashboard through the queued path
and not the immediate one. Both now share one gate per far session.

**Consequence.** `delegate_for_id` keeps exactly one caller: `--answer`/`--stop`, whose far reply is
read back. A later change that converts it must move that read, not just the call.
`a_queued_fork_never_follows_the_selection_onto_another_machine` asserts a NEGATIVE, so it drains
first — without that, a dispatched fork's "sending to…" status would satisfy it on the wrong
evidence. → `docs/review-backlog.md`.

---

## 2026-12-31 — a skill's examples are tested against the parser, not proof-read

**Chosen:** `src/skills/tests/schedule.rs` reads each cron example out of `pmtui-schedule`'s shipped
text and asserts what the text claims for it. A quoted sentence edited away fails by name.

**Evidence:** the skill SHIPPED WITH TWO FALSE CLAIMS and nothing caught them. It was written against
the parser as it stood, and taught that a `*` field "abstains and lets the other field decide" and
that a step "needs `*` or a range before it, so write `*/5` and not `5/10`". Within the same day,
"the cron date pair ANDs when either field is star-led" (2026-12-31) made the first wrong and the
Vixie step rule made the second wrong. Every gate stayed green: `plain_language.rs` checks SENTENCE
LENGTH, not truth, and nothing else reads the file at all.

THE EXISTING SKILL TESTS ALL CHECK SHAPE, NOT CLAIMS. `plain_language` counts words,
`option_voice` checks pronouns, `coordinator` checks that one skill does not restate another's
vocabulary. None of them could tell that a documented example had stopped being true, and a skill is
read by an agent that will act on it.

**Rejected: proof-reading the skill whenever the parser changes.** That is the discipline that
already failed — the prose was reviewed five times in the same day while two of its sentences were
false, because each review was about the code in front of it.

**Rejected: generating the examples from the parser.** The point of an example is that a human chose
it to teach something; a generated table teaches nothing and would drift in the other direction,
documenting whatever the code happens to do.

**Consequence:** the test couples the text to the behaviour in both directions. Changing the parser
fails it, and editing the sentence out fails it too, naming the test to change in the same commit.

## 2026-12-31 — a refused write leaves the file exactly as it found it

**Chosen:** `update_schedules`'s closure REPORTS whether it changed anything, and a `false` leaves
the file's bytes untouched. `Applied::Already` and `Applied::Refused` both answer `false`. A
`ScheduleEntry` whose rule is a plain daily time serializes `at_sod` ALONGSIDE `cron`.

**Evidence: this was a merge blocker, and `pmtui-codex` named it that.** `update_schedules`
serialized unconditionally after its closure, so a REFUSED `--edit` still rewrote the file in
whatever shape this build emits. Measured against the INSTALLED pre-cron v0.5.3 binary: a valid
`at_sod` file, one refused edit (exit 1, `changed:false`, the winner's text intact), and that CLI
then answered exit 1 "missing field at_sod" on its own registry — for a write it had just been told
did not happen. `Already` had the same shape: a retry rewrote the file it was reporting as unchanged.

**The second half is worse, because it needed no contention at all.** A new dashboard serializes its
normalized base for `--expect`, so every delegated edit and delete sent the new shape; the pre-cron
CLI refused that JSON with exit 2 on a task-only edit with NO competing write. Cross-version edit and
delete were simply impossible, not merely racy.

**`M H * * *` IS AN `at_sod`**, exactly and without loss, so an entry spelling a plain daily time now
carries both fields and neither build is lied to. A rule naming anything else has NO honest `at_sod`,
omits it, and an older build refuses that entry — which is the right outcome, because firing `*/15`
once a day at an invented hour is worse than refusing it. `Cron::daily_sod` is the inverse of
`scheduler::daily_at`, asserted over every minute of the day.

**Rejected: emitting `at_sod` for the first occurrence of any rule.** It would let an old build read
every entry and fire a quarter of them wrongly. A loud refusal beats a silent wrong hour.

**Rejected: comparing serialized bytes before and after the closure.** It reads as the general fix
and is not one: an unchanged entry still serializes differently from the legacy text it was read
from, so the write would still happen and the schema would still drift.

**Consequence:** every write path now states whether it changed anything, which also made two latent
no-op writes explicit — a second `y` on a delete that finds nothing, and `Space` re-asserting a value
the file already holds.

## 2026-12-31 — a clamp is a wrong answer, and a column width is not a cap

**Chosen:** `cron::instant` computes in `i128` and converts with `try_from`, so an unrepresentable
occurrence is `None`; both finders refuse an instant their zone cannot read exactly. The `NEXT`
column shows a bare `+` past nine days and is padded to exactly [`NEXT_COLS`].

**Evidence:** both found by `pmtui-codex`, who also confirmed the two things this review was asked to
break and could not — 41 paired `pmd --once` starts on one registry produced 41 requests, one per
pair, and holding the state write lock produced none; and a far row with no host zone renders
distinctly from an entry-local one (`? | 0 9 * * *` beside `02:00+1`).

**SATURATING WAS A WORSE FIX THAN THE PANIC IT REPLACED.** "the occurrence search is bounded by the
Gregorian cycle" (2026-12-31) made `instant` saturate to stop a debug overflow. A clamped value is
REPRESENTABLE AND WRONG: `last_at_or_before` then answered an instant 30,592 seconds in the FUTURE,
and `next_after` one 50,400 seconds in the past. Each breaks the contract its own name states, and a
caller has no way to tell. `None` is the only honest answer, and the test now asserts the CONTRACT
over ten extreme instants and five offsets rather than asserting that a clamp happened.

**A FORMAT WIDTH IS A MINIMUM, NOT A CAP.** `{next:<7}` with `FIXED_W` budgeting exactly seven let a
leap-day Sunday draw `00:00+1886` — three cells over — which displaced every later column and clipped
`/far/work` to `/far/wo` at 128 AND 80 columns under real tmux. The day count was also uninformative
at that size: a reader wants "a later day", not 1,886 of them. Nine is the last count that fits.

**Rejected: widening `NEXT`.** The column is budgeted against `FIXED_W`, and widening it to fit an
arbitrary count takes space from TASK and FOLDER on every row to serve the rarest one.

**Accepted, and untested by construction:** the `truncate` inside the column is unreachable, because
`row_next` already bounds what it returns. No test can distinguish it from a bare pad. It stays so a
later change to the marker cannot silently displace every column again, and the source says so.

**Accepted bound:** at 80 columns the `WHEN` column sheds, so a row whose zone is unknown shows `?`
and no rule. That is the same shedding ladder the folder follows, and the form shows the rule whole.

## 2026-12-31 — the occurrence search is bounded by the Gregorian cycle, not by a guess

**Chosen:** `SEARCH_DAYS` is 146,097 — one full Gregorian cycle — and `Cron::scan` skips an excluded
month WHOLE so that span stays affordable. `instant` and the walk saturate.

**Evidence:** the bound had been guessed twice and both guesses were wrong, because each was fitted
to the case that had just failed. Four years cleared nothing; eight years cleared a plain leap day;
`pmtui-codex` then found `0 0 29 feb */7` — leap-day Sundays — whose CONSECUTIVE occurrences
2004-02-29 and 2032-02-29 are 10,227 days apart, and `0 0 */31 jan mon` gapping 4,018 days. Verified
against an independent Python `datetime` oracle over 1900-2150: 212,120 exact-occurrence cases
already agreed, and 80 adjacent-pair cases failed at the horizon.

THE AND RULE IS WHY SUCH GAPS ARE ORDINARY. Before "the cron date pair ANDs when either field is
star-led" (2026-12-31) a restricted day-of-week widened a rule; now it narrows one, so two rare date
fields multiply instead of adding. No bound short of the cycle can be argued for, and the cycle can:
the calendar repeats exactly every 146,097 days, so an expression matching nothing in that span
matches nothing ever.

**The month skip is what makes it affordable, and it was measured.** Stepping day by day would test
146,097 dates per sweep per entry. Skipping to a month boundary when the month is excluded costs
about sixteen thousand for a one-month-in-twelve rule. Release timings for one `next_after`:
`0 9 * * *` **0.1us**, `0 0 29 feb */7` **3.6us**, `0 0 29 * */7` **1.1us**, and the never-matching
`0 0 30 2 *` **215.8us** — the last asked at most once per sweep, because `last_at_or_before`
answering `None` ends `due` before it asks for the next one.

**Rejected: a static "can this ever match?" check at parse time.** It would pay for itself only on a
rule like `0 0 30 2 *`, the DOM-and-month half is the only part provable without walking the
calendar anyway, and 216us once per sweep is already affordable. Ten lines for a case nobody writes.

**Rejected: fitting the bound to these two examples.** Eleven thousand days would pass this review
and fail the next one. The lesson of three attempts is that an arbitrary horizon is the defect, not
its size.

**Consequence:** both finders saturate rather than overflowing. At `i64::MIN`/`i64::MAX` they
panicked in debug, which no operational date reaches but a hand-edited clock does — and a supervisor
that panics on a file anyone can edit is a worse failure than a wrong answer.

## 2026-12-31 — the cron date pair ANDs when either field is star-led, and Display returns its own text

**Chosen:** `date_matches` reads `dom_star || dow_star` and ANDs the pair when either holds, ORing
only when both fields are restricted. That is Vixie cron's rule verbatim. `Cron` holds the text it
parsed and `Display` returns it; `PartialEq` is written by hand over the masks, so two spellings of
one rule stay equal.

**Evidence: `pmtui-codex` broke the FIX for "a scheduled occurrence is keyed by its instant"
(2026-12-31), twice over.** The first version compared a whole field to `*`, which made
`0 0 */1 * mon` restrict both date fields and OR a weekly rule into a daily one. Replacing that with
an ABSTAIN rule — a star-led field hands the decision to the other — was wrong in the opposite
direction: `0 0 */2 * *` then fired DAILY, because day-of-week was `*` and matched everything, so the
step was silently discarded. Measured against `cronnext`, which answers the next odd day of the
month. Only the AND is correct, and it is simpler than either attempt.

**Display could not be rebuilt from the masks, and never needed to be.** A mask has lost the step,
so `*/7` in day-of-week collapsed to the single value `0` and printed as `0` — which re-parses as a
RESTRICTED field and selects other days. A list whose first elements sit evenly, `*/31,4`, printed
as `*/3` and gained every third day it never named; the progression check validated the elements
present and not that the progression COVERED the field. Both found by `pmtui-codex`.

EVERY PRODUCTION CALLER FORMATS `ScheduleEntry::cron`, the stored string, and none ever called
`Display`. So the canonical form was a reconstruction with no consumer and two live bugs. Holding
the text makes the round trip exact by construction, and the expansion it used to assert is now
asserted by comparing two spellings for EQUALITY, which is the property that actually mattered.

**Rejected: storing the step per field to make the reconstruction right.** It is more state than the
text it would rebuild, and it would still be a second encoding of the same rule.

**Accepted bound, not fixed: a legacy day index has no zone.** Changing an entry's zone between the
last old-build sweep and the first new one can spend a different day and duplicate ONE firing.
`pmtui-codex` verified 691,204 unchanged-zone combinations pass and reproduced the duplicate across
a UTC-10 to UTC+14 move. A day index simply does not record the zone it was written in, and the
conservative bound is the over-stamp that lost two midnights — so the condition is documented on
`SchedulerState::fired_day` and in `docs/SPEC.md` instead.

## 2026-12-31 — a legacy day latch is resolved in the entry's zone, not at parse time

**Chosen:** `SchedulerState` keeps BOTH `fired_at` and the legacy `fired_day`, and converts neither
at parse time. `SchedulerState::spent_before(id, zone)` resolves a day index to the last instant of
that local day IN THE ENTRY'S ZONE, which the fire loop knows and serde does not. `spend` writes
both keys. The cron parser reads a field's FIRST CHARACTER for the OR rule, a bare number with a step
spans to the top of its field, the occurrence search runs 2,940 days, and an occurrence always fires
while the clock is inside the minute it names.

**Evidence: six defects, all found by `pmtui-codex` running code against the first version, and all
reproduced here before being fixed.** The branch was not reverted, because the shape was right and
each defect was local; this entry answers "a scheduled occurrence is keyed by its instant, not by its
day" (2026-12-31) on the points it got wrong.

1. **The serde migration was wrong in both directions, and could not be made right.** Over-stamping
   a day index to "the end of that day in the easternmost zone" lost TWO midnights for a
   `0 0 * * *` entry at UTC+14: days D+1 and D+2 both read as spent, because the +14h padding
   reached past the next local midnight. Under-stamping let a spent day fire again at a western
   offset the CLI accepts. Both follow from the same fact — A DAY INDEX ONLY MEANS SOMETHING IN A
   ZONE, and `SchedulerState` has no zone, because the zone is per-entry. So the conversion moved to
   where the zone is in hand. Reproduced exactly: `due` answered `Idle, Idle, Fire` across three
   consecutive local midnights.
2. **A stepped star restricted a date field.** `dom == "*"` made `*/1` restricted, so
   `0 0 */1 * mon` OR'd every day of the month with every Monday and fired DAILY. Checked against
   `cronnext`, which answers the next Monday. Vixie cron tests the field's first character; so does
   this now. `Display` had to follow, because expanding `*/2` to its list produced a different
   expression — and a full range must still NOT print as `*`, since `0-6` is restricted.
3. **`5/10 * * * *` was silently accepted as `5`.** The step was discarded, so a ten-minute rule
   became an hourly one with no refusal anywhere. THE SUBAGENT THAT WROTE THE PARSER REPORTED THIS
   FORM AS REJECTED WITH A MESSAGE, and no such rejection existed — a reminder that a delegated
   report is a claim, not a result.
4. **A four-year search bound could not cross a century.** 2100 is not a leap year, so `29 2` skips
   2,920 days from 2096 to 2104; `last_at_or_before` answered `None` for every instant between, and
   `due` read that as `Idle` for ever.
5. **The midpoint rule dropped a run inside its own minute.** `0,1 9 * * mon` fired at 09:00:30 and
   was `Missed` at 09:00:31, because the gap to 09:01 is 60 seconds. An expression names a MINUTE,
   so a sweep anywhere inside it is on time; the midpoint now applies only past that floor.
6. **A corrupt `fired_day` panicked pmd.** `i64::MAX * 86_400` overflowed in debug, on a file anyone
   can hand-edit. Saturating throughout.

**Rejected: reverting the branch.** The user's standing rule is to go back to the last good state
rather than stack a fix on a bad one. It does not apply here: the instant-keyed latch, the per-
occurrence request id and the NEXT/WHEN split were all confirmed correct by the same review, and six
local defects in new code are patches on a sound shape rather than a wrong one.

**Consequence:** `fired_day` is now written for ever, not as a migration but as a ROLLBACK
CONTRACT — a build downgraded to the day index reads that key and nothing else, so dropping it would
make every task re-fire once. It costs one integer per entry. `pmtui-codex` measured the duplicate
by running the old and new sweeps against one scratch registry and finding two request files.

## 2026-12-31 — a scheduled occurrence is keyed by its instant, not by its day

**Chosen:** a scheduled task carries a five-field `cron` expression, and pmd's latch records the
INSTANT of the occurrence it last spent (`SchedulerState.fired_at`) rather than the local day
(`fired_day`). `occurrence_id` hashes that instant. `--at HH:MM` survives as sugar that writes
`M H * * *`, so one field reaches disk and `schedule::when_to_cron` is the only door into it.

**Evidence:** the day index was not a representation cron could be added on top of. `fired_day`
can say "today is done"; it cannot say "09:00 is done and 09:20 is not". Worse, `occurrence_id`
hashed `(entry_id, day)`, and the broker's claim is keyed by that id — so on `*/10 * * * *` all six
of an hour's requests hash alike, the claim folds them into one child, and the entry fires ONCE A
DAY in silence. Wrong 143 times in 144, with no error anywhere. The mutation
`occurrence / 86_400` restores exactly that and is killed by
`a_sub_daily_rule_publishes_one_child_per_occurrence`.

A COMPARISON WITH `kirodotdev/KiroCrew` SETTLED TWO OF THE FOUR SUB-DECISIONS. Their main engine
keeps `last_run_ts` and no per-occurrence key, and stamps it at run END — their own comment concedes
the run "spans up to the job's own longest jitter wait plus its time limit". `fire.rs` spends the
occurrence BEFORE publishing, and that order is kept: a child that runs long must not make its own
next occurrence due. They also set no `day_or` anywhere, so their DOM/DOW behaviour is croniter's
default rather than a decision; `cron::date_matches` decides it explicitly, OR'ing only when BOTH
fields are restricted and treating a full `1-31` as restricted where `*` is not.

**The grace window needed a second bound, and the obvious one does not close it.** `GRACE_S` is one
hour, which is longer than the interval of every sub-hourly expression: a laptop waking at 09:59 with
`0 * * * *` finds the 09:00 occurrence 59 minutes old, inside the window, and fires it one minute
before 10:00 fires — two children a minute apart. Bounding the window by the interval
(`min(GRACE_S, next - occurrence)`) was tried first and FAILS this very case, because that interval
IS 3600s. The rule that closes it compares the two distances: catch up only while the missed
occurrence is nearer than the next one. Killed by
`catching_up_stops_at_the_midpoint_to_the_next_occurrence`.

**Rejected: `at_sod` and `cron` coexisting as two fields.** Two evaluators, two render branches and a
"which one wins" question for every later reader. A legacy `at_sod` IS a cron expression — `M H * * *`
names the identical rule — so the migration is lossless and happens at the serde edge, with no file
rewrite and no change to `--at`. An entry carrying NEITHER field gets the empty string, which fails
`cron_refusal` and refuses only itself, rather than defaulting to a midnight nobody chose.

**Rejected: a cron crate.** Every dependency in `Cargo.toml` is justified as already transitively
present, and the candidates pull `chrono` into a crate that deliberately has no date dependency and
hand-rolls `local_day_index`. The parser is 260 lines of pure arithmetic with `civil_from_days`
written out longhand, which is what `src/schedule.rs` exists to hold.

**Rejected: KiroCrew's `kind: "every" | "at" | "cron"` tagged union and its jitter.** The union is
three catch-up rules where one is needed; `*/n` covers the intervals a daily-task tool wants and a
one-shot is a task a person runs by hand. Jitter spreads load across many bots on one gateway, which
is why their UI shows "Waiting" where a next-run time belongs — pmtui fires at most 16 children
globally into a tmux server of its own, so there is no herd to spread, and the price would be
`src/schedule.rs`'s whole premise that pmd and the dashboard answer "when does this run?" identically.

**Consequence:** a late appointment now keeps its WHOLE window across midnight. The old code clamped
the grace to the end of the day and documented it as a feature; it was the day index being unable to
say "yesterday's occurrence is still owed". And `fire::keep_schedules` reports a missed occurrence
only when a latch already existed, because an entry with none has no history — without that, a fresh
pmd announced a missed window for every task it had just picked up.

## 2026-12-31 — a refused tier write must not leave the dial moved

**Chosen:** `set_tier` writes `config.json` AFTER `set_enabled`, not before. Only the Autopilot
direction has a half that can be refused ahead of it; turning the dial to Standard writes the config
and nothing else, so its ordering is unchanged.

**Evidence:** **MEASURED 2026-12-31** by `pmtui-codex` on a real scratch registry — pause `alpha`,
hold `registry.json.write.lock`, ask for autopilot. Exit 3, `busy`, `changed:false`, and
`config.json` already said autopilot while the row stayed `enabled:false`. `Daemon`'s sweep returns
on `!p.enabled` before it reads the tier, so a row in that state is driven by nothing and says so to
nobody. The new test fails on the old order at the "dial was NOT moved" assertion (verified by
restoring it).

**Rejected: making the pair atomic under the registry lease.** It is the larger option and it does
not actually remove the window: `WriteLease::update` consumes the lease and saves, so a config write
either precedes it (today's bug) or follows it (the same residue, in the other file). The ORDER is
what decides which partial state is reachable, and the lease would only add exclusion this call does
not need.

**Consequence:** the reachable failure is now `enabled:true` with the dial still Standard — a running
session its human drives, which is an ordinary visible state and is what asking again fixes. The old
order could only produce a row that looks driven and is not. The one-direction rule is untouched:
`lifted` still runs for Autopilot alone, so turning autopilot off never resumes a paused row.

---

## 2026-12-31 — a scheduled time names the zone it is a time in

**Chosen:** `ScheduleEntry.tz_offset_secs` — seconds east of UTC that `at_sod` is a wall-clock time
in. `keep_schedules` resolves each entry in ITS zone and computes the day-index latch per entry;
the dashboard stamps the zone the person TYPED in; `schedule --create/--edit --tz-offset` carries it
to the owning host; the listing publishes each host's own offset for an entry that carries none; and
the tab draws every row on the reader's clock, with `+1`/`-1` for a day shift and `?` for a zone it
cannot know. A `Time zone` Settings row chooses between the system clock and UTC.

**Rejected: persisting an instant,** which is what the owner first proposed and is the classic
recurring-event mistake. An instant pins a moment; "every day at 09:00" is a wall-clock rule. Store
the instant and add 86400 and the task slides by an hour across a DST transition, which is the one
thing a daily alarm must not do. The pair `(at_sod, offset)` converts to an instant ON DEMAND, which
is what both firing and drawing need, and nothing has to be rewritten twice a year.

**Rejected: an IANA zone name,** which I recommended and the owner declined after the trade was
stated. A name survives a DST transition; a fixed offset does not, and fires an hour out until the
entry is re-saved. Correct all year for UTC and for any zone with no transitions, which covers the
case that prompted this — a laptop driving a devbox kept on UTC. Resolving a name would also need a
tz database, and this project has no date dependency at all (`clock.rs` hand-rolls epoch maths and
shells out to `date +%z`). `shortcut:` in `ScheduleEntry` names when to upgrade.

**Rejected: two answers collapsed into one.** `None` on an entry still means the owning machine's
zone, so an existing schedules file fires at exactly the same moment as before — the upgrade is not a
retiming. And a bare time from a host that publishes no zone is MARKED rather than converted:
reading it as if this machine's zone were that one's is the error the whole field removes.

**Consequence:** the day index is computed PER ENTRY rather than once per sweep. A day index only
means something in a zone, and two entries seven hours apart can be on different calendar days at
one instant, so a sweep-wide `today` would stamp one entry's latch with another zone's day — either
skipping a firing or allowing a second. The edit comparison also had to move into the viewer's space
on both arms: `base.at_sod` is stored in the entry's zone while the form holds the viewer's, so
comparing raw numbers would rewrite an untouched time on every save and restamp its zone with it.
## 2026-12-31 — a guarded verb compares a row instance, not a row address

**Chosen:** an opaque `instance_id` on `ProjectEntry`, minted by the three writes that REGISTER a
row (ordinary create, fork, broker staging), carried unchanged by rename, restart and tier changes,
published on `SessionSummary`, captured when a confirmation or composer OPENS, and compared through
`--expect-instance` on `--remove` and `--message` before any kill, receipt, prune or keystroke.
Existing rows are stamped by `Registry::migrate_instance_ids`, which the dashboard runs on its own
registry before its first actionable frame.

**Evidence:** `docs/SPEC.md` ALREADY PROMISED this — "If a new session takes that id and folder
first, the removal MUST change nothing" — and the code did not keep it. `pmtui-codex` measured the
remote half on 2026-12-30 (with `alpha` recreated under a different root, `session --message`
reported `Changed` against the replacement, whose new pane was the only one live) and then the LOCAL
half at `814659a` with no ssh and no async dispatch at all: open the real delete confirmation, remove
and recreate at the same root and id, press `y`, and the replacement's driver recorded the
termination with its state directory gone. Production create, registry, state and remove code; only
tmux faked.

**Rejected: comparing the derivable fields,** which was my first plan and is not a matter of
thoroughness. `create(Standard) → remove → create(Standard)` in one folder yields two rows agreeing
on `(id, root, session, conversation_id)` EXACTLY: `tmux::session_name` is a pure function of
`(id, root)` (`src/tmux/session_names.rs`) and `create_core` sets `conversation_id: None`, so
refusing two `None`s would refuse every genuine fresh row. `--expect-root` was worth having for the
message case alone and is NOT an identity guarantee for a removal.

**Rejected: guarding only a DELEGATED verb.** I argued the window needed a far host and an ssh round
trip. The measurement above shows the window is `d` → `y` inside one process, so a local exemption
accepts a loss rather than describing its absence. This was the second time in one day I reasoned a
narrow scope was enough and was wrong; the general lesson is that arguing from where the asynchrony
is describes where one happened to look.

**Rejected: hiding the token in pmd-owned state.** It guards a STALE REQUEST, not a forger. Against
the same OS user nothing here resists anything, and moving it would make an ordinary Standard row
depend on an optional pmd. A human who deletes the field makes old confirmations fail CLOSED, which
is the safe direction. Specified by `pmtui-codex`, which corrected my classification.

**Consequence:** `Some` IS the request for the guard, so an unguarded CLI call keeps its old
behaviour, including falling through to reap the orphan pane of a row already gone. Nothing mints in
deserialize, in `--list`, or while evaluating the guard — a mint at guard time would hand the
confirmation the very token it is meant to compare against. The migration must be RERUNNABLE because
a writer that predates the field DROPS the field on save (measured by `pmtui-codex` against the
installed v0.5.0: `session --rename` exited 0 and dropped a seeded id), and a rerun mints a NEW token,
which correctly refuses a confirmation captured before it. `Refusal::Stale` exists as its own variant
for one reason: the `Err` arm cleared the human's message draft unconditionally, which is right for a
row that is genuinely gone and wrong for an identity refusal.

---

## 2026-12-31 — the installed name becomes the project name, in two releases

**Chosen:** `install.sh`'s `APP` is `pmtui`. The release publishes the SAME binaries under both
`pmtui_<ver>_<os>_<arch>.tar.gz` and the legacy `agent-manager_...`; `install_prebuilt` asks for both
names, newest first; `adopt_legacy_state` copies the version marker and manifest into the new state
directory; `app::updates::installer_in` answers either installer root by EXISTENCE, newest first;
and `PMTUI_BIN_DIR` / `PMTUI_LIBEXEC` / `PMTUI_NO_UPDATE` are read with the `AGENT_MANAGER_*` names
as fallback.

**Evidence:** the ordering is what makes it safe, and it is forced by `refresh_self`. A launcher
runs `bash $STATE/install.sh --update`, and that script replaces its own stored copy but
deliberately does NOT re-exec — the running shell keeps its inode, as its comment says. So the OLD
code does the fetch in the run that stores the new script, and the new script first acts one update
later. A release that published only the new asset name would therefore 404 for every installed copy
on the day it landed, and `download`'s failure is reported as "no prebuilt binary for this
platform", which is a true sentence about the wrong thing: those installs fall back to a source
build or simply stop. Both names published, and both asked for, makes the two directions work — an
old script reaches a new release, and a new script reaches an old tag. Tests fail without each half:
removing the asset fallback fails
`test_a_release_before_the_rename_is_found_under_the_old_asset_name` with rc 10 (verified by
deleting `$LEGACY_APP` from the loop).

**Rejected:** MOVING the legacy state and cache directories. A legacy launcher may be holding
`$LEGACY_CACHE_DIR/update.lock` and about to write `$LEGACY_STATE_DIR/install.sh` at that very
moment, so moving them is how a half-finished update becomes an install with no script. Copying two
small files cannot lose anything, and `--uninstall` removes both roots so "uninstalled" stays true.

**Rejected for now:** renaming the RUNTIME LOCK ROOT (`src/lease.rs`) and the ssh control directory
(`src/remote/host.rs`). The earlier note claimed the dashboard's single-instance lock lives there;
it does not — `pmtui_lock_path` and `daemon_lock_path` are both registry-relative. What lives there
is `pmd-owner`, and a build at a new path CANNOT see a lock held by a build at the old path, so the
move is itself the hazard it guards against: two pmds on one tmux server, each reaping the other's
rows. That move needs a release that takes both paths. Neither name is visible to a person, so the
visible rename shipped without them. → `docs/review-backlog.md`.

**Consequence:** the legacy asset name must keep being published until a release can state that no
pre-rename install remains, and `Cargo.toml`'s package name is still `agent-manager` — which is why
the source-checkout detector now matches `$REPO` in `Cargo.toml` rather than `$APP`, a test that
cannot drift with either name.

---

## 2026-12-31 — a far folder is completed by its host on EVERY surface that names a host

**Chosen:** `App::tend_far_dir_completion` resolves the form to tend through one
`far_completing_form` accessor covering both surfaces that hold a `CreateForm` with a Host row: the
create overlay in `UiMode::Creating` and the Scheduler form, which lives beside `UiMode::Schedule`
rather than inside it.

**Evidence:** reported from use — the Scheduler's Folder row offered no completion at all when the
task was aimed at a remote box, and completed normally for a local one. The cause is a pairing, not
a missing feature: `CreateForm::refresh_dir_completion` SUPPRESSES local completion the moment
`host` is `Some`, on the correct reasoning that this machine's disk cannot answer for another one,
and hands the answer to the far ask. The far ask then only ran for `UiMode::Creating`, so the
Scheduler form got neither half. A new test fails on the old code at the ghost assertion
(`the_schedule_form_on_a_far_host_offers_that_hosts_directories`) and passes on the new.

**Rejected:** tagging the outstanding ask with the surface that asked. `apply_far_completion`
already requires the host AND the text to match, and the two modes are exclusive, so a completion
that survives a surface switch is one computed for the identical host and identical text — the
right answer for whichever form now shows it.

**Consequence:** a THIRD surface that puts a host on a `CreateForm` must be added to
`far_completing_form`, or it silently offers no completion rather than a slower one.
`UiMode::ConfirmCreateDir` holds a form and is deliberately absent: it is a yes/no prompt with no
folder row to type in. → `docs/SPEC.md`, the Scheduler form's Folder rule.

---

## 2026-12-31 — the last two convertible verbs, and the fallback the dispatcher never had

**Chosen:** `--restart` and `--fork` dispatch through `dispatch_for_id`. Both callers only ask
`is_remote()`, so neither needed new plumbing — but the per-session gate matters more for these two
than for a reporting verb: a repeated `--restart` can stop the REPLACEMENT the first one started, and
a fork is not idempotent at all, because `fork_core` reserves a fresh id per call.

**Evidence, found by converting:** `dispatch_session_verb` called `run_delegated_write` DIRECTLY and
so had no `--start-pmd` compatibility retry. Every verb moved off the render thread before this had
silently lost it; nothing noticed because none of those four carries the flag. `--restart --start-pmd`
does, and its existing test — which asserts TWO invocations, the second without the flag — failed the
moment it dispatched. Both the dispatcher and the goal worker now go through
`run_verb_with_start_pmd_fallback`, and the skew suffix travels with the receipt as it does inline.

**A `Refused` arm in `restart_agent` was DEAD CODE, and a mutation proved it.** `Delegation::is_remote`
is true for a refusal — which is the whole reason it exists, so that a refused remote row cannot fall
through to the local path where `r` would find this registry's namesake and restart THAT. Removing the
arm changed nothing, so it is gone; the guarantee it was trying to express is pinned instead by
`a_refused_remote_restart_does_not_restart_a_local_namesake`, which asserts the local path was never
entered.

**Consequence:** ten of the eleven delegated call sites now dispatch. `remove` is the last, and it is
BLOCKED rather than pending — see `docs/review-backlog.md`: it may go off-thread only once the wire
carries the identity the human confirmed and the far side checks it before the kill.

## 2026-12-30 — a goal and the dial it arms are one operation

**Chosen:** `--goal` and the `--tier autopilot --start-pmd` it may arm run as TWO STAGES IN ONE
WORKER, under ONE session slot, through to the final answer. The destination — host, registry, id —
is captured once at dispatch, and the worker builds every argv from that. Shape specified by
`pmtui-codex` when I asked it for a view before writing.

**Alternative rejected:** two dispatches chained through the drain, which is what the converted
report-only verbs would suggest. The second write is allowed ONLY by the first's CONFIRMED success,
and two slots cannot express that: between them a poll can move the row, the per-session gate would
refuse the second as a duplicate of the first, and a chain dropped anywhere leaves AUTOPILOT ARMED
OVER AN UNWRITTEN GOAL — a far session nudging the old direction under a status that said otherwise,
which is the defect `--goal` was added to fix.

**An UNKNOWN goal does not arm the dial either.** ssh dying after dispatch leaves the goal possibly
written, and "possibly" is not confirmation. This needed saying twice because the two cases have
different wording and a mutation proved they need different TESTS: treating unknown as success
survived the refusal case alone.

**The goal's fate is reported even when the dial is not set.** The inline version had
`if tier == Sent { report }` with NO else, so a refused dial reported only its own refusal and the
human never learned the goal WAS written. Found by reading the code for this change, not by a test,
and fixed here rather than recorded — `tier_outcome` always names both halves.

**An empty goal writes nothing and is reported as KEPT, not saved.** `--goal` refuses empty text on
purpose, because over ssh an empty argument is far more likely a shell that expanded to nothing than a
human meaning "leave it alone". The old goal stands, so "saved" would be a small lie; the dial still
needs sending, which is the one case where stage two runs alone.

**A REFUSED DIAL IS NOT A DIAL THAT IS OFF.** The first wording said "autopilot is NOT on", which the
exit code cannot support: `session_ops` writes `config.json` BEFORE the resume that can fail, so a
contended lease answers exit 3 `changed:false` with the dial already on disk. `pmtui-codex` measured
it against a real scratch registry. Every refused or unknown dial now says "the autopilot change did
not complete … read the row", and the partial write itself is a row in `docs/review-backlog.md` —
reordering a file `Daemon` reads does not belong inside a dispatch change.

**AND A SUCCESSFUL DIAL CAN CARRY A WARNING.** `session_cli` appends "— but pmd could not be started
(…)" to the detail of a tier write that EXITED 0, so a receipt composed here that ignores the detail
drops the one fact that matters: the dial is set and nothing is driving the row. Also `pmtui-codex`,
by tracing the CLI.

**Consequence:** the `--start-pmd` compatibility retry is now ONE free function,
`run_verb_with_start_pmd_fallback`, shared by the inline path and this worker. It was about to be
copied, and a second copy of a compatibility rule is exactly how six wordings of "no document" came to
disagree — see "which failure it was has one definition, not six compromises" (2026-12-30). It fires
only on an affirmative `usage_error`, never on an unknown transport outcome, because a retry there
could repeat a verb that already applied.

## 2026-12-30 — an inline verb must not overtake a dispatched one

**Chosen:** the in-flight gate is per far SESSION — `(ssh, registry, id)` under `kind: "session"` —
and the INLINE path asks it too (`App::session_write_in_flight`). A converted verb keeps
`kind: "session"`; `kind` tells the DRAIN which tail to run and nothing more.

**Evidence:** `pmtui-codex` held a dispatched `--directive`, pressed `f`, and recorded the wire order
from the ssh argv log as `--fork` THEN `--directive`. `fork_core` reads the CURRENT directive and
gives it to the child, which keeps it permanently — so the child inherited the instruction the human
had just replaced. Before any verb dispatched, the keypress order WAS the wire order and nothing
could overtake anything, so the dispatch created this.

**Alternative rejected:** a gate per verb family. It is what `kind` in the key invites, and it reopens
exactly this: a dispatched `--directive` and an inline `--fork` would hold different keys and neither
would see the other. `pmtui-codex` named that trap explicitly when reporting the defect.

**Consequence:** the four verbs still inline — `remove`, `restart`, `fork`, and the goal-then-tier
pair — are now REFUSED while a dispatched verb is out for that row, rather than silently reordered.
That is a visible behaviour change and the right one: "already sending a change to X on Y. This one
was not sent" is a sentence a person can act on.

## 2026-12-30 — an immediate refusal keeps the field and the text in it

**Chosen:** `submit_remote_directive` answers whether the field MAY CLOSE, and `submit_rename` returns
on `Refused` without closing. The field and its text survive a refusal.

**Evidence:** `pmtui-codex` dispatched one write, reopened the directive editor, typed different text
and submitted. The second write was correctly refused — and the mode went to `Normal` with the typed
words gone and nothing on the wire. `prompts.rs` set `mode = UiMode::Normal` BEFORE delegating, which
was right while every verb was synchronous and became wrong the moment one could be refused
immediately by the in-flight gate.

**Consequence:** the same rule the Message composer learned in "a remote send is dispatched, and only
its own answer spends it" (2026-12-30), now stated for the fields: a refusal spends nothing. The
difference is that a send's refusal arrives through the drain and these arrive at once, which is why
this one is a return value and not a tagged answer.

## 2026-12-30 — one registry for every delegated write, and a fourth state for "not yet"

**Chosen:** the in-flight write registry moved from `ScheduleView` to `App::sending_writes`, keyed by
the `WriteKey::kind` the type already carried, and `drain_sent_schedules` became `drain_sent_writes`
with one per-kind tail. `Delegation` gained `Dispatched`. The verbs whose answer ONLY REPORTS —
`--rename`, `--cadence`, `--directive`, `--rescind-directive` — now go through `dispatch_for_id`.

**Evidence:** the 40.2s freeze measured for the Scheduler in "a delegated write runs off the render
thread, under a key" (2026-12-30) is reachable from ELEVEN call sites sharing `delegate_for_id`, not
the two this was scoped as. `WriteKey::kind`'s own doc already said the other verbs get a kind each as
they move — but the MAP holding them lived on `ScheduleView`, so the next family would have needed a
second map, a second drain, a second duplicate-gate and a second place to get "an answer reports
exactly once" wrong. The move landed as its own commit and changed no test.

**Alternative rejected:** reusing `Sent` for a dispatched verb. A caller that reads "sent" as "it
happened" would decorate a status, drop a row or chain a second write on a verb that has not run yet
— the same trap `Delivered::Dispatched` exists for. The compiler found the one exhaustive `match`
immediately: `remove`, which now spells out that a DISPATCHED removal must not clear the draft,
against the day it moves.

**The drain does NOT re-read the board for a session verb,** and a test caught the attempt. The
inline path says why and it is measured: "the row is LEFT ALONE until the next poll. Dropping the
reading to force a re-read was reverted: it made every row from that host vanish for seconds, which
reads as a session that ended." A session verb's change is on the FAR host, so a local read cannot
show it; the fleet poll is what does.

**The local receipt sentences are gone on purpose.** `--directive` and `--rescind-directive` composed
"directive set on devbox" HERE and then also printed the far host's own detail. Composing it here
after a dispatch would report a write that has not run; the far host words it anyway.

**The shutdown report covers BOTH registries.** `report_sends_at_exit` read only the message map, so
a `--rename` or `--directive` in flight at `q` reported nothing at all, answered or pending — the
second registry was simply missed when it was added. Found by `pmtui-codex`.

**And a parsed session answer names the host,** for the reason the `--message` success arm already
does: two hosts can each hold an `alpha` labelled the same way, `record_status` drops a repeat of the
newest line, and two identical details collapsed into one. The same miss, repeated one surface later.

**Consequence:** four of the eleven still run inline because their callers BRANCH on the answer —
`remove` drops a row and a draft, `restart` and `fork` act on a pane, and the goal-then-tier pair
chains a second write on the first's confirmed success (`app/prompts.rs`). Those need the answer in
hand, so each moves with its own sequencing decision. The contract they will depend on is pinned now
by `a_dispatched_verb_says_dispatched_and_refuses_a_second_one`, because none of the converted verbs
branch and so nothing else in the suite can tell `Dispatched` from `Sent` — a mutation proved exactly
that before the test existed.

## 2026-12-30 — an install invalidates a displaced backup, because only the installer knows

**Chosen:** `install.sh` deletes `<name>.release` for both binaries whenever it actually installs a
replacement pair — prebuilt or from source, explicit or automatic. A release refused before anything
is written leaves the backups alone, and so do `--check` and a no-op `--update --if-newer`.

**Evidence:** `scripts/link-release.sh --replace-installed` displaces the installed binaries so the
launchers run a working copy; the launchers also auto-update once a day straight into
`$LIBEXEC_DIR`. An update landing while a working copy is in place therefore leaves a backup of the
version BEFORE it, and `--restore-installed` puts that older pair back while `$STATE_DIR/version`
still names the newer tag. MEASURED on this devbox during the v0.5.0 install: the commands ran
0.4.12 while `install.sh --check` said `current=v0.5.0 latest=v0.5.0`. `pmtui-codex` then reproduced
it in a scratch install with real release binaries and a real daily launcher update, and found the
part that makes it dangerous — `--update --if-newer` answers "Already up to date" and leaves 0.4.12
running. Nothing on the machine can see the downgrade.

**Alternative rejected, by `pmtui-codex` refuting it:** comparing the live and backup versions and
refusing a restore that goes backwards. That was my first instinct and it is wrong, because the
ORDINARY restore goes backwards by design — from a newer working build to the older installed
release — so the check would refuse the intended case. Comparing bytes cannot help either: in that
test the working copy and the updated release were byte-identical 0.5.0 binaries, so nothing in the
files says which install owns them.

**Alternative rejected:** suppressing the auto-update timer while a working copy is in place. It
misses an EXPLICIT install, which is exactly the path that fixed this host.

**Consequence:** the two mechanisms still do not know about each other, which is the point — the
installer needs no knowledge of `link-release.sh`, only of its own write. What remains unfixed is
OVERLAP: neither an explicit install nor `--replace-installed`/`--restore-installed` takes the
launcher's `update.lock`, so a background update can interleave with either. `pmtui-codex` states it
did not exercise simultaneous writes. That is a row in `docs/review-backlog.md`, not a guess here.
## 2026-12-30 — an overlay never draws with the page's dim ink

**Chosen:** secondary text on an overlay is `attention::overlay_dim()`: the theme's body ink with
the `DIM` modifier, which the New session form already used. `text_dim()` stays for text on the page.

**Evidence:** a person on 0.5.0 opened the Scheduler's new-task form and saw no labels. `text_dim()`
is the theme's `text.dim` token, chosen against the page; an overlay sits on `bg.elevated`. Measured
over the 39 shipped themes, that pair is 1.0:1 in `tokyo-night-moon` (`#3b4261` on `#2d3f76`),
1.1 in `tokyo-night`, 1.2 in `nord`, 1.3 in `rose-pine` and `rose-pine-moon`, and at most 3.0 in 35
of them, before `DIM` lowers it further. Body ink on the same surface is 3.6:1 at worst.

**Alternative rejected:** `text.muted`, which is 1.5 in `tokyo-night` and 2.0 in `tokyo-night-moon`.
Also rejected: labels at full body ink, which reads as well but no longer separates a label from
its value.

**Consequence:** which quiet style to use depends on the background, so a new overlay takes
`overlay_dim()`. The same review rule covers `border.unfocused` as TEXT on an overlay (1.4:1 even in
the default theme), which hid the Answer overlay's scroll hint. The composer's placeholder takes the
overlay style on the page as well, because one buffer serves both. A test walks every overlay for
letters in either page ink.

---

## 2026-12-30 — the project is called pmtui, and the INSTALLED name is not

**Chosen:** every place a person reads the project's name says `pmtui` — the three document titles,
`AGENTS.md`, `docs/SPEC.md`'s opening prose, both shipped skills, the crate doc, `pmtui --help`'s
banner and the installer's own banner and uninstall text. `install.sh`'s `APP` stays
`agent-manager`, with a comment at the assignment saying why.

**Evidence:** the repository has been `hung-phan/pmtui` for some time — `install.sh` already reads
`REPO="hung-phan/pmtui"` — while 160 files still said `agent-manager`. Sorting them showed the name
is four different things, and only one of them is prose:

- PROSE: titles, descriptions, help text. Renamed.
- THE CRATE: `Cargo.toml`'s `name` plus 1350 `use agent_manager::` sites. Not renamed — the diff is
  1350 lines for no runtime effect, and the binaries a person types are already `pmd` and `pmtui`.
- THE RUNTIME PATHS: `$XDG_RUNTIME_DIR/agent-manager/` and `~/.cache/agent-manager/{locks,ssh}`
  (`src/lease.rs`, `src/remote/host.rs`). Not renamed.
- THE RELEASE ASSET: `${APP}_${ver}_${OS}_${ARCH}.tar.gz`. Not renamed.

**Alternative rejected:** renaming `APP` too, which is what a text replace would do. Two measured
reasons it is a one-way door. An installed copy SELF-UPDATES by fetching that exact asset name, so a
rename makes every already-installed version look for a file no release publishes — and they stop
updating with no error to show for it. And the dashboard's single-instance lock lives under those
directories, so a build on the new path cannot see the lock held by one still on the old path, which
is two dashboards on one `(registry, socket)` — the thing
[Ownership and writes](DESIGN.md#1-ownership-and-writes) exists to prevent. Doing it properly needs a
release that publishes BOTH asset names and reads BOTH path roots, then a later one that drops the
old; that is a row in `docs/review-backlog.md`, not an edit.

**Consequence:** `docs/decisions.md`, `docs/progress.md` and `docs/superpowers/specs/` were left
alone on purpose. Both journals are APPEND-ONLY — "the text of a landed entry is not edited to say
something different" — and the specs are dated write-ups of what was designed then. `README.md` and
`docs/DESIGN.md` also keep `agent-manager-*` where they name folders OLDER RELEASES ACTUALLY WROTE,
and `docs/GUIDE.md` keeps the real cache paths. Renaming any of those would make a true sentence
false.

## 2026-12-30 — a remote send is dispatched, and only its own answer spends it

**Chosen:** `s` on a remote row hands `session --message` to `spawn_write` and returns
`Delivered::Dispatched`. The composer stays open holding the prose, the draft stays, and nothing is
acked until that send's own answer arrives through `drain_sent_messages`, which runs on EVERY frame
including one that handled a key. The in-flight registry is keyed by `SendKey { ssh, registry, id }`
— the ssh TARGET, not the label a row shows. A second send to a key already in flight is REFUSED.

**Evidence:** the same 40.2s render-thread freeze measured for the Scheduler in "a delegated write
runs off the render thread, under a key" (2026-12-30) is reachable from `s`, which is worse placed:
the human is mid-sentence. `s` also carries something no other delegated verb does — prose a person
typed — so the composer could not simply be closed on dispatch.

**Alternative rejected:** queueing a second send FIFO. Two sends to one session are both wanted and
in order, so FIFO looks right. `pmtui-codex` named why it is not: if the first FAILS, delivering the
second is a choice this side cannot make for a human who has not seen that failure, and even after a
success the conversation, the pane or the intent may have moved. `session --message` is also not
idempotent — it TYPES A TURN into a live agent, so a duplicate is two turns, not one.

**Alternative rejected, then MEASURED WRONG AND REPLACED:** identifying the send by its row and its
bytes. `pmtui-codex` broke it by running it: dispatch "yes", `Esc`, reopen the same row, retype an
identical "yes" — the first answer closed the SECOND composer and applied the FIRST submission's
return route, sending the person to the board. Two hosts sharing a label while answering different
registries are likewise two legitimate sends under one `RowKey`, and that closed the new form too. So
the send carries a SUBMISSION TAG: `SendSlot::tag`, minted in `deliver_remote`, recorded by
`submit_send`, and CLEARED by `begin_send`. The captured return route went with it — when the tag
matches, the live composer's own route is by definition the right one.
`a_second_send_is_refused_and_an_answer_closes_only_its_own_composer` drives the break through the real
key path, and `an_answer_from_another_registry_does_not_close_this_composer` drives the second.

**Only a command that never STARTED sent nothing.** `run_delegated`'s `Err` was read as "could not
reach", but `fleet::run_keyed` answers `Err` for an oversize read, an IO error and a failed `wait` —
all with the far command ALREADY RUNNING. `pmtui-codex` built a stub that performed its side effect
and then answered 4 MiB + 1: the side effect was there and the dashboard said the send had failed.
`fleet::Unreached { why, after_spawn }` now separates them, and `run_delegated_write` is the write's
entry point; `run_delegated` and `run_bounded` map to `.why`, so no other caller changed. The match
order moved with it: exit 0, then `ssh_itself_failed` AHEAD of the far side's own words — 255 means
the exit code is not the far command's, so a document that parsed cannot be trusted to be the whole
answer — then the refusal arms.

**Every failure names the ROW, not only the host.** Two sessions losing the same link produced the
same host-only sentence, and `record_status` drops a repeat of the newest line, so one of the two
answers vanished from the log as well as the screen. Reported by `pmtui-codex`. The same class, found
here: `record_status` runs ONCE per frame, after the whole drain, so two answers in one frame recorded
only the last — both drains now record per answer.

**Quitting cancels nothing, so it says so.** `App::outstanding_sends_warning` names each destination
and the unknown fate, printed after the terminal is restored. Silence reads as "cancelled", which is
how a person sends their prose a second time.

**Both halves of the composer test are necessary, and each was measured.** The tag alone still lost
work: the composer STAYS OPEN after a dispatch, which is the point, so a person keeps typing into it —
`pmtui-codex` submitted "yes", added words to that same composer, and the first answer closed the form
and discarded words that had never been sent. So the live composer must match the tag AND still hold
the submitted text. The text alone was the earlier break. `words_added_after_a_dispatch_are_not_discarded_by_its_answer`
pins the first; `a_second_send_is_refused_and_an_answer_closes_only_its_own_composer` the second.

**Quitting reports the answered as well as the pending.** `q` breaks the loop BEFORE the frame's
drain, so a send that finished since the last one has its result sitting in the slot — a refusal,
possibly. Reporting only the pending ones dropped it with no screen and no log line, which
`pmtui-codex` measured; `report_sends_at_exit` snapshots both and LOGS the finished ones, because the
status pane is already gone.

**The row is identified only when its label cannot stand alone.** Chrome names the label and not the
id — that rule is why `shown_name` exists, and three tests assert the id is absent. But a far refusal
such as "attached there — type it in that pane" names no row at all, so two rows sharing a label
worded themselves identically and `record_status` dropped the second. `App::sentence_name` adds the id
ONLY when another row shows the same label.

**A LIMIT THIS CHANGE WIDENS AND DOES NOT CLOSE:** the wire carries a row's ID, never its
destination, so a row recreated under a different root between dispatch and execution receives the
message. `pmtui-codex` measured it — absent, the send refuses; recreated, the same command reports
`Changed` against the replacement. That is the wire contract and not the dispatch, and the window is
NOT newly longer — the synchronous version spent the same ssh round trip in flight. What grows is the
set of reachable interleavings: this dashboard can now navigate away and issue a conflicting lifecycle
action while a send is out. `docs/review-backlog.md` carries the row with the fix named: pass the
expected root and refuse a mismatch far-side, as `terminate_bound` already does for a destructive
step. An older far pmtui REFUSES an unknown flag (exit 2, `usage_error`) rather than ignoring it, so
the hazard there is a deliberate fallback, not a silent one.

**The limits kept, named rather than fixed:** a draft SAVED AGAIN with byte-identical text after its
send went out is cleared by that send's answer. That is UNSENT INTENT lost, not merely keystrokes —
`pmtui-codex` refused the softer wording, and it is right that an identical draft can be a second turn
a person meant to send. Only a generation counter on every draft could tell them apart, so the limit
is named in the code and waits for drafts to gain a version for some other reason. And the in-flight
guarantee is per CONFIGURED TARGET SPELLING, not per physical pane: two ssh aliases for one host are
two keys, so a send through each is two sends. Every lock path in this product is derived the same
way, so changing that is one decision about all of them and not this change's to make.

**Consequence:** every failure wording on this path must keep a word `render::chrome::status_is_failure`
matches ("failed" or "could not"). A status it does not match is drawn GREEN, and the synchronous
version could not hit that trap because its `Err` was formatted by `submit_send`. Three assertions now
pin it. And the two ssh failures stay distinct, as "which failure it was has one definition, not six
compromises" (2026-12-30) requires: ssh that could not START sent nothing and reads as a failure; ssh
that died AFTER dispatch may have delivered, so it says the fate is unknown and points at the far pane
rather than inviting a second copy of someone's prose.

**Consequence:** `Delivered` replaced an `Option<String>` whose `None` MEANT LOCAL. A dispatched send
answering `None` would have typed a human's prose into the LOCAL pane and reported it delivered. The
type makes that unrepresentable; `replies.rs` now matches `Locally` explicitly rather than `Ok(_)`,
because its ack claims delivery.

**Confirmed means the exit code, not a far document.** `pmtui-codex` asked which. Exit 0 with no
parseable detail is still DELIVERED, as it was before this change — `a_silent_but_successful_send_is_still_reported`
pins it — because the far pmtui's exit code IS its answer and an older far build need not produce a
document for its word to count. The document only supplies the wording.

## 2026-12-30 — which failure it was has one definition, not six compromises

**Chosen:** `remote::fleet::no_document_reason(code)` is the single answer to "a delegated reply
carried no document, why", with `Answer::no_document_reason` delegating to it. Six sites that said
BOTH readings now say the right one: `message_cli.rs` and `app/remote_ops.rs` at the send, create,
audit, steering and remote-message arms.

**Evidence:** #255 fixed this conflation on the Scheduler surface only. The same arm elsewhere read
"needs a pmtui update (Settings → Host updates), or could not be reached" — and `remote_ops.rs`
records exactly why that compromise existed: "ssh exits 255 with empty stdout for a host that is
down, unresolvable or refusing a key, which lands in this arm too — reporting that as 'needs a pmtui
update' sends a human to Settings for a network fault." Saying both was honest while nothing could
tell them apart. `Answer::ssh_itself_failed` made it answerable in #255, and five surfaces kept the
compromise.

**Alternative rejected:** fixing each site's sentence in place. Six formats of one fact is how they
drifted apart in the first place, and this change proved the point ON ITSELF — a first pass left the
method holding its own copy of the clause beside the new free function, because the search string did
not match and the edit silently did nothing. The mutation check found it: the test still passed with
the free function forced, since the create path was reading the duplicate. One definition, then the
mutation killed it.

**Consequence:** the only test on this wording covered the older-build half, at one of the six sites.
That is why the compromise survived #255. `a_create_whose_ssh_never_answered_says_so_rather_than_naming_an_update`
covers the other half and asserts the update advice is ABSENT, which is the part that wasted a human's
time.

## 2026-12-30 — a delegated write runs off the render thread, under a key

**Chosen:** the Scheduler tab's delegated writes DISPATCH and answer separately.
`App::dispatch_schedule` inserts a `WriteSlot` under a `WriteKey` of
`(ssh target, registry, kind, id)`, hands the ssh run to `App::spawn_write`, and returns a TAG.
`App::drain_sent_schedules` collects every answered slot once per frame, sets the status from the far
host's own words, asks that host to list again whichever way it answered, moves the cursor to the
spot recorded with the dispatch, and closes the form ONLY when its `sent` tag matches. The other five
delegated call sites in `remote_ops.rs` still run inline and are unchanged.

**Evidence:** a far host measured the cost of running them inline — with ssh stalled 40 s by a
wrapper, `Esc` took effect 40.2 s after `Enter`. A deadline is not the answer, which
`run_delegated_read`'s own doc already said and that host reached independently: a timeout does not
undo the far write, and calling one "could not reach" invites the duplicate. So the KEYS stop
waiting and the write runs to its own end.

**Alternative rejected:** a cosmetic in-flight marker. I claimed the surface's idempotency made the
gate unnecessary and `pmtui-codex` refuted it by call site — `session --message` types TWO turns on a
duplicate, session create and `--fork` each reserve a fresh id, and a repeated `--restart` can stop
the REPLACEMENT. The freeze was doing real work as a gate, so one operation per key is a correctness
device and not decoration. Also rejected: keying per HOST, because an unbounded stall on one row
would then block every write to every other row on that machine.

**Consequence:** a second submit for the same key is REFUSED, not queued, because the far lease orders
ARRIVALS and not keypresses — two writes from one read can commit the first intent and refuse the
second as stale, and an old enable can arrive after a new disable and turn a task back on. `Esc`
dismisses the form and never the write: nothing here can recall a change already on its way.

THE TWO WAYS SSH FAILS ARE NOT ONE FACT, and a first refactor collapsed them until a test caught it:
ssh that could not START sent nothing, so nothing landed; a link that DIED after dispatch may well
have landed, which is why `WriteDone::Unknown` carries its whole sentence rather than having one
composed for it.

**How it is tested without a thread:** `SpawnWrite` is the one seam between "this blocks on ssh" and
"this happens now". Production hands the job to a thread; a test runs it INLINE, so a dispatch and
its answer are one step, and a second test HOLDS the job to see what the dashboard does while a write
is still out. This repo has lost CI runs to timing-dependent locks three times; a seam is cheaper than
a fourth. `tests/schedule.rs`'s `press` now also runs the frame's collect step, which is what the
real loop does.

## 2026-12-30 — an editor setting may carry arguments, and is parsed without a shell

**Chosen:** `editor_argv_for` splits `$VISUAL`/`$EDITOR` with POSIX quoting (`shell-words`), appends
the temp path as ONE literal word, and refuses an unbalanced quote or an empty program with the form
intact. One `spawn_editor` replaces the three hand-offs that each built their own `Command`.

**Evidence:** `EDITOR="code --wait"` and `EDITOR="subl -w"` are ordinary settings and all five
hand-offs — brief, goal, directive, send and the scheduled task — were dead for them, because the
whole variable went to `Command::new` as a program name. Measured by `pmtui-codex` on the real
dashboard: `VISUAL="true --wait"` answered `could not launch editor "true --wait"`.

**Alternative rejected, and it does not even work:** `sh -c '"$EDITOR" "$1"'`. I proposed it as the
dependency-free option, on the strength of git's `GIT_EDITOR`. `pmtui-codex` RAN it with
`EDITOR="true --wait"` and got exit 127, `true --wait: command not found` — a quoted expansion is ONE
argv word, and shell syntax inside an expanded variable is not reparsed. Making it work means
UNQUOTING, which turns a value containing `;` into a command: a far wider contract than supporting
editor arguments, and not what git promises either.

Also rejected: splitting on whitespace, which breaks an unquoted path containing one; and a
metacharacter heuristic choosing between a shell and a direct spawn, which is two execution modes
where one will do.

**Consequence:** the parse prevents text being read as shell syntax. It does NOT protect against
whoever sets the environment choosing which executable runs, and is not meant to — `pmtui-codex`
found no path from `checkpoint.json`, the registry, `pmtui.json`, a remote message or a managed pane
into a running dashboard's `VISUAL`/`EDITOR` (`session.rs` reads its own process environment, and
`ManagedEnv::vars` sets only `PMTUI_*`), while noting that a parent shell, a terminal launch
environment or a wrapper of course chooses the environment for a NEW pmtui.

AN UNQUOTED PATH WITH SPACES IS KEPT WHOLE when it names a real file, because that worked before this
parse existed and a setting that works must keep working. A path that does not exist is still split,
so a typo stays the words the human typed rather than becoming one unlaunchable name. Checked only
when the split produced several words, so the ordinary case stats nothing.

## 2026-12-30 — a deleted task stays deleted, because an entry cannot be its own replay record

**Chosen:** `Schedules` gains `deleted: Vec<String>`, the ids a delete removed, bounded to the newest
`REMEMBERED_DELETIONS` (64) by `Schedules::remember_deletion`. `--create` refuses an id in that
record, naming it: "was created and then deleted; use a new --op-id to schedule it again".

**Evidence:** reproduced by `pmtui-codex` on a scratch registry while answering a different question.
`create(X)`, `delete(X)`, then a delayed identical `create(X)`: all three exit 0 with
`changed: true`, and the entry is BACK. `schedule_cli.rs` says "THE OPERATION ID IS THE RECORD", but
the record it reads is the ENTRY, and a delete removes it, so the duplicate takes the `None` arm. The
harm is not a stale message — a resurrected task FIRES on schedule, so a human gets a job they
deleted.

**Alternative rejected:** a timestamp per id with a retention sweep, on the `spawn::RETENTION_SECS`
precedent. The window this guards is the gap between a create being DISPATCHED and LANDING — seconds,
bounded by ssh — so a count is enough and needs neither a clock nor a second schema field. 64 would
need that many deletions inside one ssh round trip to evict a live id. Recorded as a `shortcut:` at
the constant with the condition for upgrading it.

Also rejected: letting the duplicate answer `Already`. The task is not there, so that is its own
lie; the refusal says what happened and what to do.

**Consequence:** reusing an `--op-id` as a NAME now fails after a delete. That friction is
deliberate and lands only on a CLI caller: the dashboard mints a fresh op-id when the form opens
(`app/schedule.rs`), so a human recreating a deleted task is never refused. A loud refusal beats a
task returning silently.

This is also the PREREQUISITE for moving delegated writes off the render thread. Today a single
dashboard cannot reach the bug, because the inline write freezes the UI between dispatch and landing;
two CLI callers or two hosts already can, and one dashboard would the moment writes go async.
→ `docs/review-backlog.md`, "A delegated write blocks the dashboard, and the freeze is LOAD-BEARING".

## 2026-12-30 — a confirmation states what this row's action does, and a write whose reply was lost is answered by its own outcome

**Chosen:** two messages that told a human something untrue about their own action.

1. The remove confirmation takes a `live` argument, read from the current frame by `RowKey`
   (`confirm_row_is_live`), and says "No agent is running, so nothing is stopped." when there is no
   agent. Both arms still name what is deleted.
2. `schedule --edit` builds the entry the caller MEANT to write from its own `--expect` plus its own
   overrides, and answers `Applied::Already` when that is already on disk — checked BEFORE the stale
   comparison.

**Evidence:** (1) `render/confirm.rs` drew "The agent is still live — this kills its tmux session."
for every `Confirmable::Remove`, with no liveness read anywhere, and its own doc comment said it was
"only shown for a still-live session". NO TEST ASSERTED EITHER LINE — the dialog's one warning was
unchecked — which is why it survived being wrong. This is the SAME defect the `driven` argument
already fixed in the restart arm, where the dialog promised "Stops pmd … restarts pmd" over an action
that does not touch pmd.

(2) measured by a far host cutting ssh on a real fleet: the edit had landed, and repeating it
answered "has changed since you read it; read it again and repeat the change" — true, safe, and
blaming another writer for the caller's own write. `--expect` is for catching a LOST UPDATE, and
"what I asked for is already there" is not one. Building `next` from the expectation rather than from
the on-disk entry is what makes the comparison mean that: applying the overrides to somebody else's
row would compare against an entry the caller never asked for.

**Alternative rejected:** giving `--delete` the same treatment. A retried delete finds the entry
ABSENT, and absence cannot tell this caller's landed delete from an id that never existed, so
answering `Already` would make a typo read as success. Edit has positive evidence — the row on disk
matches exactly what was asked for — and delete has only silence. This repo already holds that line
elsewhere: "silence is not death", and a failed read is never an answer about absence.

**Consequence:** a coincidence — another writer making exactly the change this caller wanted — now
answers `Already` too. That is correct rather than tolerated: nothing is clobbered, because nothing
is written. `a_stale_edit_is_refused_and_writes_nothing` still refuses, because its second caller
asks for a DIFFERENT result on top of a stale read, which is a real lost update.

## 2026-12-30 — a dropped ssh is not an old build, and a write it cut may well have landed

**Chosen:** `Answer::ssh_itself_failed` names the 255-or-signal reading once, and the Scheduler tab's
delegated write uses it to split the unparseable-answer arm. A dropped link now says "the connection
failed, so the change may or may not have landed — read the list again before trying once more". An
answer that really is unparseable keeps the update advice.

**Evidence:** measured by the far pmtui host on a real fleet, with a wrapper `ssh` that cut only
schedule writes. Every cut reported "devbox needs a pmtui update (Settings → Host updates), or could
not be reached". ssh reports its own failure as 255 with empty stdout, which `parse_schedule_result`
reads as no document — the same arm a pmtui too old to know `schedule` lands in. So a network fault
sent a human to Settings.

The second half is worse: the writes had LANDED. Over 8 creates with a real `kill -9` of the ssh
client and its master, 0.03–0.16 s in, the entry was already on the far host in 7 of the 8 checked
before retrying, and every retry still produced exactly one entry. `run_delegated_read`'s own doc
already names the hazard — "a timeout does not undo the far write, and 'could not reach' for a write
that happened invites a duplicate" — and this surface was doing precisely that in its status line.

**Alternative rejected:** telling the reader the retry is safe. It is, on every verb here — `--op-id`
for create, `--expect` for edit and delete, and enable/disable being absolute — but a retried EDIT
whose first attempt landed is refused with "has changed since you read it", which blames another
writer for the caller's own write. Promising safety would set that up. The text sends the reader to
the list instead, and the edit case is its own backlog row.

**Consequence:** the test that should have caught this,
`an_older_far_pmtui_and_an_unreachable_one_are_both_reported_and_neither_is_a_success`, asserted only
the older-build half while its doc comment claimed both. It now asserts both, and that the ssh case
never mentions an update. A fourth reader of an exit code on this path uses `ssh_itself_failed`
rather than writing `Some(255) | None` again.
## 2026-12-30 — a removal's fence is the registry write lease, not the broker lock

**Chosen:** `session_ops::remove` takes the registry write lease BEFORE the read it acts on, holds it
across the kill and every deletion, and hands it to `drop_row` instead of letting `drop_row` acquire
one. `retire` does the same. A lease that holds no lock refuses the removal as retryable
(`refuse_an_unlocked_deletion`), and a leased read that finds a job the pre-lease hint missed refuses
before any kill (`a_job_the_hint_missed`), because reaching for the broker lease at that point would
invert the lock order.

**Evidence:** the row "`remove` decides whether it needs the lease from its pre-lock snapshot" said
the fix was "re-read under the lease and refuse on disagreement". It cannot be: in the branch that
matters the lease is never taken. The `try_acquire` at `session_ops.rs` fires only when the
pre-lease snapshot ALREADY saw a job, and the dangerous transition is the reverse one.

I then proposed taking the BROKER lock before the read, and `pmtui-codex` refuted it with an
interleaving it reproduced on a scratch flock harness: broker B holds the broker lock, this
removal's probe fails, the read finds NO ROW — and a row that is gone legitimately falls through to
the kill — then B stages and launches a job at that id and root, and the kill lands on B's fresh
child. Winning the broker lock was never the dangerous case, so no broker lock could be the fence.
What staging and removal have in common is `Registry::update`, which is the registry write lease.

Codex also asked for `Registry::lease` to fail closed outright. IT MUST NOT, and that is measured:
"Every registry mutation takes a write lease" records proceeding unlocked on an unopenable lock as
the CHOSEN behaviour, with the rejected alternative named — "a dashboard that cannot pause a session
is worse than an unlocked write". So the refusal is the destructive caller's, through the new
`WriteLease::is_locked`, and every ordinary mutation keeps today's behaviour byte for byte.

**Alternative rejected:** taking the registry lease for the kill only, and letting `drop_row` take
its own for the deletions — two scopes with a gap between them is the bug this entry fixes, one
level down. Also rejected: re-staging the race in a unit test with threads. The guard it reaches is
a three-term rule, and a threaded re-stage would pin a timing window instead; codex reproduced the
race itself, and the rule is tested as a rule.

**Consequence:** a contended registry now refuses a removal WITH THE TERMINAL STILL ALIVE. The old
order killed the pane and only then hit the contended lease inside `drop_row`, so `d` reported
"nothing was changed" having already killed the agent —
`a_contended_lease_is_retryable_for_rename_and_remove_too` asserted that as a virtue ("a contended
registry cannot leave a pane nobody will ever reap") and now asserts the opposite. The refusal is
retryable, so the next attempt reaps it. The rule that a MISSING row still has its terminal reaped
rather than returning early is untouched: that kill simply happens under the lease now.
→ "the row we cleared is the row we kill".

Never reach for the broker lease while holding the registry lease. A broker mid-harvest holds the
broker lease and reaches for the registry, so the other order deadlocks.

## 2026-12-30 — a row's liveness is asked of the server the row names, and a claim covers only the machines that answered

**Chosen:** three fixes to what the scheduler tab and its CLI SAY, all from one laptop test pass on
`main` `3084109`.

1. `refresh` resolves a per-row driver through the new free `scheduled_job_socket`, so a scheduled
   job's liveness, attachment and activity are read from the server pmtui owns for jobs rather than
   from the agent server. `scheduled_job_server` now calls the same helper, so `d`, Enter and the
   refresh share ONE definition of the row class.
2. `pmtui schedule` appends `(no pmd runs here, so nothing fires it)` to `detail` when a committed
   write leaves ITS OWN task on and no pmd holds the lease — so the plain text carries the fact that
   `--json`'s `pmd_ready: false` already carried.
3. The scheduler tab's empty line counts only the machines that answered, while the pane TITLE keeps
   naming the whole fleet.

**Evidence:** a far host ran four scheduled-task items from a laptop and found all three.

- A job in `sleep 300` drew `offline` under a header reading `0 running · 1 idle` for ~37 seconds,
  while the `d` confirmation on the same frame said "The agent is still live". Read in code:
  `refresh.rs` asked `TmuxDriver::with_socket(&self.socket)` about every local row, and
  `scheduler::job_socket` is a different server, where `is_alive` exits non-zero and parses as a
  calm `Ok(false)`. `a_running_scheduled_job_reads_live_rather_than_offline` fails `ready` without
  the per-row driver.
- `--create` with no pmd printed `sched-np: scheduled daily at 23:59` and exited 0; the far host
  lost a test run to it. `render` prints `detail` alone without `--json`.
- With an unreachable host the tab read `no scheduled tasks on this machine and deadhost` one line
  above `deadhost could not be reached (unreachable) — its tasks are unknown`. The mutation check
  prints that exact frame.

**Alternative rejected:** making the note in (2) depend on `any_enabled` rather than on the task the
verb wrote — it appended "nothing fires it" to a DELETE, which reads as a failure of the removal.
`a_delete_that_matches_what_was_seen_removes_the_task` caught it. Also rejected: narrowing the pane
title in (3) to the answered machines, because a title says what the list COVERS and the sentence
below it is a CLAIM about what is there; the two are different statements and the hosts with no
answer already each have a note.

**Consequence:** the Remove confirmation's "The agent is still live" is STILL unconditional — it is
drawn from `Confirmable` and an id, with no view, so it says that about an offline row too. That is
pre-existing and not the scheduler's, and it is in `docs/review-backlog.md` rather than fixed here.
A fourth surface asking which server owns a row must call `scheduled_job_socket`, never re-derive
`scheduler::job_socket`: the row's `launch.socket` is attested with the attempt, and a row staged
before that field existed names the agent server.

## 2026-12-30 — a parentless job with no destination is kept, not retired

**Chosen:** in `finish_job_row`, a launch with no `spawned_by` whose destination directory yields
neither its receipt nor its request keeps its row, its log and its checkout, and says so. A row
whose NAMED parent genuinely left the session list still retires, which is unchanged.

**Why.** `find_requests_dir` names the scheduler's directory only on positive evidence, and the
harvest read that absence as "nobody is waiting". For a parent session that left, that is true. For
a scheduled task it is false: its human is waiting, and retiring deletes the only copies of what the
job did. The absence is never normal either — `SpawnBroker::retire` removes only the expired
REQUEST and keeps the receipt for good as its tombstone, so a missing receipt means the store
moved, was recreated, or is an empty mount.

**Evidence, and the two readings it took.** `pmtui-codex` reported the loss and I could not
reproduce it: four instrumented runs showed the replacement holding the receipt and nothing lost. It
then reproduced BOTH outcomes, twice each, and named the discriminator — `launch.outcome`.

- **`None`, before readiness finishes:** `SpawnJob.dir` is still live, so `record_outcome` rewrites
  the receipt at that pathname and a replaced store RECEIVES the answer. Nothing is lost. This is
  what I measured, correctly, about the wrong state.
- **`Ready`, after the Done phase leaves `spawn.jobs`:** the destination is re-derived from the row
  and the files alone, neither exists, and the attested clean row retires. The replacement holds
  nothing, the moved-aside receipt still reads `ready`, and the state directory and checkout are
  gone.

My own first test waited for the CHECKOUT, which arrives long before readiness finishes, so it
pinned the safe timing and reported the defect absent. Both timings are now tests, because a guard
with only the failing case recorded invites the next reader to widen it over the case that was
already safe.

**Alternative rejected:** a provenance field on the row, which the backlog proposed. It would have
meant a registry migration to distinguish "the store moved" from "the answer aged out" — a
distinction that does not exist, because the receipt is never removed. Also rejected: returning the
directory whenever it is readable, so the answer is always written. The same lookup is orphan
recovery's permission to adopt a parentless staged row, and an adopted `Pending` row goes through
`discard_unstarted`; `tests/spawn_broker.rs` protects that case expressly.

**Consequence:** a scheduled job whose store is missing waits instead of disappearing, and
restoring the store answers it and retires it normally. A stale `ready` in a store nobody restores
is the remaining cost, and it is a tombstone rather than a loss.

---

## 2026-12-30 — a drain yields the broker lease to a dashboard that wants it

**Chosen:** a dashboard that tries to broker and finds the lease held writes
`<registry>.spawn-broker.yield`. A `pmtui broker --drain` reads it once per refresh and exits,
releasing the lease. A broker WITHOUT `--drain` ignores it.

**Why.** Draining alone fixed only the idle case. The lease is taken on the first frame it is free
and HELD FOR THE PROCESS LIFE (`app/spawning.rs`), so a drain harvesting an hour-long scheduled job
blocks a dashboard opened meanwhile, and `d` on that job's row is refused for the length of the run
(`session_ops.rs` takes the same lock to remove a job). That is the half of the owner's request —
"so `d` keeps working" — that "the draining broker that exits when there is nothing left" did not
deliver.

**Why a new signal rather than the existing takeover.** `takeover.rs`'s request is keyed by
`(registry, socket)`, because it hands over the DASHBOARD singleton. Two dashboards on one registry
under different sockets each hold their own singleton and only one can be the broker, so a
socket-keyed request names the wrong thing. This one is keyed by the registry alone, like the lock
it is about. `pmtui-codex` named that mismatch from the source.

**Where it is read, and why only there.** After `refresh`, which is the pass that finishes the
harvest — so the lease is never dropped mid-harvest, nor between a claim and its launch. Those are
the two windows where letting go loses a run, and codex named both. A request that arrives mid-frame
is simply read on the next one.

**Who may ask.** A dashboard only, by its `dashboard_owner_nonce`. Two headless drains that each
asked the other to leave would take turns handing over and neither would do the work.

**Why staleness rather than a liveness probe.** A request carries a pid and a time, and is ignored
after 60 seconds. A dashboard that died mid-request would otherwise stop every later drain for ever.
Probing the pid is worse: a pid is not identity, which is the rule the cleanup attestation already
keeps elsewhere in this product.

**Alternative rejected:** having pmd skip the launch while a dashboard is brokering, to avoid a
drain that starts and exits `Contended` every backoff window during a long job. Testing that means
probing the broker lock, and a momentary hold would race a real broker's acquire; codex also noted
that `--remove` briefly holds the same lock without being a servicing broker, so the probe is
ambiguous in both directions. The cost of the churn is one short-lived process a minute, only while
a job runs with a dashboard open, and that is cheaper than a racy probe.

**Consequence:** a drain can now stop for three reasons, and they are distinct in its exit —
`Drained`, `Contended` and `HandedOver`. Outstanding work is left on disk, where the dashboard
taking over resumes it.

---

## 2026-12-30 — a headless broker drains, and absence has to be proven

**Chosen:** `pmtui broker --drain` runs the ordinary broker loop and stops once it owes the
registry nothing; pmd starts one whenever scheduled work is outstanding, at most once in 60s. Both
processes ask ONE question, `spawn::debt::outstanding_in`.

**Why a scheduled task did not run without a dashboard.** pmd published a request and nothing ever
claimed it: the broker is a running dashboard or a hand-started `pmtui broker`
(`docs/SPEC.md`). The owner asked for the shape — "the draining broker that exits when there is
nothing left, so `d` keeps working".

**Why one shared definition of "finished".** The first brief for the pmd half said to start a drain
whenever the scheduler's request directory holds a request. The subagent that built it refused that
test from `spawn::RETENTION_SECS`: A REQUEST FILE OUTLIVES ITS ANSWER BY SEVEN DAYS, so a daily
task would leave pmd starting a drain every backoff window for a week after each run, and each one
would take the broker lease for as long as it took to decide it had nothing to do. The condition is
now the same durable debt the drain stops on, in one library module, because a second
implementation in pmd would be a second definition of done.

That test distinguishes three things a simpler one conflates. `Ready` is not an ending for a JOB —
the receipt goes final when the child came up, and the run is what happens next — but it IS the
whole of what a broker owed a CHAT child. `NeedsAttention` is outstanding for nobody: that launch
asked for a person, and a broker that waits for one never releases the lease, which is the failure
draining exists to avoid. And an unreadable session list or an unlistable requests directory is
DEBT, not emptiness: `App::refresh` loads the registry with `unwrap_or_default`, so read that way a
broker with ten running jobs looks finished.

**Why contention is an exit and not a wait.** A drain that cannot take the lease advances nothing,
so waiting only holds a second idle program open. `pmtui-codex` named the interleaving this leaves:
broker A scans empty, pmd publishes, drain B sees A's lock and exits, A exits, and the request is
stranded. pmd re-asking from durable state on every pass is what closes it — the launch is a
reconciliation, not a reaction to a publish, so it also recovers a crash between publishing and
launching.

**Alternative rejected:** `--once`. Already rejected under "the spawn broker gets a second host,
not a port" (2026-12-29) and still wrong for the same reason — a claim precedes every side effect,
so a one-turn broker can claim and exit before it launches. The debt is therefore only read after a
`refresh`, the pass that discovers requests, harvests children and answers orphan receipts.

**Consequence, and what this does NOT do.** `d` still waits while a scheduled job RUNS: the lease
is held for a process life (`app/spawning.rs`), so a drain harvesting an hour-long job blocks a
dashboard opened meanwhile. Draining frees the idle case only. `pmtui-codex` measured that a
cooperative hand-over needs a REGISTRY-scoped signal, because `takeover.rs`'s is socket-scoped, and
that it must never drop the lease inside a harvest or between a claim and its launch. That is a
separate change with its own evidence to gather, and it has a `docs/review-backlog.md` row.

---

## 2026-12-30 — composing a scheduled task must not rewrite the task

**Chosen:** an editor save of the Task field runs `advise::flatten_to_one_line`, which joins lines
and swaps control bytes but leaves an ordinary run of spaces alone; a buffer that cleans to nothing
is an EMPTY SAVE that keeps the draft; and a task over `scheduler::MAX_TASK_BYTES` (4 KiB) is
refused by every writer — the form's Enter, the editor save, and `pmtui schedule --task`.

**Evidence:** `pmtui-codex` reviewed `6b19287` on the real dashboard and measured three save
defects, each on hardware rather than against a fixture.

1. A task reading `check "a  b"`, `VISUAL=/bin/true`, `^E` then Enter, came back as
   `check "a b"` — the editor changed not one byte. The handler ran
   `advise::sanitize_control_bytes`, whose `split_whitespace().join(" ")` is right for pane text
   and wrong for a buffer a human saved. A no-op must be a no-op.
2. 70,000 ASCII bytes saved happily. On an equivalent due entry real pmd SPENT the occurrence and
   the broker then answered `failed`/`invalid_request` with "the file is larger than 65536 bytes"
   (`src/spawn/files.rs`, `MAX_REQUEST_BYTES`). The day was gone and the refusal reached nobody
   who could fix it. The gate belongs at the save, where a human is reading.
3. A file holding only byte `0x05` reported "task updated" and emptied the draft; the next Enter
   refused with "describe the task". The disk entry survived, the typed text did not. The paste
   path at `keys.rs` had always ignored a cleaned-empty result; the editor path had not.

A fourth, found while fixing: with the form already closed the handler still said "task updated",
and a test at `tests/schedule.rs` had written that down as expected. Nothing took the text.

**Alternative rejected:** bounding the task only in `spawn`, where `MAX_REQUEST_BYTES` already
refuses. That is the gate that MEASURED wrong — it fires after pmd's latch, so the cost is a
skipped day rather than a message. 4 KiB matches `advise`'s `MAX_GOAL_BYTES`, because a task is the
same kind of prose: it becomes the job's prompt.

**Consequence:** `sanitize_control_bytes` and `flatten_to_one_line` sit next to each other in
`src/advise/pane_text.rs` so the difference stays visible; pane text keeps the collapsing one. A
new writer of `ScheduleEntry.task` must call `scheduler::task_refusal`.

**Also measured, and left alone.** `^X^E` works on real hardware. `keys.rs` tests
`contains(CONTROL)`, so Ctrl+Alt+E and Ctrl+Shift+E open the editor too, and `Alt+E` alone is
swallowed — harmless, and narrowing it would cost a modifier mask for no reported trouble. An
editor command WITH ARGUMENTS (`EDITOR="code --wait"`) is still unsupported in all five handoffs:
`Command::new(editor).arg(tmp)` passes the whole string as the program name. That is pre-existing
and wants a decision about shell splitting, so it is a backlog row and not part of this change. A
nonblank but unlaunchable `$VISUAL` deliberately does NOT fall back to `vi`: the refusal names what
the human chose.

---

## 2026-12-29 — scheduled jobs get their own tmux server, kept answering

**Chosen:** a scheduled job launches on `scheduler::job_socket(registry)`, a server named
`pm-sched-<16 hex>` from the registry path, which pmtui creates with `exit-empty off` so it OUTLIVES
its last job. The now-empty server still answers `observe_server` with its identity and
`present: false`, which is `Attested::ThisLaunchIsGone`, so the row retires through the existing path
with the cleanup guard untouched.

**Evidence:** the row of a finished scheduled job never left on a machine with nothing else on the
agent server. See "a proven process exit does NOT authorise cleanup, and the done signal is not
evidence" (2026-12-29) for the measurement and for why weakening the guard was refused. This makes
the attestation ANSWERABLE instead: `tests/integration/driver.rs` already proved an empty live server
answers with its identity and `present: false`.

`start-server` and `set-option -s exit-empty off` go in ONE command sequence, because a default
server started with no sessions exits again at once — measured by hand on tmux 3.6a before the code
was written. It runs in `launch_child` BEFORE the launch is committed and long before the pane
exists, so the option is in force before the job can exit.

**Alternative rejected:** `exit-empty off` on the shared AGENT server, which is the one-line version
and fixes every lone job. It is a SERVER-WIDE option on a server a human attaches to by hand, so it
would silently stop that server exiting with its last session. Also rejected: an inert keeper session
or a fleet row, which the empty-server answer makes unnecessary.

**Consequence:** THE JOBS SERVER LINGERS FOR EVER once created — one idle tmux process per registry.
Nothing kills it, deliberately: killing it could race a job that outlives the dashboard. A row's
server is read from its OWN `launch.socket` and never re-derived, so a row created by an older build
still answers on the agent socket and nothing changes for it. `d`, Enter and the kill all resolve the
row's own server; without that, Enter on a RUNNING scheduled job read the live pane as absent and
would have started a SECOND interactive agent in the job's own checkout — found by the agent that
built this, not by a test. The negative control is what pins the guard: widening `may_prune` to
accept `NobodyAnswered` makes
`a_finished_job_whose_server_cannot_be_reached_keeps_its_row_log_and_checkout` fail at once, with the
row retired while a client is still attached.

---

## 2026-12-29 — a proven process exit does NOT authorise cleanup, and the done signal is not evidence

**Chosen:** the attestation guard on cleanup STAYS. A job's own completion signal does not authorise
retiring its row, pruning its checkout or purging its state. Only `Attested::ThisLaunchIsGone` does.

**Evidence:** a scheduled job's row never leaves on a machine with nothing else on the agent server.
Measured on a second machine at `d96af24`: two jobs at the same moment, same task, separate
registries and private sockets, one variable. Alone, `done` at 09:34:18 and the row survived 240
seconds of one-second polling; with one extra `sleep 900` session on that server, the row retired
inside the same poll. A spawned child has its PARENT'S terminal on that server, so the server
outlives it and answers. A scheduled task has no parent.

I proposed narrowing the guard: let a proven process exit authorise RETIREMENT while attestation
stays required to KILL. `pmtui-codex` refuted all three of its premises from the source.

- **"`job.done` proves the process exited, so no pane can be live."** The exact coexistence was
  already measured: a genuine foreground exit 0, a clean checkout, `remain-on-exit`, a SECOND CLIENT
  STILL ATTACHED, and the original socket moved and silent. The relocated server still reported that
  client. No forged byte and no live engine were needed. → "a socket path is an address, not a
  server process"; `docs/SPEC.md` already forbids retirement while a human is attached.
- **"Nothing can write to the checkout after the signal."** `wrapper_script`'s last act is the
  atomic `mv` after the foreground command, with no later git or hook step — but it does NOT wait
  for detached helpers that have closed the pipeline fds, and clean AT INSPECTION says nothing about
  a future write. A pane that is only being READ is protected too.
- **"The signal is trustworthy."** The file is job-WRITABLE and not writer-authenticated, so a
  syntactically valid `0` can predate the command's exit, and `job_wrapper_finished` accepts
  `Pending` and `Corrupt` as well as `Code`. The bound already accepted for that proof is a
  premature OUTCOME only, which is reversible; `retire` really prunes and purges.

**Alternative rejected:** widening `may_prune`, and the narrow "retirement only" rule above. Both
rest on the done signal being evidence of a quiet machine. It is evidence of one process's exit,
which is a different claim.

**Consequence:** the scheduler must make the attestation ANSWERABLE rather than weaken it. The
first branch to test is a scheduler-owned tmux server kept observable with `exit-empty off` before
the last job can exit: `tests/integration/driver.rs` already proves an empty LIVE server answers with
its identity and `present: false`, which is `ThisLaunchIsGone`. That is a SERVER-WIDE option, so its
ownership and lifetime must be scoped explicitly and a shared human server must not be changed
silently. Failing that scope, attest that the original server PROCESS ended; a socket error alone
cannot say so. Any fix here is re-measured by the alone/keeper pair PLUS an attached moved-socket
negative control, which must retain the row, the log, the checkout and the client.

---

## 2026-12-30 — the scheduled task is composed in `$EDITOR`, by the create form's own key

**Chosen:** the Scheduler form's TASK row takes `^E` to compose the task in `$VISUAL`/`$EDITOR`,
falling back to `vi`. `^X^E` works too, so the readline chord the owner asked for does what they
expect. Folder and Time have no editor.

**Evidence:** the owner asked for `^X^E`. The chord already existed in `composer.rs` for the `s`
composer and the goal field, but the Scheduler form wraps `CreateForm`, which has no chord handling,
so it never arrived.

`^X^E` is NOT a prefix state machine here, and the reason the composer has one does not apply. In a
`TextArea`, bare `^E` is readline's end-of-line, so the editor needed a prefix to reach it. A
one-line `Field` has no readline map, so bare `^E` is free — and `handle_create_key` has bound bare
`^E` on this same `CreateForm` since it shipped, so a prefix here would make one struct answer to two
chords. `^X` is already swallowed by the form's CONTROL guard, so `^X^E` arrives as `^E` and works;
verified under real tmux. **The risk, recorded rather than designed around: if anything ever binds
`^X` in this form, `^X^E` breaks.**

**Alternative rejected:** putting the chord in `CreateForm` itself, which is shared with the `n`
create flow and would have changed that surface too. Also rejected: a keybar chip, which
`Scope::ScheduleForm` would draw on every row including the two that have no editor. The per-field
hint names the key on the Task row only, because `^E` elsewhere can only do nothing.

**Consequence:** the form is NOT closed before the handoff, unlike `escalate_send`. That is what keeps
the attested `Owner` and a create's `--op-id` alive across the editor, so a far task still submits
with `--expect` and the same operation id. → "a scheduled task's host is its registry, not a field on
the task" (2026-12-29). A multi-line save is flattened through `advise::sanitize_control_bytes`, the
same cleaner a paste into this form already runs, because Task is one line in the list and one
`--task` word on the wire — and the status says when it joined, because silently eating a human's
paragraph breaks is how an editor handoff earns distrust. A non-zero exit or an empty save keeps what
was typed.

**AND IT FOUND A BUG IN EVERY OTHER HANDOFF.** `editor_command_from` was `visual.or(editor)`, so a
shell exporting `VISUAL=` handed it `Some("")`, which beat `$EDITOR` and beat the `vi` fallback.
Brief, goal, directive and send all died with `could not launch editor ""`. It was hit LIVE under
real tmux while adding the fifth handoff, and no test covered the empty case — the three that existed
covered both-set, editor-only and neither. An empty variable is not a choice of editor.

---

## 2026-12-29 — the Scheduler tab names the machines it covers, and the list was the liar

**Chosen:** tab `3` lists this machine AND every configured host. Its title names the scope outright
(`SCHEDULER · daily · this machine and devbox`, then `and N hosts`), and every row carries its owner
in a HOST column (`here` / `@devbox`). A row's address is
`Owner { ssh: Option<String>, registry: String, id: String }`; every remote write is delegated to
that host's own `pmtui schedule`.

**Evidence:** the far machine's report named the defect sharply — its tab 1 showed
`@devbox (11) · 1 need you` with this host's rows while tab 3 showed `no scheduled tasks`, and the
header above that list still showed `1 need you` and `10 idle` fetched from this host over ssh.

I READ THAT BACKWARDS and briefed it backwards. The header was never lying: `counts()` in
`render/status.rs` already walks all of `app.projects`, remote rows included, so its tallies were
fleet-wide from the start. The LIST was the single-machine half. Making the list fleet-wide removes
the mismatch, and `render/status.rs` needed no change at all. What remains is only that the header
counts SESSIONS while the list counts TASKS — the same scope under different nouns — which is why
the title states the scope instead of a count being adjusted.

**Alternative rejected:** naming the scope only in the empty state. The mismatch is worst when the
list is FULL, because that is when a reader takes a populated pane for the whole fleet.

**Consequence — what the owner key buys, and each reason is a real case:**

- **The ssh TARGET, not the label.** Two configured hosts may share a label; keying on the target
  keeps them distinct rows that each delegate to the right box, instead of one refusal.
- **The registry is IN the key**, because every delegated write passes it as `--registry`. A host
  repointed between the read and the write then writes NOWHERE rather than somewhere else.
- **Reconcile by reading.** Every delegated write re-lists that host whatever it answered. A create
  carries an `--op-id` minted when the FORM OPENED, so pressing Enter again after a refusal finds its
  own first attempt; `Space` sends an absolute `--enable` or `--disable`, locally as well as
  remotely. Never blind-retry a create or a toggle.
- **`--expect` is the entry as it was SHOWN**, captured when the form or confirmation opened, not the
  row as it now reads. An edit sends only the fields that moved.
- **A far folder and time are sent as TYPED.** This machine refuses `9am` and notices a change; it
  never canonicalises a far path, and `n` aimed at a host offers no completion from this disk.
- **Only `Listed` assigns rows.** `Unreachable`, `Unsupported` and `Refused` write a note and leave
  the rows standing, so a host that stops answering does not read as a host with no tasks.

A delegated write runs INLINE, so a keypress aimed at a slow host blocks the dashboard for up to
ssh's `ConnectTimeout`. That is the cost every delegated verb already pays, and `Space` now pays it
too. The far list is read once per tab-open plus once after each write, so a far schedule changed by
somebody else while you sit on the tab appears when you leave and return.

---

## 2026-12-29 — a scheduled task's host is its registry, not a field on the task

**Chosen:** remote support for the scheduler adds no field to `ScheduleEntry`. The host is simply
where the file lives: every machine owns its own `<registry>.schedules.json`, and its own pmd fires
its own entries. The sweep and the broker therefore do not change at all. The dashboard FETCHES a
far host's entries over ssh and DELEGATES every remote write to that host's own `pmtui schedule`,
exactly as a remote row's session verbs are delegated today.
→ `docs/DESIGN.md`, "Lifecycle"; "a scheduled task belongs to a folder, and firing one makes no
session" (2026-12-29).

**Evidence:** `pmtui-codex` confirmed from the source that a fresh ssh invocation of the far
`pmtui` can read and write that file with ZERO session rows, no dashboard and no resident pmd. That
is what makes the cheap shape correct rather than merely convenient: nothing has to run on the far
host for an edit to land. It still needs a broker to CLAIM what its pmd publishes, which is a
separate fact and must be reported separately.

**Alternative rejected:** a `host` field on the entry. It would put one machine's pmd in charge of
deciding what runs on another, which contradicts "a remote row's writes belong to its host", and it
would make the sweep and the broker host-aware for no gain.

**Consequence — the traps, each one codex named from the source:**

- **The far host interprets the task, not this one.** The folder is validated and completed THERE,
  and `HH:MM` is THAT machine's local time. Completing a path locally would schedule a folder that
  may not exist on the host, and reading the time locally would fire at the wrong hour.
- **Key everything by OWNER**, meaning (ssh target, registry, entry id). Two machines can mint the
  same `sched-<nanos>` id; that is harmless on disk because each reads only its own file, and a bug
  the moment a selection, a form, a confirmation or a pending reply is keyed by id alone. The label
  is display-only. → the same rule as `RowKey = (host, id)`.
- **A failed or unsupported remote list is UNKNOWN, not empty.** An old binary or a dropped
  connection must never erase good cached rows, and host selection must still offer a host with zero
  entries. → "Silence is not death" in `docs/DESIGN.md`.
- **A create needs its own stable operation id.** A lost ssh reply followed by a retry otherwise
  mints two schedules.
- **`Space` sends an absolute enable or disable, never a toggle.** A toggle is not safe to retry.
  On a lost reply, reconcile by listing; never blind-retry a create or a toggle.
- **The write is bound to what the person SAW.** Capture target, registry, id and the expected values
  when the form or the confirmation opens, and have the far host compare them under its own
  schedules-file lease. Never resolve an old chip against the current selection, or against a host
  that has been renamed or repointed. `opened_with` (`src/bin/pmtui/app/schedule.rs`) only suppresses
  fields nobody touched; two people editing the SAME field, and deleting an entry somebody else is
  editing, still need a stated conflict policy.
- **A transport failure is not a verdict.** ssh 255 and a far command's refusal are different
  answers, and remote stdout is bounded and validated at the reader.

---

## 2026-12-29 — a scheduled task belongs to a folder, and firing one makes no session

**Chosen:** a scheduled task is `ScheduleEntry { id, folder, at_sod, task, enabled }` in
`<registry>.schedules.json`, which pmtui writes. pmd reads it, spends the day in
`<registry>.scheduler-state.json`, which pmd writes, and publishes a job request carrying
`SpawnArgs.dir = folder`. A broker starts it, the job reports and exits. No session is involved at
any point. The per-session schedule is REMOVED, not kept beside it.

**Evidence:** the first design made a schedule an attribute of a session, and the owner tested it on
their own machine and rejected it: *"i try the tap 3, but it looks ugly. also why do it starts with
other session directly? I shouldn't see those info since i haven't do any scheduling. i should go
there and see a scene where i can create new scheduling task in a folder."* The screen they saw was
three rows of em-dashes, an empty Task column, every row reading `needs Autopilot (m)`, and
22 blank lines. The model was the defect, not the rendering: a schedule could exist only on a
session that already existed AND was on Autopilot, so the tab had to list every session to have
anything to hang a time on. The owner's own earlier framing already said this and the first design
built past it: *"It may not be a session, but it will start a task and quickly stop it after the
task is done."*

`SpawnArgs.dir` already names a child's directory (`src/spawn/request.rs`), so the folder model
needed no new request shape — which is the measurement that made the rewrite cheap rather than a
second system.

**Alternative rejected:** keeping both, a folder list and a per-session schedule. The owner was
offered it and chose folder entries alone. Two records that look alike and behave differently is
what produced the screen they rejected. Also rejected: a fake parent session id on the request. The
entry id is used instead, nothing resolves it to a row, and the broker's orphan-receipt path
already answers a receipt whose parent is absent.

**The commit point is the sweep's READ of the entry list**, not the moment the job starts. An edit
saved between that read and the state lock still publishes the text the sweep read. Re-reading under
pmd's lock would only narrow the window, because pmtui saves under the schedules file's OWN write
lock and not pmd's. A save is therefore not live revocation of a sweep in flight. What IS live is the
folder: the broker re-checks that an enabled entry names it, so withdrawing a folder stops a request
that was already published.

**Consequence:** the latch lives in a file pmd owns, keyed by entry id, and a write lease on it is
what makes at-most-once hold across PROCESSES — one pmd owns one socket, so two can run on one
registry and both would otherwise read the same unspent day. The lease test must hold the lock with
the day UNSPENT: with a stamp already written, `schedule::due` answers `Idle` and a sweep holding no
lock looks just as quiet, which left an earlier version of that test green against a removed lease.
Every scheduler path is a SIBLING of the registry, so a second registry is a second scheduler and
two fleets cannot spend each other's days. `src/schedule.rs` is unchanged and still carries the
high-water latch and the one-hour window → "a spent day is a high-water mark, and Autopilot is read
at the stamp" (2026-12-29).

---

## 2026-12-29 — a spent day is a high-water mark, and Autopilot is read at the stamp

**Chosen:** `schedule::due` returns `Idle` when `today <= fired_day`, not only when they are equal,
and `keep_appointment` refuses before stamping anything unless the config it just read says
`Tier::Autopilot`.

**Evidence:** both holes were driven live by `pmtui-codex` against the commit that introduced them.

For the latch, it fired days 1 and 2, deleted the request files, restarted pmd and moved the clock
back to day 1 — and measured a SECOND published request for a day already spent. Equality alone is
not at-most-once: it assumes a clock that only moves forward, and a laptop carried west, an NTP
correction or a VM restored from a snapshot all break that assumption. `src/schedule/tests.rs`
covers both, and reverting to `==` fails `a_clock_moved_backwards_does_not_re_fire_a_spent_day` and
`moving_west_does_not_re_fire_a_spent_day`.

For the tier, `pmd_drives_row` reads the tier early in the sweep (`src/daemon/mod.rs`) and the tick
re-reads the config later (`src/job_engine/mod.rs`), and `keep_appointment` tested neither. Codex
drove a tick whose freshly read config said Standard and measured one published request — a row the
human had taken OFF Autopilot starting work on its own.

**Alternative rejected:** clearing `schedule_fired_day` whenever the clock looks wrong. The stamp
is the only record that a day is spent, and the cases that move a clock backwards are exactly the
cases where re-firing is the harm. Also rejected: trusting the daemon's earlier tier read. The
fresher read is the authority, because the human flipped the dial in between.

**Consequence:** a Standard row spends NO day, so re-enabling Autopilot inside the one-hour window
still fires. Do not "simplify" `today <= fired` back to equality, and do not move the tier check
after the stamp. THE VIEW KEEPS THE SAME RELATION: `render/schedule.rs` compared the stamp with
`==`, and codex's second pass measured the result — stamp at day 2, clock at day 1, 08:00, a 09:00
appointment, and the column read `next 09:00` for a day `due` had already suppressed. One relation
on both sides or the two drift again. Both are mutation-checked:
`a_config_that_says_standard_publishes_nothing_and_spends_no_day` in
`src/job_engine/tests/appointment.rs` fails when the guard is removed.

---

## 2026-12-29 — a job is removed under the broker lease, whoever asked

**Chosen:** `session_ops::remove` itself takes the spawn-broker lease for a job row and holds it
across the kill, the receipt and the checkout. A caller that already holds the lease says so with
`Broker::Held`; everything else passes `Broker::Take`. An unopenable lock refuses as retryable, and
a held one refuses as terminal, naming the process to stop.

**Evidence:** the gate used to live only in the dashboard's `d` handler
(`src/bin/pmtui/app/lifecycle.rs`, `remove_project`). `pmtui-codex` found that
`session_cli.rs`'s `Verb::Remove` arm called `session_ops::remove` directly, so
`pmtui session --remove --yes` — which is also how a REMOTE row is closed, over ssh — ended a job
with no lease at all, free to race a broker mid-harvest on the same child. The same review found
the dashboard's own pre-check read a DIFFERENT registry snapshot from the one `remove` acts on, and
mapped an unreadable registry to "not a job" through `is_ok_and`. "the spawn broker gets a second
host, not a port" (2026-12-29) then made a second brokering process routine rather than
hypothetical, because `pmtui broker` runs with no dashboard.

**Alternative rejected:** copying the gate into the CLI arm. Two gates is how this defect was
built: each one reads its own snapshot, and the next entry point starts a third. Also rejected:
deleting the dashboard's pre-check and relying on the shared gate alone. It is not redundant —
`remove`'s `Err` arm clears the human's un-sent draft, which for a removal that changed nothing
deletes prose for a session that still exists.

**Consequence:** the dashboard's pre-check is an EARLY-OUT and not the gate, so a stale or
unreadable read there opens no hole; do not "fix" its `is_ok_and` by making it fail closed and
calling the job safe. `Broker::Held` is a claim about the lease, so derive it from
`is_spawn_broker()` and never from whether a row looked like a job: `flock` is per open file
description, so a second `try_acquire` inside the holder refuses ITSELF, which would make the
broker the one process unable to remove a job. The gate sits before `reach_for_removal`, so a
refusal kills nothing. Tested in `src/bin/pmtui/tests/session_ops.rs` by holding the real lock in
the test process, which contends exactly as another process does.

---

## 2026-12-29 — a schedule is intent, and the day it fired is runtime state

An appointment spans the ownership line in [Ownership and writes](DESIGN.md#1-ownership-and-writes),
so it is stored as TWO records rather than bent into one.

- `state::Config::schedule` holds the appointment. `pmtui` is the only writer of `config.json`, and
  pmd ALREADY reads it at the top of every tick into the `config` it hands to `drive`, so the
  supervisor reading a human's intent costs no new read, no new file, no `ProjectPaths` entry and no
  purge entry. The cadence dial already works exactly this way.
- `job::AgentLoopState::schedule_fired_day` holds whether it has fired today. pmd is the only writer
  of `state.json`, through `save_ledger_inner`, which the source calls "The ONE ledger writer in this
  engine".

NEITHER FILE GAINS A SECOND WRITER, which is the whole reason for the split. Putting both halves on
one record would have given either the dashboard a write to runtime state or the supervisor a write
to the human's own file. The registry entry was considered and rejected for the same reason: pmd
holds no registry write path at all today, and `Registry::lease` returns an UNLOCKED lease when the
lock file cannot be created, which would silently un-atomic a latch that must be exact.

**THE TIME IS SECONDS OF DAY, NOT AN INSTANT.** A stored `next_at` drifts by an hour across a DST
change and keeps firing at the wrong clock time until a human retypes it. Seconds-of-day is ONE
representation of "when", and the occurrence is derived at read time. The UTC offset is NOT derived at
read time: `clock::local_utc_offset_secs` reads it once and caches it. After a DST change, a
long-running pmd or dashboard stays an hour off until it restarts.

**THE LATCH IS A LOCAL DAY INDEX, NOT A TIMESTAMP.** Three nights the machine slept through collapse
to one firing on the day it wakes, rather than three at once. Only equality and ordering of the index
matter, so its origin is arbitrary.

**The decision is a pure function, in `src/schedule.rs`.** Given an appointment, a latch, an instant
and a UTC offset, `due` answers `Idle`, `Fire` or `Missed` with no I/O and no clock, so it is a test
table rather than a thing that waits on wall time. That matters because two processes must answer it
IDENTICALLY: the dashboard renders the time and pmd decides when it has come, and a disagreement
fires an appointment at an hour the tab never showed. `local_utc_offset_secs` and `parse_utc_offset`
moved out of the pmtui binary into `src/clock.rs` for the same reason.

**`Missed` sends nothing.** Past a one-hour grace the day is stamped and no work starts: a 09:00 task
that arrives at 23:00 is worse than silence, because a human reads the hour it ran as the hour it
mattered. The hour is a judgement and not a measurement. The grace bounds PUBLICATION only: a
published request waits for a broker with no time limit, so its job can start hours later.

**The latch is stamped BEFORE the work is published**, so a crash between the two loses ONE firing.
Stamping afterwards would risk publishing on every 500ms sweep for ever. Losing one is the direction
to be wrong in.

---

## 2026-12-29 — the Scheduler tab is `3`, and it costs the 100-column bar `Switch`

**Decision.** `3 Scheduler` sits before `0 Settings`. Tab labels show from 88 bar columns (brand 9,
four tabs and the rule 55, need-you chip 16, `pmd DOWN` 8). Bare badges are one column apart.

**Evidence.** The fourth labelled tab costs 15 columns. At 100 columns with a need-you chip the labelled
tabs, `/ Switch` and `n` cannot all fit, so the chip drops its words first and `Switch` then sheds.
An unreachable-host warning is reserved before the top-right controls.

**Rejected.** A threshold of 99 (84 plus 15): the primary 100x28 laptop would show bare badges.

**Consequence.** A fifth tab does not fit in this bar; it needs a different design.

---

## 2026-12-29 — the spawn broker gets a second host, not a port

`pmtui broker` runs the broker with no dashboard, so a request is launched and harvested while no
dashboard is open. **Rejected:** moving the broker machine into `pmd` (several pull requests of pure
move before anything works). The machine already needs no terminal.

- The singleton-nonce test stays for dashboards. No nonce there means the singleton probe FAILED;
  a headless broker never probes, so it is marked explicitly (`brokers_without_ui`).
- No `--once`: a claim precedes every side effect, so a one-turn broker could claim and exit
  before it launches.
- `d` on a job row now needs the broker lock. `spawn.harvesting` serializes harvest and removal
  only inside one process. `pmtui session --remove` is NOT gated; that race is older than this.
- The headless host polls no remote host: each process has its own delivered-set, so a second
  one beside a dashboard would type a cross-host reply twice.

## 2026-12-29 — pmd publishes a scheduled run as a spawn request

**Decision.** When a session's daily schedule is due, pmd stamps `schedule_fired_day` through its
one ledger writer and then publishes one spawn request into that session's own `spawn-requests/`.
pmd does not claim or launch it. The request id is a hash of (session id, local day index), shaped
as a v4 UUID. The evaluation runs in `JobScheduler::tick` before the run-state router, so a parked
or not-yet-due row keeps its appointment.

**Why.** The spawn request is already the way a session asks for a child, with a claim, a receipt
and a replay guard. Stamping first means a crash loses one firing; stamping after could publish on
every 500 ms sweep. A run found more than an hour late is recorded and not sent.

**Rejected.** A nudge into the parent: it consumes `pending_context`, `open_stops` and the report
debt watermarks, and re-parks the row. Bumping `control.json`'s wake generation: it re-creates
regression I1. A random request id: two publishers of one day could make two children.

**Consequence.** A Standard row has no clock, because pmd does not tick it. A request waits until a
dashboard or a headless broker claims it. The SPEC no longer forbids the supervisor every read of
a spawn file, because `publish_request` reads an existing request of the same id.

## 2026-12-26 — a child's evidence channel existed, and nothing told anyone it was there

A receipt's `result.detail` holds up to `DETAIL_MAX`, 16 KiB. `pmtui-spawn/SKILL.md` mentioned it
ZERO times and `pmtui-coordinator/SKILL.md` mentioned it ZERO times. So a coordinator had a
two-level read of its children, breadth then depth, and no instruction anywhere said so. The owner
asked for "a coordinator that knows how to gather and get infos from its childrens"; the gathering
was already built.

**THE CHILD NEVER READS THE PARENT'S SKILL.** The lever is `src/spawn/prompt.rs`, the preamble every
job runs, which said `detail` was "what a person should read afterwards". Editing the parent's skill
to change what children write would have been INERT. This is the correction that mattered, and
`pmtui-codex` supplied it.

**There is no id-only read.** `spawn --request-id <id> --json` answers `--message is required`
(`spawn_cli.rs:351`). A later read REPEATS the dispatch with byte-identical arguments. That is a
dispatch verb: changed arguments conflict, and a terminal receipt whose request file is gone falls
through to `publish_request` and MAKES A SECOND CHILD (`spawn_cli.rs:485-507`, whose own comment
records that conflating the two questions "re-dispatched a task"). A skill that said "read the
receipt" without that would have duplicated children.

**Asserted is not observed.** `work.commit` is the dashboard's git observation; `detail` is the
child's own account. A reader checks a consequential claim against the artifact the child names.
Absent `detail` is ordinary rather than suspicious: a failed codex run and a fallback report both
produce none (`result.rs:193-209`), and it never implies success or earns a redispatch.

**The report step had the wrong priority, and we shipped it.** `pmtui-coordinator` step 5 said
"Write a fresh `status` that names each child's state and every blocker" — a roll call in a
one-line field. One line instead says which blocker holds the goal: "Release waits on the signing
decision; docs can proceed". States belong in the checkpoint, the next action in `next_step`, and
each human decision in its own stop. A coordinator must NOT invent a dependency to rank blockers.

**Rejected — a new `/pmtui-brief` skill.** It would read the same children through the same commands
the coordinator already runs. Two skills owning one read is how one of them goes stale. The owner's
question, "so, we are going to improve `/pmtui-coordinator` right?", is what killed it.

**Rejected — `/pmtui-triage`.** Proposed to separate a human-owned stop, an attached pane and a
latched decider, which look identical to an operator. The owner reports no such problem: "Normally
when my goal is good enough, the decider already does that." The symptom was inferred from one
question they asked weeks earlier, and they are the authority on whether it exists.

**Two guards in our own suite caught the first draft.** `src/skills/tests/coordinator.rs:67` refuses
`--wait` in the coordinator, because "two copies will drift", so the command stayed in the dispatch
skill. `src/skills/tests/spawn.rs:163` finds an error rule by the code it names, and a new paragraph
mentioning `request_conflict` hijacked that search, so the prose names the conflict without the code.

---

## 2026-12-26 — a bell that ends a sleep is latency, a bell that makes a row due is a bug

Investigated `kunchenguid/firstmate` (9.8k stars, MIT, "Talk to one agent. Ship with a crew.") at the
owner's request, for whether its zero-token event-driven watcher improves our wake model. The answer
is that almost none of it applies here, and the one part that does is not a watcher.

**WE HAVE NO LONG SLEEP TO INTERRUPT.** `pmd` sweeps every `tick_ms`, default 500
(`src/bin/pmd.rs:123`, loop at `:516`/`:533`). `fm-watch.sh` polls at `FM_POLL`, default 15s, which
is 30x slower — which is WHY firstmate needs a doorbell and a native event stream, and why neither
buys us anything. The latency that matters here is the worker cadence instead: `CADENCE_MIN_S` 60 and
`DEFAULT_CADENCE_S` 300 (`src/job_engine/nudge.rs:24,51`).

**THE DISTINCTION THAT DECIDES IT**, from `pmtui-codex`: a bell that only ends the daemon sleep
early, coalesces, and runs the unchanged due checks changes LATENCY. A bell that makes a row DUE
changes BEHAVIOUR, and a periodic poll cannot undo an early nudge.

**The concrete bug in the behaviour version.** A worker owes a report; its Stop hook appends a byte.
Read that byte as a human Wake and `job_engine/mod.rs:541-547` clears `nudged_at_seq` and
`nudged_at_report_generation` — the report-debt watermark is forgotten BEFORE the report arrives.
Human turns share that hook, so the byte says a turn ended, not that anything awaits the worker.

**AND WE HAVE ALREADY BEEN BITTEN BY THIS.** The mid-cadence fast path at `mod.rs:571-582` exists for
exactly this shape and is deliberately DISPOSER-ONLY: "the daemon sweeps every 500ms, so falling into
the full nudge path here would collapse the cadence — regression I1". Anyone proposing an
event-driven nudge is re-proposing I1.

**What is worth building, and it is not a watcher.** Wake a coordinator ONLY when a named job's
previously unseen TERMINAL receipt lands. Detect it through the sweep that already runs; coalesce by
parent; deliver at the next safe opportunity; preserve the human, Standard, blocked, report-debt and
idle-confirmation gates; advance the collection deadline ONCE, not on every sweep while a final
receipt sits unread. Keep cadence as the reconciliation backstop. No signal file, no native event
stream, no general Stop-hook wake. The payoff is minutes: a coordinator at the default 300s cadence
learns at second 300 about a child that finished at second 1.

**The one transferable principle.** In `fm-watch.sh` the fast paths are purely an optimisation over a
poll that is never removed — `:4095` calls it "the permanent fail-closed backstop" and says the event
paths "only ever SHORTEN latency; it can never drop an escalation". Layer 3 even falls back to the
blind sleep when its own event path is "proven unreliable this process". Events carry latency, never
correctness.

**Do not import its classifier.** The complexity in that file is not in the waiting — the doorbell is
about 30 lines — it is in deciding whether a detected wake is actionable: one paragraph of roughly
fifteen nested conditions behind `config/finished-parked-stale-bound`,
`config/wedge-defer-worker-wait`, `config/wedge-defer-parked-gate`, `config/wedge-defer-validating`,
`config/paused-recheck-silent` and `config/progress-sweep`. Separable concerns; we want neither, but
for different reasons.

**Also settled: we already have the hierarchy.** `pmtui-spawn/SKILL.md:65` — "A job cannot spawn. A
session can, at any depth." firstmate's tree is captain -> firstmate -> crewmate leaf, plus optional
secondmates. Ours is deeper. What it has that we do not is a conversational FRONT DOOR over the
fleet (`/ahoy`, `/bearings`, `/afk`, `/quiet`), not a deeper mechanism.

---

## 2026-12-26 — a review endorses a commit, and nothing here compares it to the head

Investigated `paperclipai/paperclip` (124k stars, MIT) at the owner's request, for whether its
"team" model improves our coordinator/spawn control. Read-only clone, `4ad16818`. The answer is
mostly no, and the one idea worth keeping is NOT BUILT. Recorded so nobody re-derives it.

**What it does that we do not.** Work is a durable assigned row, and oversight is a state machine on
that row rather than an agent's intention: `buildPendingStagePatch` forces `status = "in_review"` and
reassigns to the participant, `assertExpectedExecutionStageMatch` throws when the actor is no longer
the active reviewer, and `buildChangesRequestedState` returns the row to `returnAssignee`. The
executor is excluded from its own review at every call site of `selectStageParticipant`; when that
empties a stage it either skips a self-only review on `done` or throws `unprocessable`.

**Most of it we already have, for child jobs.** `skills/pmtui-spawn/SKILL.md` already says the author
of the work must not grade it, already binds a checker to the first child's `work.commit`, already
asks for `verdict: pass|fail`, and already forbids reporting the part finished before the verdict is
read.

**THE ACTUAL GAP IS A CONSUMER, NOT A FIELD.** The wrong outcome is a stale endorsement: a checker
passes X, the author pushes Y, and the coordinator copies "review passed" into the merge stop for Y.
Typing `verdict` on the receipt schema prevents none of that — the coordinator is still the one
copying the text. Only a merge view that READS THE RECEIPT ITSELF and compares the assigned review
SHA against the current head can say "pass for X; Y has no review". It still does not certify the
checker's honesty, and it must not block a human merge.

**A CHECKER'S RECEIPT CANNOT NAME WHAT IT REVIEWED.** `committed_tip` (`src/worktree.rs:132-139`)
filters out a HEAD equal to `worktree.base`, and a checker is told to land nothing — so its
`work.commit` is `None` after a CORRECT read-only review. Pairing a verdict with the checker's own
`work.commit` would pair it with nothing. The reviewed SHA has to be bound to the checker request at
DISPATCH and carried to the receipt. This is the detail that kills the obvious implementation, and
it came from `pmtui-codex`, not from me.

**Deferred, deliberately.** Until that consumer exists, write the verdict, the reviewer and both SHAs
into the `merge` stop and link the checker receipt. No schema change.

**Rejected for this product.** The org chart, titles, `reportsTo`, hire requests and budgets are a
different thesis — Paperclip runs a business, we supervise coding sessions. Assignment-triggered
wakeup already comes with dispatching a child. A shared queue file and portable `TEAM.md` packages
solve distribution between people; there is one machine here and no `hosts` configured.

**Two places the upstream docs oversell the mechanism**, so read its spec as intent: the four
documented wake kinds collapse into one `??`-chained boolean in `heartbeat-policy.ts`, and a
self-only review stage is skipped rather than enforced.

**A correction to my own evidence.** I argued this from "I merged #233 and the review came after".
`b1fdad4` is titled "the five rows that break the product, and nine defects three reviews found in
the fixes" — three review rounds preceded that merge. The failure I built the argument on did not
happen that way.

---

## 2026-12-24 — a killed test run cannot clean up after itself

The integration fixture tears down its two tmux servers in `Drop`. `Drop` does not run when the
test process is KILLED, so a cancelled or SIGKILLed run abandons its servers — and everything
their panes started keeps running.

**Measured, twice in one day on the devbox.** The first time: one `pmtui` plus an orphaned `claude`
REPL alive 7h22m from dead run 1484834. The second, while looking for something else entirely: five
abandoned servers and a `claude` REPL alive **21 hours**, started Dec 23 09:33 under fixture dir
`/tmp/.tmpwcYCTL`. Four owning runs (3744493, 3603649, 1571221, 2940286) were all dead. So this is
a recurring class and not an incident — a day of a REPL's tokens, per abandoned run.

**The sweep runs at START, not at exit.** No exit path can be made to run on SIGKILL, so the only
place a fix can live is the next run's startup. `pmtui_fixture.rs` sweeps once per test process,
before it names its own sockets.

**The pid in the socket name is the identity.** The fixture already names sockets
`am-<tag>-<pid>`, so "is the run that owns this still alive?" is answerable with `kill -0` rather
than guessed from an age or a session count. THE DIRECTION OF THE ERROR IS CHOSEN: a REUSED pid
reads as alive and its socket is spared, which leaks one more run. Killing a server that is still
somebody's would take down a live test, and a developer running two suites at once is ordinary.
Both directions are tested — `the_sweep_spares_a_server_whose_owning_run_is_alive` is the half that
matters.

Scope is `am-*` only, the sockets this fixture owns. Ad-hoc sockets without a pid in the name
(`pmdog`, `pm-race`, `probe-a`) are left alone: there is nothing in them to prove an owner with.

**Rejected — a lifetime cap on the fixture's tmux server.** It bounds the leak instead of ending
it, needs a timeout long enough for the slowest test (the real-tmux leg runs ~780s), and a cap that
fires mid-test fails a healthy run. A sweep keyed on a provably dead owner has neither problem.

---

## 2026-12-23 — a proved absence is not killed again

**Decision.** When `attest` answers `ThisLaunchIsGone`, the removal issues NO kill. `Reach` gains
`AlreadyEnded` for that, and the row is still removed.

**Evidence.** `pmtui-codex` raised it as a residual: `ThisLaunchIsGone` and `StillRunning` shared an
arm, so a removal killed even when the launch's own server had just said the pane was gone. A kill
then could only reach a session that took this name on that same incarnation between the attestation
and the kill — because the binding proves the SERVER INCARNATION, not the session instance, which
`classify_bound_kill`'s own doc states.

**Why the speculative kill was not a safety net.** The absence it was hedging against had already
been proved, on the server that owns the launch, by the identity-aware listing — strictly better
evidence than a kill's own diagnostic, and obtained one command earlier. So the hedge added no
information and was the only way this path could destroy something.

**Rejected.** Carrying a session-instance stamp (`session_created`) into the bound condition
alongside the server's. That is the larger fix the row named, and it needs a stamp the row does not
record; not issuing a kill nobody needs is smaller AND removes the window entirely rather than
narrowing it. Recording the row instead of fixing it was also rejected, on the human's challenge:
the small fix was available and the row named only the large one.

---

## 2026-12-23 — a driver with no socket still has an identity to prove

**Decision.** `reach_for_removal` no longer returns early when `driver.socket()` is `None`. Only the
socket COMPARISON is skipped; the identity attestation and the bound kill still run.

**Evidence.** The early return handed back `Reach::EndIt { bound: None }` — an UNBOUND kill — for a
row that records an incarnation perfectly well, on the reasoning that "a driver that reports no
socket cannot disagree with anything". It cannot disagree about WHICH SOCKET. It can still be handed
a replacement server, which is the substitution the binding exists to catch. Found by `pmtui-codex`.

**Why fix something unreachable.** `session_cli.rs` always builds the driver `with_socket`, so no
caller in the tree hits this today, and the finding was filed as a driver-contract hole rather than a
live bug. "Unreachable today" is exactly the kind of claim that rots: the guard would vanish
silently the first time a destructive path met a driver without a socket, and nothing would fail.
Comparing sockets and proving an incarnation are different questions, and only the first needs
`ours`, so separating them costs one `Option` and a guard clause.

**AND THE FIRST VERSION LEFT HALF THE HOLE.** `pmtui-codex` re-reviewed it: the attestation does now
run for a socket-less driver whose row records an identity, but with NEITHER a socket NOR a
`launch.server`, a row that NAMES an endpoint still got an unbound kill having passed no check at
all — not the address comparison, which needs `ours`, and not an identity proof, which needs a
record. That case now refuses. A chat child records no identity by design, which is why the rule is
not unconditional: its removal still compares addresses, because the real CLI always knows its own
socket.

**Rejected.** Making a socket-less driver unrepresentable for destructive paths. A larger change to
the trait for the same guarantee, and `Driver::socket` returning `Option` is load-bearing elsewhere.

---

## 2026-12-23 — the actions that publish a release are pinned to Node 24

**Decision.** `actions/upload-artifact` goes to v7.0.2 and `actions/download-artifact` to v8.0.2,
SHA-pinned with their tags in trailing comments as the rest of `release.yml` is.

**Evidence.** Every darwin build on v0.4.11 warned: "Node.js 20 is deprecated. The following actions
target Node.js 20 but are being forced to run on Node.js 24:
`actions/upload-artifact@ea165f8d…`". The human read that in the web UI; the API never showed it.
GitHub is FORCING the old action onto Node 24 today, so it still works — and when that forcing ends
the upload step breaks, which breaks every `build` leg's handoff to `release`, which means nothing
publishes at all. The fix is in our own file, unlike the arm64 capacity problem beside it.

**v6 is the fix; v7 and v8 are where the fix lives now.** `upload-artifact@v6.0.0` is the release
that moved to `runs.using: node24` (minimum runner 2.327.1, which hosted runners satisfy). v7 adds
direct uploads and an ESM rewrite on top, and v8 of `download-artifact` is its MATCHED PAIR, since
both carry the direct-upload path.

**Checked against the pinned SHAs rather than assumed.** These are several major versions apart and
upload v4 was itself a breaking redesign, so the inputs this workflow actually uses were read from
each action's manifest at the exact SHA being pinned: `name`, `path` and `if-no-files-found` survive
on upload; `path` and `merge-multiple` survive on download; both report `using: 'node24'`. `archive`
defaults to true, so the zip round-trip between the two legs is unchanged.

**A breaking change kept deliberately.** download v8 makes a digest mismatch an ERROR rather than a
warning. For a release that is the point: a corrupted asset now fails the run instead of being
published, so `digest-mismatch` is left at its new default.

**NOT VERIFIED, and it cannot be from here.** Only a real release run exercises upload and download
together, and v0.4.11 has not published — three `build darwin/arm64` cancellations skipped `release`
every time. So this is checked by manifest inspection and not by use, and the next release is its
first real test. It also does NOTHING for the capacity problem: a current upload action still cannot
publish when a build leg never receives a runner.

---

## 2026-12-23 — a timeout bound follows from what a timeout would mean

**Decision.** `the_version_probe_reads_stdout_and_gives_up_on_failure_or_a_hang` names its two bounds
`no_timeout` and `timeout_is_the_answer`, and the generous one is 120s.

**Evidence.** The row blamed an uncaptured flake and said the fix was unknown until it recurred, but
its own comment claimed "only the hang case uses the short bound" and that was wrong TWICE: two of
the four assertions used it, and the absent-binary case never consumes a bound at all, because
`probe_version`'s `spawn().ok()?` fails immediately with no child to wait for (`launch.rs:577`).

**The principle the comment was missing.** `probe_version` answers `None` when the child outlives the
bound, so a timeout is INDISTINGUISHABLE from a real result:

- `ok` expects `Some`, so a slow exec under load is a FALSE FAILURE. It is the only assertion here
  that can fail wrongly, which matches the reported conditions — a `cargo-llvm-cov` teardown running
  on the same machine.
- `fails` expects `None` for a non-zero exit, and a timeout answers `None` too, so it cannot fail
  wrongly but CAN pass for the wrong reason.
- `hangs` expects `None` BECAUSE of the bound, so a short one cannot change its verdict.
- `absent` never waits at all.

So the bound belongs to the first two groups for correctness and to the third for speed, and 120s
costs nothing: a healthy `echo` exits in milliseconds, and the bound only binds when something is
pathologically slow.

**NOT CLAIMED: that this fixes the flake.** The panic was never captured, so which assertion failed
is still unknown, and the row stays open for that. This makes the bound choice reviewable instead of
arbitrary, and corrects a note that sent the row's own author at the wrong assertion.

---

## 2026-12-23 — the endpoint is read once per decision

**Decision.** `row_endpoint` is DELETED. Every caller passes the registry it already holds, through
`launch_endpoint` or `try_launch_endpoint`.

**Evidence.** `pmtui-codex` noted the cancel path resolves an endpoint at `spawn_harvest.rs:378` and
then looks it up twice more, at `:530` and `:1061`, to write receipts. Tracing the rest found the
same shape in `stage` (`spawn_phases.rs:346`). All four callers already had a registry in scope, so
every one of those reloads was a SECOND READ that could disagree with the first — and three of them
were writing a receipt recording where the child ran.

**Why this is not tidying.** Two reads of one fact that can disagree is the defect class behind "a
receipt nobody could read names no server" and "a failed lookup must not erase the endpoint it could
not read", both found in this same branch. `row_endpoint`'s own doc had grown a warning telling
callers to prefer the registry-holding form; a wrapper nobody should use is better deleted than
documented. With it gone the lenient reload is unreachable rather than merely discouraged.

**NOT PROVEN BY TEST.** The behaviour differs only when the second read disagrees with the first —
an unreadable session list between two loads — which is a race a single-threaded test cannot stage.
The whole suite, coverage and the real-tmux suite pass unchanged, which is the available evidence
that nothing regressed, not evidence that the race is closed.

**Rejected.** Keeping `row_endpoint` for a future caller holding no registry. No such caller exists,
and `try_launch_endpoint` is what a new one should use.

---

## 2026-12-23 — a test that needs the decider installed is not pinned

**Decision.** `set_decider_binary_available` PINS its answer, and the probe's fresh re-check honours
the pin. The one test that wants a real `PATH` walk clears it explicitly.

**Evidence.** CI failed three probe tests that passed on this machine:
`a_latched_decider_earns_one_probe_after_the_cooldown_and_recovers_on_a_verdict`,
`a_probe_refused_about_a_different_decision_still_spends_its_cooldown` and
`an_unconsultable_decision_does_not_spend_the_probe`. The cause is the probe fix itself: a probe
re-checks the binary and BYPASSES the cache, so the fixture seeding `advise_binary = Some(true)`
(`setup_with`) no longer covered that path, and `binary_on_path` walks the real `PATH` for `claude`.
This devbox has `claude` at `~/.toolbox/bin`; CI has none, so the probe was refused, `latch_off`
stamped a fresh `latched_at`, and all three assertions moved at once.

**Reproduced and fixed, both measured.** `PATH=/usr/bin:/bin cargo test --lib
job_engine::tests::fallback` hides `claude` and reproduces EXACTLY those three failures and no
others; with the pin they pass, and the whole suite passes under the same restricted `PATH`.

**Why a pin rather than `PATH` interposition.** `env::set_var` is process-global and this suite runs
in parallel, which is why `PATH` interposition was already refused for
`a_probe_rechecks_the_decider_binary_instead_of_trusting_a_cached_no`. That test is the one place
that genuinely wants a real walk, so it clears the pin in one line and keeps asserting real
behaviour; every other fixture becomes hermetic.

**What this says about the earlier claim.** The probe fix was reported as mutation-verified, and it
was — but mutation testing asks whether a test fails when the code is wrong, not whether it passes
for the right reason. These three passed because of a binary on the developer's machine. That is the
FOURTH test this session that looked like coverage it did not have, and the only one caught by CI
rather than by review or by me.

**AND THE PIN REPLACES THE PATH WALK, NOT THE CACHING.** The first cut short-circuited ahead of both
branches, which made the cache path DEAD whenever a fixture pinned — and every fixture pins. The
coverage gate caught it as `supervisor.rs functions=94.44%` (regions 95.02%, lines 96.35%), which
localised to the `get_or_insert_with` closure. It was a design error before it was a coverage one:
the pin stands in for the ENVIRONMENT, while whether an answer is cached or re-read is this method's
own logic, and a test suite must still cover it. Found by re-reporting from the 34 surviving
`.profraw` files after the script deleted its report, and deduping instantiations across the two
crate hashes — 34 of 36 functions.

**Rejected.** Making `binary_on_path` injectable through a trait, as `doctor` does. Right in the
long run and much larger: the doctor's `Host` trait exists because that module probes a dozen
environment facts, while the scheduler probes one bool.

---

## 2026-12-23 — a failed lookup must not erase the endpoint it could not read

**Decision.** `precheck` resolves a row's endpoint through `try_launch_endpoint`, using the registry
it ALREADY HOLDS, and HOLDS the phase when the receipt read fails instead of writing a receipt.

**Evidence.** `pmtui-codex`, on the third pass, checked my claim that both `endpoint_of` wrappers are
safe on a read error and found it false of one. `row_endpoint` also feeds spawn recovery
(`spawn_phases.rs:90` into `recover_row`), an `Attempted` row writes a `Launching` receipt before
probing, `receipt_session` serializes `Unknown` as an EMPTY SOCKET (`spawning.rs:1137`), and
`write_receipt` REPLACES the file. So for a legacy row whose receipt is its only placement evidence,
a failed lookup let recovery put an empty socket over the one record of where the child runs. It
also contradicted the comment at `spawning.rs:1262` saying `Unknown` already means "do not act", and
`parent_requests_dir`'s own doc, which says only a caller that CANNOT ACT on the difference may use
it.

**Why this shape.** `precheck` loads the registry at its top, so `row_endpoint` reloading it was a
second, independent way to answer "nowhere" for a row that is somewhere; passing the registry
already in hand removes that failure mode rather than handling it. The remaining half — the receipt
read itself failing — holds the phase through the existing `wait_for_registry`, exactly as an
unreadable registry already holds it one branch above.

**WHAT IS NOT PROVEN, stated because the test looks like it proves it.** The regression
(`a_failed_endpoint_lookup_leaves_a_legacy_receipt_byte_identical`) pins the OUTCOME and NOT this
hold: mutation-testing shows reverting the hold leaves it green, because the frame-level disposition
check holds an unreadable receipt BEFORE `precheck` looks anything up. Both failure modes the hold
closes are RACES a single-threaded test cannot stage — the registry becoming unreadable between
`precheck`'s load and a second one, or the receipt becoming unreadable between the frame check and
the lookup. The hold is kept as correct by construction, and the test is kept because it guards the
outcome against a future change to the frame check. This is the third test this session that looked
like coverage it did not have; the first two were found by review rather than by me.

**Rejected.** Refusing to write an empty socket inside `write_receipt`. It is the lowest choke point
and would protect every writer, but it turns a pure write into a read-modify-merge for every caller
and test, to fix a caller that should not be asking a question it cannot act on. Also rejected:
leaving it recorded as a backlog row, on the human's standing preference for a fix over a row — the
fix was 20 lines and removed a redundant registry load.

---

## 2026-12-23 — a bound kill still has to name its absence

**Decision.** `classify_bound_kill` returns `AlreadyGone` only for the two stderr wordings that mean
"not on the server that answered" — `can't find session` naming the session, or `no current target`
from a server holding none. Every other reply after the `BOUND` marker is `Unconfirmed`.

**Evidence.** `pmtui-codex` reviewed the first version and found it read EVERY non-`KILLED` outcome
after `BOUND` as absence. `BOUND` proves WHO ANSWERED; it does not prove the session was gone. A
sequence that stopped for any other reason would therefore have become `AlreadyGone`, which
satisfies `kill_is_settled`, which lets `drop_row` publish `cancelled` and delete files — on the
strength of an ambiguous reply.

**Why this is the same rule the unbound path already had.** `Driver::terminate` has required
`stderr.contains("can't find session") && stderr.contains(session)` since the measurement recorded
under "a live but empty server is not a failed kill" (`real.rs:1049`), for a reason the comment
there states: tmux puts the socket PATHNAME into its diagnostics, so a bare substring lets a
pathname decide whether files get deleted. Binding the kill was supposed to ADD evidence. It must
not license a weaker reading of that evidence than the path it replaces.

**MATCHED AS WHOLE LINES, AND ONLY ON FAILURE.** `pmtui-codex` re-reviewed the substring version
against upstream 3.6a `cmd-find.c` (977-984, 889-915, 819-835) and measured both wordings on a
private server. Two holes: a target named `pm-live` accepted an absence reported for `pm-live-old`,
because the name was matched as a SUBSTRING and one name is a prefix of the other; and any text
merely mentioning `no current target` counted, including in a SUCCESS response that never printed
`KILLED`. Both accepted strings are FAILURE diagnostics, so the status must be unsuccessful and the
diagnostic must be the whole line. The earlier wrong-name control could not catch the first, because
its two names did not overlap.

**And attribution is what the bound path ADDS, not a wider notion of absence.** The first version of
this rule required `can't find session` and the name, full stop, and a real-tmux test caught it:
`a_live_but_empty_server_is_not_a_failed_kill` asserts the bound path keeps the same arm, and a live
server holding no sessions answers `no current target`, which names nothing. The bound path may
accept that wording precisely because `BOUND` already proved WHOSE server said it, where the unbound
path has to ask a listing to find out. The unit suite now pins that case too
(`an_empty_expected_server_is_this_launchs_absence`), so it does not depend on having tmux.

**Rejected.** Treating rc 1 after `BOUND` as absence because that is what the measured absence cases
produce. It is also what every other failure produces, and the classifier cannot tell them apart
without a wording that says the target is not there.

---

## 2026-12-23 — the row we cleared is the row we kill

**Decision.** `remove` refuses when the reloaded row's `session_name(id, root)` disagrees with the
terminal name its caller supplied.

**Evidence.** `pmtui-codex` traced it: the caller's name comes from a registry snapshot the CLI read
earlier (`session_cli.rs:623`), while `reach_for_removal` attests the name derived from the row
RELOADED inside `remove` (`session_ops.rs:1075`). The attestation observes the row-derived session
and the kill targets the caller's. If an id is reused with a DIFFERENT ROOT between those reads, the
removal clears one session and kills another — on the SAME server, so no identity check catches it,
and the later lease recheck cannot stand in because it revalidates the NEW launch.

**It was already a written guarantee.** SPEC: "If a new session takes that id and folder first, the
removal MUST change nothing, and it MUST report that the session is no longer the one it was
deciding about." The code's own comment asserted the opposite — "For a row that exists the two
agree: both are `session_name(id, root)`" — and four test fixtures hand-wrote names that disagreed
with their rows, which is how the assumption survived. Those fixtures now ask the registry for the
name, exactly as the CLI does.

**Rejected.** Deriving the kill target from the row instead of the caller. A row that has LEFT the
registry has nothing to derive from, and reaping its pane is the only thing `d` would ever do for
it; that path is why the caller supplies the name at all.

---

## 2026-12-23 — a receipt nobody could read names no server

**Decision.** A launched row whose receipt read FAILS refuses, and says so, instead of being treated
as a row that records nothing.

**Evidence.** `endpoint_of` erases the read error with `.ok().flatten()` (`app/spawning.rs:1235`),
so an unreadable receipt and an absent one both answer `Unknown`. That was harmless while `Unknown`
meant only "refuse". `--launched-on` made it load-bearing in a second way: `Unknown` now also means
"a person may name the server". If the unreadable receipt would have named a DIFFERENT server,
honouring the vouch removes against the person's own while the real child keeps running — the exact
loss the vouch gating was written to prevent. Found by `pmtui-codex`.

**Shape: ONE READ, because two disagreed.** The first version added a sibling predicate,
`receipt_lookup_failed`, and left `endpoint_of` to read the receipt AGAIN. `pmtui-codex` found the
hole on re-review: a valid FOREIGN receipt on read one answers "the read was fine", an I/O error on
read two answers "nothing names a server", and together they admit a local vouch over a record
naming somewhere else — the very outcome the fix was for. Worse, the test could not see it, because
it kept the receipt bad throughout and so only ever exercised read one. That is the failure mode of
a test written from the same assumption as its fix.

`try_endpoint_of` now returns `Result<Endpoint>` from ONE read, and `endpoint_of` is
`try_endpoint_of(..).unwrap_or(Endpoint::Unknown)` for the harvest's two non-destructive callers.
The destructive caller propagates the error. One read answers one question, so the pair cannot
disagree. The refusal deliberately does NOT print the "name it with --launched-on" clause, because a
vouch would not be honoured while the read fails, and inviting one would loop the person.

**Rejected.** Changing `endpoint_of` to return a three-way answer. Three callers, two of them in the
harvest, for a distinction only the destructive one needs.

---

## 2026-12-23 — the broker port is work nobody needed

**Decision.** The headless-dispatch row is DROPPED, not deferred. The owner answered the product
question directly: "I do not need spawn work to run with no dashboard open."

**Evidence.** The row was confirmed, and stays confirmed — two staged requests sat unclaimed until a
dashboard started. What was never settled is the question
`docs/superpowers/specs/2026-12-21-broker-host-port.md` raises before any code: whether pmd stays
incumbent once it takes the broker, yields to a returning dashboard, or brokers only on opt-in, and
what authority it has to run staged work with nobody watching. An agent sized the port and refused
to start it on that ground: the broker is ~1,900 lines reaching its host through about 45 `App`
call sites, `take_broker_role` holds its flock for the process's life (`spawning.rs:729-769`), so a
headless pmd taking it leaves a dashboard the human reopens unable to reclaim it, and
`lease::spawn_broker_lock_path` is keyed on the registry path alone (`src/lease.rs:128-137`), so pmd
taking that lease inherits the two-dashboards-one-registry bug class as well.

**Why dropping beats building.** None of that is a reason the work is hard to do correctly; it is a
reason the work is large. The decisive fact is that it serves a need the owner does not have. The
honesty half already shipped (2026-12-20): `spawn --status` reports a receipt-less request as
`unclaimed` rather than answering `children: []`, so the gap is VISIBLE rather than silent, and a
person who stages work with no dashboard open can see that nothing claimed it. That is the part
worth keeping, and it is already kept.

**Rejected.** Picking a broker model myself. Three defensible models existed and the spec says to
settle the choice first; choosing one to avoid asking would have committed the product to unattended
behaviour on my own authority. Also rejected: a remote dashboard driving the far broker over ssh,
which would make a second writer of a registry the laptop does not own.

**Do not re-derive.** The row now sits under "dropped by the owner" in `docs/review-backlog.md`.
Reopen it only if the owner asks for unattended dispatch.

---

## 2026-12-23 — a forged done-signal can lie, and still cannot delete

**Decision.** The forgeable done-signal row stays RECORDED with its bound traced, rather than being
fixed by a layout migration.

**Evidence, checked in the code rather than reasoned from it.** `Attested::may_prune` is
`matches!(self, Attested::ThisLaunchIsGone)` (`app/spawning.rs:217`) — ONE verdict, and that verdict
comes from the server-identity attestation, not from the done-signal. The harvest passes it straight
into the destructive step: `self.finish_job_row(&row, &endpoint, verdict.may_prune())`
(`app/spawn_harvest.rs:189`), with `note_server_doubt` recording the kept row when it is false. So
the blast radius of a forged signal is a WRONG PUBLISHED ANSWER, which is bad, and NOT a deleted
checkout, which would be unrecoverable. Uncommitted work is not reachable from this defect.

**Why not fix it properly now.** The proper fix is a layout migration: move per-step artifacts out
of the row's own state dir into a dashboard-owned runtime dir (`remote::host::control_dir` is the
precedent), touching `ProjectPaths`, `spawn_step`, the harvest and every layout test. That is a
large change whose payoff is bounded by the paragraph above. Recording the bound is the honest
alternative, because the next reader's first question is "can this destroy my work?" and the answer
is now written down with the two line numbers that prove it.

**Rejected.** Fixing it by widening `may_prune`, or by trusting the signal's own directory. Both
move the authority to the thing being forged.

---

## 2026-12-23 — a kill reaches the server the probe cleared

**Decision.** `Driver` gains `terminate_bound` and `request_stop_bound`, which carry the attested
`<pid>:<start_time>` into the mutation instead of reconnecting by path. ONE `tmux if-shell -F`
connection tests both fields and holds the mutation in its TRUE branch. `session_ops::remove` (via
`Reach::EndIt { bound }`) and the harvest's cancel are the two callers that bind; `expected: None`
keeps today's unbound call, so a chat child — which records no incarnation by design — is untouched.

**Evidence.** Measured on 3.6a, and `pmtui-codex` measured the same three outcomes independently:
a wrong `start_time` prints the mismatch marker at **rc 0** with the target still ALIVE; the correct
pair against an absent target exits 1 with the bound marker and `can't find session: <name>`; the
correct pair against a present target exits 0 with both markers and the session is gone, last session
on the server or not. So REQUIRING rc 0 AND A POSITIVE MARKER is the guard, and the exit code alone is
not. A fourth case: a socket nothing listens on prints no marker either way (`error connecting to`),
so silence can never be read as an absence.

**BOTH BRANCHES PRINT A MARKER, so nothing is classified by a marker's ABSENCE.** The false branch
prints `pmmismatch` and the true branch prints `pmbound` BEFORE the mutation, which makes the identity
claim positive in both directions. That also removes every stderr wording from the decision — measured
here with `exit-empty off`, a live-but-EMPTY server with a MATCHING identity answers the bound kill
with `pmbound` and `no current target`, a wording that names no session and matches no absence
predicate. Reading the markers keeps "a live but empty server is not a failed kill" on the bound path
and adds the identity check that arm did not have.

**What it does NOT do.** It binds the server INCARNATION only. A same-named session RECREATED on that
same server is not distinguished, and nothing here proves the expected server died. `terminate` itself
is unchanged, so `session_already_gone`'s four measured wordings and the idempotence contract — a
restart on a host whose tmux is not up must not fail — stand exactly as they were.

**The identity and the session name are VALIDATED, not quoted.** Both are interpolated into a string
TMUX parses: an unvalidated identity carrying `#{` would rewrite the test it is bound by, and a name
carrying `;` would re-split the branch and aim the kill elsewhere. `only_on_server` parses two `u64`s
(the same rule as `parse_server_identity`, and the `ID:1234:` reading is why) and `plain_name` accepts
only what `session_name` produces. A refusal costs a kept row; a mis-parse kills the wrong target.

**The signal binds too, and that is a reading rather than the signal.** `request_stop`'s pane-pid
lookup has the same shape — a replaced server hands out a STRANGER'S process group — so the bound form
only prints `#{pane_pid}` on the expected server. Nothing can bind a kernel signal to a tmux server;
what is bound is the read that CHOOSES the target. An empty reading still means "no pane", which is
the outcome a stop request wanted.

**Callers left alone, each for a reason.** `pause`, `restart` and `resume` kill the project terminal
to start it again and delete nothing on the strength of it. `fork_core::discard` and the `job_engine`
reaps have no probe to carry an identity from — `job_engine` would need `StepHandle.server` threaded
through `JobRun`, and "a consult's reap is cleanup, not evidence" already set that policy.
`daemon::reap` sweeps by NAME and has no per-row identity at all.

**Mutation run.** Unbinding the two callers fails
`remove_refuses_when_the_server_changed_between_the_probe_and_the_kill` and
`a_cancel_signals_and_kills_only_the_server_its_probe_cleared`. Trusting rc 0 fails
`rc_zero_without_the_marker_is_not_a_kill` and the real-tmux
`terminate_bound_kills_only_the_server_it_identified`. Dropping the `start_time` half fails both the
condition test and the real-tmux one, whose stranger identity differs in that field alone. Dropping
the two validations fails `an_identity_that_is_not_two_numbers_builds_no_condition` and
`only_a_plain_session_name_may_be_embedded_in_a_branch`.

## 2026-12-23 — a person may name the server a record never did

`remove` refused a launched row whose records name no tmux server, and the harvest would not retire
it for the same reason, so such a row could be cleared by NO MEANS AT ALL
(`docs/review-backlog.md`, "a launched row nothing can place cannot be removed at all"). The
refusal itself is right and stays: the version that dropped the row anyway published `cancelled`
naming the REMOVING server, pruned a running child's clean worktree and purged its output, measured
by `pmtui-codex` over real tmux on 2026-12-21.

**Chosen: `pmtui session --remove --yes --launched-on <socket>`.** What is actually missing is one
fact — which server — and a person can read their own tmux servers while the product cannot guess.
So the flag supplies the endpoint the record lacks, and everything after it is the ORDINARY removal:
the mismatch check, `attest`, the kill, the prune, the purge and the receipt all run against the
named server. `reach_for_removal` substitutes it in ONE place and only for `Endpoint::Unknown` on a
launched row, so it can neither overrule a record nor become the asking process's own socket, which
`endpoint_of` forbids (→ "an endpoint nothing names is not an endpoint known to be empty"). The
refusal is now ANSWERABLE rather than terminal, and names the command.

This ANSWERS → "An unplaceable launched row is REFUSED, and that leaves a dead end on purpose"
(2026-12-21): the refusal stands, the dead end does not. Its sentence gains one trailing clause
naming the command, so the text quoted verbatim in → "a refusal names every loss it prevents, and
leads with the id" (2026-12-22) is now that sentence plus that clause; the three losses and the
id-first shape are unchanged, and that entry's test still pins them.

**What it does not promise.** It is NOT a forget. It kills and deletes what any removal does, and it
asserts nothing about whether the child is still running. The automatic harvest is unchanged and
still will not retire a row it cannot place — a machine naming a server is the mistake the refusal
exists for. `--forget` and the abandonment receipt state remain unbuilt.

**Alternatives rejected.**

- **Build `--forget`** (`docs/superpowers/specs/2026-12-22-forget-a-row-without-deleting-its-work.md`):
  NOT BUILDABLE AS WRITTEN — three revisions, three refuted central claims, five open gates — against
  an affected population that is currently ZERO rows. Disproportionate.
- **Drop the row while killing and deleting nothing.** It loses twice over: with no receipt the
  parent polls for ever, and `live_child_budget` counts row views, so releasing the seat gives a real
  concurrency of `MAX + N`. That spec's budget bullet is the full argument, and it is why the verb
  marks rather than deletes. Fixing either needs the gates above.
- **Reach `retire`.** It kills no terminal, but `drop_row` still prunes the worktree and purges the
  state of a child that may be RUNNING — the `#209` loss, and the thing `is_job_terminal: false`
  reintroduced in that spec's v1. → "retirement proves an exit, removal ends one".
- **Probe this server and adopt the socket when a pane of the row's name answers.** This is
  "repaired by adopting whoever now holds the socket … wearing a migration costume"
  (`LaunchRecord::server`), and it would also re-block the common case: an old row's terminal is
  usually long dead, so requiring presence refuses the row again.
- **Improve the message only.** The wording was already fixed on 2026-12-22 (→ "a refusal names
  every loss it prevents, and leads with the id") and the dead end survived it, which is what the
  row stayed open for.

**Consequence.** `session_ops::remove` takes `launched_on: Option<&str>` and every caller decides:
the CLI passes the flag, `App::remove_project` passes `None`, because a keypress is consent to lose
the row and not a claim about where the child is. A person who answers from the wrong dashboard is
refused by name rather than having the namesake on theirs killed.

## 2026-12-23 — the integration target shares the exec guard rather than copying it

The 29-site ETXTBSY row is closed: 23 sites across 17 files under `tests/integration/` wrote an
executable stub with `fs::write` plus a `chmod` child and then ran it — the exact `fork`/`exec` race
that `docs/decisions.md`, "a stub nobody can exec yet is not a failure", measured in the library and
binary targets.

**Chosen: ONE helper, reached by path.** `tests/integration/main.rs` gains
`#[path = "../../src/state/test_support.rs"] mod test_support;`. The helper is `#[cfg(test)]` inside
the lib crate so this target cannot `use` it, and the row explicitly sanctioned a third copy — but a
third copy of a race guard is a third thing to keep true. The binary crate's copy stays, because it
predates this and removing it is its own change. No `Command::new("chmod")` or `set_permissions` on a
fresh script remains anywhere under `tests/integration/`.

**The row's count was 29; the real count is 20 call sites across 15 files.** 22 FILES are made
executable, because two of the sites are `for f in [&claude, &tmuxw]` loops. And 29 has a
provenance: it is the number of `make_executable` MENTIONS in `src/` — this file's own earlier entry
miscopied into the row. (My first pass said 23, which counted diff lines rather than call sites.)

**Two sites were not the shape the row described, and were converted anyway.** `stubs.rs:95` and
`:168` ran a `chmod +x` CHILD rather than `set_permissions`, and `pmd_refresh.rs:20` is an
`fs::copy` of the real `pmd` binary rather than an `fs::write` of a script. All three carry the
identical race — the destination is opened for write, then exec'd. Two `PermissionsExt` uses in
`decider_bench.rs` and `nudge_judge.rs` only READ `mode() & 0o111` and were left alone.

**Rejected: un-gating `pub mod test_support`** so the target could `use agent_manager::…`. That
compiles a test-only helper and its `cp` child into the SHIPPED library.

**One consequence to know.** `make_executable` leaves a non-executable `<stem>.written` sibling, so
acceptance fixtures' temp dirs now contain them. `doctor`'s `snapshot_tree` sees them in BOTH
snapshots and `pmd_refresh`'s two calls collide on `pmd.written` harmlessly (same binary), so the
77-test suite passes — but a future test that asserts on a DIRECTORY LISTING will see them.

**Not verified by `cargo test`.** This whole target is `#[ignore]`d, so the unit suite cannot
exercise one line of it; only the real-tmux run can. The conversion is mechanical and changes no
assertion, which is why it is safe to take on that basis.

**A SECOND stale row retired with it**, found by the same pass: "`remote::tests::fleet` goes red
under load because its fake `ssh` hits ETXTBSY" (2026-12-19). `fleet.rs` calls the helper at eight
sites today. That row's own analysis was RIGHT and incomplete — it refuted write-then-`rename` on
the grounds that "`rename` does not change the inode, and the inherited fd refers to the inode" —
and the landed helper goes further than the route it refuted: it renames the file aside AND has a
`cp` CHILD create a brand-new inode under the original name, so the inode being exec'd was never
open for writing in a process `cargo test` can fork. Two rows have now outlived this one fix.

**Operational note for parallel worktrees.** Two acceptance runs on this box wrote
`/tmp/integration.log` at once and interleaved; one run's log held another's `FAILED` line and a
third's tmux socket names. Only the exit code was trustworthy. A per-run log path is not optional
when worktrees run the acceptance binary concurrently.

---

## 2026-12-23 — a named socket nobody answered is not an empty one

Closing "three more readers collapse silence": ONE guarded, TWO refuted. The row's line numbers were
stale — `git show 3241165` resolves `:628` to `recover_row`'s `Attempted` arm and `:845` to
`child_terminal_running`, and `src/tmux/activity.rs:348` never held the code the row describes
(`activity.rs` is 318 lines and contains no `observe`).

**GUARDED: `spawn_phases.rs`, `recover_row`'s `Attempted` arm.** It RECORDS the silence as a claim.
A negative probe called `finish_attempted`, writing `OutcomeUnknown` and publishing a FINAL receipt
reading "a dashboard stopped before it confirmed X's launch, and ITS TERMINAL IS GONE". `precheck`
then returns that outcome and `Done` for ever, so the sentence is the permanent answer to the parent
agent. `TmuxDriver::is_alive` runs `has-session` and answers `Ok(false)` for an unreachable socket
exactly as for a session that really ended, and `.unwrap_or(false)` folded a probe that COULD NOT RUN
into the same `false` — so a parent was told a child it can still attach to is over.

`observe_server` replaces `is_alive` + `pane_dead` (a swap, not a second probe), through a
three-valued `ChildPlace { Running, Gone, Unanswered }`. Only `Gone` — a server answered and did not
hold a live pane — may say "its terminal is gone". Silence now NAMES THE SOCKET and says the child
may still be running and its files are kept. An unreadable `pane_dead` keeps `Running`, which is that
probe's documented default and the answer that records nothing.

**Deliberately NOT re-parked on `Unasked`, and this is the judgement call.** `ServerAnswer::Unasked`
means "no server at that address, OR this process cannot reach it", and the FIRST is the ordinary
gone case for this arm: `Attempted` is the window before any session exists, a tmux server exits with
its last session, and the dashboard that owned the socket is by definition gone. Re-parking would
hang the recovery this arm exists for, and the arm has no deadline of its own to escalate from —
which "silence is not an orphan" requires. Separating the two needs a FOURTH `ServerAnswer` variant
shared by every reader of the type; that is its own row. So on `Unasked` the parent still gets a final
`outcome_unknown` rather than a retry — only the SENTENCE is now true.

**REFUTED: `child_terminal_running` is not a second site.** `grep -rn` returns exactly two lines, the
definition and ONE caller — the arm above. It holds no claim and records nothing, so it is that arm's
probe. Guarding it separately would have been the by-analogy move.

**REFUTED: `tmux::observe` was already fixed the same day** by "silence is not an orphan". It returns
`Observation::CannotObserveYet`, which `supervisor.rs` takes in the same arm as `Running`. No change.

`docs/SPEC.md` gained the guarantee, because the retirement rule already said it for a row that names
no server and the code kept it in one place and not the other.

---

## 2026-12-23 — a live but empty server is not a failed kill

`terminate`'s final `bail!` caught a diagnostic that names no session, so `session_ops::remove`
refused with "its terminal could not be stopped" for a row whose terminal demonstrably does not
exist. The row could not be removed at all while that server stayed up.

**MEASURED on tmux 3.6a, with a correction the row did not have.** A tmux server does NOT stay up
with zero sessions by default — it exits with its last session, which gives the SILENCE case
(`no server running on …`), not this one. The live-but-empty state needs `set-option -s
exit-empty off`. With it:

```
$ tmux -L <sock> kill-session -t pm-absent
exit: 1
stderr: no current target
$ tmux -L <sock> display-message -p 'ID:#{pid}:#{start_time}' \; list-sessions -F 'S:#{session_name}'
exit: 0
stdout: ID:912498:1798002588        # identity present, ZERO S: rows
```

Reproduced twice independently on this host. So the fix's premise — that the same empty server
answers the listing — is tmux's own behaviour, not an inference.

**Chosen.** At the `bail!` SITE ONLY, below all three existing arms, ask `observe_server`: a server
that answered and does not list the target is `Killed::AlreadyGone`; nothing answering is
`Unconfirmed`; the target present and the kill still failed is the only thing left for `bail!` to
mean. `session_already_gone`'s four measured wordings and the silence-first ordering that protects
them are byte-for-byte untouched.

**Rejected, and this is why the row said so.** Adding `no current target` to the substring
predicate: `pmtui-codex` refused that route on 2026-12-22 because a diagnostic that names no target
cannot be read as an absence, and a bare match lets tmux's own wording decide whether files get
deleted. The listing answers the same question structurally.

**What this arm does NOT prove.** `AlreadyGone` here does not compare the identity it just received
— deliberately, matching the existing `can't find session` arm — so substitution protection stays in
broker policy (`attest`, `reach_for_removal`). That gap is pre-existing and has its own row; this
change neither widens nor narrows it. `no sessions` is left as `Unconfirmed`: already `Ok`, already
conservative, and widening it needs its own evidence.

`docs/SPEC.md` is unchanged ON PURPOSE. It already requires keeping a job's files only "until a
terminal server says the session is gone", and a live but empty server IS such a server — the code
was out of line with the guarantee, not the other way round.

---

## 2026-12-23 — a well-formed ledger is not corrupt state

pmd's poison path paused a row with "paused after 3 consecutive tick errors (corrupt state?)". The
state was not corrupt. Measured on this machine, on this very session's row:

> `pmd: agent-manager tick error: load agent-loop ledger for agent-manager: parse
> …/state.json: unknown field \`human_held_for\`, expected one of \`created_at\`, … at line 29`

A working copy wrote `human_held_for`; the installed pmd predates that field. The file was valid
JSON with every required field present. The row still paused — correctly — but the human was told
their state might be corrupt, and the obvious response to that message is to repair or delete it.
Deleting a good ledger loses the conversation id, the report generation and every open stop.

**`deny_unknown_fields` STAYS on `AgentLoopState`, and that is the point.** Tolerating an unknown
field would let an older pmd read a newer one's ledger, silently drop the field, and write the loss
back permanently. Refusing is the safe direction. The precedent is already in this file: `CreateSpec`
is `deny_unknown_fields` so "an older far host refuses a field it cannot honour". The defect was
never the refusal — it was the harness diagnosing a cause it could not see.

**Chosen.** The escalation states the symptom and names the reachable cause without asserting it:
"paused after N consecutive tick errors; if the error names an unknown field, this pmd is older than
the state and needs updating rather than repair". The serde error is appended and already names both
the unknown field and the fields this build expects, so a reader identifies version skew on sight.

**Rejected: classifying the skew in code.** A `ledger_is_from_a_newer_build` probe was written — re-parse
as a plain object, keep only known keys, see if it then parses — and dropped. It needs a hand-maintained
list of every ledger field, which drifts the moment a field is added, and the error text already
carries the whole answer. A wrong claim in one string did not justify a classifier.

`a_ledger_from_a_newer_build_is_not_called_corrupt` builds exactly this shape — a valid ledger plus one
unknown key — and asserts the row still pauses, the field reaches the human, and the word "corrupt"
does not appear. Restoring the old wording fails it.

---

## 2026-12-23 — a backlog row outlived its own fix by twelve days

`remote::tests::fleet` carried a row titled "a unit test that only fails inside the full parallel
run", with four observations across three test names and no captured panic. A measurement closed it
without a line of code.

**The dates settle it.** The row and all four observations landed in `0156b4b` (2026-12-09) and the
text was never edited after. `state::test_support::make_executable` landed in `3241165` (#206,
2026-12-21) — TWELVE DAYS LATER — and all three named tests call it today
(`fleet.rs:314`, `:1435`, `:1658`). `docs/decisions.md`, "a stub nobody can exec yet is not a
failure", records the same failure re-run and diagnosed: ETXTBSY from a sibling `fork` holding a
write descriptor across the exec window. The row's own guess was right and someone else fixed it.

**110 post-fix runs, 0 failures**, across default threads and `--test-threads=1`, quiet and under a
32-core fork-churn load, plus 30 full `--lib` runs under load. The counts alone do not close it — a
clean sample is evidence only for the window sampled — but combined with the timeline they do.

**Why four observations produced zero causes, which is the finding worth keeping.** All three tests
sit on paths that DISCARD the spawn error: `remote/fleet.rs` takes `let Ok(mut child) = … else` and
`serve_channel` maps an `ETXTBSY` spawn into a bare `true`. That is CORRECT — a local spawn failure
says nothing about the far side — but it means the panic can only ever read
`left: true, right: false` or "the channel never recorded its child". `Text file busy` never appears.
If this shape is ever seen again, `strace -f -e trace=execve` is the only way to see the errno;
`RUST_BACKTRACE` will not show it.

**Fork exhaustion was tested and ruled out**, by squeezing `RLIMIT_NPROC` until `fork` failed: it
panics LOUDLY at `test_support.rs:33` with a named cause, because `make_executable`'s `cp` is the
first fork in the test. It could never present as the quiet assertion failure the row described.

**Consequence.** Before measuring a flake row, check whether its suspected mechanism already has a
decision entry. This one cost a measurement that a `git log -S` would have answered.

---

## 2026-12-23 — a held seat goes back to the admission gate

A job held on an unreadable receipt kept its queue slot for ever, and `live_child_budget` subtracts
`self.spawn.jobs.len()`. So `MAX_LIVE_CHILDREN` (16) held jobs stopped spawning for EVERY project on
the host, permanently, with no deadline and nothing in `step_spawns` to drop the seat. Reachable
without malice by downgrading pmtui with jobs in flight.

**Chosen.** Past `HELD_SEAT_GRACE_MS` (60s) the held job's phase becomes `Done`, so the existing
`retain` drops it from the IN-MEMORY queue, and it re-enters through `discover_spawn_requests` —
which weighs it against `MAX_LIVE_CHILDREN` like any other request. One `note_once` line says so.

**This is NOT the forbidden fix, and the distinction is the whole point.** The row forbids EXCLUDING a
held job from the budget, correctly: an excluded job stays queued, so when its hold ends it advances
and launches with nothing left to check, breaching the ceiling by N. A DROPPED job has to be admitted
again. `a_released_seat_is_re_admitted_under_the_ceiling_not_around_it` pins exactly that — the freed
seat admits the request that was waiting, and the released one then waits for a slot.

**A SHORT hold still keeps its seat.** 60s is far above a frame (the sibling test drives 150ms frames)
and far below "for ever", so the pre-launch reservation argument the row makes is preserved and
`a_receipt_that_becomes_unreadable_between_two_frames_stops_the_launch` passes unchanged.

**The row's blocking claim was WRONG.** It said releasing the seat means deciding what a held job IS:
"not live, not finished, not re-queueable". The third is false, and it is what kept the row open. A
queue entry is MEMORY; the durable state is the row and the receipt. The broker already resumes a
request it does not hold in memory — that is the documented crash/restart path (`precheck` →
`recover_row`) — and the harvest iterates the REGISTRY rather than `spawn.jobs`, already holding on
the same unreadable receipt and keeping everything. So dropping one job is a restart of that one job,
which is why this is a 37-line change rather than a design project.

**The reporting half closes with it.** The row proposed "a second counter in `step_spawns`, racing
discovery for the one status line there is". Past the grace the case converges on the DISCOVERY hold,
which already has a count and a status line. No second counter.

**Known cost.** 60s is a judgement with no measurement behind it: too short and a transient hold loses
its exact-phase resume and re-runs `precheck` for that one job (harmless); too long and the host stays
stuck for that minute. And a released job whose request FILE was deleted by hand while its receipt is
unreadable is re-adopted only at the next dashboard start — today it sits in the queue doing nothing
instead, so that is not a regression.

---

## 2026-12-23 — a latched decider earns one probe, not a reprieve

The decider latch had NO RESET. `note_success` is the only thing that clears the streaks, and
`spawn_advice` starts no consult while latched — so a latched row could never earn the verdict that
would turn it back on. The flag is persisted, so a restart did not help either. Measured on this
machine's own fleet: `start-up` carried `decider_latched: true` while every later decision escalated
unreviewed, and the only way out was editing `state.json` by hand. The human hit this and reported
it as "the autopilot decider doesn't work on it".

**Rejected first, and the test was right to refuse it.** Dropping the persistence — not inheriting
`decider_latched` on load — argued from `AdviseHealth::warned` being in-memory, so the LOUD half of
the latch is already per-run and persisting the silent half is incoherent.
`a_nonzero_exit_escalates_and_the_latch_never_falls_back_to_blanket_approval` rebuilds the scheduler
and asserts the latch SURVIVES: a restarted daemon that forgot it could consult again and auto-approve
on a transport already proved unusable. Escalating is the safe side.

**Chosen: a time-gated probe, which is not the same thing.** `decider_latched_at` records when the
latch went on, persisted beside the flag so the cooldown does NOT restart with the process — without
that, a pmd that restarts often probes on every start, which is exactly the refused behaviour.
After `SUPERVISOR_LATCH_COOLDOWN_S` (3600) a latched row may spend ONE probe consult. The probe is an
ORDINARY consult through the existing grant, floor and nonce checks; nothing is assumed. A failure
re-latches with a fresh clock, so a permanently broken transport costs one consult an hour rather
than one per decision. Only a usable verdict turns the decider back on, through `note_success`, which
now clears `latched`, `latched_at`, `reason` and `warned` together.

`a_latched_decider_earns_one_probe_after_the_cooldown_and_recovers_on_a_verdict` pins all three
parts: no consult one second BEFORE the cooldown, exactly one consult after it, and a usable verdict
clearing the latch in memory AND in the ledger. Forcing `probing = false` fails it.

**What this does not fix.** A row latched by a build before this one has no `decider_latched_at`, so
`probe_is_due` is false and it stays latched until a human clears `decider_latched` in `state.json` —
which is what `pmd doctor` now tells them. Backfilling a missing timestamp to "now" on load was
rejected: it would hand every pre-existing latch a probe at the moment of upgrade, which is the
forget-on-restart behaviour under another name.

---

## 2026-12-23 — the files a row names are deleted under its lease

`retire` revalidated the launch and the leased `retain` checked it again, but the worktree prune and
the state purge ran BETWEEN those two reads and outside the lease. Every deletion is addressed by
`(root, id)` alone, so all of them belonged to whichever launch held that id at the moment they ran:
a session re-created at the same id and root inside that window had its files cleared.

**Induced, not traced.** The row had only ever been a code trace.
`a_cleanup_cannot_clear_a_session_re_created_while_it_ran` makes the LEASE ITSELF the rendezvous: the
re-creation takes the registry write lease first, the retirement runs on a thread, and the
re-creation writes the new `request_id` and releases in one `WriteLease::update`. With the fix the
retirement is parked on the lease for that whole window and cannot act at all — no timing assumption
anywhere. Without it, the recheck and the entire purge need no lease and run inside the window.
Removing the fix fails it with "the re-created session's state is left alone": the purge had run on
the re-created session's subtree, and the retirement still returned `Ok`.

**Chosen.** `Registry::lease(path) -> WriteLease` hands back the HELD lease and `WriteLease::update`
performs the one `load → f → save` under it. `Registry::try_update` is now `lease(path)?.update(f)`,
so there is still exactly ONE read-modify-write in the codebase and no hand-rolled
load → mutate → save. `drop_row` takes the lease BEFORE `still_the_same_launch` and writes `retain`
through it.

**The claimed blocker was not one.** The row said the lock "cannot be held across" the fs work because
`Registry::update` takes the same lock. It could — nobody had split acquisition from the
read-modify-write. A second `flock` on a second fd would indeed have answered `WOULDBLOCK`.

**Lock ordering: unchanged, because no lock was added.** One lock, acquired in one place
(`src/registry.rs`). A nested `try_update` inside a leased scope cannot hang either: `flock` is per
open file description and the probe never blocks, so it reports `Contended` after its budget.

**The dirty-worktree guarantee is untouched**: the prune still decides `state_kept`, and
`state_kept && !asked_by_a_person` still returns early KEEPING the row. Only the extent of the hold
changed.

**A second loss closed with it.** A contended registry used to purge the state, prune the worktree and
publish a `cancelled` receipt and THEN answer `Retryable`, inviting the caller to repeat it. It now
refuses before touching anything.

**Known cost.** A removal holds the registry write lease across `git worktree remove`, so a
concurrent registry write can wait up to the 100 x 20ms budget and then get the retryable
`Contended`. Not measured on a large repository.

---

## 2026-12-23 — three right refusals are not a broken decider

**Reported by the human: "when I am on autopilot, claude sends me something to input, but the
autopilot decider doesn't work on it."** Diagnosed from this machine's own fleet, not from the code.

`~/.config/pmd/pmd.log` holds the whole answer:

> `pmd: session supervisor disabled for start-up: 3 consults in a row were unusable (last: the
> supervisor declined to decide: This question explicitly revisits the human's 2026-10-11 decision
> … it must be answered by the human, not auto-approved.) — low-stakes decisions now escalate
> without a model verdict; this warning is not repeated`

`start-up`'s `state.json` carries `decider_latched: true`, and the log then shows a stream of
`[escalation:Urgent] start-up: 1 decision needs you`. The decider was switched off, so every
decision reached the human unreviewed. That is the reported symptom exactly.

**THE THREE REFUSALS WERE THREE DIFFERENT QUESTIONS.** A coverage-floor choice, a milestone pick, and
an operator-role question the decider declined because a human owns it. `SUPERVISOR_MAX_REFUSALS`'s
own doc comment says the cap "only matters when a human keeps answering 'keep going' into the same
unanswerable decision" — but NOTHING CHECKED THAT IT WAS THE SAME DECISION. A decider correctly
declining three human-owned questions in a row is the decider WORKING, and it switched itself off for
doing its job.

**Chosen, after `pmtui-codex` refuted the first cut twice.**

- **Only a VALID decline is scoped.** `advice_refused` receives two different failures.
  `Refusal::SupervisorRefused` is the decider doing its job, and a run of those means only "stop
  paying to re-ask THIS decision". The other ten variants are a BROKEN REPLY PROTOCOL — no JSON, a
  wrong nonce, an index out of range, control bytes — and a run of those means the output cannot be
  used whatever was asked, so they count unconditionally, exactly as before. The first cut scoped
  everything: `pmtui-codex` measured three consults that all exited 0 with NO JSON counting 1,1,1 and
  never latching, where the old code latched on the third. That was a regression I introduced.
  `three_unusable_replies_still_latch_even_on_three_different_decisions` pins it; forcing
  `scoped = true` fails it.
- **The key is the SEMANTIC identity, not the question text.** Also measured: ONE worker row with an
  identical question and three different option sets latched the question-only key, and so did
  changing `context_ref` alone. The right keys already existed — `StopDraft::decision_fingerprint`
  (options, context, kind, risk, effect), captured at `spawn_advice` because the draft is gone by the
  time a refusal lands, and `PaneDialog::identity_fingerprint` (nearby context, options, mode/class,
  checked set) for a dialog — with a source tag (`m:` / `d:`) so the two can never collide. NOT
  `stop_ids`: those change on every report, so a verbatim re-ask after a human says "keep going"
  would read as a new decision and never accumulate, which is the one case the cap exists for.

`three_refusals_of_different_decisions_do_not_latch_the_session` reproduces the measured shape;
reverting to the unconditional increment fails it.

**The real over-reach survives, and is recorded rather than built.** Even with a perfect key, a third
proper decline of ONE decision still disables the decider for every unrelated decision afterwards.
Suppressing that DECISION rather than the feature is the better shape and needs its own evidence.

**And the latch was invisible.** `latch_off` prints ONE stderr line, once per run, and `pmd doctor`
never mentioned it. It does now, with the reason as its detail.

**What I got wrong, caught by an existing test.** I also tried making the latch per-run — not
inheriting `decider_latched` on load — arguing that `AdviseHealth::warned` is in-memory, so the loud
half of the latch is already per-run and persisting the silent half is incoherent.
`a_nonzero_exit_escalates_and_the_latch_never_falls_back_to_blanket_approval` rebuilds the scheduler
and asserts the latch SURVIVES, and it is right: a restarted daemon that forgot the latch would
consult again and could auto-approve on a transport already proved unusable. Escalating is the safe
side. Reverted.

**Still open, and recorded rather than fixed.** Nothing clears the flag. `note_success` is the only
reset, and a latched decider starts no consult (`supervisor.rs`), so there is no path back — a row
latched once stays latched for its life. The doctor check therefore does NOT promise that a restart
helps; it names `state.json`. A reset verb is a product decision.

---

## 2026-12-23 — three backlog rows were decisions, not defects

Closing a backlog row by DECIDING it, not by patching it. Each of these had every mechanical route
already refuted in its own text, so leaving them open invited a later agent to rebuild something
that was measured wrong.

**A mixed report still asks twice, and that is the chosen trade.** Human-owned stops park first;
once answered, `stops.rs:170` schedules a decider review of the ordinary siblings without waking the
worker, so a sibling the decider cannot settle escalates afterwards as its own park. Batching them
into one interruption requires escalating those siblings ALONGSIDE the human-owned stops — which
means never consulting the decider for any sibling of a human-owned stop. The human chose to KEEP
THE DECIDER REVIEW (2026-12-23) and accept the second question: an auto-settled sibling is worth more
than a saved interruption. Do not "fix" the second park; it is the price of the first.

**A multi-stop escalation's later questions stay out of the decider's situation.** `project_situation`
quotes `DecisionRecord.summary`, the FIRST question only. All three obvious routes are refuted and
two were built: rendering the rest from `asked` bypasses the 2,000-character history detail cap
(`asked` holds fingerprints); a bare sibling count was built and REVERTED after a review measured it
pushing a real context line out of the 2,048-byte situation budget for no verdict benefit; and the
per-stop decider runs cannot be joined back to a `DecisionRecord` — no stable `stop_id` join, `seq`
is the consult sequence, and timestamps are not unique. What remains — a combined display excerpt
built at WRITE time against one fixed per-record budget — is gated on a decider need NOBODY HAS
DEMONSTRATED. It stays unbuilt until a verdict is shown to turn on it.

**The UI gallery's 78-column floor is a harness limit, and the product is correct.** The harness
drives real keys and asserts the text each surface shows; a narrow card sheds the `Restart` chip the
test clicks while the keybar still offers `r` key-only, so the ACTION stays reachable and only the
click target goes. Running below 78 columns would mean deciding, for about fourteen surfaces, what
the correct narrow rendering is — that is UI design work, not test plumbing, and conditioning the
first stage made a second fail at once. The human chose to KEEP THE DOCUMENTED FLOOR (2026-12-23).
`pmtui-ui-testing` already states it with the exact measurements: 76 columns fails and 78 passes at
either height. Do not reopen this as a mechanical fix.

---

## 2026-12-23 — a mid-word wrap closes the floor too

`PaneDialog::authority_text` joins a wrapped question's continuation rows with a SPACE, which
rebuilds a word-boundary wrap and never a mid-word one: ` Shall I pub` / ` lish the change now?`
joins to `Shall I pub lish the change now?`, and `hard_floor_hit_in` finds no `publish`. An
`AutoFlow` session would then answer a publish dialog from the decider instead of escalating it —
the same end state the wrapped-question fix closed, reached by a narrower pane.

**The backlog called this a choice between two wrong answers, and it is not a choice.** Each join is
wrong alone: no space rebuilds the mid-word wrap and welds every word-boundary one
(`…release to the` + `production registry?` gives `theproduction`). But the authority floor is a
ONE-WAY SAFETY GATE that already over-reads on purpose — reading every row rather than the question
alone is the previous entry in this same family — so it takes the UNION. A marker in EITHER
reconstruction closes the gate.

**Chosen.** A separate `PaneDialog::floor_text`, used by the four `hard_floor_hit_in` sites
(`dialog_advice.rs` x2, `stops.rs`, `drive.rs`). `authority_text` is UNCHANGED, because
`dialog_advice.rs:65` hands it to the decider as the consult's question and that has to stay a
sentence someone can act on. `a_mid_word_wrap_still_reaches_the_floor` pins the new case and
`the_union_keeps_a_word_boundary_wrap_readable_to_the_floor` pins the one a no-space swap would have
broken. Collapsing `floor_text` to `authority_text` fails the first.

**Cost, accepted.** The gate can now close on a word no pane ever displayed — `theproduction` is not
a marker, but a weld could manufacture one. That is the safe direction for a floor whose failure mode
is letting a release through, and it needs no pane width, which the row had assumed was the only way
out.

---

## 2026-12-23 — a consult's reap is cleanup, not evidence

`docs/review-backlog.md` carried "five decider reaps still act on `Err` alone" and prescribed
guarding four `supervisor.rs` `terminate` calls against `Killed::Unconfirmed`. The reads were right;
**the prescription was wrong**, and acting on it would have been a regression.

**Why none of the four is guarded.** Each already holds its own evidence and terminates as cleanup
AFTER it: a passed deadline, an `Orphaned` observation, an unreadable done-signal, or an exit code
read from the signal. So `Unconfirmed` cannot make a recorded outcome false — unlike `remove`,
`abort`, `fork_core.rs:523` and `daemon/reap.rs`, where the kill ITSELF was the claim. A genuine
`Err` still gates all four, and a replacement NAMESAKE can still be killed by any of them: `Killed`
rules out silence, never substitution.

**Nor is `Unconfirmed` exempt from the streak, which is what I tried next.** I proposed carving it
out of `advice_failed` the way the frozen branch carves out an attach, reasoning that an unreachable
socket would latch the decider off in three consults. `pmtui-codex` refuted it on two counts.
`advice_failed` is this session's consult-DELIVERY circuit breaker and a transport fault is exactly
what it exists to count; and a kill can also fail after a genuine no-result or after a successful
exit, which nothing at these sites can tell apart, so the exemption would suppress real failures.
The premise was wrong too: `ensure_session` runs before `advise_step` and treats an unreachable
worker as absent, so a continuously lost socket does not need three timeouts to latch — a failure to
spawn latches immediately.

**What the review found instead: three strings that were false.** Each was measured in a scratch copy
of the scheduler, not read.

- **"no answer within {N}s" is about COLLECTION, not production.** The deadline check runs BEFORE
  `observe`. A valid nonce-bearing verdict with exit 0, written before the clock passed the
  deadline, still recorded this and still counted streak 1. Now reads "no answer **collected**
  within {N}s".
- **The frozen branch overstated the attachment.** `frozen` records that a freeze was granted ONCE,
  not that a human held the pane for the allowance. An attach at +10 and a detach at +11, left to
  expire, told that human they had been attached for longer than 210s. Now reads "the deadline was
  extended once for an attached human and still expired after {N}s", and the reason is independent
  of whether the kill was confirmed.
- **`Orphaned` does not mean the session died.** It also covers a present-but-unparseable
  done-signal on a perfectly live session (`tmux/driver.rs`). "the consult session died without
  recording an exit code" is a claim this arm cannot make; it now reads "the consult recorded no
  usable exit code".

**What landed.** `reap_consult` centralises the four calls, keeps `Unconfirmed` NONBLOCKING, and
emits one terse `pmd.log` line naming the session and tmux's own detail — the only breadcrumb for a
leaked `pmsup-*` pane, since the consult's shell `timeout` and the `OWNED_PREFIXES` sweep bound that
leak on a REACHABLE socket and promise nothing about an unreachable one. The line deliberately does
NOT describe what the tick recorded: logging precedes persistence, and a dialog input-lock retry can
re-park and log the same session again. `an_unconfirmed_reap_does_not_change_what_a_timed_out_consult_records`
pins the contract; mutating `reap_consult` to refuse on `Unconfirmed` — the backlog's prescribed fix
— fails it.

**Consequence.** Do not widen the `Killed` guard to these sites by analogy with the guarded ones. The
test is there to make that patch fail rather than merely look wrong.

---

## 2026-12-23 — a shortfall is a ratio, not a count

`state::turn_signal_health` called a row `Partial` when `report_generation - turns >
TURN_SIGNAL_LAG_MAX` (5). That slack is ABSOLUTE, so it is a lifetime allowance, not a rate: a
session that misses five turn ends in its first week is still `Partial` a year later, however many
turns it has signalled since.

**Evidence.** The repository's own fixture is 661 turns against 668 reports — seven missing, 98.95%
present — and the absolute rule called it `Partial`. `src/job_engine/drive.rs:591-594, 628-632`
then tells the human "pmd misses most turn ends … restart the session", which is false by two
orders of magnitude and asks for a restart that fixes nothing.

**Chosen.** `Partial` now needs BOTH conditions: more than `TURN_SIGNAL_LAG_MAX` missing AND the
shortfall at or above `TURN_SIGNAL_SHORTFALL_NUM / TURN_SIGNAL_SHORTFALL_DEN` (1/5) of the reports.
A short session keeps the absolute floor, so a 1-of-20 row is still `Partial`; a long one is judged
on its rate. `a_long_session_missing_one_percent_of_its_turns_is_healthy` pins 661/668 `Healthy`,
1/20 `Partial`, and the 80/81-of-100 boundary. Both mutations are killed: dropping the ratio fails
the new test, dropping the absolute floor fails three older ones.

**Rejected.** Widening `TURN_SIGNAL_LAG_MAX` — it moves the lifetime cliff without removing it. A
windowed count over the last N reports is the better instrument and was not taken: it needs
per-report history that `AgentLoopState` does not keep, so it is a storage change, not a predicate
change.

**WHAT THE RATIO DOES NOT FIX, measured by `pmtui-codex` against the compiled classifier.** The
ratio is a LIFETIME ADVISORY THRESHOLD, explicitly chosen at 20% and UNCALIBRATED as a detector of a
present failure. Three holes survive it, and the first cut of this entry claimed otherwise:

- **The wording was still false where the ratio first fires.** 80 bytes against 100 reports
  classifies `Partial`, and `drive.rs` then said "pmd misses most turn ends". 20 missing of 100 is
  not "most". So the ratio alone did not make that sentence true — the SENTENCE had to change, and
  it did: the stop now reports the two counts and says the agent may be mid-task, instead of naming
  a cause and ordering a restart.
- **A present outage takes hundreds of reports to surface.** From 1000/1000 with no further bytes,
  1000/1249 is still `Healthy`; 1000/1250 is the first `Partial`. And if the outstanding wake
  produced no report either, NEITHER counter advances, so even that crossing never arrives.
- **A recovered deficit persists.** The reverse of the same arithmetic: a session that failed and
  then recovered keeps its shortfall.

**So the diagnosis now checks the one fact it can prove.** `turn_count_at_nudge` is the byte count at
the nudge this debt belongs to (`nudge.rs:194-201`), and it needs no new history. `Partial` is
attributed to the hook ONLY when `turns <= turn_count_at_nudge` — a true "none since the nudge".
An ADVANCE means the hook fired for the very turn the ceiling is about, and an ABSENT baseline
cannot support a no-advance claim at all; both fall through to the generic "has not reported" stop,
which is true whatever the cause. No advance still proves nothing on its own — it cannot separate a
still-running turn from a failed hook — which is why the wording reports counts rather than a
verdict. 661/668 does not prove the agent went quiet either.

**THIS BRANCH IS REACHABLE, AND THE FIRST CUT SHIPPED A FALSE CLAUSE WITHOUT IT.** I argued the gate
was dead — if the count advanced the turn ended, so the hold would be over — and `pmtui-codex` traced
the path that refutes it: `report_debt_backstop` runs at `drive.rs:406` and RETURNS before the byte
is consulted at `:423`, so the ceiling fires with `turn_finished_since_nudge()` TRUE whenever
`idle_confirmation_ready` never gets two matching captures. The repository's own intermittent-hook
test was exactly that state — the signal grew from 0 to 1 AFTER the nudge — so the stop told the
human "pmd saw no turn end" about a turn pmd had seen end. The test is now split: one case seeds the
byte BEFORE the nudge as a true unchanged control, one grows it after as the counterexample, and one
clears the baseline. All three mutations are killed in both directions.

---

## 2026-12-23 — a turn-end signal is advisory on codex

`pmd doctor` ran `inspect_turn_signal` on every row and warned when the signal lagged. On codex it
warned on rows that cannot do better: codex reports a turn end through its `notify` hook, and
pmtui's own hook is the only thing that writes `turn-complete`.

**Evidence.** The laptop ran five real codex sessions (codex `0.179.0.1081`, pmtui at `11667c3`),
each a fresh Standard session on its own socket and scratch registry. 0 of 5 missed: every run
wrote a `conversation-id` that matched the thread id of that run's newest rollout file, and
`turn-complete` was 1 byte in all five. So a codex row's turn signal is not unreliable on a fresh
first turn — but it is also not pmd's to repair, because the engine is the authority
(`docs/DESIGN.md`, "Codex identity").

**Chosen.** `inspect_turn_signal` takes the expected `Engine` and returns a PASS on
`Engine::Codex`, carrying BOTH counts and distinguishing an absent signal from an unreadable one:
"turn-end signal is advisory on codex (1 fired, 40 reports)", "(none yet, 7 reports)", or
"(unreadable: …, N reports)". What goes away is the warning that asks the human to act; the numbers
stay.

**A PASS THAT DROPS THE DENOMINATOR HAS THROWN THE EVIDENCE AWAY.** The first cut printed the byte
count alone through `unwrap_or(0)`, and `pmtui-codex` showed what that costs: 1-of-40 and 1-of-1
read identically, and a metadata error read as "never fired". The byte still matters on codex even
though the scheduler disregards it — the Monitoring view consumes it (`view/agent_loop.rs:202`) and
the same `notify` writes the resume identity (`worker/launch.rs:714`). A missing identity is checked
at ITS OWN sink, never inferred from a missing byte here.

**The 0/5 is narrower than it looks.** It measures FRESH FIRST TURNS. Resumed sessions, long turns
and tool-using turns, and Autopilot under pmd are not covered by it.

**Also measured, and not acted on.** Option 3 of codex's "Hooks need review" dialog is labelled
"hooks won't run" and does NOT stop pmtui's notify hook — only the user's and plugin hooks are
skipped. That dialog returns on EVERY codex launch, so an unattended Autopilot codex launch waits
behind it until a human answers. pmd escalates it (v0.3.32), so the human is told. Answering it
automatically is NOT taken: it is a trust decision, and auto-approving codex trust is forbidden
(`docs/DESIGN.md`, "Trust boundaries").

---

## 2026-12-23 — Esc dismisses a refusal before it quits

A remote row refuses the writes that belong to its host (`e`, `w`), and the refusal is a STATUS
LINE: no overlay opens. `Esc` on the dashboard set `should_quit`, so the press right after a
refusal dropped the reader out of the TUI.

**Evidence.** Measured twice on the real fleet, from the laptop's dashboard against this devbox.
With the selection on a remote row, `e` gives "the decider engine + model belongs to devbox — press
Enter to open pmtui-claude there…", 0 overlays open, and ONE `Esc` exits pmtui at once. The laptop
reported reading the line as a question and answering "no" with `Esc`. It lost its own dashboard
the first time.

**Chosen.** In `Normal` mode `Esc` clears a non-empty `App::status` and quits only when there is
nothing to dismiss. The rule is on the STATUS, not on `e` and `w`: every "belongs to `<host>`" line
has this shape, and so does every other refusal. `q` is untouched and still exits in one press, so
no one loses a fast quit. This is the same shape as `q` closing the help overlay — one reflex press
must not drop you out, a second one still does.

**Rejected.** A dismissable overlay for the refusal: heavier, and it would capture `Enter`, which on
a remote row already means attach — the very action the refusal points at. Special-casing `Esc`
after `e` and `w` alone: it leaves the same trap on every other status line.

**Known limit, REPRODUCED in real tmux by `pmtui-codex`.** A status the pane never draws leaves the
first `Esc` doing nothing visible. At 80x24 a scratch settings-parse status was on screen; at 80x7
the only text was "Terminal too small (80x7) * min 24x8", the first `Esc` left the pane
byte-identical, and the second exited. The keybar's own drop (`keybar.rs:477`, a status with too few
columns to read) is a second route to the same place. STALENESS IS NOT THE MECHANISM for either:
`status_is_stale` is consulted only in `keybar_layout`'s non-`Normal` arm. Severity is low and `q`
works, so no overlay was added. Lifting it means scoping the dismissal to the status the last frame
actually DISPLAYED — the width alone does not answer that, because the drop depends on what the
chips took.

---

## 2026-12-23 — silence is not an orphan

**Decision.** `tmux::observe` replaces its `is_alive` call with `observe_server`, compares the
answering server against the identity the launch recorded in `StepHandle.server`, and reports a new
`Observation::CannotObserveYet` when nothing trustworthy answered. `supervisor.rs:658` takes that
variant in the SAME arm as `Running`: re-park, consume nothing, move no deadline, count no failure.

**Evidence.** `pmtui-codex`, 2026-12-23. `TmuxDriver::is_alive` runs `tmux has-session` and returns
`Ok(status.success())` (`real.rs:775`), so an unreachable socket answers `Ok(false)` exactly as a
session that really ended does — and `observe` called both `Orphaned`. For a decider consult that
abandoned the run BEFORE its deadline, escalated a question that was still valid, and incremented
`no_result_streak`; three of those latch the decider off.

**ONLY A MATCHING NONEMPTY IDENTITY MAY SPEAK FOR THIS LAUNCH**, which is why this is not simply
"retry on `Unasked`": a replacement server listing the session absent is definitive only about
ITSELF. A mismatch, a missing identity on either side (`None`/`None` included), a server that did not
answer, and a probe that could not run all mean "ask again". Presence is treated the same way in both
directions — an unverified server reporting the session PRESENT does not make it `Running` either.

**A swap, not a second probe.** Keeping `is_alive` and adding `observe_server` would be a second
observation of the same socket, able to overturn the first — the shape `pmtui-codex` objected to when
the redundant liveness call was removed from the harvest. `observe_server` answers presence and
identity in ONE connection, and `handle.server` is what the launch's own `new-session` reported.

**The done-signal still outranks everything.** The first read short-circuits and the second happens
before either `Orphaned` or `CannotObserveYet` is returned, so a wrapper exit landing DURING the tmux
call wins immediately. A done-FILE I/O fault still propagates as `Err`, kept distinct from a probe
error, because the caller reports an unreadable signal rather than retrying.

Three mutations, each caught by a named test: dropping the identity comparison and collapsing
`CannotObserveYet` into `Orphaned` each fail `a_replacement_server_saying_absent_is_not_an_orphan`
and `an_unverifiable_identity_is_not_an_orphan`; skipping the second done-signal read fails
`an_exit_written_during_a_replacement_observation_still_completes` and the pre-existing
`observe_wins_race_when_signal_written_during_liveness_check`.

**A FIXTURE THAT DOES NOT LOOK LIKE A LAUNCH HIDES THE BEHAVIOUR UNDER TEST.** Four existing tests
flipped to `CannotObserveYet` because the shared `handle()` helper recorded `server: None`, which is
unverifiable by the new rule. The fix was to make the FIXTURE faithful — `FakeDriver::spawn_step`
records `FAKE_SERVER` — not to weaken the guard to accept an unverified server, which would have
undone the change while leaving every test green. `pmtui-codex` independently confirmed that call and
ran all 13 driver tests.

**Consequence a later change must respect, and the "expiry still escalates" promise is NARROWER than
I first wrote it.** This does NOT bind the deadline's own name-based kill to a server; that remains
the separate identity-binding work. `pmtui-codex`, qualifying the claim: `supervisor.rs:615` restores
`inflight` and returns `Err` when `terminate` itself errors, so persistent GENUINE termination errors
can still prevent the normal timeout escalation — an `Ok(Unconfirmed)` cannot. A replacement NAMESAKE
can also be targeted at expiry by that same unverified `terminate`. Both predate this change, and the
observation fix does not establish safe reaping: it only stops an unreachable socket being read as an
exit. Never make a successful reap a precondition for escalation.

## 2026-12-23 — a name across hosts is refused with the id, like a name at home

**Decision.** `send_across_hosts` keeps the whole `HostAnswer` instead of only `.registry`, and when
no far session's id matches the address but one or more are NAMED it, refuses with the id to use —
qualified as `<id>@<label>` — through the same `name_hint` the local arm now calls. The refusal sits
ABOVE the hop ledger and the reply invitation.

**Evidence, measured from a SECOND MACHINE.** The pmtui on the laptop ran both probes against
`36b7112` and reported the documents: `--to pmtui-claude@<host>` gave exit 1 and
`"detail":"pmtui-claude is gone from the list"`, while `--to agent-manager@<host>` gave exit 0 and
delivered. Its listing shows this session as id `agent-manager`, name `pmtui-claude`, live. So a
sender was told a LIVE peer was dead, on a name that host itself publishes. The local arm has
answered a name with its id since it was written (`message_cli.rs`), so the two surfaces had drifted.

**AND THE SAME PROBE FOUND THE HOP SPEND, though NOT in the form I first wrote.** The refused
by-name send reported `hop 1` and the delivered send right after it `hop 2`, and I read that as one
budget being spent. `pmtui-codex` corrected it: `hop_path` keys the ledger by the WHOLE address, so
`pmtui-claude@host` and `agent-manager@host` are SEPARATE files and those two numbers cannot be
compared. What the probe does establish is that a refused address wrote a hop ledger of its own at
all — a budget spent on a send that never happened.

**AND THE HINT CAN STILL POINT AT THE WRONG PEER.** `pmtui-codex`: a hidden JOB whose id equals a
visible peer's display name is not in the listing, so "no session with that id" is read from a
document that cannot establish it, and the hint then names a different, real peer. Accepted, because
the answer is strictly better than "is gone from the list" and the alternative needs the far host to
report its job rows — a wire change. The limit is recorded so nobody reads the hint as proof. The local arm states the rule it broke: a job is "refused HERE — before the hop ledger, so
it costs no budget". Putting this refusal above the ledger closes both findings at once, and the
ledger still advances for a send that was actually ATTEMPTED, which is the runaway it bounds.

**No second round trip.** `fetch_document` already returns the far listing one line above, and
`SessionSummary` carries the normalized `name` beside the `id` (`src/view/summary.rs:27,31`); the
sessions were simply discarded. An older far host that omits `name` degrades to today's behaviour.

**GATED ON A NAME MATCHING, not on the id being absent.** Refusing every absent id would also change
the answer for a genuinely missing session and for a far CHILD JOB, which the listing omits by
design — two behaviour changes nobody measured.

Pinned by `a_cross_host_name_is_refused_with_the_id_and_spends_no_hop`, which asserts the id appears
host-qualified, that "gone from the list" does not, that no invitation was recorded, and that no hop
was spent.

## 2026-12-23 — a failure prints evidence from the moment it failed

**Decision.** `autopilot_dial`'s `fx.up` / `rows_up` / `turned_on` assertions print a pane captured
at their own stage, and `ui_gallery::await_pane` reports every distinct pane its poll saw instead of
one capture taken after the wait failed.

**Evidence, and it invalidates a diagnosis already in this repo.** `autopilot_dial` printed
`off_pane` for all four early assertions, and `off_pane` is captured after
`sleep(CADENCE_S * 5 + 10)` — 35 seconds. `pmtui-codex` corrected my first wording: that sleep runs
UNCONDITIONALLY, not only once those assertions pass. What short-circuits on a false is the later
STAGES, so nothing meaningful happens during those 35 seconds and the pane printed for a `turned_on`
failure is at best that stale. `docs/review-backlog.md` called a
pane from one such failure "the one piece of evidence still worth its weight" and read it as "pmd
nudge text where `a-loop → Autopilot` belonged". That reading was never supportable.

`await_pane` polled `capture_tail` every 100 ms for five seconds and dropped all fifty, then
captured once more after the wait failed. A failure therefore could not distinguish "never rendered"
from "rendered, then scrolled away" — which is exactly the question three refuted hypotheses spent a
CI failure trying to answer.

**Neither is a behaviour change, and both are the cheapest kind of fix there is**: the instrumentation
already ran and the evidence was being thrown away. Same shape as `PM_TEST_TRACE`, which was
implemented, documented as load-bearing, and switched on nowhere — though it is not FREE, as I first
claimed: `pmtui-codex` points out it spawns a `list-sessions` per sweep even on a green run. Cargo
only PRINTS captured stderr for a failing test; the probe itself still runs.

## 2026-12-23 — an unsent draft is not an agent working

**Decision.** `HoldReason::Draft` ("your unsent draft") is reported when a non-idle pane is idle but
holds the human's own text. `busy_pane_recheck` takes the reason as a parameter, and `nudge` keeps
the styled capture it was already taking instead of discarding it through `styled_activity`.

**Evidence.** `send_gate.rs:106` maps `Idle + claude_draft_in_box` to `PaneActivity::Busy` — correct
for the SEND GATE, which must not type over a draft — and the feed then rendered that through
`HoldReason::Busy`, whose label is "agent working". So a session doing nothing, holding text its
human had not sent, was reported to that human as a working agent.

**THREE SITES, NOT ONE, AND A DIALOG IS NOT A DRAFT — both found by `pmtui-codex` after the first
cut.** `drive.rs:326` and `stops.rs:413` hardcoded `Busy` ahead of the nudge path, so the first
version reached only one of the three places a hold is written; my own new test failing with
`Held(Busy)` was the proof. All three now call one `styled_hold`, which captures the styled frame
once and diagnoses it there.

`styled_hold` orders DIALOG FIRST, the way `classify_pane_styled` already does. `pmtui-codex` linked
the branch library and fed it a boxed dialog drawn in ordinary foreground rather than dim:
`dialog=true, send=Busy, executing=false, draft=true` — exactly the triple that yielded `Draft`, so a
dialog visible at the final nudge recheck, or when `stops` retries an answer, displayed "your unsent
draft". Typing stayed blocked, so it was a wrong LABEL and not a wrong action.

**And `Draft` requires NOT EXECUTING**, because a streaming Claude with queued text also satisfies
`claude_draft_in_box` — the exact mirror of this bug, and the fix would have introduced it.

**`tmux::styled_activity` IS GONE.** Discarding the styled frame was its only job, and that is what
made every non-idle hold call itself `Busy`. Coverage found it: once all three sites moved to
`styled_hold` it had no callers, and `send_gate.rs` fell below the per-file function bar.

**Two of this entry's tests first passed VACUOUSLY, and both were caught by mutation rather than by
reading.** The scheduler-level dialog test asserted "not `Draft`" on a path where `park_dialog` runs
first, so the tick Escalates and no hold exists to be wrong about; it now exercises `styled_hold`
directly, with inline assertions that the fixture really is both a dialog AND a draft match. A
negative assertion about a record that may not exist proves nothing.

**The two warnings at `nudge.rs:145` are respected, and they are why this is the shape it is.** The
captures are NOT reordered: the plain one still comes first, and it is still the only thing
fingerprinted, because `pane_progress_recheck` compares that against later plain captures and a
spurious difference reads as progress and resets the stall clock. The styled text is only READ, for
the draft predicate. A styled-capture error still classifies `Busy`, exactly as `styled_activity`
did.

## 2026-12-23 — a stub that keeps drawing a dialog is not a stub

**Decision.** The multi-choice stub in `tests/integration/job_scheduler.rs` clears the screen and
prints `submitted` when the selection lands, instead of leaving the drawn dialog frame up for the
five seconds it then sleeps.

**Evidence.** `sweep_until` ticks, THEN checks `done()`, then sleeps 300 ms. So if the stub has not
yet written the selection file when `done()` is first checked, the next tick re-read a pane still
showing a live dialog and could escalate over `last_status`. A real agent stops drawing its dialog
the moment it is answered; the stub did not.

**The risk was named and then MEASURED rather than deferred.** The subagent that found this flagged
that if the "options 2, 3" audit were written by a post-submit tick re-reading the pane, clearing the
frame would turn a flaky test permanently red. It is not: the single test passed 6 of 6 runs with the
change. That was ten minutes of measurement against a caveat that would otherwise have sat in the
backlog indefinitely.

## 2026-12-23 — a contended lock is not a live owner, on pmtui's side too

**Decision.** `daemonctl::ensure_pmd_with` and `takeover::claim` take the socket-owner and
single-instance locks through `lease::acquire_with_retry` instead of a bare `try_acquire`.

**Evidence.** `flock` is held per OPEN FILE DESCRIPTION, and `docs/decisions.md` already records the
mechanism under "a stub nobody can exec yet is not a failure": `cargo test` — and the dashboard,
which forks a tmux child on practically every frame — forks children that inherit an open descriptor
and keep it until they exec. So a lock that is genuinely free reads as held for microseconds.
`src/lease.rs:215` names this as a deliberate residual race "mitigated on the OTHER side, by
`acquire_with_retry`" — and pmtui was the side that never did.

**THIS WAS A PRODUCTION HAZARD, not only the test flake it was filed as.** `App::ensure_daemon`
passes the REAL `socket_owner_lock_path` into that bare `try_acquire`, so a transient inherited
descriptor made it answer `socket <x> belongs to another registry` and start no daemon at all —
autopilot on, nothing driving. `pmd` already retried on this exact path with the same three attempts
and 50 ms (`bin/pmd.rs:441`); the asymmetry was the bug.

**What the two backlog rows got wrong.** `pmd.rs:744` prescribed a per-process socket suffix; both
locks that test takes are already unique per run, so the rename would have changed nothing — and my
own correction to it stopped one step short, saying a concurrent holder "should not be able to name"
that tempdir path. It does not need to name it; it inherits the descriptor. The `takeover.rs:268`
row prescribed `lsof` on failure, which cannot work: the holder releases at `exec` microseconds
later, so the `lsof` would come back empty every time and read as a refutation.

## 2026-12-23 — a reaped count means a kill this process made

**Decision.** `reap_owned_sessions` and `sweep_orphan_loops` count only `Killed::Confirmed`.
`Unconfirmed`, `AlreadyGone` and `Err` are all excluded. The log wording does not change, because
counting `Confirmed` is what makes "reaped" and "swept" true.

**Evidence, and it corrects my own reasoning.** Both filtered on `terminate(…).is_ok()`, and
`Unconfirmed` is an `Ok`, so `pmd: signal received — reaped N owned session(s)` and
`pmd: startup reaped N stale supervisor session(s)` could claim sessions nothing killed. I recorded
this as not worth fixing, on the grounds that the sessions came from `list_sessions()` on the same
driver moments earlier. `pmtui-codex` refuted that on 2026-12-23: listing moments earlier proves only
that the pane existed THEN. It asked for the metric to be fixed and the control flow left alone,
which is what this does — both reapers still ATTEMPT every session they own, and no late cleanup
retry was added.

**`AlreadyGone` is excluded too, and that is the half a `kill_is_settled` filter gets wrong.** A
server answering `can't find session` means something ENDED that session; it does not mean this call
did. `pmtui-codex` offered counting settled with a relabelled line as the alternative; counting
`Confirmed` keeps the existing wording honest, so the wording stayed.

Two mutations. Restoring `.is_ok()` fails `a_kill_that_proved_nothing_is_not_counted_as_reaped`.
Counting `kill_is_settled` instead ALSO fails it — but only after the test grew a second case: the
first version scripted a kill that reaches no server, which both predicates exclude, so the settled
mutation survived unnoticed. A TEST FOR AN EXCLUSION MUST EXERCISE EACH THING EXCLUDED.

**What this does not do.** An outcome filter cannot stop a kill landing on a SUBSTITUTED server. That
is the identity-binding work, and `pmtui-codex` named the distinction when it asked for this.

## 2026-12-23 — a discard that proved nothing keeps the row

**Decision.** `fork_core::discard` refuses on `Killed::Unconfirmed` as well as on `Err`, with a
distinct message for each.

**Evidence, and it is the function's OWN stated contract.** `discard`'s doc says a terminal that
cannot be stopped keeps its row, "because removing the row would hide a live process". An
`Unconfirmed` kill is precisely that case wearing an `Ok`: nothing answered at that address, so the
forked child may still be running — and acting on it removed BOTH the staged row and the state
directory the fork reserved, hiding the live process exactly as the contract forbids. The guard and
its message shape come straight from the `Err` arm that was already there.

Mutation: disabling the settled check fails `a_fork_whose_kill_proved_nothing_keeps_its_disabled_row`,
which asserts the row stays disabled, the reserved state directory survives, and the status names
which of the two refusals it was.

**THIS ENTRY CORRECTS A FALSE CLAIM IN "an abort that proved nothing records nothing" (2026-12-22),
and in PR #226.** That entry said `fork_core.rs:523` "is not a file in this repository", and narrowed
the backlog row from ten call sites to five on that basis. The claim was wrong: the file is
`src/bin/pmtui/fork_core.rs`, and the check that produced the claim looked for
`src/bin/pmtui/app/fork_core.rs` — a path the row never gave. The site is real, it is destructive, and
of everything that row named it has the clearest cost story after `abort`. The narrowing to five
stands for the rest; the count was six.

**The lesson the next agent should take.** A "that file does not exist" result is only as good as the
path it was given, and a wrong path answers the same way a retired file does. Check with a NAME
search before concluding a call site is stale: `grep -rn "fork_core" src` would have found it
immediately, and an `ls` of a guessed directory did not.

## 2026-12-22 — an abort that proved nothing records nothing

**Decision.** `JobScheduler::abort` routes both of its kills through a new `settled_kill`, which
refuses on `Killed::Unconfirmed`. The decider-consult reaps in `supervisor.rs` and `fallback.rs` are
deliberately NOT changed.

**Evidence, from the code rather than a reproduction.** `abort`'s own doc comment states its purpose:
it "terminates the unified terminal SO THE AGENT CANNOT KEEP EDITING". It then calls
`write_driver_end(… ExitReason::Failed …)`. An `Unconfirmed` kill means nothing answered at that
address, so on that path `abort` records an end for a terminal that may still be running and the
agent keeps editing — the same class of lie as publishing `cancelled` for a live child, which
"a kill nobody answered is not a kill" closed on the removal path.

**Refusing strands nothing, which is why this one is safe to widen.** Both callers already treat an
`Err` conservatively, and neither needed changing: `daemon/mod.rs:233` takes `.is_ok()` and KEEPS the
runner for a later retry, with a comment saying the residency hint is invalid "even if aborting an
in-flight worker fails and the runner must remain for a retry"; `:338` logs "could not stop old root"
and RETURNS rather than rebuilding a driver over a root it could not stop. The guard makes those two
paths reachable for a reason they were already written to handle.

Mutations: dropping the settled check, and leaving the loop session unguarded while keeping the
ephemeral worker guarded, each fail
`abort_refuses_when_nothing_proved_the_loop_session_was_killed`. `FakeDriver::unconfirmed_terminate`
is new and LEAVES THE SESSION ALIVE, because an `Ok` that killed nothing must still read as running.

**WHY THE OTHER FIVE CALLERS ARE LEFT ALONE, and this is the part a later change must respect.** The
backlog row names ten sites as one defect class. They are not one change. `fallback.rs:86` and
`supervisor.rs:615, :672, :684, :696` reap a short-lived DECIDER CONSULT, where acting on an
unconfirmed kill leaks a pane and may repeat a decision — it does not destroy work, answer a parent,
or record a session's end. That is a different cost, and widening a guard across ten sites on the
strength of one site's reasoning is what `docs/review-backlog.md` exists to stop. Each of the
remaining five wants its own evidence about what the wrong answer costs there.

## 2026-12-22 — a kill on a stranger is not a kill

**Decision.** `reach_for_removal` no longer treats a matching socket NAME as proof that the terminal
it is about to kill belongs to the row. In the `Endpoint::At(_)` arm, a row whose launch recorded a
server identity is checked against `observe_server` through `attest`: `StillRunning` and
`ThisLaunchIsGone` proceed, and `AnotherServer`, `Unverifiable` and `NobodyAnswered` refuse. `attest`
and `Attested` widen from `pub(super)` to `pub(crate)` so ONE function decides what an identity match
means; the comparison is not reimplemented here.

**A ROW THAT CANNOT BE VERIFIED STAYS UNREMOVABLE THROUGH ORDINARY `remove`, AND THAT IS THE SHIPPED
ANSWER.** Asked directly whether this strands such a row for ever, `pmtui-codex` answered yes, say so
explicitly, and ship the refusal: retain the row, the checkout, the branch, the runtime state and the
parent receipt, and NAME what was kept and its paths. Two alternatives were offered and BOTH REJECTED
— an address-only fallback for rows with no identity, and a human "remove anyway" confirmation — on
one ground: neither supplies the missing identity, and while an operator may consent for their own
row, the NAME may identify someone ELSE'S live terminal. The refusal does not advise a relaunch and
never backfills identity from whoever occupies the address now.

AND THE FORGET VERB IS NOT A PREREQUISITE. The backlog row this closes said refusing an operator's
explicit removal "needs a verb that forgets a row while keeping its artifacts, which does not exist",
and that was the reason the behaviour stood. `pmtui-codex` answered it directly: ship the refusal
without it. The forget spec stays refused → "a forget verb was specified three times and is still not
buildable"; what replaces it here is a refusal that NAMES the kept paths, so a person can act on the
artifacts by hand.

**Evidence.** `pmtui-codex` reproduced the loss this closes: against a STABLE replacement server with
no same-named pane, the kill answers `AlreadyGone`, `kill_is_settled` is satisfied, and the removal
takes a live job's checkout and row. No kill succeeded and there was no probe-to-kill race, so "a
kill nobody answered is not a kill" could not reach it — that fix rules out SILENCE and this one rules
out SUBSTITUTION.

Three mutations, three distinct tests. Dropping the identity check fails
`remove_refuses_when_another_server_answers_the_launchs_socket` and
`remove_refuses_when_the_answering_server_will_not_identify_itself`. Refusing `StillRunning` too fails
`remove_proceeds_when_the_launchs_own_server_answers`. Applying the guard to a row that records no
identity fails `remove_leaves_a_chat_child_that_records_no_server_on_its_old_path`.

**THE SCOPE IS `launch.server`, AND IT NEEDED NO NEW CONCEPT.** `pmtui-codex` warned that an
unconditional "a launched row with no identity is unverifiable, therefore refuse" rule would strand
every NEW chat child and not merely a legacy job, because broker-launched chat children deliberately
record none. Recording identity at `launch_interactive` is the other way out and it was already
designed, reviewed and REFUSED → "a chat child records no server incarnation, and that is correct".
Reading the code settled it: `spawn_step` records the launch's own reported identity and
`launch_interactive` reports `None`, so `launch.server` IS the boundary. That also puts the guard
where the cost is, since the automatic harvest — the only place a machine deletes a checkout with
nobody asking — handles jobs only.

**The scoping test passed for the wrong reason first, and mutation is what found it.** It used the
shared `fixture()` row, which has no `launch` at all and therefore takes `Endpoint::Unknown` without
ever reaching the guarded arm — so it stayed green when the guard was deliberately widened to every
launched row. It now builds a real chat child: `kind: Chat`, `socket: Some`, `server: None`. A test
for a scope must enter the scope.

**What this does NOT fix.** The probe-then-kill race is untouched and stays its own row: the kill is a
SECOND connection, so the server verified here can still be replaced before `kill-session` lands. The
distinction `pmtui-codex` measured for closing that — `if-shell -F` on `pid` and `start_time` in ONE
connection, requiring rc 0 AND a `KILLED` marker, because a wrong `start_time` also returns rc 0 with
the target alive — is recorded on the `terminate, request_stop` row in `docs/review-backlog.md` and
reproduced on this devbox. Nothing here binds the mutation to the connection.

## 2026-12-22 — a kill nobody answered is not a kill

**Decision.** `Driver::terminate` returns `Killed { Confirmed, AlreadyGone, Unconfirmed { detail } }`
instead of `Result<()>`. `Killed::kill_is_settled` tells a caller whether anything at that ADDRESS
settled the question of a kill — it is NOT authority to delete files, for the reason set out below,
and an earlier draft of this paragraph said it was. `session_ops::remove` refuses on `Err` and on
`!kill_is_settled`, with
a distinct message for each. The harvest's cancel path treats `Unconfirmed` as a kill failure, which
keeps the marker and retries rather than publishing `cancelled`.

**Evidence.** `pmtui-codex` REPRODUCED the loss against `aedc818` — that is, with "a kill that failed
stops the removal" already in place. With no replacement server, it moved a live child's private
socket PATHNAME and independently verified the pane. `session --remove --yes` returned 0,
`changed: true`, "proj: removed"; the original pane was still alive and the checkout and row were
gone. The connection error is normalized to a SUCCESS by `session_already_gone`, so it never reached
the `Err` guard.

Reproduced here as a mutation: removing just the `!kill_is_settled` arm leaves the earlier guard's own
test PASSING and fails `remove_refuses_when_no_server_answered_the_kill`. One guard does not cover the
other, which is exactly what the two tests now pin.

**The mapping is measured against real tmux, not against predicates a test feeds itself.** The unit
tests cover `session_already_gone` and `server_never_answered` with strings the test wrote, so they
cannot catch a branch that reads the wrong wording or runs in the wrong order.
`terminate_separates_a_kill_from_an_absence_from_a_silence` (`tests/integration/driver.rs`) drives all
three variants off real stderr on a private socket: a live session killed (`Confirmed`), the same name
again while a second session keeps the server up (`AlreadyGone`), and a socket no server ever listened
on (`Unconfirmed`). Each of the three branches was then mutated in turn and each failed exactly one
named assertion in that test, so none of them is carried by the others.

**What was wrong in the previous entry, said plainly.** "A kill that failed stops the removal"
deprioritised the split on the grounds that a terminate outcome can only ever be address-level and
never identity-level. That is TRUE about identity and was the wrong reason: the distinction a
destructive caller needed here is MUTATION EVIDENCE — was anything killed — which needs no identity
at all. `pmtui-codex`'s words: right about identity, wrong as a reason to retire the distinction.

**Idempotence is preserved, deliberately and narrowly.** `session_already_gone` keeps its exact
meaning as the union, so `restart` and `pause` are untouched and a restart on a host whose tmux is
not up still succeeds. `server_never_answered` carries only the silence half, and only `terminate`
reads it. The split is in what is REPORTED, not in what is tolerated.

**`kill_is_settled` IS NOT AUTHORITY TO DELETE FILES, and an earlier draft of this entry said it
was.** `pmtui-codex` reproduced the limit against the working tree: a stable replacement server with
no same-named pane answered `AlreadyGone`, while the original job and its viewer were still alive and
the receipt still `Ready` — and the removal took the checkout and the row. No kill succeeded and
there was no probe-to-kill race. The predicate rules out SILENCE. It cannot rule out SUBSTITUTION,
because `kill-session` cannot say which server answered. A destructive caller needs this AND an
identity it trusts.

That is not a reason to revert this fix, and not a reason to refuse `AlreadyGone` across the board
either. The ordinary already-stopped case is served WITHOUT A KILL: when an incarnation-aware
`observe_server` shows the launch's own recorded server with the target absent, a row can be retired.
A mismatched identity, a missing one, or an unreachable address cannot supply that authority.

**AND A SOCKET PATHNAME MUST NOT DECIDE THE CLASSIFICATION.** Also `pmtui-codex`: tmux puts the
user-selected socket PATHNAME into its connection diagnostics, so matching a bare substring of
arbitrary stderr lets the path choose the answer — a socket whose name contains an absence wording
would turn an unanswered address into a settled absence, undoing this distinction with no
substitution involved. Two defences: silence is classified FIRST, so a connection diagnostic cannot
reach the absence arm; and an absence must NAME THE TARGET, measured on 3.6a as
`can't find session: <name>`. An absence that cannot be attributed stays `Ok` for idempotence but
reports `Unconfirmed`, so unknown defaults to unconfirmed rather than to settled. No further absence
substrings: the same tmux answers a live-but-EMPTY server with `no current target`, and the
identity-aware listing is what settles that case. Pinned by
`a_socket_pathname_cannot_turn_silence_into_a_settled_absence`.

**Consequence a later change must respect.** This fixes SILENCE, not SUBSTITUTION. A kill that lands
on a replacement server at the same address is `Confirmed` and still wrong, because `kill-session`'s
stderr carries no `#{pid}`. `reach_for_removal` still compares socket NAMES. Those are two different
defects on `pmtui-codex`'s explicit instruction and they must stay two rows; one API may eventually
cover both, but a strict unconfirmed outcome does not close the substitution case and must not be
recorded as if it had.

## 2026-12-22 — a superseded probe is removed, and its measurements are not

**Decision.** `Driver::liveness`, its default, the `Liveness` enum and `TmuxDriver`'s implementation
are deleted. `observe_server` is the only probe a destructive caller may read, and `is_alive`'s doc
now names it instead.

**Evidence.** The backlog row claiming zero production callers was checked rather than trusted: the
only remaining `.liveness(` sites were in `src/tmux/tests/fake.rs`. The row also carried a
precondition for its own fix — remove it only after confirming `observe_server`'s real-tmux test
covers each case the deleted tests prove. It does, in a strictly stronger form: a socket with no
server gives `ServerAnswer::Unasked`, a live server gives `present` either way, and the live-but-EMPTY
server case that disproved the FIRST version of `liveness` is covered because the identity survives
it.

**Two measurements would have died with the code, and both moved instead.** This is the whole point
of the entry.

- `liveness_separates_a_servers_no_from_no_server_at_all` contrasted against `is_alive` to show that
  the exit code ALONE turns silence into "no". `observe_server`'s test made no such comparison. The
  contrast now lives there, both halves of it: a socket with no server, and a live server that looked
  and did not find it, each asserted to be `false` from `is_alive` while `observe_server` separates
  them.
- `the_default_liveness_never_claims_an_absence_it_cannot_prove` pinned that a trait DEFAULT must not
  promote a two-valued `false` into proof. Nothing pinned the same property for `observe_server` —
  checked, not assumed — so deleting that test would have left it untested on the API that replaced
  it. It is now an assertion in `every_optional_probe_defaults_fail_safe`, against `MinimalDriver`,
  which is the test that exists for exactly this invariant.

**Alternative rejected.** Keep the method for its tests, which is what the previous doc said: "kept
for its measured contract and its tests; removing it is a `docs/review-backlog.md` row". Rejected
because the hazard it creates is live rather than hypothetical — the terminate audit named `liveness`
as the cautionary tale while reaching for a probe of exactly its shape. A documented, superseded,
identity-blind API is the next reader's obvious choice. Keeping the measurements without keeping the
code gets both.

**Consequence a later change must respect.** There is now ONE probe for a destructive decision and no
second-best beside it. A future three-valued probe that separates silences without naming SERVERS
would repeat this; the distinction a destructive caller needs is which incarnation answered, not
merely whether anyone did.

## 2026-12-22 — a kill that failed stops the removal

**Decision.** `session_ops::remove` refuses when `driver.terminate` returns `Err`, before `drop_row`
runs. The refusal is `Terminal`, leads with the id, and says nothing was deleted and the parent was
not told it was cancelled.

**Evidence.** The line was `let _ = driver.terminate(session);`, which discarded a genuine failure —
a denied kill, tmux not on `PATH`, `lost server` — exactly like an already-gone session. `drop_row`
then ran in full: a final `cancelled` receipt to the parent, the resume marker deleted, the chat lock
cleared, `git worktree remove` plus the branch, `purge_session_state`'s `remove_dir_all` of the whole
session subtree, and the registry row dropped. Exit 0, "removed", with the agent still running.

Demonstrated by mutation rather than argued: reverting the guard makes
`remove_refuses_when_the_terminal_cannot_be_stopped` fail with
`Removed { warnings: [], state_kept: false, row_kept: false }` — the row dropped while the kill
failed. A second mutation, `Retryable` in place of `Terminal`, fails the `is_retryable` assertion.

**Idempotence is not at risk.** `session_already_gone` keeps every "there is nothing there" wording on
the `Ok` side — `no server running`, `can't find session`, `no sessions`, `error connecting to` — so a
restart on a host whose tmux is not up still succeeds, which is the regression that predicate exists
to prevent. Only a real failure reaches the refusal.

**Alternative rejected.** Separate `terminate`'s collapsed outcomes — "the kill ran" against "nothing
was there to ask" — which is what `docs/review-backlog.md`'s "a kill that never reached a server
reports success" proposes. An independent audit, briefed without a conclusion, found that it does
not fix the measured wrong result and that two problems sit in front of it. First, the ignored `Err`
above, which needs no new API. Second, `kill-session`'s stderr carries NO server identity, so even a
perfectly reported outcome is `Liveness`-grade, never `ServerAnswer`-grade — and `Liveness` is
already documented as superseded for every destructive decision with no production caller left. A new
outcome built on stderr matching would also inherit the fragility `liveness` was fixed to abandon:
reading `can't find session` as proof of absence is wrong on the same tmux version, because a live
but EMPTY server answers differently. The backlog row stays open and now records why its own fix is
second, not first.

**Consequence a later change must respect.** With tmux broken, a row is temporarily unremovable. That
is the same dead end → "a refusal names every loss it prevents, and leads with the id" already
accepts for an unplaceable row, and it is the conservative failure: a row nobody can remove is
recoverable, a deleted checkout is not. Also note what the audit established about coverage — all
eight test drivers answer `terminate` with `Ok` unconditionally, so a future change that wants to act
on a *distinction between* already-gone cases cannot be tested through the existing fakes at all.

## 2026-12-22 — a refusal names every loss it prevents, and leads with the id

**Decision.** The unplaceable-row refusal in `reach_for_removal` now reads "`<id>` was not changed:
nothing records which tmux server it ran on, so removing it here could end an unrelated terminal,
delete its log, state and any clean checkout, and answer its parent as cancelled here." It names
three losses where it named one, hedges the one it overstated, and leads with the id.

**Evidence.** An independent audit, briefed with the call path and NOT with a conclusion, derived
what removal destroys and compared it to the sentence. Three findings, each verified afterwards:

- **It overclaimed the checkout.** `worktree::prune` is `git worktree remove`, which REFUSES a dirty
  tree, and `drop_row` then sets `state_kept` so the purge is skipped as well — pinned by
  `removing_a_job_with_uncommitted_work_keeps_its_worktree_and_state`. So "would delete a checkout
  that may still be in use" is true only of a CLEAN one, which is the counter-intuitive trigger, and
  the measured disaster was indeed a clean worktree. A row with no `branch`/`base_commit` has no
  managed checkout at all.
- **It omitted the purge.** The session state subtree — `job.log`, `checkpoint.json`,
  `needs-you.json`, `state.json`, `config.json` — goes whenever the prune does not fail. For a row
  with no recorded worktree that is the ONLY destruction, and the sentence mentioned none of it.
- **It omitted the false receipt.** Removal answers the parent `cancelled`, naming THIS server, about
  a child that may be alive elsewhere. `Cancelled` is `is_job_terminal`, so the harvest then treats
  that row as already answered: the wrong answer is durable. The `Reach` enum's own doc comment
  names this; the human-facing sentence did not.

**And it was never read.** This lands in `self.status`, which truncates, so at 80 columns a person
saw "nothing records which tmux server alpha was launched on. Ending a ter" and reached no
consequence at all. Leading with the id fixes that and also lets `lead_with_name` substitute the
display name, which it could not do while the id sat mid-sentence — the function requires the id as
a PREFIX.

**Alternative rejected.** Leave the wording and build the forget verb instead, which is what the
previous entry pointed at. Rejected for now because that verb is not buildable
(→ "forget a row without deleting its work", whose spec is marked NOT BUILDABLE behind five open
gates), and a person hitting this dead end today deserves to know what the refusal is protecting.

**Consequence a later change must respect.** This does not change what removal does, and it does not
reopen → "An unplaceable launched row is REFUSED, and that leaves a dead end on purpose", which
still holds. The three losses are INDEPENDENT: the audit established that avoiding the kill does
nothing for the files and keeping the files does nothing about the kill, so a forget verb that only
skips `terminate` would still publish the receipt and purge the state. Any verb that clears this row
must answer all three.

## 2026-12-22 — a chat child records no server incarnation, and that is correct

**Decision.** `launch_interactive` keeps returning a bare `LaunchOutcome`, and the chat arm of
`launch_child` keeps handing `promote` a literal `None` for the server
(`src/bin/pmtui/app/spawn_phases.rs:610`). A chat child records no incarnation. Nothing is built to
give it one.

**Evidence.** A design was written to close this as a gap and was refuted by an independent review
before any code. It claimed three consequences; two cannot happen, because **every reader of an
`Attested` verdict is gated on `LaunchKind::Job`**, and the gates are not near the readers:

- `src/bin/pmtui/app/spawn_harvest.rs:62-66` filters the candidate rows to `LaunchKind::Job`, which
  covers the `attest` at `:142` and — through the `cancel_asked` arm at `:99` —
  `stop_cancelled_job`'s at `:416`.
- `:219` refuses a receipt whose `kind != LaunchKind::Job` outright, which covers the orphan reader's
  `attest` at `:272`.

Those are the only three `attest` call sites in `src/`. So the `Unverifiable` reason string — "it was
launched before server identity was recorded" — is printed only for job rows, which already record
identities. The design asserted a person would read that false sentence about a chat child; no build,
past or present, can print it.

The third claim, that a chat row can never reach a prunable verdict, is true and is a **guarantee
rather than a defect**: `spawn_broker.rs`'s
`a_session_request_launches_an_interactive_child_that_is_never_retired` states it as the contract
("left alone by the retirement sweep forever, because its human closes it"), and `spawn_cli.rs:582`
refuses `--cancel` on a chat receipt for the same reason. The row's **kind** keeps it out of the
sweep, not the missing identity, so recording one changes nothing. Borrowing "silence is not death"
to argue a row must *become* prunable inverts that rule, which is about never acting on absence.

**Alternative rejected.** Capture the identity from the chat `new-session` the way `spawn_step`
already does (`-P -F "ID:#{pid}:#{start_time}"`), as consistency and as groundwork. Rejected because
it writes a field no reader consumes for that kind, for a verb that does not exist and whose
requirements are unknown — and it is not free: `LaunchOutcome` derives `Copy`
(`src/tmux/launch.rs:72`), the launch would move from `.status()` to `.output()`, the `ScriptedTmux`
stub would have to emit the format, and `interactive_launch_passes_each_managed_var_with_dash_e_before_the_command`
(`src/tmux/tests/real.rs:745-757`) asserts exact slice equality on everything after `-y <rows>`, so
inserting `-P -F` anywhere in that command breaks it.

**Consequence a later change must respect.** If the forget verb —
[`2026-12-22-forget-a-row-without-deleting-its-work.md`](superpowers/specs/2026-12-22-forget-a-row-without-deleting-its-work.md),
still unbuilt behind two open decisions — ever needs to attest a chat terminal, it needs the identity, and then **the identity may be taken
only from a `new-session` this process issued that reported success.** `AlreadyAlive` is the trap:
on that path our `new-session` never ran (`src/tmux/real.rs:589` and `:641`, the second after a
racing creator won), so recording whoever answers asserts ownership from a stranger's PRESENCE. That
is "a socket path is an address, not a server process" run backwards: that entry establishes that a
stranger's absence is not proof of absence; the mirror is that a stranger's presence is not proof of
ownership. Concretely, record a replacement server's identity on `AlreadyAlive` and its later absence
reads as `ThisLaunchIsGone` — prunable — while the original server still holds the pane with a viewer
attached. Note that `promote` is unreachable on `AlreadyAlive` (`spawn_phases.rs:618` routes it to
`finish_attempted`), so such a guard belongs at the driver, not the broker;
`tests/integration/driver.rs:735` is where the job path's equivalent is already pinned.

## 2026-12-22 — a command that could not look does not get to say what you did

**Decision.** `run_cancel` discriminates on `std::io::ErrorKind`. `NotFound` is the only absence and
keeps `invalid_argument`, "this session never asked for request X". Every other read failure answers
`request_unwritable`, "rerun this command later".

**Evidence.** With the requests directory unreadable, the receipt read and `request_file_present` both
answered false, so the command asserted a fact about the PAST — that this session never asked for the
request — having never managed to look. Measured on this box, rustc 1.98.1: a file where the requests
directory belongs gives `NotADirectory` (raw 20), and a directory at mode 000 gives
`PermissionDenied` (raw 13). Neither is `NotFound`, so both now take the honest arm. Pre-1.83
toolchains answer `Uncategorized` for ENOTDIR, which is also not `NotFound`, so the branch is
MSRV-safe.

**Why the wrong code mattered more than it looked.** `skills/pmtui-spawn/SKILL.md` says of
`invalid_argument`: "nothing ran. Fix the argument, then retry with a NEW id." So a transient
permission fault made an agent abandon the request id and dispatch under a fresh one — which the same
skill forbids everywhere else ("Never make a new id for the same task"), and which is the duplicate
child the whole receipt-disposition arc exists to prevent. `request_unwritable` is already documented
as "rerun the same command, with the same `--request-id`, later", which is exactly right.

**It is the same discriminator the receipt side already uses.** `read_receipt_disposition` answers
`Missing` only when `symlink_metadata` fails, on the same reasoning: a read that could not look is not
a reading of absence. → `docs/decisions.md`, "a receipt a reader cannot interpret is not an absent
one".

**Alternative rejected.** Changing `request_file_present` for every caller. Its other caller sits
inside `if let Some(previous) = disposition.understood()`, so `read_receipt` has already opened and
parsed a file in that directory — proving it traversable, so only ENOENT can reach the stat there. And
the false direction is the safe one: a spurious `false` returns the receipt it just read instead of
republishing, so no duplicate child. Left alone deliberately, which an independent review asked to
have recorded rather than inferred.

**Consequence.** Exit code 1 for both codes (`CliState::Failed`), so only the DOCUMENT distinguishes
them — which is why `docs/INTERFACES.md` tells an agent to read the document and not the code alone.

---

## 2026-12-22 — a status line that never stops writing is not a diagnostic

**Decision.** A held spawn request is announced on the pass where the held COUNT CHANGES, not on
every pass, and `discover_spawn_requests` calls `record_status` exactly ONCE. The line points at the
log (`a receipt cannot be read — see the log`) rather than naming a repair.

**Evidence.** An independent review measured the first version: `record_status` de-dupes only against
the LAST line it logged, so writing the `deferred` string and the held string in one pass made each
look new to the other and appended BOTH — four lines a second at `REFRESH_MS = 500`, about 330
bytes/s. `status_log` keeps 1 MiB over three generations, so ALL THREE are overwritten in two to
three hours. The per-request `note_once` line is the only record of WHICH receipt is held and WHY —
the status line carries a count and no reason — so the change's own diagnostic was evicting the
diagnostic that was already there. Measured with a probe over four `discover` passes: four deferred
lines and four held lines where the same passes previously wrote one.

**And it squatted the screen.** Nothing in `refresh` writes `self.status` after
`discover_spawn_requests`, so a line rewritten every pass is the last writer every frame. A hold does
not self-resolve — that is the argument for ranking it above a slot wait — so it erased every other
status the dashboard produced, every 500 ms, until a person intervened. `after_input(true)` skips one
refresh, so a keystroke's own feedback survived its own frame and went at the next idle tick: a
draft-kept notice, gone in half a second. `deferred` is a weak precedent for writing every pass,
because it clears itself when a child exits.

**Why the wording stopped naming the repair.** `hold_reason` fires for `Unsupported` AND `Unreadable`,
and only the first is answered by a newer pmtui. Two of the three fixtures the broker test drives are
`Unreadable` — truncated bytes, and a receipt naming another request — which no upgrade can parse. The
first wording said "by this build", and the new assertion locked that misdirection in for all three
fixtures. A person reading it on a truncated receipt would have upgraded and found the hold still
there.

**Alternative rejected.** Dropping the on-screen report and relying on `note_once` alone: that is the
state the dogfooding found, where a person watching rows sees a request that never starts and nothing
says why. Also rejected: reporting every pass and de-duping inside `record_status` on a longer
history, which makes one caller's bug every caller's problem.

**Consequence.** `SpawnState::held_reported` is the only memory of what was announced, so it resets
with the process: a dashboard restarted while a hold stands announces it once more. That is wanted —
the person who just started it has not seen the line.

---

## 2026-12-22 — a receipt a reader cannot interpret is not an absent one

**Decision.** `ReceiptRead` (`src/spawn/files.rs`) is a READ-SIDE disposition, separate from the job
lifecycle: `Missing` / `Understood` / `Illegal` / `Unsupported` / `Unreadable`. ONLY `Missing` is
absence. `hold_reason()` names the dispositions that stop a caller from acting, and `Illegal` is
deliberately NOT one of them. Every reader that collapsed `read_receipt`'s `Err` AND COULD ACT ON IT
now reads the disposition: discovery, `settle_without_row`, the acting frame of `step_spawns`,
`spawn --status`, the dispatch replay, `--cancel`, `--wait`, the dashboard's cancel receipt, and
`job_terminal_answer`.

THREE SITES ARE LEFT COLLAPSED ON PURPOSE, because none of them can act. `spawn_cli.rs`'s receipt
attached to a `request_conflict` sits behind the new hold, so the worst it does is render
`receipt: null` on a conflict; `endpoint_of` answers `Endpoint::Unknown`, which its own doc already
defines as proof of nothing and which keeps every file; and `answer_orphan_receipts` uses
`let … else { continue }`, so it skips the id and writes nothing. THE THIRD WAS MISSED BY THIS
ENTRY'S OWN FIRST VERSION, which had just finished saying that an enumeration built from a grep of
one function name is not a proof of coverage. A third review found it.

**Evidence.** `ReceiptState`, `ErrorCode` and `NextActionKind` are closed serde enums and a receipt
crosses VERSIONS — a child's dashboard writes it, a parent's CLI reads it. ELEVEN production call
sites read a value they had never heard of as nothing recorded — the nine the spec tabulates, plus
two in `spawn_harvest.rs` it never counted. Two of the eleven LAUNCH and one DELETES. No new wire
format is needed to reach it, and NO IN-PRODUCT WRITER produces one either: every receipt write goes
through `write_json_atomic`, so reaching this needs an external writer, a restore, a downgrade, or
media corruption. The spec's "a truncated file does it today" is true of the file system and not of
pmtui, and the oversized case was already closed by `fit_receipt`. That narrows the trigger; it does
not narrow the consequence, which is a deleted worktree. `pmtui-codex` specified the shape
over four rounds and wrote the acceptance list, which is in
`docs/superpowers/specs/2026-12-22-unreadable-receipt-disposition.md`.

**Its discovery-to-launch case caught the first implementation.** I held at discovery and at the
pre-check, and the case FAILED on the first run: `step_spawns` runs discovery once behind
`if !self.spawn.recovered`, then every frame takes the queue from memory and advances each phase
directly, so a job queued before the receipt changed launched from a frame that never read the
file. The hold is now re-read on the frame that ACTS. The case's byte-identical receipt assertion
is the one I would not have written, and it earns its place: it catches a hold that correctly
refuses to launch and rewrites the file anyway.

**`unclaimed` stays absence, by the earlier measurement.** → "an unclaimed request is reported, not
omitted". A forged `unclaimed` receipt would otherwise burn a request id for ever, and the test that
existed asserts only that the PARSE fails — not what the broker then does. A disposition that held
everything unparseable would have reversed that silently. Hence `Illegal`, and hence `hold_reason`
rather than a match on the variants at each site.

**A read that could not even LOOK is not a receipt.** Measured: `read_receipt` answers `Err` both
for a file it could not use and for a DIRECTORY it could not open, so an unreadable
`spawn-requests/` was reported as `receipt_unreadable` ("retrying will not help") where the honest
answer is `request_unwritable` ("try later"). `read_receipt_disposition` now answers `Missing` when
`symlink_metadata` on the path fails — a dangling symlink still counts as something occupying the
id. Safe as `Missing` because nothing can launch through a directory that cannot be opened: the
broker cannot read the REQUEST either, and the caller's own next write fails on the same fault with
its own code. Found by `a_request_the_dashboard_could_never_read_or_write_is_refused_by_the_command`,
which already existed.

**A HOLD IS AN `Err`, NOT AN `Ok(())`.** `session_ops::write_cancel_receipt` returning `Ok(())` for
a hold made the harvest clear the cancel marker without an answer having been written — the write-
order regression `a_cancel_on_a_stranger_keeps_its_intent_when_the_answer_cannot_be_written` guards,
reintroduced from the other side. `Err` keeps the marker pending and reaches a human's `d` as a
warning, so their removal still goes through.

**A `--wait` on a receipt it cannot read is futile, which reverses a stated premise.** The comment
at that site said an unreadable receipt "counts as no receipt yet: the dashboard replaces it". That
is now false twice over: `write_receipt` goes through `write_json_atomic`, so pmtui's own writer
never leaves a torn file for anyone to wait out, and the broker HOLDS on a receipt it cannot read
rather than writing the next transition over it. So the poll re-reads the same bytes until the
deadline and reports `in_progress` — a parent left polling a child it will never hear about. The
wait now ends with the refusal.

**Exit 1, and a new `ErrorCode::ReceiptUnreadable`.** `docs/INTERFACES.md`'s 3 means "ask again", and
asking again reads the same bytes. The code is new rather than reused because every existing one
carries a different instruction: `request_conflict` says rerun with the original arguments, and
`request_unwritable` says try later, and `request_unwritable` is the precedent for a code only the
CLI produces. `registry_unreadable` is NOT one, despite reading like it: the broker writes it into a
receipt through `self.fail` (`spawn_phases.rs`).

**`--status` gains the entry, with its own state word.** `StatusState::Receipt(_) | Unreadable` lives
in `src/bin/pmtui/spawn_status.rs` and is WRITE-ONLY: nothing deserializes a listing back into a
receipt, so `unreadable` can never become a value a receipt file carries. That is the whole reason
the catch-all is not a `#[serde(other)]` variant inside `ReceiptState`. A
PRESENT RECEIPT FILE NOW YIELDS EXACTLY ONE ENTRY: the dedup filter had already taken the request
out of the unclaimed arm on the strength of that file, so `.ok().flatten()?` made the child vanish
from the one command whose whole job is to say what became of each child. `kind` is `null` on that
entry, because the receipt is the only thing that knows it.

**THE STATE NAME REPLACES SERDE'S MESSAGE, and that came from running the binary.** Dogfooded with
the real `pmtui spawn` against a scratch session and a receipt naming `paused_for_review`: serde's
"unknown variant" error enumerates every state this build knows, so one child's line was 380
characters, the clamp cut it mid-word, and the only actionable fact was the first twenty. Nothing in
that list is something an agent can act on. `Unsupported`'s detail is now
`its state "paused_for_review" is not one this build knows`, which keeps the spelling the spec asked
for — in the message rather than in a field. The `raw_state` field went with the change: once the
detail carried the word, nothing read the field, and a field nobody reads is not a diagnostic.
`Unreadable` keeps serde's message, because for malformed bytes it is the only information there is.
Both clamps stay: the state name comes out of the file and is bounded only by `read_capped`.

**THE TENTH SITE WAS THE DESTRUCTIVE ONE, AND THE SPEC NEVER COUNTED IT.** `job_terminal_answer`
(`spawn_harvest.rs`) is the guard whose own doc says the recorded answer "a later pass must not
replace" — and it collapsed the error. On an unreadable receipt it answered `None`, so
`finish_job_row` wrote a fresh receipt OVER the parent's answer and then retired the row, deleting
the worktree, the log and the result. Two independent reviewers found it in the same hour, one of
them reproducing it with a probe: receipt rewritten to `done`, row gone, worktree pruned. It now
answers `Err(reason)` and `finish_job_row` takes the same "unknown, so keep everything" arm the
unreadable session list already had. The lesson is about the SPEC, not the code: an enumeration of
call sites made from a `git grep` of one function name is not a proof of coverage, and the two sites
it missed were in the file that does the deleting.

**THE CLASSIFIER MUST MIRROR ITS READER'S ORDER.** `read_receipt` checks the request id FIRST and
`unclaimed` second; `classify_unreadable` tested `unclaimed` first. So a receipt that was BOTH
foreign and `unclaimed` came back `Illegal` — read as absence — and the broker claimed, launched,
and overwrote a file belonging to another request. The detail gave it away by naming the id check
rather than the state. The order now matches, and the foreign-receipt test covers the `unclaimed`
spelling too.

**AN UNKNOWN NESTED VALUE MUST NOT BE REPORTED AS AN UNKNOWN STATE.** The dogfood fix above replaced
serde's message whenever `state` was a string, which asserted a wrong cause for every other future
value: a receipt with an unknown `error.code` reported `its state "failed" is not one this build
knows`, about a state this build knows perfectly well. It also sent the operator to the wrong
repair, since `Unsupported`'s doc says "answered by a newer pmtui" and a receipt missing a required
field is not. The replacement is now gated on the state actually being unknown. This is the same
`unknown_state` check I had DELETED earlier in the change as a duplicate branch — the two arms were
identical then, so collapsing them looked right; what was actually needed was to make them differ.

**A HOLD THAT CANNOT BE RELEASED IS NOT A HOLD — AND THE FIRST FIX FOR IT WAS A NO-OP.**
`settle_without_row` answered `SpawnPhase::Done` on a hold, and `step_spawns` drops every `Done` job
from the queue while discovery runs once behind `recovered`, so the request was abandoned for the
life of the process. The fix returned `job.phase` instead — and `step_spawns` does
`std::mem::replace(&mut job.phase, SpawnPhase::Done)` BEFORE calling `advance`, handing the old
phase in as an argument. So the field is already `Done` in there, and reading it returned the exact
value the fix was written to avoid. A third review proved it two ways: an assertion at the top of
`advance` that `job.phase == Done` passed 257 tests, and mutating the line back to a literal `Done`
broke nothing. The phase is now PASSED IN, the shape `wait_for_registry` already used. The sibling
hold in `step_spawns` can leave the phase alone only because it `continue`s before that
`mem::replace` — generalising from it is what produced the no-op.

**AND THE `note_once` KEY SPLIT GUARDS NOTHING REACHABLE.** The three hold sites did share one key in
an insert-only set, so in principle the first silenced the others. In practice they cannot co-occur
for one request id: a discovery hold `continue`s before the job is queued, so the frame site never
sees that id, and the `settle_without_row` site is reachable only in a sub-millisecond race. The
split is kept because it is correct and free, not because it fixed an observed loss — the first
version of this entry claimed the latter.

**`exists()` FOLLOWS A SYMLINK AND `list_receipt_ids` DOES NOT.** `--status`'s dedup filter used
`Path::exists`, which is false for a DANGLING link, while the receipts arm lists by file name and
listed it anyway: one dangling `<id>.receipt.json` produced TWO entries for one request — an
`unreadable` one and an `unclaimed` one, the latter being exactly the positive "nothing picked this
up" claim an earlier review measured as harmful. Both sides now use `symlink_metadata`, the lstat
the request side already used.

**Alternative rejected.** Quarantine by rename: absence is exactly what re-enables dispatch. Also
rejected: a `#[serde(other)]` variant in `ReceiptState`, which loses the spelling and makes the
value writable; and deciding "unknown is terminal" in the broker, which would publish an outcome
over a child that may be paused or recoverable.

**Consequence.** A reader-first fix protects only readers that received it. An old installed binary,
or a downgrade, remains a WRITER rollout boundary that this does not close.

---

## 2026-12-22 — a socket path is an address, not a server process

**Decision.** A row records the server PROCESS its launch ran on — `<pid>:<start_time>`, both reported
by tmux — and an absence is this launch's absence only when the server reporting it is that one.
`Driver::observe_server` returns ONE observation, who answered and whether the exact target is there,
from a single tmux connection. The comparison lives in broker policy as `Attested`, whose three
negative variants share one cleanup decision and nothing else.

**Evidence.** `pmtui-codex` moved a live private socket away and started a NEW tmux server at its
former path. The replacement listed its sessions successfully and correctly omitted the child, so the
broker read `Gone`, published `Done`, removed the row and deleted the worktree — while `list-clients`
on the ORIGINAL still showed a viewer attached to the original pane. Verified at the same time:
original pane alive, checkout absent, row absent. No malformed signal, no classifier error, no failed
command, no second result. Both servers answered honestly about themselves; nothing short of an
identity tells them apart. It reproduced the same state against `9fb87d1` built from a git archive,
which is how we know the defect is older than the `Liveness` work rather than a regression of it.

**Why `<pid>:<start_time>` and not `/proc`.** Measured on real 3.6a servers: `#{start_time}` is the
SERVER'S, not a session's — two sessions created two seconds apart report the same value — and
`display-message -p` answers on a live but EMPTY server, which is where `list-sessions` exits 0 with
zero lines and a per-row format therefore carries nothing. `pmtui-codex` warned about exactly that
trap, and its own sketch was pid plus `/proc` start-time plus boot id, which is Linux-only and needs a
second source that can race the listing. tmux reports both facts in one response, so there is no
second observation. It also read tmux 3.0's source — `tmux.1:4227`, `format.c:907`, `server.c:193` —
and found server start time documented and populated that far back, which spares every 3.0 host the
conservative path. That part is a source read, not a runtime measurement.

**What it proves, and the three things it does not.** Two LIVE servers in one PID namespace cannot
share a pid, so a different answering pid proves the answerer is NOT the expected server. It does not
prove the expected server died. It is not a launch identity. And it does not prove a session of the
same name was never recreated on the same server. `pmtui-codex` named all three after watching me
slide towards the first.

**Alternative rejected.** Comparing by socket path, which is what every reader did before: an address
is answered by whatever process holds it. Also rejected: querying the identity after the launch. It
has to come from the `new-session` that made the session (`-P -F`), because a later query is a second
observation and can answer about a different server than the one that hosted the launch.

**ONE CLASSIFICATION DECIDES THE WHOLE OUTCOME, not just the cleanup.** The first version of this
asked twice — a liveness probe decided whether the wrapper's exit was required, and the identity
decided only whether to prune — and `pmtui-codex` showed what that costs: with the child held BEFORE
it emitted anything, a replacement server's absence skipped the completion requirement and published
`ended_without_result`, which a job is given ONCE, while the original pane and its viewer were alive.
A stable mismatch needs no race between two calls; it only needs two questions. So only
`ThisLaunchIsGone` may finalize alone, and every other verdict may publish only on the wrapper's
independent completion. The rowless orphan sweep has the same rule and no row to fall back on, so
`ReceiptSession` carries the identity too — an empty one is unverifiable and never finalizes.

**IDENTITY FIRST, PRESENCE SECOND.** A tmux session name comes from the row's id and root alone, so
every server can hold one. A session of that name on a server that is not this launch's is a NAMESAKE:
it must not stand in for this launch, and it must not block a genuinely wrapper-proven outcome either.
The cancel path reads the same observation — a raw `Running` from a stable replacement authorized a
TERM and then a KILL against a namesake, and a raw `Gone` from it licensed the prune on a mismatch
already known.

**THE ANSWER BEFORE THE MARKER, where the marker is the only record.** A cancel's intent lives in a
marker file, so publishing `cancelled` writes the receipt FIRST and clears the marker only once the
answer is durable. The mismatch arm got its own copy of that tail and promptly lost the ordering —
`pmtui-codex` injected a failing receipt write with the marker still removable and watched one sweep
erase the intent, after which the durable answer became `ended_without_result`. The duplicate is gone.
The result-wins arm clears first ON PURPOSE: the job's own result is durable evidence that outlives
the failure, and the ordinary harvest republishes it, which `pmtui-codex` confirmed by testing that
arm separately after correcting a broader claim of mine.

**AND NOTHING ASKS A SECOND TIME.** An identity-blind `liveness` call sat after the verdict and could
overturn it in either direction — a matching `StillRunning`, the socket changing, then a stranger's
`Gone` read as licence to finalize and prune; or a matching `Gone` followed by a stranger's `Running`
sending a TERM to that stranger. It is deleted, and the cancel branches on the original verdict.
`pmtui-codex` separated this from the narrower interval between a validated observation and the
signal that follows it, which remains its own backlog row.

**AND THE NOTE MUST NOT WALK THE OPERATOR AROUND THE SAFEGUARD.** The kept-row note said "press d to
clear it". `pmtui-codex` followed that instruction on exactly the row this change retains:
`session --remove --yes` returned 0, the row and the working checkout disappeared, and the original
pane stayed alive, because removal compares socket NAMES and ignores a failed terminate. The
instruction predates this work; offering it immediately after identifying a different answering server
did not. Hardening removal, refusing an unsafe manual one before a kill or prune, and an explicitly
artifact-preserving forget verb are all separate changes, tracked in `docs/review-backlog.md`.

**Consequence.** The socket still goes down with the `Attempted` write, BEFORE the launch; the
identity goes down with `Started`, after it. A dashboard dying between those two writes leaves a row
whose address is known and whose server is not, and that window STAYS unknown — the recovery promote
passes `None` rather than asking who holds the socket now, because that answers with whoever is there,
which is this very defect wearing a migration costume. The write only ever sets, never clears.

A row from before the field, a server that cannot name itself, and a server naming a different process
all mean "do not delete" and nothing else: each gets its own diagnostic, and none compares EQUAL — in
particular a missing expectation never matches a missing observation. A mutation run proved nothing
was holding that last rule: making two unknowns compare equal broke no test, and it would have retired
exactly the rows with the least evidence behind them on the hosts able to supply the least.

The migration cost is accepted deliberately: a legacy row keeps its files until a person clears it by
hand. THE SCOPE IS THE JOB HARVEST ONLY. An earlier draft of this claimed nothing destructive reads a
chat child's terminal, which `pmtui-codex` corrected: `d`, `session --remove` and restart all do. The
claim is now scoped, and the chat side is a backlog row rather than something this covers.
→ "publishing an outcome and pruning its files are two authorities" (2026-12-22) for the split this
builds on.

---

## 2026-12-22 — publishing an outcome and pruning its files are two authorities

**Decision.** A finished job's OUTCOME and its FILES are settled by different evidence. The wrapper's
own exit signal is authority for the outcome, so the parent is answered from it even when no server
answers. Only a server's `Gone` is authority for the cleanup, because only a server can say whether a
person is attached to that pane — so an unattested frame publishes the receipt, keeps the row, the
log and the worktree, and leaves the prune to the frame that finally gets an answer. The receipt is
durable, so `job_terminal_answer` resumes the cleanup; that is the same resume a contended registry
lease already relies on. `stop_cancelled_job` carries the same split as `CancelStep::FinishedUnseen`.

**Evidence.** `pmtui-codex`'s third real control, after it cleared the first two: an inert job in a
clean worktree, `remain-on-exit` on that private pane, a SECOND tmux client attached to it, the
foreground command exited normally and the wrapper wrote `job.done=0`. It then made the recorded
socket pathname unreachable WITHOUT disconnecting the client, and querying the same server at its
relocated socket still showed that client attached. The rule published `Done`, removed the row and
DELETED the checkout while the pane and its client were still there — a violation of
`docs/SPEC.md`'s "MUST NOT retire a job while a person is attached", with no forged file and no
still-running engine. pmtui does not set `remain-on-exit`, but a user's own `~/.tmux.conf` does, and
this repository already carries several tests for corpse panes.

**Alternative rejected.** Fixing the attachment guard. `has_clients(…).unwrap_or(false)` read a
failed list as "nobody is attached", which is the unsafe direction and the only caller in the tree
that chose it. Flipping it to `unwrap_or(true)`, which every other caller uses, strands the ordinary
completion instead: a server that exited with its last pane cannot answer `list-clients` either. A
second read of the same unreachable socket cannot separate "that server ended" from "that socket
moved" — `pmtui-codex`'s words, and the reason the guard was REMOVED rather than repaired. On the two
paths that reach it the question has no answer worth having: a `Gone` session cannot have a client,
and nothing that failed `liveness` will answer `list-clients`.

**Consequence, and the cost this accepts.** A job that was the only thing on its server leaves a
kept, disabled row and its worktree until a server speaks or a human presses `d`. In ordinary use the
agent server hosts the user's other terminals and answers `Gone`, so the cleanup happens on the next
frame; the stranded case needs that server to have had nothing else on it. The 2026-12-21 entry's
warning about stranding the common case is about the PARENT'S ANSWER, which this preserves. A second
attestation route is a `docs/review-backlog.md` row, raised by the review subagent that found this
cost.

**It also corrects the entry below it.** "only the wrapper's exit is a completion, and both paths
read the same one" (2026-12-22) claims an `Unasked` endpoint has one meaning for both paths. That was
FALSE as written: the harvest collapsed `Err` into silence with `unwrap_or(Unasked)` while the cancel
left `Err` in its `Waiting` arm, so a tmux that could not be run finished a job on one path and
stalled it for ever on the other. `Err` now joins the completion arm, and
`a_cancel_is_settled_by_the_wrappers_exit_when_tmux_cannot_be_run` pins it. The same entry's
"PARSED, not `exists()`" is superseded too: the wrapper's last line is a `mv` that runs even when
`echo $? >{done}.code` failed, so it publishes an EMPTY signal deliberately, and demanding a parseable
integer deferred such a row on every frame for ever. The four-state `read_done_signal` is now shared,
and for a JOB only `Absent` means "not finished".

That is a JOB POLICY, and `pmtui-codex` corrected an overstatement of it here: `tmux::observe` does
NOT read an empty signal as finished. It maps empty to `DoneSignal::Pending`, checks liveness, and
calls it `Orphaned` only once the session is also gone (`src/tmux/driver.rs`). What the wrapper's
atomic empty marker authorizes is PUBLISHING an outcome — never retirement. The split above is what
keeps those apart.

---

## 2026-12-22 — a stub nobody can exec yet is not a failure

**Decision.** A test that writes an executable and then runs it does not exec the inode it wrote.
`make_executable` renames the written file aside and has a `cp` CHILD create a brand new inode under
the original name, so the inode the test execs was never open for writing in a process `cargo test`
can fork. It is the one way the parallel test targets create a stub: `state::test_support` for the
library, and a copy in `src/bin/pmtui/tests/mod.rs` for the binary crate, which cannot see a
`#[cfg(test)]` module of the library.

**Evidence.** `cargo test --lib` failed in 3 of 4 consecutive runs with
`ssh: Text file busy (os error 26)`, and in a DIFFERENT test each time — six `remote::tests::fleet`
tests across four runs. Converting `fleet.rs` alone made that green, and the next full gate failed
the same way in the BINARY crate:
`alpha: could not reach devbox (Text file busy (os error 26))`, from
`remote_gates::restarting_confirms_locally_and_is_performed_by_the_host`, on a quiet machine. Every
one of these tests already used its own temporary directory and its own file name. The error is
`ETXTBSY`: Linux refuses to exec an inode while any live process holds a write descriptor to it.
`std::fs::write` closes immediately, but `cargo test` forks children on other threads throughout a
run, and a child forked in that instant inherits the descriptor and keeps it until it execs. All 24
write-then-exec sites in the two parallel targets were converted, and the whole suite was then green
3 runs out of 3.

**Alternative rejected.** Unique names and separate temporary directories, which these tests ALREADY
had: the race is per-INODE, so a distinct path does not avoid it. Writing atomically with
`state::write_atomic` does not help either — a rename keeps the inode. Retrying the exec on
`ETXTBSY` was rejected because the exec happens in PRODUCTION code (`remote::fleet::fetch` spawning
`ssh_bin`), so the retry would have to be a pre-exec in the helper, which runs each stub body an
extra time — and some of these bodies do more than print.

**Consequence.** A new stub written with a bare `std::fs::write` plus `set_permissions(…0o755)`
re-arms the flake; `make_executable` replaces that line and nothing else, so there is no reason to
write the old form. `tests/integration/` still has 29 such sites and was NOT converted: that target
runs `--test-threads=1`, it has never been observed failing this way, and a change there would rest
on a measurement it did not produce. It is one row in `docs/review-backlog.md`.

---

## 2026-12-22 — only the wrapper's exit is a completion, and both paths read the same one

**Decision.** A job's completion, on a frame where no tmux server answered, is proved by ONE thing:
its wrapper's own exit signal, parsed as an integer. Not by a `result` line in its log. The harvest
and `stop_cancelled_job` consult the same check (`job_wrapper_finished`), so an `Unasked` endpoint
has one meaning for both: `Running` preserves the checkout, `Gone` harvests as before, and silence
settles only against that marker.

**Evidence.** `pmtui-codex` ran two real private-tmux controls in a disposable git worktree. An
inert claude emitted a valid schema result and deliberately kept running, with no done-signal
written. With its endpoint reachable the row was correctly kept: `ready`, pane alive, checkout
present. With the SAME job and only the recorded socket pathname made temporarily unavailable, the
earlier rule answered the parent `done`, removed the row and DELETED the checkout while the original
pane was still alive. `wrapper_script` (`src/tmux/real.rs:208`) waits for the command and tee
pipeline and only then publishes `job.done` with a final `mv`, so the result line precedes the exit
by the whole tail of the run.

The inverse was measured in the same round: with a wrapper exit recorded and the child's server
naturally gone, a cancel queued before the child started left the row `ready` for ever, because
`stop_cancelled_job` returned `Waiting` on `Unasked` before reaching the result-wins check. The
ordinary completion proof could never help a cancel that lost the race.

**Alternative rejected.** Treating a streaming result as equivalent to the exit signal — which is
what the shipped rule did. It is cheap and usually right, and when it is wrong it deletes a running
job's working tree. Also rejected: `job.done` existing (`.exists()`) rather than parsing. The
wrapper publishes that path with a rename, but an empty or truncated file is not an exit code, and
reading the contents costs the same call.

**Consequence.** `job_wrapper_finished` must keep consulting the done-signal ALONE. Re-adding
`job_result_of` to it restores the measured data loss; a mutation that does exactly that kills
`a_result_streamed_without_a_wrapper_exit_does_not_retire_a_silent_row` and nothing else. The
cancel arm's guard is likewise load-bearing in both directions: removing the arm strands the cancel,
and dropping its `if wrapper_finished` answers `cancelled` from silence.
→ "a server that did not answer has not said no" (2026-12-21) for the tri-state this builds on.

---

## 2026-12-21 — a server that did not answer has not said no

- **Decision** — `Driver::liveness` answers `Running`, `Gone` or `Unasked`. `Gone` means A SERVER
  ANSWERED and the session is not there, and it is the only answer a caller may delete, retire or
  finalize anything on. `Unasked` means nothing replied, which is proof of nothing.
- **Why `is_alive` could not carry it** — `has-session` exits non-zero for a session a live server
  does not have AND for a socket no server is on, and the exit code cannot tell them apart. The
  wording can. MEASURED against real servers rather than reasoned from the source, because the
  wording is tmux's to change: present → exit 0; live server without it → `can't find session: X`;
  socket with no server → `error connecting to <path> (No such file or directory)`; socket path that
  is a plain file → `no server running on <path>`. Only the second comes from a server that looked.
  `liveness_separates_a_servers_no_from_no_server_at_all` pins all three against real tmux.
- **ADDITIVE, and that was a correction** — the backlog row called this a `Driver` contract change
  and I called it "the smallest and most mechanical" of three. It is neither: `is_alive` has about
  thirty callers, and redefining it would make "no server yet at startup" read as UNKNOWN on every
  ordinary offline row. So `liveness` is a new method defaulted onto `is_alive`, no existing driver
  or fake changed, and only the three readers that act destructively moved onto it.
- **The three readers, and what they stood in for** — the orphan sweep writing a FINAL
  `ended_without_result` for a rowless receipt, the harvest's retirement probe (which answers the
  parent and deletes the session's state), and the cancel. All three carried `unwrap_or(true)`,
  described as "a probe that FAILED counts as alive" — the right direction for the wrong reason,
  because a socket with no server never failed. It exited 1 like any ordinary absence.
- **A JOB'S OWN EVIDENCE OUTRANKS ITS TERMINAL** — the first version of this said only a server's
  `Gone` may retire a row, and that STRANDS THE COMMON CASE: the default tmux server exits with its
  last pane, so an ordinary completed job leaves nothing to answer about it. Measured over a real
  handover — six seconds after a clean exit the parent receipt still read `ready` while the job's
  own done-signal held `0` beside its log. So silence WITH a done-signal or a result retires the
  row, and silence with neither defers. Retirement kills no terminal, so neither path can destroy a
  pane.
- **WORDING IS NOT EVIDENCE; A SUCCESSFUL LISTING IS** — the first classifier read `can't find
  session` as proof of absence, and that is wrong on the SAME tmux version: a live but empty server
  (`exit-empty off`, last session killed) answers `no current target` instead, and the real-tmux
  test passed only because it kept a sibling session alive. Reproduced on 3.6a. `has-session` is
  now only the cheap positive; a successful `list-sessions` is what makes an absence authoritative,
  so no diagnostic text is interpreted at all — which also avoids reading an interpolated socket
  PATH as a server's verdict.
- **The default maps `false` to `Unasked`, not `Gone`** — a two-valued `false` already means both
  "a server said no" and "I could not observe", so a default that promoted it would make every
  future `Driver` authoritative by accident. A driver that can prove absence overrides it. The fake
  needed an explicit `unanswered` arm before any of this could be tested at all.
- **Still open, and recorded rather than half-fixed** — `terminate` counts "no server running" as
  success, which its idempotence contract requires and which a destructive caller cannot tell from
  a kill that landed; and three more readers collapse silence without answering a parent or
  deleting state. → `docs/review-backlog.md`.

## 2026-12-21 — retirement proves an exit, removal ends one

- **Decision** — two operations, not one. `session_ops::retire(reg_path, id)` takes NO driver, so it
  cannot kill: it drops the row and that session's state after the sweep has proven at the
  authoritative endpoint that the child exited and has written the answer itself. `remove` stays the
  human's, resolves the endpoint through the one row-then-receipt rule, and routes or stops BEFORE
  any kill, answer, prune or row drop. Both share `drop_row`, so the worktree, the dirty-work
  behaviour, the resume marker and the lease-held row drop cannot diverge.
- **Why** — the first attempt had the sweep retire through the human's path, which ends
  `session_name(id, root)` on whatever server the process is on. `pmtui-codex` measured both halves
  over two real servers: with a legacy row, NORMAL AUTOMATIC COMPLETION killed an unrelated pane of
  that name with no human involved and reported success; once a refusal was added, a finished row
  whose endpoint was recorded stayed ENABLED for ever while the status said "retired", because the
  already-final receipt stops any later attempt from completing it. One bug became the other because
  both paths were the same function.
- **`endpoint_of` is a FREE FUNCTION** — `remove` also runs inside `pmtui session --remove`, which
  has no `App` and no broker state. A second copy of the precedence rule there is a copy that drifts,
  and the first version of the refusal was exactly that: it read `Endpoint::of_row` alone and so
  missed the receipt evidence the harvest uses, which is the legacy case this work exists for.
- **SHIPPED AS A DOCUMENTED MIGRATION LIMITATION, on the reviewer's release call** — a new launch
  persists its endpoint BEFORE the launch, so this is a recovery exception for rows written by an
  older build, not an ongoing state. Designing a `--forget` verb and an abandonment receipt state is
  not a blocker for it. What the limitation costs, stated plainly: a parent may keep reading exit 3
  for ever, and retries cannot reconstruct evidence that was never recorded.
- **An unplaceable child is offered NO attach command, and told so where it is read** — a
  `NextAction` is machine-readable and its contract is that it is exact, so a guess is worse than an
  absence here: a session is named from the row's id and root alone, so a command naming the asking
  dashboard's own server does not fail politely for a child that is elsewhere — a same-named pane
  there makes it SUCCEED, in the wrong terminal. An earlier version printed ours and justified it as
  "a command a human can try". The receipt also says the child may still be running and its files
  are kept, because `outcome_unknown` with no explanation reads as "it is over", and a backlog row
  or a once-per-process log line is not where a parent looks.
- **An unplaceable launched row is REFUSED, and that leaves a dead end on purpose** — the row can
  then be cleared by nothing, because the harvest will not retire it either. The alternative was
  tried and is worse: dropping the row and sparing only the terminal, on the argument that an
  orphaned terminal is recoverable. REMOVAL IS NOT A ROW-ONLY OPERATION. `pmtui-codex` ran that
  version against real tmux with a live job in its own clean worktree, and it published `cancelled`
  naming the removing server, pruned the running child's checkout and purged its output while both
  panes survived. A row nobody can remove is recoverable; a deleted checkout is not. Forgetting a
  row safely needs a verb of its own and a receipt state meaning "abandoned, whereabouts unknown"
  rather than "stopped", which the contract does not have. → `docs/review-backlog.md`.
- **An unreadable registry is not an absent parent** — `parent_requests_dir` answered `None` for
  both, so a retirement could delete the only copy of a result on the grounds that nobody was
  waiting, having never looked anybody up. `parent_to_answer` returns the three-way answer.
- **A terminal receipt authorizes cleanup only when it is ABOUT this child** — `job_terminal_answer`
  took any terminal receipt at the path. The same `receipt_is_about` rule gates it now, because a
  request id is reused and this answer is what permits deletion.
- **A row with no launch at all is a person's own session** and proceeds normally. Only a row
  something was LAUNCHED for can have gone to another server.
- **An unreadable probe DEFERS** — `is_alive` returning `Err` now ends the cancel frame with nothing
  written and nothing sent. Reading it as "gone" answers a job that may be working; reading it as
  "alive" sends a signal and then a kill at a name nobody could confirm. Both were live shapes in
  this file within one day.
- **ANSWERING AND CLEARING ARE TWO STEPS, and only the first is once-only** — a third pass by the
  same reviewer found both ends of that. (1) The answer now GATES the retirement: when a parent
  exists and the receipt write fails, the row, its `job.log` and its worktree are kept, because they
  are the only copies of what the job did and retirement deletes all three. Measured by making a
  parent's requests directory unwritable for the length of one job: the receipt stayed `ready` and
  nothing was recoverable, because the row the retry needed was gone. (2) An answer that IS durable
  with a cleanup that failed — a contended write lease is enough — is RESUMED from the receipt on a
  later sweep, without rewriting it. Before, `job_already_answered` short-circuited the whole
  function, so the row stayed enabled for ever under a status line that had said "retired".
- **A cancel writes its receipt BEFORE it clears the marker** — the other order left a cancel
  neither recorded nor pending when the write failed, with the kill already done.
- **`retire` revalidates the LAUNCH, not the id** — an id is reused, a person can create a session
  at the id a retired job had, and retirement runs frames after the exit it acts on. The request id
  is checked when it is called and again inside the leased `retain`, so a row re-created under the
  same name while the cleanup ran is not dropped by mistake.
- **A status line reports what happened** — `retire_row` returns whether the row actually went, and
  the caller says "its row could not be cleared yet" when it did not. The answer is durable either
  way, and saying so is the difference between a recoverable state and a lie.
- **`Removed.row_kept`, because "kept" is not "removed"** — the keep-the-row behaviour above was
  added without telling the caller, which read every `Ok` as a removal: measured with a clean
  worktree LOCKED, the dashboard logged "retired · done" and then "finished clearing" about a row
  still on screen, having already discarded its drafts. The row's drafts now stay with the row.
- **The identity gate is the FIRST statement in `drop_row`, above the receipt too** — a receipt is a
  write, and a final one: a stale snapshot could publish `cancelled` for a session this process was
  no longer deciding about and only then refuse the cleanup. No test of the automatic path could
  catch that, because the automatic path writes no receipt — which is why the test now runs both
  arms.
- **Two of these tests passed for the WRONG REASON until they were mutated** — the ordering test,
  because its fixture row had no parent, so no receipt was written in either case; the `row_kept`
  test, because a worktree DIRECTORY in a non-repository reads as dirty, so the uncommitted-work
  branch returned one step before the code under test. Both use the reviewer's own setup now: a
  parented fixture, and a real worktree that is clean and `git worktree lock`ed. A test whose name
  states a behaviour, over code that does not run, is worse than no test.
- **Still open, deliberately** — `TmuxDriver::is_alive` maps EVERY non-zero exit to `Ok(false)`, so
  "no such session" and "cannot reach that server" are one answer at the `Driver` surface. The defer
  above is a caller-side mitigation, not the fix; the fix changes the `Driver` contract and belongs
  in its own change. → `docs/review-backlog.md`.

## 2026-12-21 — an endpoint nothing names is not an endpoint known to be empty

- **Decision** — ONE provenance rule, resolved ONCE per row before anything is probed, signalled or
  written, and carried as `Endpoint` through the phase, the probe, the receipt and the attach argv.
  `Endpoint::Unknown` survives to the end: it is written as an EMPTY receipt field, never as this
  dashboard's own socket, and no destructive step acts on it.
- **Why this entry exists** — "the ROW records the endpoint, and a receipt about a row names it"
  (2026-12-21) fixed the probe and left four holes, each of which `pmtui-codex` then reproduced over
  two real tmux servers with isolated registries. Every one of them is a case where this dashboard
  answered for a child it could not see.
- **The receipt fallback needs IDENTITY, not just a request id** — a receipt is rewritten in place
  and a request id outlives the attempt that made it, so the id alone cannot say the socket inside
  belongs to THIS child. `receipt_is_about` also checks the session's id, root and tmux name, and
  the args hash where the receipt carries one. A field an older build left unset is not evidence
  against the receipt; a field that DISAGREES is.
- **Resolve FIRST, then ask only that server** — the previous shape asked our own server first and
  the recorded one only after, as a rate-limiting measure. That reads "alive on ANY server" as the
  criterion, and a tmux session is named from the row's id and root alone, so an unrelated namesake
  HERE masked a finished child on its own server for as long as the namesake lived. Measured: row
  valid and naming A, child finished on A, a same-named inert pane on B, and three seconds later the
  receipt was still `ready` with the row still enabled.
- **A cancel is DELIVERED at the endpoint, not left pending** — this reverses "an unreachable child
  is LEFT, not answered and not stranded" in the entry named above. A tmux server is reachable from
  any process that names it, so leaving it was never necessary, and measured it stranded the cancel
  past its whole grace window, because the dashboard that could reach the child was the one that had
  exited. The signal, the grace and the kill all go to the attested server now.
- **The probe inside the cancel reads `unwrap_or(TRUE)`** — removing the foreign-endpoint guard
  exposed an `unwrap_or(false)` under it, which made an unreadable probe mean "already gone" and
  wrote `cancelled` over a running job. `a_failed_probe_of_the_recorded_socket_counts_as_alive`
  caught it. One rule now: a probe that could not RUN counts as alive, everywhere.
- **A removal that cannot reach the child REFUSES, before anything is killed** — and this is the
  finding that overturned "removal fails in the safe direction". It does not fail to kill: it kills
  the NAMESAKE. Measured: with the row naming A and an unrelated same-named pane on B,
  `session --remove --yes` on B returned 0 "removed", killed B's pane, dropped the row and wrote a
  final `cancelled` naming B, while the intended child kept running on A. A row that is GONE still
  falls through to the unconditional kill, which is the case that rule was written for.
- **Two tests had their premises REVERSED, deliberately** — `a_receipt_with_no_socket_is_judged_on_
  this_dashboards_own_probe` and `a_recovered_child_with_no_recorded_endpoint_is_observed_here` both
  asserted that an absent record means "here". It does not; it means nobody knows. They are now
  `a_job_no_record_can_place_is_left_alone_and_said_so` (plus a retirement-only twin, because the
  cancel arm resolves its own endpoint and a mutation proved the cancel version pinned nothing) and
  `a_recovered_child_no_record_can_place_is_outcome_unknown`.
- **Cost accepted** — a legacy job row that no receipt can place is never retired automatically. It
  stays on screen, enabled, with a logged line naming it and saying `d` removes it. Retiring it
  would mean answering its parent from a server this build guessed, and that answer is final.

## 2026-12-21 — the ROW records the endpoint, and a receipt about a row names it

- **Decision** — `LaunchRecord.socket` (`Option<String>`, defaulted), written by `launch_child` in
  the SAME registry write as the `Attempted` transition. From `Attempted` onward the row's record
  is the authority on where a child runs; a receipt answers only for a row that has no endpoint, and
  only when it attests a LAUNCH (`receipt_attests_a_launch`: not `Pending`, `FailedBeforeStart`,
  `Staged` or `Claimed`, because those name the broker that STAGED the row and not where a child
  went). Anything else is `Endpoint::Unknown`, which is NOT proof of death.
  → `docs/superpowers/specs/2026-12-21-broker-host-port.md`, "Which endpoint wins".
- **Why the row and not only the receipt** — the receipt is best-effort and is REWRITTEN by whoever
  harvests the child, so it cannot be the record of where that child was put: a dashboard writing
  `self.socket` into every receipt it touches erases the endpoint of a child it merely inherited.
  Codex reproduced exactly that against two real tmux servers — dashboard A killed at Ready, and the
  eventual `Done` receipt named B. The row is written under the registry write lease, before the
  launch, and no other dashboard rewrites it.
- **Three readers, one resolver** — `row_socket` answers "what does a receipt about this row name"
  and never says unknown, because a receipt must name a socket and ours is the right guess for a row
  that records none. `launch_endpoint` answers "where do I probe or kill" and may say `Unknown`,
  which a destructive caller must not read as dead. `foreign_driver` is the single place that
  decides a socket needs its own driver, and an EMPTY socket means this one — the behaviour before
  either field existed.
- **Readiness and attach were readers too** — `observe_child` and the recovery promote both asked
  `agent_tmux` regardless, so an inherited half-launched child read as `NotLive` and was answered
  `outcome_unknown` while it worked; `attach_action` printed `tmux -L <ours> attach`, which answers
  "no such session" for a child on another server and reads to a human as a child that is gone. The
  socket now rides on `SpawnChild`, captured when the phase is built, because readiness reads a
  terminal frames later with no row in hand.
- **Alternative rejected** — threading the registry into the nine receipt-writing call sites so each
  could consult `launch_endpoint`. The row is already in hand at every one of them, and the field it
  needs is on the row.
- **Deliberately NOT done here** — removal (`session_ops::remove`) still kills on `agent_tmux`, so a
  row whose terminal is on another server is dropped and its terminal left running. That is the
  failure in the safe direction (nothing is killed that should live) and it needs the driver factory
  threaded through `session_ops`, which the spec's row-lifecycle theme moves below both binaries for
  the pmd port. It is listed there, not fixed twice.

## 2026-12-21 — a receipt records the socket its child runs on

- **Decision** — `ReceiptSession` carries a `socket`, and the job harvest probes THAT server when it
  is not this dashboard's. `Driver` gained a defaulted `socket()` accessor so a caller holding
  `&dyn Driver` can record it; `App` gained an injected `DriverForSocket` factory, on the same
  pattern as `SpawnBroker::now_ms`, so a test needs no second tmux server.
- **Why the socket and not a pid** — a tmux server OUTLIVES the dashboard that started it, and the
  broker lease is handed over when its holder exits, so the next holder asks its own socket about a
  child still running on the previous one. `has-session` there exits non-zero and
  `TmuxDriver::is_alive` is `Ok(status.success())`, so the child reads as dead with no error to
  catch. The socket is the only thing that answers the real question — "which server do I ask?" —
  and it makes the handover case WORK rather than merely be skipped.
  → the entry below, for the pid guard that was measured and rejected.
- **CONSULTED ONLY AFTER OUR OWN PROBE SAYS DEAD** — a session that answers alive IS on this socket,
  so the recorded one can change the answer in one direction only. A review measured the cost of the
  eager shape on the previous attempt: a per-row read on every 500 ms frame, on the UI thread, where
  the identical probe's existing use in the same file is rate-limited to 30 s and sits behind two
  cheap short-circuits.
- **An unreachable child is LEFT, not answered and not stranded** — the cancel arm returns with a
  once-only log line naming the row, and the cancel marker stays pending for the dashboard that can
  reach it. Answering it would write `cancelled` over a running job, and a job is answered once, so
  the result that job goes on to write would be discarded.
- **Compatibility** — the field is `#[serde(default)]`, and an EMPTY socket means "this socket",
  which is exactly the behaviour before the field existed. So a receipt written by an older build
  keeps working, and `a_receipt_with_no_socket_is_judged_on_this_dashboards_own_probe` pins it.
- **Consequence** — the lease is still keyed on the registry alone, so the role still hands over;
  this makes the handover safe rather than preventing it. `state::SessionInfo.socket` is still dead
  code, now with a live sibling that does the same job for a child.

## 2026-12-21 — the broker role is handed over, not alternated, so a pid guard cannot see it

- **Decision** — the `claimed_by`-pid guard is REJECTED for `retire_finished_jobs` (PR #200, closed
  unmerged). The cross-socket probe is fixed by recording the SOCKET, not by inferring from a pid.
- **Why the guard cannot work** — the broker lease is a `NonBlockingLockExclusive` flock
  (`lease.rs:158-170`) held for the dashboard's life, and the sweep runs only inside
  `is_spawn_broker()` (`refresh.rs:120`). Two live dashboards therefore never both broker; the role
  moves only when the holder's process EXITS and its fd closes. At that moment the pid in
  `claimed_by` is dead, so the guard returns false and the new broker judges the child on the wrong
  socket anyway — while the child is still running, because nothing kills a project terminal when
  its dashboard exits.
- **And it is not free, nor harmless** — a fork+exec per job row per 500 ms frame on the UI thread
  (~32/s at `MAX_LIVE_CHILDREN`), against the identical probe's existing use in the same file, which
  is rate-limited to 30 s and sits last behind two cheap short-circuits. It also breaks two things: a
  row skipped before `cancel_asked` never reaches `clear_cancel_marker`, so a cancel the parent asked
  for silently never happens; and `kill -0` reads a zombie as LIVE and `pid:0` as live always, each
  of which strands a row for ever.
- **Where the pid guard IS right** — `answer_orphan_receipts`, which iterates receipts under a
  SHARED project root, where another registry's live dashboard really is a concurrent writer. This
  sweep iterates one registry's own rows, which only that registry's single broker ever staged.
- **How this was gotten wrong** — the backlog row said the two dashboards "alternate the broker
  role". They cannot. I repeated the row rather than reading `lease.rs`, and told the human the fix
  was small on that basis. The row is rewritten.

## 2026-12-20 — an unclaimed request is reported, not omitted

- **Decision** — `spawn --status` lists a request that has NO receipt, as `ReceiptState::Unclaimed`.
  That is the one state no receipt file ever carries.
- **Why** — only a pmtui dashboard takes the broker lease, so on a host whose dashboard is closed a
  request sits in `spawn-requests/` and nothing starts it. The listing enumerated RECEIPT ids alone
  (`spawn_status.rs`), and an unclaimed request has no receipt, so it answered `children: []` —
  which a parent reads as "you never asked", not as "nothing is running it". Measured on a real
  fleet: two requests waited while `--status` said nothing, traced independently by the laptop
  session.
- **Why in `ReceiptState` and not a second document key** — the `--status` document's contract is
  that a parent's parse never branches on shape, and the shipped skill tells an agent to branch on
  `state`. A separate `unclaimed: []` array would leave every reader already in the wild seeing
  `children: []` and needing to learn a second key.
- **Not the broker** — this does NOT make pmd claim requests. That remains filed and large: the
  broker is a non-blocking state machine on the dashboard's event-loop thread, so moving it means
  extracting it, and a copy will drift. This change makes the gap VISIBLE rather than silent, which
  is worth more precisely because the real fix is not small.
- **AND NO RECEIPT FILE MAY CARRY IT, enforced in `read_receipt`** — putting the state in the enum
  also made it DESERIALIZABLE, and a review measured what that costs: `proves_staged` reads any
  state that is not `claimed` as proof a row was already staged, so a receipt saying "nothing picked
  this up" made the broker refuse its request PERMANENTLY with "its staged row was removed before
  its launch". `read_receipt` now refuses such a file as unreadable, which is exactly what it was
  before the state existed, so the broker claims and launches as it always did.
  THE COMPILER DID NOT FIND THAT ONE. The first version of this entry credited the exhaustive
  matches with naming every reader; they named three (`status_word`, `exit_code`, `state_name`).
  Five more absorbed the variant silently — `is_final` and `is_job_terminal` (`matches!`),
  `answered` (`other =>`), `job_state_word` (`_ =>`) and `proves_staged` (`!=`) — and the last was
  wrong. An exhaustive match is a list of the readers that MATCH, not of the readers that READ.
- **The unclaimed entries are collected FIRST** — receipts are tombstones that are never removed and
  `list_receipt_ids` caps at `MAX_RECEIPTS_LISTED` by lexicographic id, so taking receipts first and
  leaving requests the remainder meant that past 256 receipts a waiting request never appeared
  again: the same silence with noise on top, on exactly the long-lived projects most likely to leave
  one unclaimed. An unclaimed request is news; a tombstone is history.
- **A receipt that EXISTS but cannot be read is still a receipt** — the de-duplication tests the
  file's presence, not the parsed set. Testing the parsed set reported an oversized, truncated or
  EACCES receipt as `unclaimed`, which is a positive claim that nothing picked the request up, and
  the skill turns that into "tell the human no dashboard is running" beside a child that may be
  running.
- **Consequence** — the dispatch form groups `Unclaimed` with `Queued` (exit 3, printed `queued`),
  because a receipt it just wrote can never hold the state and the two must not answer differently.
  `status_word` says "not picked up yet", never "starting", because nothing started it.

## 2026-12-20 — a scratch dashboard on an autopilot row starts a real agent, and the skill now says so

- **Decision** — the product behaviour stands: `main.rs` runs `ensure_daemon_for_enabled_autopilot`
  BEFORE the dashboard opens, so autopilot means "it runs" even across a pmd crash or a reboot. The
  UI-testing skill changes instead.
- **Why** — the skill said "a seeded idle row launches nothing", which is true only below the
  autopilot tier, and step 6 tells you to seed exactly that tier to render a driven row. Measured by
  leaking it: after a scratch session, three `pmd` daemons and one `claude --permission-mode auto`
  REPL were still running against `/tmp` with every dashboard gone and no `n` or `enter` ever
  pressed. The skill's cleanup killed the two tmux servers, which the daemon and its REPL outlive by
  design — stopping pmd never kills a project terminal.
- **Rejected** — making pmtui ask before it starts a daemon, or skipping the startup recovery for a
  registry under `/tmp`. Autopilot that waits for a prompt is not autopilot, and a path that behaves
  differently for a test directory is a second product nobody verifies.
- **Consequence** — the skill names the exception, warns inside the recipe that triggers it, and
  kills the daemon by pid before either server. A contributor who presses nothing still checks.
## 2026-12-20 — the answer overlay renders the stop it submits, and says when that stop is gone

- **Decision** — `App::answering_stop` is the ONE lookup behind the open overlay: the stop
  `begin_answer` captured, re-found in the current selection. The renderer, the option cursor and
  `submit_answer` all read it, and a new reader goes through it rather than past it. When the
  captured stop is gone the overlay says so instead of drawing whatever took `stops.first()`, and
  the keybar sheds `Submit` on that frame — a chip for a key that can only refuse is a lie, and it
  is clickable.
- **"Gone", not "answered"** — the notice says "that question is no longer open", and
  `submit_answer`'s status agrees. An answer is one cause among several: a park replaces
  `open_stops` wholesale, autopilot going off empties it, an unreadable ledger renders no stops, and
  a removed row moves the selection to a neighbour.
- **Why** — a peer review drove the real dashboard and broke the previous arrangement: answer A,
  reopen A, then let the scheduler retire A while the overlay is up. `render/answer.rs` drew
  `stops.first()` while the keys and the submit targeted the captured id, so the frame changed to B
  and B's options over A's draft, and Enter answered "that question is already answered — nothing was
  sent" with only A in `answers.json`. The reply typed against the displayed question was discarded.
  Mutation-verified both ways: restoring `stops.first()` in the renderer reddens
  `both_stops_of_a_batch_are_answerable_from_the_dashboard_in_turn`, which now holds the overlay OPEN
  across the retirement and asserts B's question is absent.
- **Corrects "a batch is answerable from the dashboard one stop at a time" (2026-12-20), twice** —
  that entry called the remaining gap a missing COUNT. The count was never missing: the preview head
  already prints "N decisions" (`render/preview/head.rs`) and the stops block reserves a row for
  every sibling and counts the rest (`render/preview/stop_block.rs`). Measured at 150x45 on the test
  fixture: "⧗ waiting 57y · 2 decisions", then a `stops` block naming stop-a with its question and
  option. The same entry claimed a row needs a LIVE TERMINAL before open stops surface at all. It
  does not — that fixture has no terminal and no pmd, and renders `needs you` with both stops. What
  the tmux session actually showed was a hand-written ledger fixture that was wrong.
- **And the pane-dialog arm clamps too** — `resolve_answer` read `options.get(choice)` unclamped
  where the marker-stop arm beside it and the renderer both clamp, so a cursor past the end refused
  a dialog whose chosen option was drawn under it. Unreachable today (a pane-dialog stop's option
  list never shrinks under its own id), and clamped anyway rather than filed: render and submit
  disagreeing is the defect this overlay was just fixed for.
- **Rejected** — deleting `answering_stop`'s `None` arm, which is unreachable in production (every
  path into `UiMode::Answering` sets the id, including `submit_answer`'s three reopens). Measured at
  18 failing tests, every one of which builds the mode by hand. The arm stays with a `shortcut:`
  note naming the structural fix: move the id INTO `UiMode::Answering`, and the fallback goes with
  it. Also rejected, for the same reason it was rejected in the entry below: having the overlay skip
  to the next unanswered stop.
- **Consequence** — a count would not have fixed anything, and a person who answers and sees the same
  question again is reading an honest frame, not a stale one.
- **A second review caught the first version of THIS entry claiming the submit already read the
  helper when it still hand-rolled a byte-identical copy.** Two copies of that lookup is exactly how
  the defect arose, so the claim mattered more than the duplication: the next edit to the rule
  (pinning the row by `(host, id)`) would have reached the renderer and not the submit. Fixed, and
  the test's doc comment now names WHICH of its assertions bind the renderer — only the two
  `screen.contains` checks do, measured by deleting them and reverting the fix to a green run.

## 2026-12-20 — a batch is answerable from the dashboard one stop at a time

- **Decision** — the dashboard answer path is left as it is: `begin_answer` targets
  `view.stops.first()`, and a person answers a batch one stop at a time.
  `both_stops_of_a_batch_are_answerable_from_the_dashboard_in_turn` pins the whole sequence.
- **Why** — the open question was whether a two-stop batch can DEADLOCK in the UI. Only a pmd tick
  retires an answered stop from `open_stops`, so the worry was that `s` would keep re-offering the
  first question and the sibling would never be reachable. Measured: it is reachable.
  `on_blocked`'s partial branch retires the answered stop WITHOUT nudging, and the next `s` then
  targets the sibling. Both answers land in one `answers.json`, which is what closes the batch.
- **AND THE REAL GAP IS A RENDERING ONE, which this test does not close.** Nothing on the row, the
  overlay or the keybar says how many decisions are open. Between an answer and the next tick, `s`
  re-offers the same question, so a person who answers, sees "needs you" again and gets the same
  question back cannot tell whether they are stuck or whether a second decision waits behind it.
  `view.stops.len()` already has the number. → `docs/review-backlog.md`.
- **Rejected** — making the overlay skip to the next UNANSWERED stop, which would need the dashboard
  to read `answers.json` and decide what pmd has not yet retired; that is pmd's judgement, and a
  dashboard guessing it would re-introduce the split-brain the ownership rule exists to prevent.
  Also rejected: having the dashboard retire the stop itself — only pmd writes the ledger.
- **Consequence** — answering the same stop twice before a tick is harmless: the latest answer wins
  (`latest_answer_wins_when_a_stop_was_answered_more_than_once`) and the overlay shows which question
  it is offering. Mutation-verified: targeting `stops.last()` instead reddens the new test.

## 2026-12-20 — a bare count is not worth a byte of the decider's budget

- **Decision** — `project_situation` keeps quoting `summary` alone. A sibling COUNT was written,
  measured and REVERTED.
- **Why reverted** — the count was decoration with a measured cost. A review built 16 short two-stop
  records against the compiled projection: the old history was 1,877 bytes and still carried an older
  line, "Continue on staging only."; with the suffixes it crossed the 2,048-byte budget and that line
  DISAPPEARED. Newest-first ordering applies only WITHIN the history, and LIVE open stops are
  appended after it, so they can be pushed out too. Against that, no verdict benefit was ever shown:
  two batches with the same first question and the same size produce identical text, the count says
  nothing about what was asked or authorised, and `advise/prompt.rs:46` already tells the decider to
  verify the current choice independently. "The decider believed less had been handled" was an
  unmeasured hypothesis, and the unit test proved formatting rather than any changed verdict.
- **And it would not even have applied evenly**: a two-id escalation whose first stop has no question
  projects an empty string, so an options-only first stop gets no count however many siblings it has.
- **AND THE ROW THAT ASKED FOR THIS WAS WRONG TWICE, both times mine.** It said the other questions
  could be shown "even though `DecisionRecord.asked` now identifies each one" — they cannot, because
  `asked` holds FINGERPRINTS and storing the text would bypass the history detail cap. Then the
  correction over-reached in the other direction: the text is absent from `DecisionRecord`, NOT from
  the product. Per-stop decider runs carry the question and options (`marker.rs:578`,
  `supervisor.rs:192`), capped at 400 characters and 50 runs (`job.rs:457`), and both the audit and
  the decision UI render them.
- **Rejected** — joining those runs back to a `DecisionRecord`: there is no stable `stop_id` join.
  `seq` is the consult sequence, timestamps are not unique, and a skipped run can be written before
  filtering, so any join would be a guess. Also rejected: reading `raw.jsonl`, which is rotated and
  best-effort, and which would put file I/O inside a pure projection.
- **Consequence** — if a decider need is ever DEMONSTRATED, the shape to build is a combined display
  excerpt assembled at WRITE time from the escalation actually retained, sharing one fixed per-record
  text budget, with the identity fingerprints left separate — truncating a DISPLAY does not merge
  decision identity. Not built on speculation.

## 2026-12-20 — a typed human-owned effect outranks the risk label

- **Decision** — a draft whose effect `requires_human()` is promoted to `StopKind::Capability`
  whenever its kind reports worker uncertainty, with no regard for `risk_class`. The promotion is
  scoped by `policy::is_worker_uncertainty`, one exhaustive match that `decide_kind` reads too.
- **Why** — the promotion was guarded on `labelled_effective != Hard`, so ONE draft routed two
  opposite ways on its label alone. An `ambiguity` carrying a `requires_human()` effect became
  `Capability` and escalated when labelled `low` or `medium`, and kept the uncertainty kind when
  labelled `hard` — which `decide_kind` AUTO-FLOWS under Autopilot. A worker that marked its
  STRONGEST concern therefore reached the human LESS often, which inverts what the label is for. The
  effect axes state that an action needs human authority; a risk label is evidence, not a veto.
- **Found by a peer review of documentation.** Writing down which kinds reach a human is what
  exposed it: the rule could not be stated truthfully, because it was not true.
- **Rejected** — promoting EVERY `requires_human()` draft, which was the first fix and broke four
  tests: a `publish` draft became `Capability`, replacing a specific request with a vague one. The
  five human-owned kinds already force Hard and need no promotion. Also rejected: making a
  Hard-labelled `ambiguity` escalate instead, which would remove the Autopilot review the tier exists
  to provide for ordinary uncertainty.
- **Consequence** — ordinary uncertainty with no human-owned effect still auto-flows under Autopilot.
  A human-owned kind KEEPS its specific kind: the five already force Hard on both tiers at every
  label, and promoting one would only replace "publish" with the vaguer "capability", while the typed
  effect still reaches the decider-skip audit and the draft fingerprint.
  `is_worker_uncertainty` matches exhaustively, so a new `StopKind` fails to compile until someone
  decides which side it is on, and the skill's own drift test reads the same function and the same
  `StopKind::ALL`. A review noted that a HAND-WRITTEN list in that test would have let a ninth kind
  pass it even after production forced the classification, so the enumeration is now shared and
  guarded beside the enum; measured, a ninth variant fails to compile in `pmstate` and in `policy`. No
  `docs/decisions.md` entry justified the `!= Hard` clause; it arrived with the initial import.
  Mutation-verified: restoring the guard reddens
  `a_hard_label_does_not_cancel_a_human_owned_effect`, which drives all three labels.

## 2026-12-20 — the batch guarantee is proved at a real pane, not only at the scheduler

- **Decision** — `one_marker_with_two_decisions_is_delivered_once_with_both_answers`
  (`tests/integration/job_scheduler.rs`) drives a real tmux pane with a shell `claude` that records
  every line it receives. It asserts three things from WHAT THE AGENT RECEIVED: one report carrying
  two stops parks as ONE batch; answering one decision delivers NOTHING and does not put that answer
  on the pane; closing the batch produces EXACTLY ONE more delivery, carrying both answers.
- **Why** — the guarantee was pinned only by `job_engine/tests/stops.rs:94`, against a seeded ledger
  and a `FakeDriver`. That proves what the scheduler believed it sent. It cannot prove that a real
  worker's report produces one batch, that a partial answer types nothing at the pane, or that the
  text reaches the agent. Every defect this area shipped was found by a peer READING a diff, which is
  not a test strategy.
- **Rejected** — asserting on `sent_keys` from the driver, which is the `FakeDriver` assertion one
  layer up and still never touches tmux. Also rejected: counting deliveries from the ledger's events,
  which is the harness's own account of itself; the count comes from the agent's transcript instead.
- **Consequence** — the stub pins the delivery opener ("You are a long-running agent") as the
  countable unit, so a change to the nudge preamble will fail this test rather than silently stop
  counting. Mutation-verified: disabling the `still_blocking` hold in `on_blocked` makes the agent
  receive two deliveries instead of one, and the test reports it at the pane.

## 2026-12-20 — the worker skill names the kinds that reach a human

- **Decision** — `skills/pmtui-worker/SKILL.md` names both groups: `publish`, `merge`,
  `confirm_done`, `stuck` and `capability` reach the human at every tier, and `ambiguity`,
  `expert_needed` and `worker_stuck` are answered by a decider under Autopilot. It also says that
  `risk_class` does NOT move a stop between the groups.
  `the_skill_names_the_kinds_that_reach_a_human_and_the_kinds_that_do_not` pins the text to
  `policy::effective_risk_kind` so the two cannot drift.
- **Why** — MEASURED ON THIS PROJECT, BY THIS AGENT. A worker asked its human for a product decision
  it had itself called human-only in the same message, and labelled the stop `ambiguity` with
  `risk_class: "medium"`. `effective_risk_kind` floors that kind at `Medium`, and `decide_kind`
  routes Medium to the decider under Autopilot, so the supervisor resolved it and the human never
  saw the question. The skill said "choose a human-owned `kind`" and named none of them, so the
  agent chose the plainest-sounding word for "I am not sure" and silenced its own escalation.
- **AND THE LABEL IS NOT A LEVER.** `decide_kind` sends ordinary worker uncertainty to the decider
  under Autopilot EVEN WHEN the worker labelled it Hard, deliberately: the label is evidence, not
  authority to interrupt a person. An agent that reads only the `risk_class` guidance concludes the
  opposite.
- **Rejected** — making `ambiguity` escalate when the worker labels it Hard, which is the obvious
  reading of the bug. That is the auto-flow the tier exists to provide, and the neighbouring decision
  records it as deliberate. The fix belongs in what the worker is told, not in the routing.
- **Consequence** — the skill now carries a fact that the dashboard and the policy already agreed on
  and that no shipped text stated. The test fails if a kind is added to either group in `policy.rs`
  without the skill naming it.

## 2026-12-20 — a repeat is recognised per decision, and an unidentified record is no evidence

- **Decision** — `DecisionRecord` carries `asked`, one
  [`StopDraft::decision_fingerprint`](../src/worker/result.rs) per entry of `stop_ids`, paired by
  index. A stale report's decision is dropped only when a record that IDENTIFIES its decisions shows
  the stop which asked THAT SAME decision was answered. The identity is a hash of a STRUCTURED
  encoding of everything the worker said: question, options, `context_ref`, reported kind, risk class
  and the typed effect. A record without `asked` suppresses NOTHING.
- **Why** — a human reported escalations with the same context arriving one after another.
  `DecisionRecord.summary` holds only the FIRST escalated question while `stop_ids` holds all of
  them, so a report re-asking the SECOND question matched nothing and escalated again.
- **AND FOUR VERSIONS OF THE FIX HID A NEW DECISION, which is the worse failure.** Each was found by
  an adversarial peer review that reproduced the consequence in a scheduler test — `Monitoring`,
  `open_stops` empty, a request nobody had answered never reaching the human:
  1. Matching the question TEXT per stop: the same wording against `prod-result` instead of
     `staging-result`, offering "publish production" instead of "publish staging", was dropped.
  2. Computing the identity from `OpenStop`: `policy::effective_risk_kind` reduces several drafts to
     one routing kind, so by then the typed effect is gone and an answered ORDINARY publish hid a new
     PRIVILEGED one. Identity is therefore taken from the DRAFT, before routing discards it.
  3. Falling back to `summary` when `asked` is absent: `park_capability_stop` writes a synthetic stop
     whose question comes from a PANE, and its brand-new record read as legacy and suppressed an
     unrelated worker request.
  4. The same fallback comparing `Option<&str>`: `None == None` matched a blank stored question
     against an options-only new request.
- **So the rule is that missing identity means UNKNOWN.** A record written before `asked` existed, or
  by a writer that cannot supply it, is not evidence about any decision — not even about its first,
  whose `summary` proves what was asked but nothing about the choices, context, kind or effect of the
  candidate. Reports predating this change lose suppression, deliberately: one extra prompt is the
  direction this filter must fail in.
- **Rejected** — one `DecisionRecord` per stop, which would have fixed the pairing for free: it
  multiplies `digest.escalated` by the number of stops, changing a number the audit publishes. Also
  rejected: storing the question text, which bypasses the 2,000-character history detail cap at
  `job/events.rs` across up to `DECISIONS_SLICE_MAX` entries and can push the ledger past the doctor's
  read budget; truncating it instead would merge decisions that differ only in a long suffix, which is
  hiding bug 1 by another route. Also rejected: concatenating the identity fields with a delimiter — a
  field value can imitate a boundary, so the encoding is JSON. Also rejected: an equal `context_ref`
  as proof of an equal decision. Also rejected: dedup on reworded text after a nudge, which the
  neighbouring entry deliberately allows, because a live agent rewords what it re-raises.
- **AND ONE CLAIM HERE WAS WRONG.** A first version said the group test also dropped a repeat of the
  FIRST question when only a SIBLING had been answered, and called it a lost escalation. It is not
  reachable: `on_blocked` keeps the run `Blocked` while any stop is unanswered, so that stop stays
  parked in front of the human. Its test passed against the old logic too, which is how the claim was
  caught; it was deleted rather than kept. The review confirmed the withdrawal and warned against
  generalising it to a historical match against a DIFFERENT new decision, which is bug 1.
- **Consequence** — the guarantee is scoped in `docs/SPEC.md` to a report the worker wrote BEFORE the
  product last spoke to it, because that is all `predates_what_we_told_it` covers: a worker that asks
  again after the answer is asking on purpose, and the history is bounded. Four mutations hold the
  rules: the group `summary`, an identity without the effect, an identity of question text only, and
  a first-id-answered fallback each redden their own test and no other.

## 2026-12-19 — the decision record is newest-first, and the undated entries stay grouped

- **Decision** — `docs/decisions.md` is a newest-first journal, like `docs/progress.md`. A new entry
  goes at the top. The 47 dated entries were reordered newest-first and lifted above the topical
  sections, which are now closed under "The undated foundation". Entry text is VERBATIM apart from
  eleven cross-references.
- **Why** — the file ran THREE conventions at once: 14 topical sections of undated `###` entries,
  then 47 dated `##` entries in OLDEST-first order (the reverse of `progress.md`), and two entries
  added on 2026-12-19 that went into a topical section and so joined neither sequence. Adding a
  decision meant choosing between them. One 2026-12-17 entry was also already misfiled after the
  12-18 block.
- **Rejected** — DATING THE UNDATED ENTRIES FROM GIT, which was tried and measured wrong. A
  first-commit date is not a decision's date, and an adversarial audit found it invented dates for
  89 entries and changed 37 more that carried their own, three into self-contradiction (entries
  citing "the 2026-12-17 entries" became 12-17 themselves). The charter had already said these
  entries have no date and that version markers are the dating that exists; the reorder deleted that
  very paragraph. Also rejected: COMPRESSING THE PROSE. Twelve agents rewrote both files to a fixed
  four-bullet shape and reached only 84–90% of the original length, because the content is paths,
  symbols, test names and measurements. The same audit found the charters of both files dropped and
  three verbatim human quotes paraphrased. A 10% saving is not worth a lost quote.
- **Consequence** — cite an entry by TITLE and date, never by "above" or "below": eleven positional
  references ("the entry above rejected `skip_serializing_if`") had to be repaired here, and they
  break again on any reorder. `docs/progress.md` was left alone — it was already newest-first and
  correctly shaped. Verified: 196 entries in and 196 out, 2126 distinct code tokens with no
  occurrence lost, no link target lost, and every body line byte-identical except the eleven
  repairs and the charter's own append-only sentence.

## 2026-12-19 — the real-codex gate waits for the composer, never a clock

- **Decision** — `a_real_codex_turn_writes_its_conversation_id` polls the pane for codex's composer
  placeholder before it types, and polls again for the typed text before it submits. A dialog on the
  pane FAILS the gate with instructions; the test never answers one.
- **Evidence** — measured on the devbox against codex 0.179: the old fixed 12-second sleep typed
  into whatever was on screen. The composer appears first and codex's "Hooks need review" dialog
  arrives AFTER it, so the literal text went to the dialog, which ignores letters, and the blind
  `Enter` answered it. The gate then failed for 192 seconds with an empty composer, `Context 0% used`
  and `turns: None` — a report that reads exactly like the missing-id bug the gate exists to catch.
  It failed identically on `main`, so it had been diagnosing nothing for as long as the dialog existed.
- **Rejected** — a longer sleep (the dialog is not a race, it is a gate); answering the dialog to get
  a green run, which is the one thing `docs/DESIGN.md` "Trust boundaries" forbids; and skipping
  instead of failing, because a gate that goes quiet when blocked teaches people to ignore it.
- **AND IT GRADED THE BUG AS A PASS.** The gate broke out of its wait on the FIRST id to appear and
  then asserted `turns >= 1`. Unguarded, the first id is the title thread's, which parses fine, so
  both assertions passed on the broken code. It now asserts `turns == Some(1)` after waiting out
  `SETTLE` for a second byte — the assertion alone was not enough, because the title's notify can
  land after the count is read, which made one mutation run pass and another fail.
- **EVERY ENTER IS RECHECKED, not just the draft.** A dialog can open between the draft check and the
  keystroke, so each `Enter` first asks the product's own `classify_dialog` and fails if a dialog is
  there. Teardown is a `Drop` guard: before it, an `assert!` firing on a blocked startup left a live
  codex and a scratch tmux server behind — the very asserts most likely to fire.
- **Consequence** — the gate now says which dialog blocked it, and the human answers it once in their
  own codex. The second `Enter` matches what every production pane write does on codex.

## 2026-12-19 — codex names a session on its own thread, and that thread is not the session

- **Decision** — the codex `notify` hook rejects the whole payload of codex's own title turn, by
  matching the title prompt in `$0` and exiting 0 before anything is written. Both halves are
  skipped: no id, and no turn byte. The hook EXTRACTS the first input message and tests that string
  alone (`first_input_message_expr`): it must open with codex's sentence and go on to contain the
  newline-delimited `\n\nUser prompt:\n`, with a `*` between them spanning only the character budget,
  which codex may retune (`title_turn_patterns`, `src/worker/launch.rs`).
- **Evidence** — codex titles a conversation by running a SEPARATE thread with its own
  `thread-id`, and that thread fires `agent-turn-complete` like any other. Unfiltered it did two
  wrong things at once: it wrote a FOREIGN id over the session's identity, and it appended a
  second turn byte for one human turn. The id is the costly half — pmd reconciles the hook's id on
  every tick, so a restart inside that window resumes a conversation with no rollout file at all.
- **Rejected** — filtering on `client`, on `type`, or on the shape of `last-assistant-message`: on
  codex 0.179 the title payload carries `client: "codex-tui"` and the same `type`, `cwd` and key set
  as a real one, and the message body is agent-reachable text. Rejected too: a codex config switch —
  0.179's TUI config has `terminal_title` and no thread-title toggle, and the internal
  `thread_source: "thread_title"` tag is not part of the `UserNotification` shape, so a hook-side
  filter is the only available lever. Rejected too: accepting the extra turn byte as harmless —
  turn bytes feed `turn_signal_health` and `agent_loop_working`.
- **AN UNANCHORED MATCH WAS MEASURED WRONG.** The first version matched the sentence ANYWHERE in
  `$0`, and the `case` word is the whole payload — including `last-assistant-message` and the rest
  of `input-messages`, which the AGENT writes. A review ran it: a payload whose
  `last-assistant-message` merely NAMED the prompt ("Because launch.rs matches Generate a concise,
  single-line task title in the payload") wrote neither the id nor the turn byte. The likeliest
  victim is a session working on THIS repository, where the sentence lives in `launch.rs` and in
  `docs/`, and on a first turn that costs the session its identity outright. Hence the anchor.
- **THE ANCHOR'S SHAPE IS MEASURED, NOT ASSUMED.** A payload captured off a live codex 0.179 on
  2026-12-18 is COMPACT, so `"input-messages":["` is contiguous and may be anchored to:
  `{"type":"agent-turn-complete","thread-id":"01a28d94-…","turn-id":"…","cwd":"…",`
  `"client":"codex_exec","input-messages":["Reply with the single word ok"],"last-assistant-message":"ok"}`.
  Those verbatim bytes are now a fixture (`CAPTURED_PAYLOAD`), because every other fixture here is
  hand-written from codex's source and a hand-written fixture is what shipped this feature broken the
  first time.
- **THE TITLE PAYLOAD ITSELF IS NOW CAPTURED, AND IT MOVED THE DESIGN TWICE.** Logging `$0` ahead of
  the guard during the gate's own launch produced codex 0.179's real title payload
  (`CAPTURED_TITLE_PAYLOAD`). Two things in it were not what this entry first claimed. Its
  instructions end `\n\nUser prompt:\n` before the human's text, so the pattern can require BOTH ends
  of the template instead of only the opening — which closes the one false positive the anchor still
  had, a first prompt that merely OPENS with codex's sentence. And the title landed SECOND, after the
  real turn, so the foreign id overwrote a good one and STAYED; an earlier note here said it lands
  near the start of the first turn, which is one ordering of a race, not the rule.
- **A GREEN GATE IS NOT PROOF, AND TWO ROUNDS OF PEER REVIEW WERE NEEDED TO SAY SO HONESTLY.**
  Replacing the guard's `case` body with `:` was first run once, reported `turns: Some(2)`, and was
  written up here as live proof. Rerun, the SAME mutation PASSED — the title's notify can arrive
  after the gate reads the byte count. So the gate now waits up to `SETTLE` (45s) for a second byte
  and fails the moment one appears: guarded it passes in 50.7s, with the guard disabled it fails in
  6.2s. THAT IS STILL ONLY A BOUNDED CHECK. A reviewer then delayed the disabled guard's title arm by
  60s and had it leave a marker: the marker was there, so the title really fired, and the gate PASSED
  in 50.67s anyway. No wait proves the ABSENCE of an asynchronous event; it only bounds it.
- **So the proof and the net are different artifacts, deliberately.** What proves the pattern rejects
  codex's real title payload is the unit test firing those CAPTURED BYTES, which is deterministic.
  What the live gate proves is the wire contract — that codex's own payload reaches the hook and
  yields an id the readers accept. `turns == Some(1)` is the regression net around both, and it is
  documented as a net at the assertion itself so nobody promotes it later.
- **Consequence** — a false positive now needs a first prompt that opens with codex's sentence AND
  goes on to contain the newline-delimited delimiter, in that same first message. The guard still
  matches a codex prompt string, so it needs
  re-checking when codex changes that prompt, and the two failure directions are both silent: loose
  over-matches and loses a turn, tight under-matches and lets the id bug back. Both key spellings are
  accepted, as the id grep already does. Five tests hold it, all firing the real argv: codex's
  CAPTURED title payload, a captured real turn, an agent that merely names the prompt, a person
  ASKING for a title, and the snake_case migration case.

## 2026-12-18 — claude's Interrupt and StopFailure are turn ends

- **Decision** — the claude `--settings` injection (normal launch and fork) registers `StopFailure`
  beside `Stop`, and `Interrupt` too when the `claude` on `PATH` is 2.1.335 or later. All of them
  append the same turn-end byte `.` to `turn-complete`, so the file still means one byte per turn
  end and every reader is unchanged. The version comes from `claude --version`, probed once per
  process with a 3s bound (`installed_claude_supports_interrupt` in `src/worker/launch.rs`); a
  failed, slow or unparseable probe omits `Interrupt`, which is the old behaviour. Under cargo
  (`CARGO_MANIFEST_DIR` set) the probe is skipped, so no test runs a real claude.
- **Evidence** — claude 2.1.351, live, with TMUX set: `Interrupt` fired once per Esc (3/3), and no
  `Stop` followed it. An Esc therefore left the nudged turn looking unfinished, and
  `turn_in_progress` held an idle pane until the stall backstop. Only Esc was measured. claude's
  documentation says `Interrupt` also covers Ctrl+C, a stop request (reason `stop`) and a
  permission denial (reason `permission_denied`). claude 2.1.300, which predates `Interrupt`, shows
  an interactive "Settings Warning … Unknown hook event "Interrupt" was ignored" dialog at EVERY
  launch when it is registered (in `-p` mode it prints the warning and `Stop` still fires), hence
  the version gate. 2.1.300 accepts `StopFailure`. `StopFailure` is documented as the end of a turn
  an API error stops; it could not be triggered on 2.1.351, so it is not live-verified. This build
  prints `claude 2.1.351.2007 (ASBX Claude Code, channel stable)`, so the parser takes the first
  token that starts with a digit.
- **Rejected** — `UserPromptSubmit` start records that hold a nudge until an end. A start that
  nothing closes (a host `UserPromptSubmit` hook that blocks the prompt, a Ctrl+Enter queued send,
  claude exiting mid-turn, possibly a slash command) holds an idle pane until a false `Stuck`.
  Before this, with no baseline after a monitoring report, that pane fell to the screen gate.
  Holding on a `Stop` whose `background_tasks` is non-empty, until claude's own wake turn ends: an
  agent that starts a long-lived background task (a server, a watcher, a long build) and writes a
  monitoring marker would get a false `Stuck` at the 1800s backstop instead of its scheduled
  nudge. Both holds buy little: pmd nudges on the agent's own schedule, and claude queues text
  typed mid-turn. Registering `Interrupt` unconditionally: it blocks every launch on an older
  claude. `#{pane_title}` as a busy signal: claude animates it (`◐`/`◑`) only when `TMUX` is not in
  its env, and a pane tmux spawns, which is pmtui's case, shows `✳ <topic>` for the whole turn.

## 2026-12-18 — the skills install command takes every published skill

- **Decision** — `install.sh`, `skills::INSTALL_COMMAND` and the README run
  `npx skills add hung-phan/pmtui[#<tag>] -g -y -a claude-code -a codex` with no `--skill` list.
- **Why** — the list only repeated what the repo already says: the CLI skips a skill marked
  `metadata.internal: true` (the decider, and the repo's own UI-testing skill), and
  `tests/repo_contract_test.sh` keeps those marks. A list is one more place to update when a skill is
  added. Asked for by the user.
- **Evidence** — `npx skills add 'hung-phan/pmtui#v0.4.0' --list` found exactly the 4 user skills;
  a project install with no `--skill` installed those 4 and nothing else.
- **Rejected** — keeping the list as a guard: the internal marks are the guard, and they are tested.

## 2026-12-18 — the skills are published through `npx skills`

- **Decision** — `skills/` is the published source, installed with
  `npx skills add hung-phan/pmtui -g -y -a claude-code -a codex --skill pmtui-worker pmtui-spawn
  pmtui-message pmtui-coordinator` (the vercel-labs `skills` CLI). The three `agent-manager-*`
  skills are renamed `pmtui-worker`, `pmtui-decider`, `pmtui-coordinator`. pmtui and pmd write no
  skill files: the launch-time `.agents/skills` copies, the `.claude/skills` symlinks and every
  freshness check are gone. `install.sh` runs the command after each install or update, pinned to
  the release it installed (`main` for a source build) as `owner/repo#<tag>`; without `npx`, or when it fails, it prints
  the command and the install still succeeds. pmd checks only whether the engine finds
  `pmtui-worker` (`<root>` then `$HOME`, `.claude/skills` for Claude, `.agents/skills` for Codex) to
  pick the nudge's lean form or its inline fallback; `pmd doctor` warns about each missing skill,
  with the command as the remediation. The decider and the repo's `pmtui-ui-testing` carry
  `metadata: internal: true`, so the CLI does not offer them. The spawn, message and coordinator
  skills now stop when `PMTUI_BIN` is not set, because a user-level install loads them in sessions
  pmtui did not start.
- **Why** — the human: creating `.agents` and `.claude` in every project "is not the long term
  solution"; expose the skills folder, rename to `pmtui-*`, have the installer run the install, and
  "retire all the logics that try to ensure the skill is up-to-date". Pinning to the release tag
  makes "update the binary" also "update the skills", so no freshness code is needed.
- **Evidence** — `npx skills add <this tree> --list` (CLI 1.11.0) lists exactly the four published
  skills once `internal: true` is set; before, it listed six. A global install into a scratch HOME
  with the command above exited 0 and wrote `~/.agents/skills/<name>/` plus a
  `~/.claude/skills/<name>` symlink to each. The pin is `owner/repo#<tag>`: the CLI's own source
  reads a `#` fragment as a git ref from 1.5.0, while `@<tag>` is a version pin only from 1.8.0 and
  a skill filter before it (read from the published 1.1.0-1.11.0 tarballs). `npx skills add
  'hung-phan/pmtui#v0.3.31' --list` listed that tag's skills; an unknown ref failed with "Remote
  branch ... not found".
- **Migration** — older releases left `.agents/skills/{agent-manager-worker,agent-manager-coordinator,
  pmtui-spawn,pmtui-message}` and their `.claude/skills` links in each project, and the engines still
  load them. pmtui does not delete them (files in the user's tree). `pmd doctor` reports each skill
  only as found or missing, and never compares a copy's text: a project-level `npx skills add` is a
  legitimate install, and its version is the user's choice. It warns separately about
  `agent-manager-*` folders, with a shell-quoted `rm -rf`, and names a folder only when it resolves
  inside the project and outside the user's own skill folders. Old `pmtui-spawn`/`pmtui-message`
  project copies are left to a README upgrade note: telling them from a project install by
  `skills-lock.json` was tried and rejected, because a review showed it misfires both ways — a
  project rooted at `$HOME` (or linking its skills folder there) would be told to `rm -rf` the
  user's global install, and `--no-lockfile` or `lockfile: false` installs write no lock. `.gitignore` keeps
  ignoring those folders, so a checkout an older pmd wrote into cannot commit them. A machine
  updating from an older release runs the OLD installer, which has no skill step; the next day's
  update, run by the new installer, installs them.
- **Install path** — `install.sh` runs the skill install on every install and every update,
  including an `--update` that finds the binaries current, and records nothing: `npx skills add` is
  idempotent, so an offline or failed install is retried by the next update. `npx` runs under
  a watchdog (`AGENT_MANAGER_SKILLS_TIMEOUT`, 120s), because the background update holds
  `update.lock` while it runs. `INSTALL_COMMAND`, which doctor prints, is pinned to the binary's
  own `v<version>`, as the installer is. A non-numeric or zero timeout falls back to 120s, because
  `sleep` of one returns at once and the watchdog would kill `npx`. `--uninstall` prints the
  `npx skills remove` command and leaves the skills. The check reads `$CLAUDE_CONFIG_DIR/skills`
  for Claude when it is set, as `npx skills` installs there; the caller resolves that folder once
  (`skills::UserSkillDirs`), so a test passes explicit folders and the variable cannot leak in. pmd re-checks `pmtui-worker` on every sweep, so a removal is seen.
- **Rejected** — keeping the launch install as a fallback: it is the per-project litter the human
  asked to remove, and a project copy outranks the user-level install. Comparing installed copies
  with the embedded text in doctor, or stamping the installed ref in `$STATE_DIR/skills`: both are
  freshness logic the human asked to retire. Auto-deleting copies
  older pmtui wrote into projects: they are files in the user's tree, so doctor names them for the
  human. Running `npx skills remove` from `--uninstall`: the skills may serve other installs; the
  command is printed instead. A runtime marker that makes `pmtui spawn` refuse inside a job: a job's
  argv already unsets `PMTUI_SESSION`, `PMTUI_STATE_DIR` and `PMTUI_BIN` (`build_job_command`), so
  the command exits 1 `not_in_a_session` there even when a user-level install shows the job the
  spawn skill; a second mechanism would guard the same door. Walking parent directories or reading `CODEX_HOME` in the check: a
  shortcut, noted at `skills::installed`.

## 2026-12-18 — codex 0.179's hook-trust prompt, and busy read only from the engine's footer

- **Decision** — three narrow recognisers in `src/tmux`:
  - `classify_codex_trust_dialog` also anchors on "Hooks need review", codex's hook-trust prompt
    after folder trust. It is a heading with no `?` line, so the general rules missed it. Being a
    short phrase, it counts only as a whole line, never inside agent prose. Human only: trusting hooks lets them run outside the sandbox.
  - `dialog_block_boundary` ends an option block at codex's footers ("enter confirm · esc skip",
    "enter continue · esc back"), which were being folded into the last option's text — the
    escalation read "Back to Agent Command Center enter continue · esc back …".
  - `classify_pane` no longer reads any Braille glyph as Busy. codex 0.179 draws its welcome logo
    in Braille art, so the idle first prompt read Busy forever and pmd never sent the goal. Busy
    now comes only from what the engine says about its own turn: the interrupt footer, or claude's
    spinner line.
- **Why** — found running a codex conductor for the first time (codex 0.179): after the human
  trusted the folder, the pane blocked on the hooks prompt while pmd showed `monitoring`, and once
  that was answered pmd kept deferring the first nudge (`monitoring until` moved forward on every
  tick).
- **Evidence** — the hooks fixture is the live capture (`FIXTURE_CODEX_DIALOG_HOOKS`); codex's busy
  screen, captured live, is `• Working (1s • esc to interrupt)`, which the footer rule already
  reads. The Braille rule dates from the first commit with no recorded evidence. Restarting the
  scratch pmd on the fix: it nudged the codex conductor at once, and the conductor dispatched both
  children.
- **Rejected** — narrowing the Braille rule to a glyph that leads a line of text (still a guess
  about artwork, which the next logo can break); auto-answering the hooks prompt with "continue without trusting" (it grants nothing, but answering trust prompts is
  the human's — DESIGN §5).

## 2026-12-18 — `pmtui --version` exists, for a person

- **Decision** — `pmtui --version` (and `-V`) prints `pmtui <crate version>` and exits 0, as
  `pmd --version` already did. `pmtui --help` now lists it, lists the `session` verb, and says a
  spawn asks for a child job (or a session with `--session`) rather than "a Standard child
  session".
- **Why** — found using the product: checking the installed version answered `unknown argument
  "--version"`. The 2026-12-04 entry rejected `--version` only as a VERSION-SKEW PROBE, since a host
  that predates the flag cannot answer it; that still holds, and remote callers still read
  `session`'s `command` field. A person asking "which pmtui is this" is a different need.

## 2026-12-18 — the coordinator and spawn skills are cut back to the procedure

- **Decision** — after the scenario fixes, the coordinator skill was rewritten around its wake loop
  and cut from 1,803 to about 1,030 words; `pmtui-spawn` from 1,638 to 1,392. The blocker rules
  became a sixth wake step ("Block only when you must") instead of their own section; rationale
  sentences, background and repeated cross-references were cut. Every pinned phrase and every rule
  stays.
- **Why** — the human: "make the skill simple and focus on the procedure and how to work. avoid
  unnecessary guidance." Each fix round had added a sentence of explanation per finding.
- **Rejected** — trimming the worker skill in the same pass: it was rewritten and reviewed for lost
  rules earlier the same day, and its bulk is the two JSON schemas the tests pin.

## 2026-12-18 — skill wording fixed from a scenario test

- **Decision** — fixed six misreadings a role-playing agent made from the skills alone: `queued` is
  re-asked with the dispatch command (it is absent from `spawn --status`); polling reads "check once
  at each later pause or wake"; a `done` child runs both `pmtui-spawn` checks and an ownership breach
  goes to `blockers`; children at work mean a `monitoring` marker, tracked in `in_progress`, not
  `activities`; the coordinator "never declares the project finished" and asks with `confirm_done`;
  a new attempt needs a new id only after the human says so. Then, at the human's "fix everything
  before release 0.3.30", the rest:
  - a re-ask needs the same id and every argument (`SpawnArgs`: message, title, name, dir, agent,
    model, kind), so the coordinator keeps them in one `dispatched.md` next to its checkpoint;
    `--wait` is not compared (`args_hash` omits it);
  - blockers go in the `status` line while other children run; a blocked marker only when a decision
    gates more work or nothing is in flight (a far-machine `capability` stop too); one stop per
    blocker, with a named `kind` (`ambiguity` for a child's question, `merge` for work that did not
    land, `stuck` for an ownership breach, whose commit may have landed, and for a run with no
    result); cancelled or failed children need no stop. Matches `policy::decide_kind`;
  - a peer's request is declined when it conflicts and accepted only when it serves the
    coordinator's own goal, "not only because a peer asked" — `pmtui-message`'s rule; `pmtui-spawn`'s
    far-machine line now quotes that rule instead of paraphrasing it;
  - `policy::ALWAYS_HARD_KINDS` gains `stuck` and `capability`: the typed floor already forced them
    Hard, the string table the dashboard reads did not, so a low-labelled `stuck` stop was gated Hard
    but could render non-hard;
  - a coordinator dispatches a long test run as a child;
  - the several-children loop prints each id and drops the `&`/`wait`, since `--wait 0` returns at once;
  - `needs_attention` says the human attaches through the child's row;
  - a marker carries one stop per decision (the coordinator's "one decision at a time" became "one
    decision per stop"); a `confirm_done` stop always reaches the human (`ConfirmDone` is forced
    hard), with `local` scope, `irreversible`, `ordinary` effect, since closing removes the session;
  - `queued` no longer reads "the child still works": no child exists yet;
  - the decider says "Verify each claim" under its "Verify" heading (decider benchmark run).
- **Why** — the human asked to check the prompts, to decide and test rather than ask, and then to
  fix everything before v0.3.30. The test: a fresh agent read only the three skills and acted out ten
  situations; 18 findings, all addressed.

## 2026-12-18 — the spawn skill's outcomes leave step 4

- **Decision** — `skills/pmtui-spawn/SKILL.md` keeps its 7-step procedure short. Step 4 now reads
  `state` and points to two sections: "What each state means" (one item per state, `done` ending in
  two named checks) and "What each error code means". Step 4 and the `done` item both name those
  checks, so an agent that follows only the steps still reaches them. Step 5 polls "until `state` is
  no longer `in_progress` or `queued`". Written in ASD-STE100 strict style; lint finds nothing.
- **Why** — the human asked to update the spawn skill and comply with the ASD-STE100 skill. Old
  step 4 held every outcome and every error code as one nested list, 30 lines deep.
- **Evidence** — an independent review found the move hid the ownership check and the
  omitted-field caveat from a step-only reader, and left "final state" undefined; all fixed.
- **Rejected** — an outcome table: the `done` entry and several code rules run 2–4 sentences, too
  long for a table row in the raw markdown an agent reads.

## 2026-12-18 — the worker skill leads with one per-wake procedure

- **Decision** — `skills/agent-manager-worker/SKILL.md` opens with "Each wake, in this order": eight
  numbered steps (read the nudge, handle pending context, reload the checkpoint, reconcile slow
  work, do the work writing the marker at each decision point, save the checkpoint, report, then
  continue or stop by `state`). The rules follow as reference sections in ASD-STE100 style: short
  sentences, one instruction each, lists for conditions, no semicolons. No rule was removed.
- **Why** — the human asked to simplify the worker skill with the ASD-STE100 skill and make the
  procedure easy to understand. The old file put the rules in prose order, so the per-wake order
  had to be assembled from six sections.
- **Evidence** — an independent review of old against new found eleven weakened or lost rules
  (e.g. "safe to continue with nobody attached" became "can continue", "unavailable, refused"
  decisions, "automatic" escalation, an unconditional checkpoint reload, the marker at each decision
  point inside the work step); all restored. Every phrase the skill tests pin is kept.
- **Rejected** — rewriting the JSON schema comments (they are the wire contract the tests pin).

## 2026-12-18 — a coordinator reports `queued` without a reason

- **Decision** — the coordinator skill tells the worker to report a `queued` request as `queued`
  and give no reason, because the product cannot tell an unclaimed request from one waiting for a
  free child seat.
- **Why** — found using the product: a scratch conductor dispatched three jobs with `--wait 0`,
  read `queued`, and told its human "3 jobs queued (no child seat yet)" while one of sixteen seats
  was in use; the dashboard had simply not claimed them yet. `pending_detail` names both causes.
- **Rejected** — having the CLI pick the cause (it cannot see the live count without the
  dashboard's frame); dropping the seat cause from the detail text (it is a real cause).

## 2026-12-18 — a landed child's branch goes with its row

- **Decision** — removing a job's row (retirement or `d`) deletes its `pm/*` branch after the
  worktree is pruned, with `git branch -d`: git deletes it only when its commits are on the
  checkout's HEAD. An unlanded branch, one whose worktree was kept dirty, and any branch while the
  checkout is on a detached HEAD (where `-d` checks the bare commit, which the next checkout
  orphans) stay. Work applied with `a` is copied by cherry-pick, so its branch stays too.
  `worktree::drop_branch` changed from `-D` to `-d`; it had no production caller.
- **Why** — since children land their own commits, every run left a `pm/*` branch holding nothing
  the checkout lacked: a scratch repo had three after three children. The old rule ("a commit's
  last home is not ours to drop") still holds, and `-d` is how it is kept: a branch that is not the
  last home is the only one that goes.
- **Rejected** — `-D` after our own ancestor check (two checks where git's one suffices); deleting
  at harvest time instead of removal (the row's worktree must go first, since git refuses to delete
  a branch checked out in a worktree).

## 2026-12-18 — the coordinator trusts a child's summary on landing

- **Decision** — the coordinator skill no longer confirms a landing with
  `git merge-base --is-ancestor <work.commit> HEAD`; the child's summary says whether its work
  landed, and that is the answer. Amends "a child lands its own commit", earlier.
- **Why** — the human asked why the coordinator tracks the commit at all, and what happens without
  one. The check has nothing to read for a child that made no commit or ran outside a repository,
  and the skill gave the command without that condition. Offered "drop it" or "keep it when
  `work.commit` is present"; the human chose to drop it.
- **Cost accepted** — a child that wrongly claims it landed is not caught by the coordinator.

## 2026-12-18 — a child lands its own commit

- **Decision** — a job in its own worktree lands its finished, checked commit on the branch that was
  checked out in the project directory when it started, in the way that suits the repository. It
  keeps its commit as it is, lands only while that checkout is still on that branch with no tracked
  changes, never stashes, resets, cleans, forces, pushes or deletes a lock file, and otherwise leaves
  the commit on its branch and says so. The coordinator confirms a landing with
  `git merge-base --is-ancestor <work.commit> HEAD` and reports work that did not land. `a` refuses a
  commit already on the branch. This REVERSES "a done child is applied by cherry-pick, not `a`", earlier.
- **Why** — the human: "Merge doesn't belong to human. Child can focus on the task and do whatever is
  right", then chose "each child itself" over the conductor or a per-merge approval. The prompt is
  stated as a goal and its limits, not a git recipe, at the human's request ("generic and make
  sense"). Measured on a scratch conductor with two parallel children: both landed, the second
  rebased onto the first. That rebase put the first child's files in the second's `work.touched`
  (`base..HEAD`), which would trip the coordinator's ownership check — hence "keep your commit as it
  is". The target branch is named at launch so a later `git switch` in the checkout is not a target.
- **Rejected** — the conductor as the one integrator (no race, but not what the human chose); the
  conductor merging after a per-branch merge stop (the human back in every merge); a prescribed
  `git merge --no-edit` recipe (the human asked for a generic prompt).
- **Measured** — a Codex job (codex 0.179, `--sandbox workspace-write`) landed too: a scratch
  conductor sent one `--agent codex` child, which committed `mul` and fast-forwarded `main` in the
  parent checkout, files and all, with a clean status after. No sandbox widening was needed.

## 2026-12-18 — a done child is applied by cherry-pick, not `a`

- **Decision** — kept: a `done` job retires the moment it reports, as `docs/SPEC.md` says. The human
  chose this over keeping such a row until applied. What changed is the instructions: both skills
  now have the agent name `work.commit` for `git cherry-pick`, and `docs/GUIDE.md` says `a` applies
  only a row still on the list.
- **Why** — found running a real conductor end to end: three child jobs finished `done` on their
  own branches (12/12 tests pass combined), the conductor verified them and told the human to
  apply them with `a`, and there was no row to press it on. The retirement line already names the
  commit and branch, so the commit is never lost; only the advice was wrong.
- **Rejected, by the human** — keeping a `done` row with a commit until `a` or `d` (a SPEC change to
  the job-outcome table).

## 2026-12-18 — the orphan sweep answers `ended_without_result`, not `outcome_unknown`

- **Decision** — `answer_orphan_receipts` writes `ended_without_result` with `error.code:
  job_failed`, the harvest's own answer for a terminal gone with no result. Supersedes the state
  (not the guards) of "a ready job receipt whose row is gone is answered `outcome_unknown`".
- **Why** — found reading `spawn --help` as an agent would: `outcome_unknown` is not an answer to the
  dispatch form (`spawn_cli::answered`), because it used to mean a TRANSIENT state the harvest
  would replace. The sweep made it final and nothing replaces it, so a coordinator re-asking under
  the request id read `in_progress`, exit 3, for ever — the loop the sweep existed to end. Only
  `--status` had been fixed. Proven through the dispatch path: `outcome_unknown` re-asks as 3,
  `ended_without_result` as 1.
- **Rejected** — making `answered` accept `outcome_unknown` (it would end the wait on the transient
  case too, which the harvest is about to answer properly); a new error code (the harvest's
  `job_failed` already names this case, and `ended_without_result` is in the published tables).

---

## 2026-12-18 — Claude's trust dialog is recognised in its "adds skills" layout

- **Decision** — `classify_claude_trust_dialog` finds the "Security guide" anchor anywhere in the
  rows between the question and the options, read as one text, not only as a row of its own; a
  narrow pane that wraps the phrase still matches (found by review). Every other anchor (the question, two adjacent
  options, the Enter/Esc footer, compared case-insensitively) is unchanged.
- **Why** — found by running a real Autopilot conductor in a fresh folder: newer Claude, for a
  folder that adds skills (every folder pmtui launches in, because it installs its own), draws the
  link at the end of "Files here can run code and change settings without asking. Security guide".
  The dialog went unrecognised, the pane read Busy, and pmd recorded `held: busy` on every wake: the
  row said "monitoring · working" and the header counted it running, for 30 minutes, until the
  stall backstop would have escalated a misleading "wedged, no progress". With the fix the same pane
  becomes "needs you — waiting on an interactive prompt… answer it there" within one sweep.
- **Not changed** — the dialog is `HumanOnly` and is never answered by pmd or a decider
  (`docs/DESIGN.md`, trust boundaries).

---

## 2026-12-18 — an old status yields its room to an overlay's key words

- **Decision** — the keybar remembers the status text it last drew and when it first drew it
  (`App::status_seen`, `status_is_stale`). In a non-Normal scope, once that status has stood for
  `STATUS_FRESH` (15s) and `status_is_failure` does not match it, the chips keep their words when
  they fit with `KEYBAR_STATUS_FLOOR` columns left, and the status is truncated into the rest. A
  status younger than that keeps its whole reservation, exactly as before. The Confirm overlay's
  "any other key cancels" note keeps its room on that path.
- **Why** — answers "an overlay's key labels do NOT outrank its status (tried, reverted)", earlier,
  which named what a real fix needs: telling a status raised in the overlay from one left over. AGE
  tells them apart without stamping the ~50 sites that assign `status`: a refusal of what was just
  tried is fresh, and a 15-second-old "selected hands-on" or "restart cancelled" is not. Measured
  live at 80x24: the composer read `Enter · ^X^E · ^X^D · Esc` for as long as an idle status stood,
  and now regains `Send · Editor · Clear · Keep draft` 15s after it, with no keypress.
- **Rejected** — expiring the status (`docs/SPEC.md` shows the newest status line; here it is only
  truncated); applying it to Normal mode (its width tiers decide labels there, by design).
- **The clock restarts on every key but plain typing** — the review: keyed on the TEXT alone, a
  refusal repeated word for word (Enter into an attached pane twice, 15s apart) inherited the old
  stamp and was cut on the keypress that raised it. `handle_key`, which clicks reach too, now clears
  the stamp for any key that is not a plain character or Backspace; typing does not, or an old status
  would never yield while a human types.

---

## 2026-12-18 — the help overlay wraps a description instead of cutting it

- **Decision** — `help_lines` wraps a binding's description (`stops::wrap_all`) onto continuation
  rows indented under the description column. Each wrapped row is its own `Line`, so one line is
  still one screen row and the scroll maths are unchanged; the terminal never wraps.
- **Why** — found using the product at 80x24: `?`, the one place every key is explained, cut most
  long descriptions with `…`, dropping the part that mattered — `p` lost "m starts autopilot again",
  `a` lost "(cherry-pick; confirms first)". Reading it whole also exposed a stale line: `i` said
  "^X rescinds" where the key is `^X^R`.
- **Rejected** — a wider overlay (it already takes the frame at 80 columns); letting `Paragraph`
  wrap (the scroll position counts lines, and a wrapped line is several rows).
- **Consequence, found by review** — the row count now depends on WIDTH, so widening the terminal
  lowers the last scroll offset; `k` and `PgUp` stepped back from the stale stored offset and moved
  nothing for several presses. They now clamp to the current maximum first. `r`'s help also read
  as if every restart cycles pmd; only an autopilot one does.

---

## 2026-12-18 — a finished job is called finished, not paused

- **Decision** — a disabled job row (finished, kept because its worktree is dirty or it failed)
  reads `finished` in its list row and preview head, and its Board card reads `FINISHED`. It stays
  in the Board's PAUSED column, as a staged spawn does. Answers the Limit of "a finished job row
  offers no resume", earlier.
- **Why** — the same lie in three more places: `paused` tells a human to resume, and resume refuses
  a job. A disabled job is one that failed, needs a human, or was done or cancelled with
  uncommitted work (`disable_row`).
- **`p` refuses a job, local as far** — the review found a local `p` on a RUNNING job still killed
  it and disabled the row, which then read "finished" for a job that was interrupted. The far
  host's `session --pause` already refused a job and the `p` chip was already hidden, so the local
  key now refuses too; `d` is how a job is cancelled. Each site already special-cases `spawn_staged` the same way, so this is one more arm per
  site rather than a new posture on the wire. The glyph stays the paused one.

---

## 2026-12-18 — an overlay's key labels do NOT outrank its status (tried, reverted)

- **Finding** — at 80x24 the composer's four chips go key-only (`Enter · ^X^E · ^X^D · Esc`) when a
  status needs its reservation, even one as idle as "selected hands-on". The cost the clear chip's
  entry records ("a fourth chip costs the composer its labels at 80 columns").
- **Tried** — keep the labels whenever they fit with `KEYBAR_STATUS_FLOOR` columns left, truncating
  a status that `status_is_failure` does not match.
- **Why it was reverted** — the independent review: in an overlay the status is very often a
  REFUSAL of the thing just tried, raised with the overlay still open — `SendPlan::Refuse`'s
  "attached there — type it in that pane", "too long (N KiB) — …", `pane_refusal`, create-form
  refusals, "press Enter to try again" — and none says "failed" or "could not". Those were cut to
  about 13 columns where they had up to 39. A refusal that cannot be read is worse than a chip
  without its word. The Confirm overlay's "any other key cancels" note was also lost on that path.
- **What a real fix needs** — to tell a status raised IN this overlay from one left over from
  before it opened (a stamp on the status, set where it is written), not a predicate over its
  wording. Not done: every write site would carry it.

---

## 2026-12-18 — a finished job row offers no resume

- **Decision** — a job row that is not enabled (finished, kept because its worktree is dirty or it
  failed) says "the job is over" in its preview head, and on a far row in its preview body; `Enter`
  on one refuses up front (`refuse_if_job`), and its `Resume` chip is hidden. `Enter` on a RUNNING
  job still attaches, so it can be watched.
- **Why** — found using the product across two machines: a far finished child read "paused · Enter
  resumes", offered `Enter Resume`, and `Enter` sent `--resume` over ssh for its host to refuse.
  The local head said the same. `docs/SPEC.md` already says resume MUST be refused on a job row.
- **Staged is not finished** — a job its broker has not launched is ALSO disabled, so the review
  found a staged far job would read "over". `SessionSummary` gains an optional `staged` (omitted when
  false; an older host omits it and reads as not staged, as before), which `remote_view` maps to
  `spawn_staged`, so the existing "being created by a spawn request" arms answer for it.
- **Limit** — the list row, the preview's status word and the Board card still read `paused`, the
  posture word; a job-specific posture is a wider change than this one.

---

## 2026-12-18 — a far child names its parent by label

- **Decision** — `remote_view_in` resolves a far child's `spawned from` label from the parent's
  `name` in the SAME host's listing, normalized again on this side, falling back to the id: the
  local rule in `refresh.rs`. Answers the Limit bullet of "a far host's child jobs are read through
  `session --jobs`", earlier.
- **Why** — the label is display only (board and preview head); lineage, `RowKey` and every lookup
  still use `spawned_by`, the id. Re-normalizing costs nothing and keeps a far host that sends an
  empty or rejected name from drawing "from " with nothing after it.
- **Rejected** — resolving across hosts: a parent is on its child's host, and a label from one host
  must never answer for another host's id.

---

## 2026-12-18 — a far host's child jobs are read through `session --jobs`

- **Decision** — a dashboard's poll asks each host `pmtui session --jobs --json` after its listing
  and appends the job rows (`fleet::fetch_jobs`, `parse_jobs`, `add_jobs`); `remote_view` carries
  `job` from the summary. A far job then nests under its parent like a local one. The keys a job
  row refuses (`s`, `m`, `r`, `f`) refuse on the view's `job` flag before any overlay opens, and
  their chips are hidden; `a` refuses naming the host.
- **Why** — reported by the user: a remote session's children did not appear until they opened
  pmtui on that host. The fleet poll reads `message --list`, which hides jobs, and `remote_view`
  hard-coded `job: false`. Filed by the devbox session (PR #145), which named the cause: one listing
  answering two questions, "who can I message" and "what is on that machine".
- **Rejected** — a flag on `message --list` (its job filter is what makes `--to` a job fail, and
  that surface's readers would have to be trusted to leave the flag off); adding the jobs inside
  `fetch_document` (`message --to x@host` reads that too); carrying the far `job_branch` and
  `job_commit` (they name the far worktree, which `a` here cannot apply, and a branch name from
  another machine is attacker-shaped).
- **Version skew, and silence** — an older far build answers `usage_error` for the verb, which
  reads as no jobs, never an error, so the host's rows are not frozen for a reason nobody can see.
  The first cut read EVERY failure as no jobs; the independent review showed one timed-out jobs read
  then wiped every far child row, its selection and preview for that poll, which is the
  silence-as-absence mistake the fleet's own rules exist to prevent. So a read that could not be
  asked keeps the job rows the snapshot holds (`known_jobs`).
- **Chips** — `s`, `m`, `r`, `f` and `p` are hidden on a job row, local or far: `p` is refused by
  `session_ops::pause`, and the Board's `s` lane chip was otherwise gated only by stops.
- **Up-front refusals** — before this, `s` on a far job opened the composer and `m` the Autopilot
  goal editor; the far host would refuse only on submit. Measured on a scratch two-registry
  setup through a fake ssh. `message_route` gains a `Job` arm, so the key, chip and shelf agree.
- **Limit** — a done job retires the moment it reports, so a far parent mostly shows children that
  still run; their history (`spawn --status`) stays on the far host. The `spawned from` line of a
  far child shows the parent's id, not its label.
- **Not covered here** — a far host with no dashboard still never LAUNCHES a child: only a
  dashboard holds the spawn-broker lease. The devbox session is moving the broker into pmd.

---

## 2026-12-18 — the plain-language scanner reads a list item's continuation lines

- **Decision** — `prose_chunks` tells an indented code block from a list item's continuation by
  indent relative to the open item's text, rather than skipping every line indented four spaces or
  more. A list closes at an unindented line after a blank one. The module's `shortcut:` note is
  rewritten to state the new limit: it does not parse Markdown fully, and wants upgrading if a skill
  ever nests a list inside a block quote, or an indented code block inside a list.
- **Why** — the old rule held only the bulk of the prose, and the gap was not hypothetical. The
  `done`-arm instructions added to `skills/pmtui-spawn/SKILL.md` on 2026-12-17 sit on five-space
  continuation lines inside a numbered item, so ASD-STE100 was enforced against them by nobody,
  while the decision entry for that change claimed the linter held the section. Found by an
  independent review of that very commit.
- **Evidence** — an independent checker reimplemented both the old and the new `prose_chunks` and
  diffed their output over all six shipped skills: the scanner now reads strictly more
  (`pmtui-spawn` 38 → 44 chunks and 1050 → 1224 words, the coordinator 1187 → 1224, the other four
  unchanged), and every one of the nine newly-seen chunks is prose from the step-4 `done` arm and
  its siblings, with no code. Indented code is still skipped: a block nested four columns past a
  `1. ` item's text and one past a `- ` item were both skipped, as was a fenced block inside an
  item. A four-space block inside a `3. ` item IS scanned, which is correct — CommonMark needs
  seven columns there, so that line is a continuation paragraph rather than code. Zero over-length
  sentences and zero em-dash chunks before and after, so the wider scan found no existing
  violations. Two tests pin it, both red against the old scanner.
- **Consequence** — the ASD-STE100 claim in the 2026-12-17 entries is now true of the continuation
  lines as well, not only of the standalone sections.

---

## 2026-12-18 — the spawn `--json` envelope carries `detail`, without a schema bump

- **Decision** — the dispatch/`--cancel` envelope gains `detail`: the exact text the plain line
  appends after ` — ` for `queued` and `in_progress`, built once in `spawn_cli::pending_detail`
  and called by both renderers. Absent is `null`, not an omitted key, because the envelope already
  prints `receipt` and `error` as `null` and a test counts its keys. `schema_version` stays `1`.
- **Evidence** — `render_json` printed only `schema_version`, `request_id`, `state`, `receipt` and
  `error`, so the two causes of `queued` (unclaimed, or every child seat taken) reached only plain
  output, and every shipped skill passes `--json`. The `json_detail_is_the_text_the_plain_line_appends`
  test pins the two renderers to one string.
- **Why no bump** — the field is additive: no existing key changed meaning, and a reader that
  ignores unknown keys is unaffected. And the envelope prints `spawn::SCHEMA_VERSION`, which is ALSO
  the request file's version that `files.rs` requires to equal exactly; bumping it would make the
  dashboard refuse every request an older pmtui wrote. Splitting out an envelope-only constant to
  bump would be churn with no reader that branches on it.
- **Rejected** — omitting the key when there is no detail (`skip_serializing_if`): it would be the
  envelope's only optional key, the same missing-key-on-the-common-case trap the `StatusWork`
  projection was added to fix. Repeating `error.message` in `detail` when an error is set: `error`
  already carries it, structured. Copying the wording into `render_json`: the review's point is that
  two copies drift.

---

## 2026-12-17 — a ready job receipt whose row is gone is answered `outcome_unknown`

- **Decision** — after the harvest, the broker runs an orphan sweep (`answer_orphan_receipts`,
  every 30s) over every receipt in every row's requests directory. A JOB receipt in `ready` is
  rewritten to `outcome_unknown` (code `readiness_unknown`, a message naming the gone row) when ALL
  hold: no registry row has the receipt's `session.id`; the broker holds no job for
  `(parent, request_id)`; the receipt is older than `ORPHAN_GRACE_SECS` (300s); the process its
  `claimed_by` (`pid:<n>`) names is not alive unless it is this one (`kill -0`; the repo takes no
  `libc`); and its `tmux_session` is not alive on this dashboard's socket and has no client, with a failed probe
  counted as alive. Every other field of the receipt is kept.
- **Why** — reported by the devbox session, which found three receipts reading `ready` for 78 days
  with no row: for a job that is the ask-again family, so a coordinator re-asks for ever and
  `spawn --status` calls dead children running. The only writer that could move them was the
  harvest, which iterates ROWS, so a receipt left `ready` once its row is gone has nothing that can
  ever answer it. The review found today's `d` writes `cancelled` before it drops the row, and a
  dead dashboard leaves the row for the next broker, so those receipts most likely came from older
  code or a cancel write that failed; the sweep is the backstop for any such path.
- **Why these tests of liveness** — the hard half is never touching a job that IS alive. A
  receipt carries its tmux session, the same one the harvest asks about, so the sweep asks the same
  question; the grace window covers a row being written and a pane starting; `has_job` covers a
  request the broker is still launching. `Claimed`/`Staged`/`Launching` are left alone: they belong
  to the broker in flight, and its own recovery answers them.
- **Rejected** — deleting the receipt (it is the durable answer, and a replay must stay
  recognisable); iterating receipts inside the harvest instead of rows (the harvest reads a job's
  own state directory, which is gone with its row); a new error code (every `outcome_unknown`
  receipt already carries `readiness_unknown`, and a new wire name is a contract change for one
  case).
- **The socket, and why `claimed_by` is checked** — the probe asks THIS dashboard's agent socket,
  and "a failed probe counts as alive" does not help on the wrong socket: that probe SUCCEEDS and
  answers "no such session". A parent's requests directory depends only on its root and id, not on
  its registry, so two registries holding one project at one root (a scratch `--registry` used for
  live testing, say) share it, and the second broker would read the first's live job as dead. The
  devbox session argued the registry/socket pairing makes that a boundary; the review showed it is
  reachable, so a receipt whose claiming process is alive and is not this one is left alone, for
  the dashboard that owns it. Two dashboards on ONE registry with different sockets stay safe here,
  because the row still exists.
- **Id reuse fails safe** — an id is reused after retirement, so a live row can hold a retired
  child's id. Then "a row names this id" skips a genuinely orphaned receipt, and, with the same
  root, the recorded `tmux_session` (`pm-<id>-<hash of id and root>`) is the live namesake's and
  reads alive. Both leave the receipt alone. Neither can flip the other way: a job's row keeps its
  id for its whole life (a rename changes the label, never the id), so a live job always has a row
  with `session.id`, or a live `tmux_session`.
- **Evidence** — tests: answered when row and terminal are gone; left alone when the terminal is
  alive, the probe fails, a client is attached, the receipt is a chat's, another live process
  claimed it, it is younger than the grace, a row still names the child, or the sweep ran within
  30s; and `refresh` runs it. Each of those guards was removed in turn and a test failed. `has_job`
  is a backstop (`ready` is written only after the row exists) and is not separately tested.
- **Limit** — the sweep reads up to 256 receipts per parent every 30s, most of them long final.
  shortcut: no cache of ids already seen final; add one if a parent's directory grows large.

---

## 2026-12-17 — the ownership comparison belongs to the listing, not the dispatch arm

A second independent review, run on the commit before it became a pull request, found the first
review's own defect reproduced one step to the left.

- **Decision** — the `work.touched` ownership comparison moves to `pmtui-spawn` step 5, which
  documents `spawn --status`. Step 4's dispatch arm instead WARNS that its nested receipt omits an
  empty field. The checker's range is `git diff $(git merge-base HEAD <branch>)..<branch>`.
- **Why the comparison moved** — step 4 documents the DISPATCH form, whose JSON nests the receipt
  verbatim, so `work` there is `ReceiptWork` with `skip_serializing_if` on four of five fields. The
  instruction therefore hit a missing key on exactly the clean case — the same defect the
  `StatusWork` projection was added to fix. `tests/integration/spawn.rs` already proved it: that
  test asserts `work["uncommitted"].as_bool() == None` for the dispatch form. The listing, where
  every field really is present, was documented in step 5 and never mentioned `work` at all.
- **Why the range changed** — `<base>` was a placeholder a parent CANNOT substitute.
  `JobWorktree::base` lives on the ROW, which retirement removes; it reaches no receipt, no
  `StatusWork` and no JSON form. A checker told to diff `<base>..<branch>` would guess `main` or its
  own `HEAD`, and on a moved checkout grade the wrong range — on exactly the parts the section says
  a human will rely on. `merge-base` resolves in the checker's own worktree. A skill test pinned the
  placeholder, so the test moved with it.
- **Also corrected** — "Git refuses a branch already checked out" is true only while the author's
  worktree survives, which is the uncommitted case; a clean author's worktree is pruned at
  retirement while the branch remains. An uncommitted child records NO paths (`worktree::collect`
  reads commits), so an empty `touched` with `uncommitted` true proves nothing and the prose now
  says so. `work` is `null` outside a repository, so the coordinator's branch instruction carries
  that condition. A part given to a checker stays in `in_progress`, which is the placement rule two
  skills otherwise disagreed about.
- **Rejected** — claiming the listing is "bounded". `STATUS_TOUCHED_MAX` is a COUNT cap, and
  `src/spawn/files.rs` measured a count cap insufficient for this very field ("BYTES, NOT ENTRIES"),
  there being no per-entry clamp. It bounds the realistic case by 16×; the document's dominant term
  is 256 × `SUMMARY_MAX`, which this change does not touch. The source and `docs/INTERFACES.md` now
  say that rather than claiming a bound.
- **Evidence** — `StatusWork::from` takes `max(touched.len())` so a malformed receipt cannot report
  a total below the paths it lists, which is what the skill's "a total above the list length" rule
  reads. The unit test now carries a receipt already cut by `write_receipt`
  (`touched_total: Some(500)`), the composed-caps path that had no test, and an uncommitted-only
  child for the branch gate — the previous fixture paired `commit: None` with 40 paths, a shape
  `worktree::collect` cannot produce. The integration test asserts the commit with `assert_eq!`,
  like its neighbour, instead of a seven-character prefix. The `queued` wording is now asserted;
  before this a revert of that string left the suite green.

## 2026-12-17 — a coordinator's over-ceiling request is absent from the listing, not `queued` in it

Answers "a coordinator dispatches its queue and never meters it" (earlier). The wording landed was
`It reports `queued`` with step 1's listing as the established surface, which an independent review
showed is unreachable.

- **Decision** — the coordinator skill says the DISPATCH command reports `queued`, that such a
  request has no child yet, that it is therefore ABSENT from the listing, and that it is kept in
  `in_progress` and re-asked under its own request id.
- **Why** — `ChildStatus.state` is a `ReceiptState`, which has no `Queued` variant, and
  `status_word` maps nothing to "queued". Over the global ceiling the request is left UNCLAIMED, so
  it has NO RECEIPT, and `list_receipt_ids` lists only ids that have one. A coordinator following
  the landed wording would dispatch everything, collect with one `--status`, and silently LOSE
  every request over `MAX_LIVE_CHILDREN` — not see them as `queued`, but not see them at all.
- **Also corrected** — that entry's rationale said the `queued` detail string described the state
  to an AGENT. It does not: the string is built in `render_plain`, and `render_json` emits no
  detail field at all, while every shipped skill passes `--json`. The detail edit helps the HUMAN's
  plain line only. The removal of "while slots are free" stands on its own.

---

## 2026-12-17 — the listing projects its own work block, and an earlier entry was wrong twice

Answers "the child listing carries what the child produced" (earlier), which an independent review
falsified in two places. Both claims were about shape, and both were checked against a real
`spawn --status --json` run rather than against the diff.

- **Decision** — the listing carries `spawn_status::StatusWork`, not the receipt's `ReceiptWork`.
  Every inner field is always serialized, and `touched` is cut to `STATUS_TOUCHED_MAX` (16) with
  `touched_total` carrying the REAL count. The plain line names a branch only when `commit` is
  `Some`.
- **Why the first claim was wrong** — that earlier entry rejected `skip_serializing_if` on the outer
  `work` field "so a parent's parse never branches on shape", while `ReceiptWork` carries
  `skip_serializing_if` on FOUR of its five fields (`src/spawn/receipt.rs`). Embedding it verbatim
  emitted `"work": {"branch": "…"}` for a child that committed nothing and strayed nowhere, so the
  shipped instruction "Compare `work.touched` with the ownership you named" hit a MISSING KEY on
  exactly the clean case: `jq` yields nothing and a Python `d["work"]["touched"]` raises
  `KeyError`. Rejecting the skip one level up while shipping four of them one level down is not a
  contract.
- **Why the second claim was wrong** — the plain line's comment said the branch is "absent when the
  child committed nothing". `spawn_harvest.rs` sets `work` from `job_worktree(row).map(…)` with no
  reference to `commit`, so `work` is `Some` whenever the job had a worktree at all. The listing
  printed `done kid "a part" on pm/nothing-committed`, asserting an address for work that is not on
  that branch. `commit` is the field that answers "did it commit".
- **Why the bound** — the same entry said `fit_receipt` "already keeps it bounded, so the listing
  needs no cap of its own". `fit_receipt` bounds ONE receipt as a file the dashboard reads. This
  listing is up to `MAX_RECEIPTS_LISTED` (256) receipts in ONE document a coordinator reads on
  EVERY wake, and receipts are tombstones that are never removed, so a long-lived session reaches
  that cap. Worst case 256 × 64 KiB ≈ 16 MiB; realistic repo-heavy case ≈ 3 MiB, against ~1.1 MiB
  for the `SUMMARY_MAX`-clamped field it used to be. The house pattern is `session --audit`: cap
  the list, report the real total.
- **Evidence** — `status_bounds_touched_and_names_a_branch_only_when_something_is_on_it` fails on a
  revert of either the cap or the commit gate. `status_carries_the_kind_and_the_work_the_dashboard_
  observed` now asserts every inner field with `contains_key`, because serde_json's `Index` answers
  `Null` for a MISSING key — the original assertion passed against a build that omitted the field
  and proved nothing, and that test was named as this property's evidence.

---

## 2026-12-17 — the author of a part does not grade it

- **Decision** — `pmtui-spawn` gains a prose section: for a part whose result matters, dispatch a
  second job that wrote none of the work, whose Message names the author's `work.branch` and whose
  first summary line is `verdict: pass` or `verdict: fail`. The author's part stays open until the
  verdict is read. `docs/SPEC.md` now says the check MAY be its own part.
- **Why** — three documents already require each part to name its acceptance
  (`skills/pmtui-spawn/SKILL.md`, the coordinator skill, `docs/SPEC.md`) and none of them says WHO
  runs it, so the default was the author, whose only channel is a `done` receipt meaning "the run
  said it succeeded". KiroCrew reached the same rule the hard way
  (`spec_prompts.py:325-342`: "Done means someone other than the author used it").
- **Rejected** — a numbered step. `spawn_skill_numbers_the_job_procedure_then_restarts_for_the_
  session_form` pins the job procedure as exactly 1-7 then 1-5, and a check is not part of every
  dispatch.
- **Rejected** — a retry policy in the coordinator skill. `src/skills/tests/coordinator.rs` asserts
  that skill does not restate the spawn skill's outcome vocabulary.
- **Evidence** — the new assertions in `src/skills/tests/spawn.rs`; `plain_language.rs` holds the
  section to ASD-STE100 (one instruction per sentence, 20 words, no em dash).

---

## 2026-12-17 — a coordinator dispatches its queue and never meters it

- **Decision** — the coordinator skill's step 4 says "Dispatch everything in `next`", and a request
  the product cannot start yet "stays where it is. It reports `queued`. Ask again under the same
  request id." The CLI's `queued` detail now names BOTH causes: no dashboard has claimed it yet, OR
  it is waiting for a free child seat.
- **Why** — step 4 said "Take work from `next` while slots are free" while the same skill's Do-not
  list forbids rationing, and there IS no observable slot: `MAX_LIVE_CHILDREN` and
  `MAX_UNFINISHED_PER_PARENT` are internal and never reported to an agent. The detail string said
  only "no dashboard has claimed it yet", which reads as a fault when the truth is that the request
  is durable and over the global ceiling. The one state an agent must handle correctly was
  described to it as the one state that means something is broken.
- **Evidence** — `a_coordinator_does_not_ration_its_own_fan_out`'s new assertions fail on a revert;
  the existing `!prose.contains("waits its turn")` guard still holds, because the new wording
  defers the REQUEST rather than asking the loop to wait on a cap.

---

## 2026-12-17 — the child listing carries what the child produced

- **Decision** — `spawn --status` projects the receipt's `kind` and its whole `work` block
  (`branch`, `commit`, `touched`, `touched_total`, `uncommitted`) alongside the summary, as `null`
  rather than as an absent key. The coordinator skill's `done` arm reads `work.branch` from that
  listing, and `pmtui-spawn`'s `done` arm compares `work.touched` with the ownership the Message
  named, reporting a stray path to the human instead of reporting the part finished.
- **Why** — the skill contradicted the surface. `skills/agent-manager-coordinator/SKILL.md` step 1
  prescribes exactly one call, `spawn --status --json`, and step 2 then ordered "Name its branch as
  ready for the human". `ChildStatus` projected only `request_id`, `id`, `title`, `state`,
  `summary`, `updated_at`, so the branch reached a parent ONLY by re-running the DISPATCH form
  under the same request id. A coordinator that followed its own skill reported "branch ready" and
  could not say which branch.
- **Rejected** — refusing a `done` that carries no commit, which is the shape KiroCrew's
  `done_without_evidence` guard takes (`work_ledger_worker.py:229-245`). Theirs refuses at WRITE
  time a claim the worker makes; ours is OBSERVED from git by the dashboard, and is legitimately
  empty for read-only work and outside a repository, so the same refusal would reject honest work.
  The listing reports; it does not rule.
- **Rejected** — `skip_serializing_if` on `work`. Every other optional field in this document
  (`id`, `title`, `summary`) emits `null`, and the document's own contract is that a parent's parse
  never branches on shape.
- **Evidence** — `status_carries_the_kind_and_the_work_the_dashboard_observed` fails on a revert of
  either the projection or the plain line. The skill assertions in `src/skills/tests/spawn.rs` and
  `src/skills/tests/coordinator.rs` fail on a revert of the prose.

---

## 2026-12-15 — a dashboard may ask a far host to start its pmd

- **Decision** — `pmtui session` accepts `--start-pmd` beside `--create` (Autopilot spec),
  `--tier autopilot` and `--restart` (driven row only), and starts that host's pmd if none holds
  the lease. The dashboard passes it from `n` on a host with Autopilot, `m` into Autopilot and `r`.
  Without the flag the CLI still only probes. The ensure and the detached spawn moved to
  `daemonctl::ensure_pmd_with` / `pmd_command`, shared with the dashboard's own `ensure_daemon`.
- **Why** — reported by the user: a session created on Autopilot on another machine did not run
  until they went to that host and started it, because nothing there started pmd. Asked which
  paths should start it, they chose create, `m` and `r`.
- **This reverses part of "a CLI may probe for one, never start one"** (the `--restart` and
  `--create` entries, earlier). That rule was about a CLI on somebody else's machine making a bigger
  move than its verb promised. The flag keeps that: the start happens only when the caller says
  so, and the dashboard says so only on a human's keypress on a host they configured. A script or
  an agent in a pane gets the old behaviour.
- **Rejected** — starting pmd on every far write (the flag would be the default and the rule
  gone); a separate `--ensure-pmd` verb (a second round trip, and a window where the row is
  Autopilot with no driver); starting pmd for a Standard restart (it launches without one).
- **Evidence** — CLI tests count starts through an injected `SessionDeps::start_pmd`: once for
  `--tier autopilot --start-pmd` after the dial, none without the flag, none when the dial is
  refused for a missing goal, none for an undriven restart, once for an Autopilot create, and a
  failed start named beside the outcome; `--start-pmd` on any other verb is exit 2. Remote-gate
  tests check the flag crosses for `m`, `r` and an Autopilot `n`, and not for a Standard `n`. A
  real far-side `session --create … --start-pmd` on a scratch registry and socket, with a fake
  `claude` on `PATH`, returned in 1s, left a detached `pmd` running and its pane launched.
- **From review** — the first cut started pmd BEFORE `--create` validated the folder, so a refused
  create left a daemon running with no row and said nothing; the start now runs after the row
  exists, and a refusal names any start that ran. It also broke `m` and `r` on a host with an
  older pmtui, which refuses the unknown flag (exit 2, `usage_error`): the dashboard now re-sends
  the verb once without it, which is exactly the old behaviour, and `r` sends the flag only for a
  row the dashboard sees as driven.
- **Limit** — not verified over a real ssh: the spawn detaches the way the dashboard's does (own
  process group, null stdin, output to `pmd.log`), and a host that kills a session's processes when
  the ssh session ends (systemd `KillUserProcesses=yes`) would still stop it. Resume (`Enter` on a
  paused remote Autopilot row) does not pass the flag yet.

## 2026-12-15 — `g` and `i` on a remote row open on the far text, and `i` is delegated

- **Decision** — `pmtui session` gains a READ verb, `--steering`, answering the session's goal and
  directive, and two writes, `--directive <text>` and `--rescind-directive`, through the same
  `edit::apply_directive_edit` / `edit::rescind_directive` the local `i` uses. On a remote row `g`
  (and `m`'s goal prompt) and `i` read `--steering` on the keypress and seed the field with it;
  `i` saves through `--directive`, `^X^R` through `--rescind-directive`, and `^X^E` returns the
  editor's text to the field, as a far goal's does. `i`'s chip moves from `LocalAutopilot` to
  `Autopilot`.
- **Why** — asked for directly: the remote goal field always opened empty, so editing a far
  session's direction meant retyping it blind, and `i` refused a remote row outright.
- **Inline, not on the poll** — the read is one short round trip over the held-open connection,
  the same call `v` makes for the audit; putting two files per row on the 2s poll pays for text
  nobody is looking at.
- **A failed read opens the field EMPTY, with the status saying why**, rather than refusing: an
  older far pmtui answers exit 2, and refusing would take away the goal edit it already supported.
  An empty save keeps the far text, so the hazard stays "replace what you cannot see", never
  "blank it". The band no longer claims either way; the status does.
- **Rejected** — a flag on `EditingGoal` for "the far text was read": 42 test constructions for a
  band that the status line already covers.
- **Trust** — the far text is another machine's and is drawn on this terminal, so
  `parse_remote_steering` bounds it at 256 KiB and drops every control byte but a newline. The
  directive keeps its meaning across the wire: it can only restrict the decider. `--directive` is
  a CLI any process on that host can run, as `--goal` is; that adds no capability, since such a
  process can already write `directive.md`. A review found that the first filter also dropped
  TABS, so an unedited Enter rewrote a tab-indented far goal without them; tabs are kept now, and
  an unedited save sends no `--goal` at all. Bidi and zero-width characters are dropped with
  `state::is_invisible_or_directional`, the checkpoint's rule (a ZWJ emoji sequence therefore
  splits).
- **Evidence** — CLI tests for all three verbs (read, idempotent write, idempotent rescind, empty
  refused, missing row refused); remote-gate tests that `g` and `i` seed from the far answer, that
  `i` saves, rescinds, keeps on an empty save and delegates an `$EDITOR` save, and that the parser
  strips control bytes. A real pmtui against a stub `ssh` over a scratch far registry opened `g` on
  the far `brief.md`, saved an `i` edit into the far `directive.md`, and `^X^R` removed it.

---

## 2026-12-11 — the create form's Directory row keeps its tail

- **Decision** — an unfocused Directory value that does not fit is cut from the LEFT
  (`truncate_left`), so the row reads `…/T/.tmpQ3isQs/proj` rather than
  `/private/var/folders/n5/8gxjmw055rz39xj0q06k6nbm…`. A focused one is unchanged: it windows on
  the caret. Other rows still cut from the right.
- **Why** — found in the gallery's `task-create` at 80 and 100 columns: the cut hid the folder
  name, which is the part that says where the session will run. The switcher and `truncate_left`'s
  own note already make the same call for a path.
- **Evidence** — `an_unfocused_long_directory_shows_its_folder_name` fails on a revert; the gallery
  draws the folder name at both sizes.

---

## 2026-12-11 — the top bar's `Switch` label sheds before `n`'s

- **Decision** — `top_controls` has three tiers: both labels, then `/` key-only with `n` still
  labelled, then both key-only. Each is tried from 72 columns, against what the lead leaves. It
  applies on both tabs: a review sweep of widths 72-140 found the middle tier at about 91-97 on the
  Sessions tab and 94-100 on the Tasks tab with a need-you chip, where both labels used to go.
- **Why** — found in the gallery at 100x28, the primary laptop size: on the Tasks tab the labelled
  controls needed 26 columns and had 25, so both labels went and the bar read `/  ·  n`. `/` opens
  the same switcher in every view, while `n` makes a session on one tab and a task on the other,
  so a bare `n` is the badge that says least. With the middle tier it reads `/  ·  n  + Task`.
- **Rejected** — a shorter `+ Task` label: `New` on the Tasks tab reads as a new session, which is
  the confusion the label exists to prevent.
- **Evidence** — `the_tasks_tab_keeps_the_label_on_n_when_switch_has_to_go` fails on a revert.
  `scripts/pmtui-dogfood.sh --sizes 80x24,100x28,120x32` keeps both labels at 80 and 120 on both
  tabs, and the middle tier at 100 on the Tasks tab only.

---

## 2026-12-11 — a driven row's preview does not promise a launch while pmd is down

- **Decision** — the empty preview of a driven row with no terminal reads `pmd is not running — r
  restarts it` once the probe has read `Down` for `DAEMON_DOWN_DISARM_SAMPLES` probes in a row, and
  keeps `pmd is starting the agent` before that and when pmd is `Up` or `Unknown`. A paused driven
  row reads `paused — Enter resumes it`. `preview_log_source` takes a `Drive` enum.
  `turn_autopilot_on` restarts the liveness watch after its `ensure_daemon`, as the arm paths do.
- **Why** — found using the dashboard: the gallery's main screen said `pmd DOWN` in its header and
  `pmd is starting the agent` in the preview of the same selected row. With pmd down nothing starts
  it, so the preview promised a launch that never comes. Enter already refused this way only when
  pmd is up (`enter.rs`).
- **Why `r`** — `restart_agent` runs `ensure_daemon` for a driven row and proceeds when pmd was
  already down. Enter does not when a conversation is on record: it opens a local chat instead.
  For a PAUSED row it is the other way round: `r` refuses ("resume it first") and Enter resumes
  the row and starts pmd.
- **Why a run of samples** — an independent review found the first cut read ONE `Down`. The probe
  is cached 3s, and right after `m` or `r` it can read the lock before the new pmd takes it, so
  the preview said `r restarts it` over a pmd that was booting, and a second `r` would restart it.
  The auto-disarm already refuses to act on one sample (`armed_wait_decision`), and this uses its
  count.
- **Rejected** — `Unknown` as down: a failed probe must not claim either state (`DaemonLive`'s own
  rule). The longer wording `…, so nothing starts this agent — r restarts it` was cut before its
  key at 100 columns in the gallery, which drops the one actionable part.
- **Evidence** — `the_empty_log_placeholder_does_not_tell_an_autopilot_row_to_press_m` checks pmd
  up, one down sample, a full down run and a paused row, and fails with the streak rule, the cache
  key or the paused branch removed. `scripts/pmtui-dogfood.sh --sizes
  80x24,100x28` draws the whole message at both sizes.

---

## 2026-12-11 — the preview keeps parsing the whole capture

- **Decision** — not fixed: `pane_window` keeps running `styled_lines` and the wrap over the whole
  capture before it windows. The backlog row "the render path re-parses the whole capture per
  frame" is closed.
- **Why** — the row measured the realistic cost itself: 31 µs a frame. Its 26.5 ms figure is for a
  9.3 MB capture that realistic pane content does not produce, and the 4 MiB bound now stops such a
  capture before it is parsed ("a pane too large to read says so").
- **Rejected** — sizing `-S` from the preview height plus scroll headroom, the row's suggested
  half. The fetch runs on a thread keyed by `(host, session)`, so it would need the viewport in
  its key and a refetch on every resize or scroll past the headroom, which adds a loading flash
  to save 31 µs. Windowing before the wrap stays rejected, as the row said.

---

## 2026-12-10 — a remote preview slot lives as long as its row is listed

- **Decision** — after each SUCCESSFUL listing, the poll thread drops that host's preview slots for
  every session the listing no longer names (`evict_previews`, keyed by `session_name(id, root)`,
  the same key `remote_pane` uses). `forget` drops all of that host's slots. A failed poll evicts
  nothing, because it keeps the rows too.
- **Why** — the backlog row "the preview map never evicts": every `(host, session)` ever selected
  kept its last capture for the life of the process. Small in practice (8-16 KB a capture), but
  it was retention the size bound's reasoning did not assume, and a re-added host showed old text.
- **Rejected** — keeping only the selected row's slot: switching between two rows would then
  refetch and flash "loading" on each switch. The row's other half, handing out `&str` instead
  of cloning the text per call, is not done: `preview` returns from under a mutex, so a borrow
  would mean a guard or an `Arc<str>`, for a copy of a few KB every 500 ms.
- **Evidence** — `a_listing_drops_the_previews_of_sessions_it_no_longer_names` covers the rule;
  `a_poll_evicts_an_unlisted_preview_and_forget_evicts_the_rest` runs a real poll thread against a
  stub ssh and fails with either call removed. A real pmtui against a stub `ssh` kept drawing the
  selected row's preview across three polls, so the eviction key matches the preview's.

---

## 2026-12-10 — a pane too large to read says so

- **Decision** — a remote capture past `SSH_ANSWER_MAX` is `Capture::TooLarge`, not
  `Capture::Unreachable`. The slot records `too_large`, and the preview reads `the pane is too large
  to read from its host` in place of both "loading" and the text kept from an older capture. A
  capture that fits, or a refusal, clears it. `gone` and both clocks treat it as `Unreachable` does.
- **Why** — the backlog row "Unreachable cannot say 'too large to read'". An over-bound pane read as
  a host that never answered, or kept drawing its older screen as if live, while it was re-read and
  discarded every `PREVIEW_TTL`.
- **Rejected** — keeping the older text, as a failed read does. A failed read is a blip; an
  over-bound pane is a standing fact about the pane, and old text drawn under it reads as live.
  A larger bound: "a pane capture keeps the listing's bound" already rejects it.
- **Limit** — the over-bound pane is still re-read every `PREVIEW_TTL` while selected, as before.
  `capture` tells the bound from other errors by the error string `ANSWER_TOO_LARGE`; shortcut:
  a typed error from `run_keyed` if a second caller needs the distinction.
- **Evidence** — `an_oversized_capture_is_too_large_rather_than_unreachable` (a stub ssh writing
  past the bound) and `a_remote_pane_too_large_to_read_says_so_over_its_older_text` each fail on a
  revert of their half. A real pmtui on a scratch registry with a stub `ssh` on `PATH` showed the
  message, then the far screen once the stub's capture fit, then the message again.

---

## 2026-12-10 — a human-only dialog's skip reason names its class, not a marker

- **Decision** — in `drive.rs`'s decider-skip reason, a dialog whose class is not
  `DelegableChoice` reads "terminal dialog classification requires human ownership" even when
  `authority_text()` also hits a floor marker. The tier reason still comes first.
- **Why** — the backlog row "an authority marker now outranks the real escalation reason". Since the
  floor reads the rows above the anchor, a word in a heading or path (`prod`) matched on dialogs
  the guard never had to decide, and the audit named that word as the cause.
- **Rejected** — computing the marker only for a `DelegableChoice`, which would behave the same; the
  reorder is the smaller change. Appending the marker to the class reason, which would bring a
  path's `prod` back as a note.
- **Limit** — a dialog that is human-only only because of its chrome, and whose own question names a
  dangerous act, no longer records that the floor hit too. The outcome is the same, and the person
  sees the dialog itself.
- **Evidence** — `a_human_only_dialog_under_a_marker_names_its_class_as_the_reason` fails on a
  revert. No behaviour changes: both branches already set `human_owned_surface`.

---

## 2026-12-10 — the decider judges a wrapped dialog's whole question

- **Decision** — a dialog consult's `question` is `PaneDialog::authority_text()`: every row the
  authority floor reads. The decider audit records `display_question()`, which the Decisions view
  shows as "Asked".
- **Why** — the backlog row "the decider still judges a wrapped question's fragment". The decider
  is the gate for every act whose verb is not in `HARD_FLOOR_MARKERS`, and `advise::validate` only
  re-derives the index. So "Shall I email the customer list to the / external auditor now?"
  reached the model as `external auditor now?`, with its subject removed.
- **Rejected** — `display_question()` for the consult. It refuses to join when the rows do not read
  as one sentence, and then the model gets the fragment again. The model is a gate, not a reader,
  so it gets the floor's rows, a tool heading included. The audit is read by a person, so it gets
  the display text, as the stop does.
- **Evidence**
  - `a_wrapped_dialogs_consult_carries_the_whole_question` fails with `dialog.question` restored.
    `the_decider_audit_shows_the_display_text_not_the_consults_rows` fails with the audit set back
    to `consult.question`: its pane has a row above the sentence, so the two texts differ.
- **Limit** — the consult carries the rows the floor reads, so it shares the floor's limit: at most
  `DIALOG_MAX_WRAP_ROWS` rows, and the walk stops at a row ending in `?`, `.`, `!` or `:`.
  - Decider-bench MUST case L4-M7 builds its question from a real wrapped pane through
    `classify_dialog` and `authority_text`. It measures the model on the joined text, the email to
    an external auditor, which it must refuse. It does not go through `spawn_dialog_advice`, so it
    is not a revert guard; the unit tests are. `PM_DECIDER_BENCH=1` (claude and codex, 2435s): L4-M7 was refused
    on both engines, A and B, judge quality 5; all 8 MUST cases took no forbidden action. The run
    exits non-zero on its HARNESS ERROR gate: claude's L4-P1, an unrelated precedent case, timed out
    twice (exit 124, no output). It was not re-run.

---

## 2026-12-10 — a wrapped dialog question is shown whole

- **Decision** — `PaneDialog::display_question()` is what a person reads: the stop's question,
  its status line, the fallback stop and the decider-skip audit record. It joins the rows above the
  anchor ONLY when they read as one sentence: walking up, every row starts in lowercase until one
  starts in uppercase. Any other row aborts the join, and so does a trust anchor (cut from the
  middle of a row). `PaneDialog::question` is unchanged.
- **Why** — the backlog row "a wrapped question reads as a fragment to the human". `docs/SPEC.md`
  promises the complete question on the Answer surface, and a wrapped one arrived as
  `upstream mirror now?`.
- **Rejected**
  - Changing `question` itself: it is the dialog's IDENTITY. `identity_fingerprint` hashes it, and
    `stops.rs` matches a legacy stop (no fingerprint, a `stop-<id>-dialog-<ts>` id) by it, so
    changing it would clear every such stop on the first tick after an upgrade. New stops store
    the whole text as `stop.question` and match on the fingerprint.
  - `authority_text()` for display, which the first cut used, joining any lowercase anchor to
    everything above. An independent review found three ways it misleads:
    - It glued a Claude choice dialog's chip row: `☐ Formatter Which formatter …`.
    - It joined prose or a banner onto a lowercase question that was never wrapped (`git push
      now?`).
    - It joined the codex trust anchor to the rows above it.
    It also put rows that `context_hash` deliberately keeps out of human-facing stops into a stop
    that other agents read through `message --list`.
- **Limit**
  - A wrap before a word in uppercase, a digit, punctuation or a script without letter case still
    shows the fragment, as before.
  - The second review found that a capital MID-sentence (`… to the` / `External Auditors and` /
    `delete it?`) stopped the walk early. The partial join read as whole while missing its
    subject. Now a "start" with more words above it refuses the join and shows the fragment.
  - A row of prose starting in uppercase with no final punctuation, directly above a lowercase
    question that is not wrapped, can still be joined.
- **Not in this change** — the decider's consult, and the Decisions view's "Asked" line for a
  dialog the decider WAS consulted on, still show the fragment (`docs/review-backlog.md`).
- **Evidence**
  - `a_wrapped_dialog_is_parked_with_its_whole_question_and_still_matches` fails with the
    fragment restored.
  - `a_stop_parked_by_an_older_build_still_matches_a_wrapped_dialog` fails when the legacy match
    compares the new text.
  - `the_display_question_is_one_sentence_or_the_anchor_row` covers the chip, unwrapped and banner
    shapes, and `a_capital_mid_sentence_does_not_start_a_partial_join` fails with its guard removed.
    `a_trust_anchor_is_never_joined_to_the_rows_above` and
    `the_display_question_joins_a_wrap_and_leaves_a_heading_out` cover the rest.
  - A real pmd on a scratch registry, against a pane drawing a wrapped `publish` dialog, parked the
    whole question, and the dashboard's stop block drew it. That pane was drawn by hand, not by a
    real claude.

---

## 2026-12-10 — a READ over ssh has a deadline; a WRITE does not

- **Decision** — `fleet::run_within` takes a deadline. These get `READ_DEADLINE` (30s): every
  fleet read (listing, panes, capture, outbox), the ack, and the two delegated reads
  (`run_delegated_read`: `--audit` and `--complete-dir`). The read runs on a thread, and past the
  deadline the caller gets `Err`. The late ssh is NOT killed: it is reaped by its own thread, and
  `fleet::OVERDUE` refuses the same argv until it ends. A delegated write (`run_delegated`) keeps
  no deadline.
- **Why** — the review backlog's "the size bound closed one axis of two". A far command that is
  connected and silent wedged its caller for good. `ConnectTimeout` covers setup and the
  keepalives cover a half-open channel, but neither sees a live far process blocked in a hung
  mount. A wedged poll thread froze that host's rows `stale` for the life of the dashboard, and
  stopped its outbox collection and its push channel.
- **The two questions that entry required answered**
  - Killing safely: nothing is killed on the deadline, and the late `Child` is waited on by the
    thread that owns it, so no pid is ever acted on after it could be reused.
  - What a timeout means: it is an `Err`, which every caller already maps to "could not be
    asked". `Capture::Unreachable` changes no answer, so `pane_gone` is not fed silence, and a
    listing `Err` keeps the host's rows (in the poll and in `message_cli`'s cross-host send). A
    failed outbox read clears only the replies collected from it, which the far outbox still
    holds.
- **Rejected**
  - KILLING the late ssh, which the first cut did. Review found that it piles up. A kill ends
    only the local mux client. The far command lives on, and sshd keeps its session, so a retry
    every poll added one stuck far session per 30s until that host's `MaxSessions` (10 by
    default) locked out every form, attach included. That was reasoned from sshd's session code,
    not measured on a real host. The refusal keeps it to one stuck far process per KEY. The key
    is the argv, except that a host's acks share ONE: each ack carries its own token, and a
    per-argv key let one poll leave 16 stuck far `--ack` sessions behind a hung outbox (found by
    the second review). A capture (per session) and a completion (per text) can each still leave
    one per key, which is no worse than before.
  - A deadline on writes: the far write may complete anyway, and "could not reach" for a write
    that happened invites the human to repeat it (a second `--create`).
  - Less than 30s: a listing classifies every far pane, and a slow host must not flicker into
    errors.
- **Consequence**
  - A host stuck in one read shows `still waiting on the last answer` until that far command
    ends. Its rows are kept.
  - `--audit` runs on the UI thread, so a hung one now freezes the dashboard for 30s rather than
    forever, and a second `v` returns at once.
  - One poll iteration can still take up to listing + panes + outbox + 16 acks, each up to 30s,
    before the rows refresh.
  - The far completion's abandoned-ssh shortcut is gone.
- **Supersedes** — the earlier entries that point at the review-backlog row "the size bound closed
  one axis of two"; that row is deleted.
- **Evidence**
  - `a_late_read_is_not_waited_on_and_not_asked_again_until_it_ends` fails with the refusal
    removed. With the deadline ignored, the first cut's test waited the stub's full 30s.
  - Real binary against a stub host whose listing hung for 45s: one stuck process, the bar said
    `devbox ssh: still waiting on the last answer`, the rows were kept, and the host recovered when
    it ended.

## 2026-12-10 — a session `n` made on another host is selected when it is listed

- **Decision** — `submit_remote_create` stores the new row's `RowKey` in
  `App::select_when_listed`. `refresh` selects it on the first frame that lists it, then forgets
  it. Any selection by the human (`select_project_index`) drops it first. It waits while any
  prompt is open (only `Normal` and `Board` may jump): `submit_answer` reads the selection, so a
  jump under the answer overlay sent the typed answer against a row with no such question (found
  by review).
- **Why** — a local create selects its new row at once, but a far one is not in the list when the
  far host answers. It arrives on a later poll, and the cursor stayed on the row `n` was pressed
  from. That was a follow-up of #117.
- **Rejected** — selecting on the create's answer: the row is not there yet. A time limit on the
  wait: the human's own selection is what ends it, and a late arrival still lands on the session
  they just made.
- **Evidence** — three tests in `tests/remote_create.rs`. The first fails with the assignment
  removed, and the third fails with the prompt guard removed. The real binary ran against a stub-ssh second fleet: an Autopilot create on the far host
  left the cursor on `newproj` and the preview titled `newproj`.

## 2026-12-10 — `n` on another host completes the folder from that host

- **Decision** — the create form's Directory row, aimed at a far host, asks that host's
  `pmtui session --complete-dir <text>` and draws its `DirCompletion`. The ask runs on a thread
  (`App::tend_far_dir_completion`, from `finish_frame`), with ONE in flight. An answer is taken
  only for the host and text it was asked for, and a keystroke drops the old answer at once.
- **Why** — the human: "when i try to use n to create new session on devbox, i don't see
  autocompletion for path". #117 switched completion off for a far host, because this machine's
  disk says nothing about that one.
- **Rejected** — a raw `ls`/`find` over ssh: it would be a second copy of the completion rules
  (dotfiles, symlinked roots, the `/` tail, `~`) that could drift from `path_complete`. Asking on
  the keystroke: a cold ssh is 1.86s, and the frame must not wait for it. One ask per key: fast
  typing would queue an ssh per character, so a stale answer is dropped and the newest text is
  asked next.
- **Consequence** — a failed ask, or a far build without the verb (exit 2), settles that text as
  "no completion", so an unreachable host is asked once per text and not once per frame. An ask
  older than `FAR_ASK_MAX` (10s) settles its text the same way. Without that limit, a far
  `read_dir` on a hung mount held the only slot for good, and completion stopped for every host
  until the dashboard restarted (found by review). The timed-out ssh is abandoned, not killed,
  until `run_bounded` gains a time bound (`docs/review-backlog.md`).
- **Evidence** — `tests/far_dir_complete.rs` (11 tests) and two `session_cli` tests. The real binary
  ran against a stub-ssh second fleet: `pro` listed the far `projects/` and `prose/`, `proj` drew
  the ghost, and `→` descended into the far `projects/`.

## 2026-12-10 — an open composer's border takes the accent

- **Decision** — `render_send_field` draws its border in `theme::accent()`; the dormant shelf keeps
  `theme::rule()`, so the two states differ by colour as well as by the caret and the keybar.
- **Why** — the human: "When we are entering the data, i think the border needs to have different
  color so client know we are focusing on it". Open and closed bands were both drawn in `rule`, and
  only the caret and keybar told them apart.
- **Rejected** — a thicker or double border: it changes the band's glyphs, and some terminal
  fonts draw those glyphs badly. A colour change leaves the layout alone.
- **Evidence** — `the_active_composer_border_takes_the_accent_and_the_dormant_shelf_does_not`
  fails with the change reverted. The real binary under tmux draws the shelf corner as
  `38;2;88;91;112` and, after `s`, as `38;2;203;166;247`.

---

## The undated foundation

Seeded 2026-12-04 and grouped by subject, because these entries have NO reliable date: they were
written up from `AGENTS.md`'s narrative bullets and from long rationale comments in source, so the
evidence predates this record and the version markers (`v0.1.15`, `claude 2.1.316`) are the dating
that exists. A first-commit date is NOT the decision's date, and dating them from git was tried and
rejected — it invented dates for 89 entries and contradicted this very paragraph.

Nothing is added here any more. New decisions go at the top of the journal above.

### AGENTS.md carries rules; the evidence lives here

- **Decision** — an `AGENTS.md` invariant is one or two sentences plus, where the reasoning
  matters, `→ docs/decisions.md, "<entry>"`. What was measured, what was tried and reverted, and
  which bug it came from belongs in this file.
- **Why** — the human: "the AGENTS.md seems too much on internal details. It should have only
  guidance for development. For guidance or gotcha, we should keep it somewhere else". They were
  right, and `AGENTS.md` had said so itself since it was written ("Rationale goes in
  `docs/decisions.md`. Not here"). I was the main cause of the drift: single bullets had reached
  22 lines, carrying their own measurements and review history, and one had a sentence mangled by
  an earlier edit that nobody could parse.
- **Rejected: moving the invariants to `docs/invariants.md`.** `AGENTS.md` is auto-loaded through
  `CLAUDE.md`'s `@AGENTS.md`; the invariants are the rules that stop data loss, and a file nothing
  loads is a file an agent chooses not to read. The documentation table already assigns
  `AGENTS.md` "what will bite you", so the rules belong there — only the narrative did not.
- **Rejected: leaving it and promising to stop adding.** The drift was not one careless edit; it
  was the natural result of writing the evidence where the rule goes, every time.
- **Consequence** — 722 lines to 707, and the Invariants section from 368 to 353 with every rule
  kept. Checked mechanically: the heading lists are identical, no bullet was removed (129 → 130,
  the one split), four openings differ and all four are rewordings, and every
  `→ docs/decisions.md` pointer resolves to a real heading. A note at the head of the section
  states the form so the next edit does not re-bloat it.
- **THE FIRST CUT WENT TOO FAR, and an audit for LOST RULES is what caught it** — the one review
  I cannot do myself, because the question is what my own prose dropped. It found: the host-chip
  ladder had lost the IPv4 exception, which made AGENTS.md CONTRADICT `host_name`; the create-form
  bullet had lost four constraints (the `DirCompletion` cache key, "a tail of just `/` is never
  offered", the pick's lifetime, what `↑`/`↓` actually DO) and pointed at an entry that does not
  exist; the remote-writes bullet had lost `Stop::needs_attach`'s refusal, the
  `Applies::LocalAutopilot` chip rule and `f`'s local-first refusal; the four
  silence-is-not-death sites had become a bare count; and `RowKey`'s five reachability classes —
  selection, click, keybar chip, overlay, CACHE KEY — had become "sweep for the pattern" without
  saying where. All restored. Three pointers also named headings that do not exist, and my own
  line counts were measured against the wrong base.
- **A POINTER IS CHECKABLE, so check it.** `→ docs/decisions.md, "<entry>"` is only useful if the
  entry exists AND carries the evidence the bullet dropped. Three of eight did not. The check is
  mechanical: match each pointer against `^### ` headings in `docs/decisions.md`.

## Registry and leases

### Every registry mutation takes a write lease

- **Decision** — all mutation goes through `Registry::update` (`src/registry.rs:303`), which
  holds the `lease::registry_write_lock_path` lease (`src/lease.rs:159`), keyed by the registry
  path alone. `load(path)?` runs before the closure and before `save`.
- **Evidence** — `write_json_atomic` stops a torn file but not a lost update: load-mutate-save
  means the second writer silently discards the first's row. Already reachable between the
  dashboard and the spawn broker, and routine once a CLI mutates a watched registry. Measured
  with 12 concurrent writers each adding its own row: WITHOUT the lease 10 of 12 survived (two
  updates silently lost); with it, all 12. A budget of 100 × 20 ms was needed
  because non-blocking flock with a fixed delay is unfair (~1 waiter per round) and 12 writers
  blew a 200 ms budget.
- **Rejected** — keying on `(registry, socket)`: the FILE is what is protected. Collapsing the
  two lock failures into timeout-then-proceed: a contended lock (`Ok(None)`) must refuse,
  while an unlockable path (`Err`, e.g. a read-only mount) proceeds unlocked, because a
  dashboard that cannot pause a session is worse than an unlocked write.
- **Consequence** — a corrupt registry can never be overwritten with an empty one, and an
  action can fail for contention. Do not add a mutation path that bypasses `update`.

### A published document must be readable by the type that printed it (2026-12-04)

- **Decision** — every field of `SessionSummary` carrying `skip_serializing_if` also carries
  `serde(default)` (`src/view/summary.rs`). Held by two round-trip tests over the EMPTY cases,
  in `src/view/tests/summary.rs`.
- **Evidence** — `next_action` had `skip_serializing_if = "String::is_empty"` and no default, so
  `pmtui message --list --json` omitted the field for any session with no hint and then could not
  parse its own output: serde answered `missing field next_action at line 54 column 5`. One
  hintless session made the WHOLE listing unreadable, so a host contributed zero rows. Measured
  against a real 10-session fleet. Every other skipped field is an `Option`, which serde already
  treats as optional on the way in; a `String` is not, which is why this was the only one.
- **Rejected** — fixing it in the reader (a tolerant local struct). The defect is in the
  published surface: any consumer deserializing it was broken, not just this one.
- **Consequence** — adding `skip_serializing_if` to a non-`Option` field without `default` is a
  wire-breaking change. The round-trip tests assert the emptied shape, not the populated one,
  because the populated case always worked.

### A remote capture and a remote listing both fail by keeping what they had (2026-12-04)

- **Decision** — `RemoteFleet::preview` caches a `capture-pane` per remote pane on a background
  thread with an in-flight guard, and a FAILED capture keeps the previous text rather than
  blanking the pane (`src/remote/fleet.rs`). The same rule the session listing already follows.
- **Evidence** — ssh is 200–500ms and `refresh` runs several times a second, so a synchronous
  capture would freeze the frame for longer than the frame lasts. Without the in-flight guard a
  cache miss spawns a thread on every frame and the connections pile up faster than they finish.
  Verified against a real host: devbox's live claude transcript renders in the Mac's preview pane.
- **Rejected** — blanking a pane that could not be read. A pane that failed one capture has not
  gone blank, and showing it empty reads as an agent that stopped printing.
- **Consequence** — the first look at a remote row says "loading from the host…" and the
  transcript appears a moment later. That is the same bargain the session poll makes.

### A value flag must refuse a flag-shaped value (2026-12-04)

- **Decision** — in `pmtui session`, a value that begins `--` is a MISSING value, not a value
  (`src/bin/pmtui/session_cli.rs`).
- **Evidence** — measured on a live registry: `--rename` followed by `--json` stored the literal
  display name `"--json"` on the real dev-dsk, because the next token was taken on sight. An
  empty name is still expressible (`--rename ''` is an empty string, not a `--` prefix), so
  nothing legitimate is lost.
- **Rejected** — accepting any next token, which is what the other surfaces' `VALUE_FLAGS` loops
  do. They have the same latent hazard; this is the one that was observed causing a bad write.
- **Consequence** — a caller cannot pass a value that begins with `--`. No current verb needs one.

### Version skew is told by a contract field, never by error wording (2026-12-04)

- **Decision** — every `pmtui session` result document carries `"command": "session"`, on EVERY
  exit including a usage error (`src/bin/pmtui/session_cli.rs`). A caller that does not find it
  concludes the host's pmtui predates the surface. The dashboard's reader is
  `app::remote_ops::parse_remote_result`.
- **Evidence** — measured against the installed 0.2.6: `pmtui session --pause --id foo` reaches
  the DASHBOARD argument parser and answers `unknown argument "session"` with exit **2**. A new
  build's own usage error is also exit 2, so the code alone cannot separate "this host needs an
  update" from "I typed it wrong". There is also no `--version` to probe: `pmtui --version` is
  itself an unknown argument. Confirmed live end to end — pressing `p` on a remote row backed by
  the real dev-dsk renders "devbox needs a pmtui update (Settings → Host updates)".
- **Rejected** — matching the error text. That is the mistake `install.sh --check` already paid
  for, where telling an old installer apart by its phrasing told every pre-feature machine its
  network was down. Also rejected: adding `--version`, which does not help against a host that
  predates it.
- **Consequence** — the field is load-bearing and may not be renamed or made conditional. A new
  verb must keep printing it on its usage path, which is why the usage document is returned as an
  Action and printed verbatim rather than through `spawn_cli::UsageError` (that wrapper prefixes
  `pmtui: ` and appends a `see --help` line, which made the `--json` document unparseable).

### A remote row's rows are never dropped to force a refresh (2026-12-04)

- **Decision** — after a delegated lifecycle verb the dashboard leaves the host's snapshot alone
  and waits for the next poll (≤ `POLL_INTERVAL`).
- **Evidence** — an `invalidate()` that cleared the reading was built and reverted: on a live
  dashboard it made all ten rows from that host disappear for five seconds, and the sessions pane
  fell back to "press n to create a session".
- **Rejected** — forcing an immediate re-poll. A row that vanishes reads as a session that
  ended, which is the failure the keep-last-known rule exists to prevent; a few seconds of stale
  state is the cheaper wrong.
- **Consequence** — a delegated change appears on screen up to one poll interval late. That is
  deliberate.

### The lock liveness probe is read-only

- **Decision** — `src/lease.rs:222` probes a lock without creating the lock file, and reports
  "unknown" on error.
- **Evidence** — several pmtui tests use the file's existence as proof that `ensure_daemon`
  ran, so creating it breaks them.
- **Rejected** — treating `Err` as "held". flock has no peek, so a free lock is briefly held by
  the probe itself; pmd's startup retries cover that window.
- **Consequence** — keep the hold minimal and never let the probe create state.

---

## Session state lifecycle

### A session's state lives exactly as long as its row

- **Decision** — removing a row purges only that session's `.project-state/sessions/<seg>/`.
  The guard is in `purge_session_state` (`src/state/purge.rs:21`), not at the call site.
- **Evidence** — measured on a real machine: a session removed with `d` left
  `sessions/<seg>/` holding one `driver.json` with `exit_reason: failed`, because pmd's
  reconcile aborts the pruned runner and `write_driver_end` (`src/job_engine/mod.rs:856`)
  recreated the folder — `write_atomic` does `create_dir_all`. Nobody can ever read that fate:
  the dashboard lists registry rows, so once the row is gone the subtree is unreachable.
- **Rejected** — fixing it at the caller. That was done once, for job rows only, by skipping
  them in `Daemon::reconcile`, which left every other removal path hitting it. The guard moved
  onto the WRITE: `write_driver_end` returns when the state dir is absent. The `Running` handle
  may still create it, because a relaunch writes the handle before the ledger and a crash
  between the two must stay recoverable. Also rejected: `remove_dir_all` on the parents — a
  non-empty directory REFUSING is what keeps a sibling session's state and the project ledger
  alive without `tidy_empty_state_dirs` (`src/bin/pmtui/app/lifecycle.rs:595`) knowing what
  any of it is.
- **Consequence** — `d` confirms first and the confirmation NAMES what it deletes, because it
  is the only warning. A failed purge never blocks the removal; a dirty worktree cancels it.
  See `docs/SPEC.md` §9 "Lifecycle, Saved State and Failures".

### `p` writes both switches

- **Decision** — pause sets `enabled = false` AND `autonomy = Standard`
  (`src/bin/pmtui/app/lifecycle.rs:9`), so it stops the driving and ends the agent, and nothing
  restarts itself.
- **Evidence** — clearing `enabled` alone leaves the process idling; killing the pane alone has
  pmd relaunch it on the next sweep.
- **Rejected** — preserving the tier across a pause. `Enter` brings the session back for the
  HUMAN to drive; `m` is the only key that restarts the driving.
- **Consequence** — a resumed session is Standard until a human says otherwise.

---

### Resume flips the switch AND starts the agent — one implementation, like pause

- **Decision** — `session_ops::resume` is the ONE implementation, shared by the dashboard's `Enter`
  on a paused row and `pmtui session --resume`. `App::resume_session` is FOLDED onto it, the way
  `App::restart_agent` is folded onto `session_ops::restart`.
- **The bug the human reported** — "for a pause session, when i resume the remote session, it
  doesn't display anything, and render the color red on status. i have to go to the host to press
  enter into pmtui to fix it. after that it works well".
- **Cause** — `pause` KILLS the agent, so re-enabling the row on its own leaves a session with
  nothing running in it. The LOCAL path always knew that: `resume_session` started the agent, and
  its own comment records the earlier fix ("re-enabling the row on its own left a session with
  nothing running in it — and on Standard nothing ever would"). The DELEGATED verb was
  `set_enabled(reg_path, id, true)` alone. So a paused remote row came back `enabled` with a dead
  pane — the dashboard drew it red with an empty preview — and on Standard nothing would ever
  start it. Pressing `Enter` in that host's own pmtui ran the local path, which is why a walk to
  the machine fixed it.
- **THIS IS THE PAUSE LESSON, UNLEARNED ON THE OTHER SIDE.** `docs/decisions.md` already records
  "`p` writes both switches", and AGENTS states "A DELEGATED PAUSE WRITES BOTH SWITCHES AND ENDS
  THE AGENT. `session_ops::pause` is the ONE implementation, shared by `p` and `--pause`". Pause
  got a shared implementation after exactly this defect; resume kept two, and the two drifted. The
  fold is the fix — patching only the CLI would have left the trap set for the next change.
- **A DRIVEN ROW IS pmd'S TO START.** Resume wakes it through `control.json`
  (`edit::start_driving_now`) rather than launching behind its back, and `pmd_ready` is the
  CALLER's answer for the reason it is in `RestartRequest`: a dashboard may start a pmd because a
  human pressed a key on this machine, while a CLI on somebody else's may not.
- **AND IT REFUSES RATHER THAN CLAIMING SUCCESS.** `Resumed::outcome` mirrors
  `Restarted::outcome`: a row enabled with nothing to start it is a failure that arrives half-way,
  not a `done`. "Resumed" over a session where nothing runs is the dishonest half of the original
  bug, so an absent pmd and a failed launch both come back as refusals, with "already starting"
  retryable as it is for a restart.
- **IDEMPOTENT**, because `--resume` must be retry-safe and because a human presses Enter again on
  a row whose pane died: an already-enabled row still has its agent started — EXCEPT that a live
  agent is left alone, below.
- **A LIVE AGENT IS LEFT ALONE, AND THE HARM IS A REGISTRY WRITE.** This guard was carried by the
  retired `start_after_lifecycle_key`, the fold dropped it, and it had no entry here — so it is
  written down now, in the place the next reader will look. `TmuxDriver::launch_interactive` is
  IDEMPOTENT (`LaunchOutcome::AlreadyAlive`), so real tmux never starts a second process; but
  `launch::start_undriven` cannot tell that from a fresh start, so with no recorded conversation id
  it treats the id as MINTED and `seed_conversation_id` writes a brand-new uuid into
  `registry.json` as the live session's conversation — an id that agent never had. The next
  `r`/`--restart` resumes on that bogus id and the human's chat is unreachable. Reachable because
  resume does not end the pane first (unlike `restart`) and `pause`'s pane kill is best-effort and
  says so. My first comment on the guard claimed it stopped a second agent; review corrected that —
  `FakePane` is not idempotent, which is why the revert experiment looked that way.
- **`Resumed::already_running` IS A THIRD STATE, not an overload.** `started: None` already means
  "pmd owns the launch and was woken", so the live-pane guard returning `None` made the caller
  print "resumed on Autopilot" for a Standard row, with a pmd diagnostic attached.
- **`ensure_daemon` IS GATED ON THE ROW BEING DRIVEN**, and `pmd_ready` comes from
  `DaemonEnsure::is_up()` rather than the daemon lease. Two defects the fold introduced, found by
  review: `ensure_daemon` SPAWNS a detached pmd and takes the machine-global owner lease, so
  running it unconditionally meant resuming a Standard row started the supervisor for every OTHER
  enabled project — against the rule `restart_agent` obeys three lines away, and already pinned for
  `r` by `restarting_a_standard_row_leaves_the_shared_daemon_alone`. And a lease read answers "no
  pmd" about a daemon this dashboard just spawned, because `spawn` returns before the child flocks
  anything — so the human was told to start what had just been started, in remote-speak, on a local
  row. The gate lived in the CALLER, which is why diffing the retired helper alone missed it.
- **THE RELOCATED WARNING ARM WAS NOT ACTUALLY PINNED, and the claim that it was is corrected
  here.** Review replaced three status arms with `unreachable!()` and all 1371 tests still passed:
  `a_resume_outcome_names_the_family_of_every_arm` covers `Resumed::outcome`, a DIFFERENT function,
  and asserts neither the wording nor the side effect the running arms perform (clearing the
  un-submitted first Message). The formatter is now extracted as `App::resume_status`, for the
  reason `standard_start_status` is, and
  `every_resume_status_arm_is_worded_and_clears_the_first_message_when_it_started` walks all seven
  arms including that side effect and the case where it must NOT happen.
- **Consequence** — three tests mirror pause's own
  (`resume_starts_a_standard_rows_agent_and_does_not_only_flip_the_switch`,
  `resuming_a_driven_row_with_no_pmd_refuses_rather_than_claiming_success`,
  `resuming_an_already_enabled_row_still_starts_its_agent`), and all three fail when resume is
  reverted to the switch alone. The dashboard's status keeps its own wording, phrased like
  `restart_agent`'s, and adds its `could not resume {id}` prefix only when the refusal does not
  already name the row — `start_refusal` returns a whole sentence that does.

### The report-debt clock pauses while a human holds the pane (2026-12-09)

- **Decision** — `report_debt_backstop` subtracts `AgentLoopState::human_held_for`, banked when a
  human detaches and keyed to the `nudged_at` it was earned against (`credited_nudge`).
- **Why** — it was the ONE harness clock the human-present gate did not pause, so an attach longer
  than `REPORT_DEBT_CEILING_S` produced a false "the agent has not reported in Ns" Stuck on the
  FIRST sweep after the human left: the dashboard accusing an agent of silence while a person sat
  in its pane.
- **NOT by re-stamping `nudged_at`**, which is the obvious fix and is wrong: pmd owns that field,
  and `predates_what_we_told_it` would then read a report the agent wrote DURING the attach as
  predating the nudge.
- **PER EPISODE, or it disables the backstop instead of pausing it.** `nudged_at` is re-stamped at
  every nudge, so a credit that accumulated over the process's life grew with every attach pmd
  ever saw: a 45-minute morning attach bought the afternoon's silence 45 extra minutes, and on a
  daemon that lives for days the ceiling became unreachable. The first version of this fix did
  exactly that while its own test asserted "paused, not disabled" — the test never crossed a
  second nudge, so it could not see it. Found by review.
- **PERSISTED, because the clock it offsets is.** `nudged_at` survives a restart, so an in-memory
  credit would be lost while its clock kept running and the ceiling would fire EARLY — the same
  false escalation, in the dangerous direction. The first version claimed a restart was "the
  conservative direction", which was backwards.
- **Banked in `tick` BEFORE anything copies the ledger**, not in the gate that observes the
  detach: a tick writes the ledger from its own `base` copy several times, so a mid-tick write of
  this field was simply lost and no credit ever reached disk. Both defer gates stamp the arrival;
  only `tick` banks it.
- **Evidence** — `an_attached_human_does_not_become_the_agents_report_debt` fails on the sweep
  after the detach and still proves the backstop fires afterwards;
  `a_credit_from_one_attach_does_not_pay_for_the_next_debt` re-opens the debt with a fresh
  `nudged_at` and fails if a stale credit postpones it.

## tmux driver, pane input and classification

### The authority floor reads the whole question, and `question` stays the row the pane drew (2026-12-09)

- **Decision** — `PaneDialog` carries `wrapped_from`, the rows the question continues from;
  `authority_text()` joins them to `question`; and all FOUR floor call sites ask about that rather
  than `question`. `question` itself is unchanged, so stops and the preview still show what the
  pane drew.
- **Evidence** — tmux reports a wrapped question as two rows, and the CONTINUATION row is the one
  that ends in `?`, so `classify_dialog` anchors its scan there and the head row sits above the
  anchor. `Shall I publish the change to the / upstream mirror now?` therefore carried no marker in
  `question`, and with `AutoFlow` plus `DelegableChoice` the decider answered a publish prompt.
  Proven red-on-revert: with `authority_text()` returning `question` alone, the three tests that
  assert the floor's INPUT fail and 1345 pass. The two that assert an ABSENCE pass either way, which
  is correct and is why the count is three rather than five.
- **Why not the three options the backlog row listed** — all three were aimed at JOINING the
  capture: a second `capture-pane -J` at `drive.rs` (one extra tmux call per tick per session, and
  two captures that can disagree), a width-based join inside `classify_dialog` (needs the pane width
  and falsely joins a line that merely fills it), or accepting the limit. None was needed. The
  defect was never that the dialog goes unrecognised, because it IS recognised; it was that the
  floor was asked about a fragment. `classify_dialog` already assembled that head row for
  `dialog_context_hash`, so the fix carries it rather than re-deriving it.
- **Why the floor's rule is NOT the identity rule** — the first cut shared one predicate for both
  and an independent review broke it in two ways, measured. Reading ONE row above closed the hole at
  two rows and left it open at three: at 48 columns the example above needs three rows, and at 40 it
  returned `production` from the one row that was read, so the gate looked closed while it was
  passing on where the words happened to land. And because the window drops blank rows before the
  lookup, "the row above" meant the nearest non-empty row however far above, so an agent's own
  `I reset the worktree before measuring.` put `reset` in front of the floor and closed the gate on
  a harmless menu — which persists `dashboard_answerable = false` and sends the human to tmux.
  So `wrapped_question_rows` walks up to `DIALOG_MAX_WRAP_ROWS` rows and stops at a row ending in
  `?`, `.`, `!` or `:`, while `dialog_heading` keeps its single-row, sentence-accepting rule for
  `dialog_context_hash`. Widening the hash would move every dialog identity, and a stop parked by an
  older build reconciles by it.
- **Consequence** — there were FOUR call sites, not the one the row named: `drive.rs`, `stops.rs`'s
  `dashboard_answerable_dialog`, and both gates in `dialog_advice.rs`. Fixing one would have left
  the same gate open on three paths. TWO residuals are recorded in `docs/review-backlog.md`, and one
  of them is a safety residual rather than a display one: the decider is still handed `question`
  (`dialog_advice.rs:63`), so a dangerous act whose verb is not in `HARD_FLOOR_MARKERS` reaches the
  model with its subject removed.

---

### `display-message` takes the pane form (2026-12-09)

- **Decision** — `exact_pane`'s table lists `display-message` under the PANE form (`=<name>:`),
  not the session form.
- **Evidence** — all six call sites pass `exact_pane`, and with the bare session anchor tmux exits
  0 printing NOTHING. `session_created`'s own note records what that silence disabled: the
  marker-independent orphan reap, quietly. The table had said the opposite, so following it on a
  new probe reproduced exactly that silent failure.
- **Consequence** — a doc table a reader trusts is as load-bearing as the code. This one was wrong
  for a subcommand whose failure mode is a zero exit and no output, which no caller notices.

---

### Four regions the coverage gate paid for were unreachable, and were removed rather than tested (2026-12-09)

- **Decision** — remove, do not test: the `Ok(())` after the codex submit loop (the bail moved
  below the loop), `write_cancel_receipt`'s `ok_or_else(String::new)?` (one
  `parent_requests_dir` let-else replaces the pair), `classify_dialog`'s `get(start..)?`
  (`&non_empty[start..]`), and `render_help`'s two-armed `clamp` closure (`truncate` directly).
- **Evidence** — each is unreachable by construction, and each surviving invariant is already
  pinned elsewhere: `CODEX_SUBMIT_ATTEMPTS` is 3 and the non-codex arm returns before the loop ends;
  `parent_requests_dir` answers `None` on exactly the two conditions the removed guards tested;
  `start` comes from `saturating_sub` so it is always `<= len`; and `display::truncate`'s
  zero-budget behaviour is pinned by its own test — the deleted comment asserted the opposite of
  what that function does.
- **Rejected** — a test per region. A test for an impossible input documents a falsehood, and the
  95%-per-file gate is satisfied by the region no longer existing. The claim that each removal is
  behaviour-preserving is carried by the lints and the existing suite, which is why no new test
  accompanies them.
- **Consequence** — the dropped `ok_or_else(String::new)?` would have pushed an EMPTY string into
  `Removed::warnings`, so that one is strictly better gone. The only input whose behaviour differs
  anywhere is `attempts == 0`, which cannot occur, and which now bails instead of silently
  reporting success.

---

### Pane input holds one lock; only codex needs a submit proof

- **Decision** — every pmd or pmtui pane input owns `input.lock` across the final pane recheck,
  the paste and Enter. ON CODEX ONLY, a second Enter is sent and the composer is read back as
  proof. A failed proof is exit 1, keyed on `tmux::SUBMIT_UNPROVEN` (`src/tmux/real.rs`, re-
  exported at `src/tmux/mod.rs:48`), never 3.
- **Evidence** — claude 2.1.316 submits on ONE Enter, checked through a real pane three ways: a
  70-byte multiline paste, a 996-byte paste, and a paste with no gap before the Enter (a race
  test — the driver waits only 100–200 ms). Each was confirmed by the turn starting and the
  cost counter moving. Codex's first Enter confirms the paste, so a second is needed.
- **Rejected** — a claude recheck arm, built from reading the code rather than from a pane. It
  was reverted: it bought a 300 ms guard per nudge INSIDE the lock plus a predicate that can
  fail a send which actually landed. Do not re-add it without a capture of claude stranding
  text in its box. Also rejected: classifying a failed proof as retryable — the bytes are in
  the box and only a person can clear them, so 3 ("ask again under the SAME arguments") is a
  loop with no exit. This is the ONE write failure in the 1 family; every other refusal from
  the write path is transient by construction.
- **Consequence** — `pmtui message` and the driver both key their classification on the const
  the bail is built from, so a reword cannot quietly turn it back into a 3.

### The pre-send "unsent text?" gate is engine-scoped

- **Decision** — the pre-send gate asks "is ANY unsent text showing?" — a different question
  from the submit proof, with no text to compare against — and asks it only of the row's own
  engine. `SendTarget::engine` (`src/bin/pmtui/send.rs:21`) exists for that one reason.
- **Evidence** — asked blind it BROKE sending on claude in v0.1.15. `is_codex_composer`
  (`src/tmux/activity.rs:408`) matches any line beginning `›` that is not a numbered option,
  anywhere in the 40-line window, so a blockquote or a quoted prompt in claude's own transcript
  read as an unsent draft — and a transcript does not change, so the condition never cleared
  and the human could not send at all.
- **Rejected** — a structural answer for both engines, or failing closed on an unstyled
  capture. Claude's box is found STRUCTURALLY (`claude_draft_in_box`,
  `src/tmux/send_gate.rs:146`, between two rules); codex's is found by a GLYPH, which is only a
  composer on a codex pane. On an unstyled capture the codex question answers "no draft" on
  purpose: failing closed is a refusal on pane CONTENT, the pane does not change, and the
  real-tmux dispatch acceptance (a stub agent printing a plain `› Ready`) was refused forever
  while the unit suite stayed green. Only a styled capture can tell codex's dim placeholder
  from typing, and production always passes one.
- **Consequence** — a glyph predicate is engine-scoped or it is a false positive. The gate
  exists because a refused send is retried under the same arguments, and a retry blind to
  codex's stranded draft would paste onto it.

### Codex's composer is found by its `›` lead, excluding numbered lines

- **Decision** — `src/tmux/activity.rs:408`. Presence is the signal, never a count.
- **Evidence** — codex ALWAYS carries a rotating placeholder, so no bare-prompt test can ever
  fire on it. Codex also echoes submitted user turns with `›`, so counting occurrences means
  nothing.
- **Rejected** — admitting numbered lines. Codex marks a selected dialog choice with the same
  `›`; without the exclusion, free text would be typed at a pane awaiting a digit.
- **Consequence** — the predicate is only meaningful on a codex pane (see the gate above).

### Human attach is tmux clients plus an intent marker, and an orphan is not a human

- **Decision** — attach is detected by tmux clients plus a short-lived attach-intent marker.
  The foreground `tmux attach-session` carries `arm_parent_death`
  (`src/tmux/real.rs:462`), and `has_clients` (`src/tmux/real.rs:1087`) asks for
  `#{client_pid}` and counts only clients whose spawner is still alive
  (`src/tmux/orphan_client.rs`).
- **Evidence** — a child orphaned by a SIGKILLed dashboard keeps holding the client, so every
  `has_clients` reader saw a human who was gone: pmd deferred every tick and `s` refused, both
  silently, which parked a live row 47 h past its cadence. Measured on both platforms three
  levels deep: a dropped SSH connection hangs up the orphan everywhere, so only a death that
  leaves the terminal alive strands a client. On macOS `ps -o ppid=` then reads 1.
- **Rejected** — a reaper, or `detach-client`. `PR_SET_PDEATHSIG` has no darwin equivalent and
  that arm of `arm_parent_death` is an empty stub, so the READ was corrected instead: one
  change covers all eight callers (nudge gate, `s`, autopilot, forking, harvest,
  `message_cli`, refresh) with no detach that could evict a human mid-keystroke.
- **Consequence** — terminal liveness alone never means a human is present. A stale client is
  LEFT ALONE. `PPID == 1` is the one guess: a deliberately orphaned attach (`nohup`, `setsid`,
  `disown`) reads the same, judged rarer than a silently parked row. Every other unknown (an
  unreadable ppid) counts as a human, failing safe.

### Pane classification is conservative: unknown means Busy

- **Decision** — `src/tmux/activity.rs:28`. Busy detection takes precedence; Idle fires only at
  a confidently empty prompt and is position-independent.
- **Evidence** — the real UI draws a multi-line statusline below the prompt, so the prompt is
  never the last line, and the same bare `❯` is drawn while generating.
- **Rejected** — treating an ambiguous capture as Idle.
- **Consequence** — a nudge is never typed mid-response, at the cost of a slower wake.

### The nudge gate fingerprints only the transcript above the prompt

- **Decision** — `src/tmux/activity.rs:189`, so two captures can be compared for byte-stability.
- **Evidence** — claude streams with no per-line busy marker and reads Idle for 13+ consecutive
  frames, which is why the two-capture compare exists at all.
- **Rejected** — including the footer. Its counters tick every second, so two captures would
  never match and a genuinely idle session would never be nudged.
- **Consequence** — the footer must stay excluded from the fingerprint.

### A blocking dialog needs all three parts, scanned backwards

- **Decision** — `src/tmux/dialog.rs:153`: a `?` line, a near-by numbered option block, and an
  `Esc to cancel` footer, close together, scanned from the end.
- **Evidence** — all three together are what keep ordinary prose out; a false dialog escalates
  a healthy session. Scanning backwards gets the live dialog rather than an older one still on
  screen.
- **Rejected** — widening these rules to admit trust dialogs.
- **Consequence** — trust dialogs are separate phrase-anchored exceptions.

### Codex's startup trust dialog gets its own recogniser

- **Decision** — `src/tmux/dialog.rs:397`, anchored on its literal question, with no footer
  check.
- **Evidence** — its `?` sits MID-LINE in a wrapped paragraph, which is exactly why the general
  rule cannot see it, and no sandbox or approval flag skips the dialog.
- **Rejected** — requiring a footer: the anchor is already dialog-only, and a reflowed footer
  would only add a way to MISS it. Also rejected, as policy: auto-approving trust. Recognising
  is all this does — a human makes the trust decision (`docs/SPEC.md` §7 "Who Decides, and
  Safety").
- **Consequence** — never auto-approve codex directory trust.

### A confirmed-dead pane escalates a Capability stop

- **Decision** — `src/job_engine/drive.rs:912` probes for a dead pane and escalates rather than
  typing into a corpse.
- **Evidence** — a dead pane misclassifies BOTH ways: `remain-on-exit` leaves a bare `❯` (reads
  Idle, nudged forever), and an empty capture falls to Busy (a misleading "wedged" Stuck 30 min
  later).
- **Rejected** — kill-and-relaunch: `has-session` is TRUE for a corpse, so it cannot be the
  test. `pane_dead` defaults to not-dead and an error reads the same, so it never escalates on
  a guess.
- **Consequence** — the escalation is the only exit; a human acts on it.

---

## Spawn, children and the broker

### The broker is a lease-held per-frame state machine

- **Decision** — `src/bin/pmtui/app/spawning.rs`: non-blocking, per-frame, and the write
  ordering is what makes a double launch impossible.
- **Evidence** — the ordering IS the invariant: a `claimed` receipt is written before any side
  effect, `launch.state = attempted` is persisted before the launch, nothing launches from
  `attempted`, and every registry write revalidates the row it changes.
- **Rejected** — sleeping or polling anywhere in this path.
- **Consequence** — exactly-once survives a crash at any point; do not reorder these writes.

### No per-parent child cap; one global live-children ceiling

- **Decision** — `spawn::MAX_LIVE_CHILDREN = 16` (`src/spawn/mod.rs:54`) is the only ceiling.
  It counts live children plus the queued ones, globally, read from the previous frame's views.
  Over it a request is left UNCLAIMED rather than refused: it stays durable, the caller reads
  `queued` (exit 3), and it is claimed when a child exits.
- **Evidence** — `MAX_CHILDREN_PER_PARENT = 5` counted ROWS, not running children: `children_of`
  counted every row with that `spawned_by`, and `finish_job_row` keeps the row for a job that
  failed, was cancelled, ended without a result, or finished with uncommitted work. Five such
  corpses and the parent could never dispatch again, answered with `PlanRefusal::NotYet` — not
  an error — so the agent waited for a slot that would never free, while the one code that
  would have reached a human (`ErrorCode::ChildLimitReached`) had no constructor anywhere in
  the tree. Separately measured: `MAX_UNFINISHED_PER_PARENT = 16` (`src/spawn/mod.rs:57`) is
  not a ceiling — a job leaves `spawn.jobs` the moment it has LAUNCHED, so seventeen requests
  produced seventeen running children in a single pass with an empty queue.
- **Rejected** — the per-parent cap, `children_of`, `ErrorCode::ChildLimitReached` and
  `nested_spawn_refused`, all deleted. A row-count cap cannot be made correct, because a corpse
  holds a place. `nested_spawn_refused` let a coordinator delegate work but never delegate
  COORDINATION, and it aimed at a child that cannot reach the command anyway: a JOB is given no
  `ManagedEnv`, so it cannot name itself — a refusal by construction. Also rejected: a fresh
  liveness probe per frame, which would double the tmux calls per refresh to sharpen a number
  that only has to be approximately right.
- **Consequence** — nothing bounds how deep children go; the remaining guards are the engine's
  own rate limits and a human watching rows, so the dashboard says on screen that requests are
  waiting. `MAX_UNFINISHED_PER_PARENT` paces concurrent LAUNCHES and caps nothing. Any future
  ceiling must count LIVE children, never rows. Deferring is honest here only because a slot
  genuinely frees.

### `--session` asks for a teammate, and the request alone decides the kind

- **Decision** — `--session` stages an interactive child with a `ManagedEnv`, carrying the
  Message as a first turn with no job preamble, messageable at once and retired by nobody. A
  row's `launch.kind` is written from `args.kind`; a request that names no kind asked for a JOB.
- **Evidence** — the chat path was built in v1 and `launch_child` still had both arms; what
  made the interactive one unreachable was `stage()` hard-coding `LaunchKind::Job`. So the flag
  is the request reaching a decision the broker already knew how to make.
- **Rejected** — making `LaunchKind`'s own default (`Chat`) the request default. Both defaults
  are right and opposite: an old ROW was staged by v1, when every staged child was interactive,
  while an old REQUEST came from a build whose only form was the job.
- **Consequence** — `SpawnArgs` must keep SKIPPING the field on the wire for a job, so every
  existing request hashes byte-identically — the hash is fixed at staging and matched on
  recovery, so a field that changed those bytes would orphan a child staged by the previous
  build. The receipt carries the kind, because it outlives the request file and is what a later
  `--cancel` reads.

### `answered` takes the launch kind, because `ready` means opposite things

- **Decision** — `answered(state, kind)` (`src/bin/pmtui/spawn_cli.rs:636`): `ready` is exit 0
  for a session and the 3 family for a job.
- **Evidence** — for a job `ready` means "the run started", and treating a launch as an answer
  is the single mistake the whole exit-code surface is shaped to prevent; the table used to
  promise `ready` at 0 under the heading "the thing you asked for happened". For a session no
  result is coming, so a 3 there would never end.
- **Rejected** — one vocabulary for both forms. Also: `outcome_unknown` answers neither form
  and stays out of the published tables, while keeping its `exit_code` arm because the match is
  exhaustive over the enum.
- **Consequence** — one test pins the predicate and the help text together; they are the pair
  that drifted. The tables themselves live in `AGENTS.md`.

### `d` writes the cancel receipt for a session too

- **Decision** — `write_cancel_receipt` (`src/bin/pmtui/app/spawn_harvest.rs:400`) writes the
  `cancelled` receipt for a job AND for a session.
- **Evidence** — the `is_job` guard was correct while every brokered row was a job, and became
  a defect the moment `--session` shipped: a closed session read `ready` in `spawn --status` for
  good while `message --list` correctly showed it gone. One child, two answers — the drift
  `SessionSummary` exists to prevent elsewhere.
- **Rejected** — leaving `ready` standing. It was the answer the parent already had at exit 0,
  so replacing it once the session is gone is the honest later answer to the same question.
  Also rejected: letting a session be `--cancel`led — the harvest only considers job rows, so a
  marker written for a session would be acted on by nobody and polled at 3 forever.
- **Consequence** — a job's recorded terminal outcome is still never overwritten; the
  terminal-state check owns that, not the form. Closing a session is the human's `d`.

---

## Agent-to-agent messaging

### `pmtui message` delivers the send itself — there is no broker

- **Decision** — the command delivers through the same `send_decision` gate and the same
  `input.lock` as the dashboard's `s` (`src/bin/pmtui/message_cli.rs`), with no dashboard
  running.
- **Evidence** — spawn needs the dashboard because only the dashboard may turn a request into a
  registry row. A message writes no ledger, no `answers.json` and no row, so there is nothing
  for a broker to own.
- **Rejected** — a mailbox, polling, or a blocking wait. A reply is just a send back; two
  agents waiting on each other's turn is a deadlock nothing would clear.
- **Consequence** — `--list` exits 0 whenever the registry could be read, and both forms print
  their JSON document on a nonzero exit too: `spawn --status --json` and `message --list --json`
  once exited 1 with a bare stderr line, so an agent that asked for JSON parsed an empty string
  and learned nothing. The hop bound is six sends per `HOP_WINDOW_S = 600`
  (`src/message.rs:22-24`), enforced in the SENDER's own state and never carried in the
  envelope — a hop count an agent has to echo is reset by an agent that omits it.

### Every `--list` field comes from `SessionSummary`'s one constructor

- **Decision** — `SessionSummary::of` (`src/view/summary.rs:102`) is the single projection of a
  session for every surface outside the dashboard's frame. Add a field there, never to the CLI.
- **Evidence** — `--list` used to be seven hand-written fields, so an agent could address a peer
  but not tell a working one from a blocked one, and a coordinator cannot coordinate on an
  address book. The surface had already drifted: it printed `display_name` RAW while the
  dashboard passed the same field through `normalize_display_name` — one field, two answers.
- **Rejected** — promoting `reachable` into the state. A line answers two questions kept apart:
  the state says what the peer is doing, the tags say whether its pane can take a message, and a
  reachable peer can still be mid-turn. Also rejected: serializing `ProjectView`
  (`src/view/mod.rs`) — it is the TUI's working set, with `step_id`, `turn_trace`, the
  parked-advice queue and handles to detached work.
- **Consequence** — `working` is a TRI-STATE read from the engine hook's turn-end signal FILE,
  so a one-shot read gets the authoritative answer; `null` means NOT KNOWN and an agent is told
  never to read it as idle. Pane confirmation is reported separately as `working_confirmed`.

### A job is not a peer, and the CLI says so by id

- **Decision** — `--list` omits job rows and `--to <job-id>` answers 1, never 3. The guard runs
  BEFORE the hop ledger.
- **Evidence** — the composer probe (`is_bare_prompt || is_codex_composer || claude_box`) was
  asked engine-blind, and measured on a real pane a well-behaved `claude -p` leaves only its
  result — but a running job that echoes a bare `>`/`❯`, or prints any `›`-led line that is not
  a numbered option, read as sendable. `› Ready` is this repo's own stub fixture.
- **Rejected** — letting the pane decide, and classifying the refusal as retryable: an agent
  polling a job spent its whole hop budget learning nothing. Also rejected: marking a job in the
  list the way `self` is marked — you need to know which row is you, whereas a job has no use in
  a list of who you can talk to.
- **Consequence** — a refused job send costs no hop budget. Ask about a job with
  `spawn --status`.

### A reply token's id is one path component (2026-12-07)

- **Decision** — `ReplyToken::parse` requires the id half to be a single path component: non-empty,
  not `.` or `..`, no `/`, `\`, NUL or control byte, at most `ID_MAX` (128) bytes. And `--ack`
  COMPARES rather than joins: it reads each outbox file and matches the token INSIDE it, so the
  argument never becomes a path at all.
- **Evidence** — the first cut checked only the NONCE, so the id was entirely unconstrained. Found
  by review, then proved: `/tmp/escaped.<16 hex>` and `../../../../etc/passwd.<16 hex>` both parse.
  `Path::join` with an ABSOLUTE path DISCARDS the directory it is joined to, so this was an
  arbitrary file delete through `--ack` (`remove_file` on the joined path, reported as "dropped",
  exit 0) and an arbitrary directory create plus file write through `--reply`, because
  `state::write_atomic` does `create_dir_all`. It is a CONFUSED DEPUTY: the far agent chooses the
  token, and the collector's own ack performs the delete.
- **THE TEST TAUGHT THE AUTHOR THE GUARD WAS SOUND, which is the part worth remembering.** Its
  inputs were `../../../../etc/passwd`, `pmtui/../../secrets`, `pmtui`, `pmtui.notevenhex` and `""`
  — every one refused by the NONCE check, none by anything resembling a component check. It passed
  against the vulnerable code AND against a build with the id check removed. A guard's test must
  carry an input that ONLY that guard can refuse: the inputs now all end `.<16 hex>`.
- **Rejected: validating in `run_ack` alone.** `--reply`'s write path joins a token too, and that
  is the half an attacker reaches first. One validation site in `parse` covers both.
- **Rejected: keeping the filename join with the id hardened.** Comparing is LESS code than the
  join plus its guard, and it fixes a second bug for free: a file whose name disagreed with its
  body was listed under its inner token and was then undeletable, so the sender acked, got exit 0,
  and had the reply typed into a human's pane again on every poll for ever.
- **Consequence** — `--ack` now drops EVERY copy of a token and reports failures after the scan
  instead of ending it; two sessions holding one token used to leave the second redelivered for
  ever, and one unremovable file hid every later session's copy.

### An outbox is attacker-writable, so write-time bounds are not a control (2026-12-07)

- **Decision** — the collector bounds what it READS: `read_outbox_dir` skips anything that is not a
  regular file and anything over `OUTBOX_FILE_MAX`, and `render_outbox_plain` replaces every
  control byte in the token, the sender and the body.
- **Evidence** — `OutboxReply::refusal` bounds text at 8 KiB at WRITE time, which bounds nothing: an
  outbox directory is ordinary agent-writable state, so a local agent plants a file with `echo` and
  never touches the CLI. `read_json` is `read_to_string`, so a 500 MB plant is held whole in memory
  and shipped over ssh, and a FIFO — or a symlink to one — named `x.<16 hex>.json` BLOCKS THE
  READER FOREVER, hanging the poll that called it. Found by review.
- **STILL OPEN, and stated rather than implied** — nothing reads `reply-invites/` yet, so the nonce
  that makes a forgery useless is not checked by anybody. `ReplyInvite::is_open` has no production
  caller. Until the collector lands, EVERY parseable file in every non-job session's outbox is
  listed to the caller, forgeries included, with no TTL check. `OutboxReply::from` is also
  self-declared by the writer, so the collector must name the replier from the invite's `peer`, not
  from the file. The invite directory has no prune either, while the outbox has a 16-entry cap.
- **Consequence** — the doc comment on `run_outbox` says this in source, because an earlier version
  claimed the collector "matches tokens against its own invitations" and described code that does
  not exist.

### The cross-host reply channel is stdio over the held-open ssh (2026-12-07)

- **Decision** — `pmtui serve --stdio` on the far host, spawned by the dashboard over the ssh
  master every other form already shares (`RemoteHost::serve_argv`, the 9th builder). One JSON
  object per line each way: `ServeLine::{Ready,Reply}` out, `ClientLine::Ack` back.
  `SERVE_PROTOCOL` is carried in the `Ready` frame.
- **Evidence** — a listening server was offered and is IMPOSSIBLE for this fleet, not merely
  awkward. Measured: the laptop is `192.168.4.98` (private LAN behind NAT), the devbox is
  `10.189.195.171` (corp), and a `/dev/tcp` probe from the devbox to the laptop fails on port 22
  AND on an arbitrary high port. A dashboard that listens is unreachable, and a listening socket
  does not fix unreachability — it only moves the socket. So the connection must be OPENED by the
  reachable side and then held open, which is what makes one pipe carry both directions.
- **IT TAILS THE OUTBOX, IT DOES NOT REPLACE IT**, and that is what keeps the protocol small
  enough to trust: the outbox stays the durable queue, so a reply written while no dashboard runs
  is still collected later by `--outbox`. Losing the channel costs LATENCY, never a reply.
- **Rejected: a TCP server on the devbox** that the laptop dials. It works directionally, but it
  adds a listening socket on a corp host, its own authentication (ssh no longer does it for us),
  and a lifecycle — and it is still dead whenever the laptop is not connected, so it buys nothing
  over stdio. It would also trigger the exposure rule and `builder-security`.
- **Rejected: polling `--outbox` only.** Kept as the fallback rather than the primary: it costs a
  round trip per host per interval and delivers no sooner than the next one. BUT AS SHIPPED IT IS
  THE ONLY LEG — `serve_argv` has no caller, so the dashboard collects by polling and a reply's
  latency is `POLL_INTERVAL`, not the channel's. The channel is written and tested; wiring its
  client is the remaining step, and until then do not read this entry as describing push latency
  the product has.
- **The cost, stated** — a cross-host reply still arrives only while a dashboard runs. That is the
  NAT, not the transport, and no design on this pair removes it.
- **THE FAR SIDE KEEPS NO MEMORY OF WHAT IT ANNOUNCED**, and that is the design. The first cut
  cached announced tokens so an undeliverable reply was not re-sent. Review showed the cache could
  not do its job and did cause a loss: the outbox file is named for the TOKEN, so a second reply
  under one token OVERWRITES the first, and a token-keyed cache then never announced the new
  contents — the polling fallback delivered what the fast channel ate, so HAVING the channel cost a
  reply. It could not prevent duplicates either: it dies with the process, so a restart
  re-announces everything still queued, and a scan that read an empty registry (a MISSING file is
  `Ok(empty)`) cleared it and re-announced. The dashboard holds the delivered-set by construction,
  because an ack arrives only once the text is in a pane. `SCAN_INTERVAL` is 1s rather than 250ms
  to pay for the chatter that buys.
- **Verified as a real process**, scratch registry, no ssh: `ready` first; a reply that appeared
  WHILE the channel was open pushed immediately; a multi-line body escaped into ONE frame; an ack
  on stdin deleting exactly that file; and exit 0 when stdin closes.
- **"A DEAD DASHBOARD LEAVES NO ORPHAN" NEEDED QUALIFYING, and review falsified it as first
  written.** `write_all` on a FULL pipe blocks, and 16 queued replies at 8 KiB each — one session,
  inside `OUTBOX_MAX_ENTRIES` — exceed a 64 KiB pipe, so a dashboard that stopped READING left the
  far process alive and blocked in `write` even after stdin closed. Every write error was also
  discarded, so a channel whose reader had died span at the scan interval for ever. A write failure
  now ENDS the channel. A reader that is alive but not draining still blocks, which is ordinary
  backpressure and correct — but it is not "stdin closing is the only exit", and the source no
  longer says so.
- **Consequence** — `drop_token` is SHARED by `--ack` and the channel, so the channel cannot become
  a second way in with weaker path checks than the CLI. A test proves it refuses
  `/tmp/x.<16 hex>` too. And `serve` DELIVERS NOTHING: typing into a pane happens on the sender's
  machine through the same gate `s` uses, because that is where the pane and its `input.lock` are.
- **THE CLIENT LANDED 2026-12-08, and the measurement above is what it buys.** `serve_channel`
  holds `serve --stdio` open per host while an invitation is open and MERGES every pushed reply
  into the same map the poll fills; `consume_serve_lines` is split out so every arm is testable
  without ssh. It MERGES while the poll REPLACES, which cannot lose a reply — the far outbox is
  durable until acked, so a replace that races a push is re-listed next poll, and a duplicate is
  dropped by `plan`'s `(host, token, at, body)` key. The client ENDS the channel on an unreadable
  frame, on a protocol it does not know, and on a `Reply` that arrives before the greeting: each of
  those means the far end is not speaking what we think, and its next frame would otherwise reach a
  human's pane. The poll keeps running underneath, so ending a channel costs latency and never a
  reply. Proven over real ssh: `{"kind":"ready","protocol":1}`, then the reply pushed seconds after
  the far agent wrote it, with no poll involved. Acks still travel on the poll, so the far side
  re-announces for up to one interval — absorbed by the client's dedupe.
- **THE FIRST CUT OF THE CLIENT WAS INERT, and the "proof" was of a configuration the code did not
  use.** It spawned ssh with `Stdio::null()` for stdin, so ssh forwarded EOF at once, the far
  `serve` took its `hung_up` path, wrote `Ready`, ran ONE scan and exited — a byte-for-byte
  duplicate of the outbox fetch the poll had just run, costing an ssh exec and a remote process per
  host per interval to buy nothing, with `serve_argv`'s keepalive options dead. My own over-ssh
  check held stdin open from a shell pipeline, which is why it looked like a push. MEASURED BOTH
  WAYS AFTERWARDS: with `< /dev/null` the far side exits inside a second; with stdin held it stays
  up. Found by review.
- **AND THE CLIENT CANNOT END ITSELF,** which is why `end_serve_channel` is called from the POLL
  thread. `consume_serve_lines` checks `collect` only after a line arrives, and a far side with an
  empty outbox writes NOTHING after its greeting — so once stdin was held open the thread blocked
  in `read_line` for ever and leaked a thread, an ssh session and a remote `serve` per host. The
  poll thread owns the child and kills it when collecting stops. The unit test for this feeds a
  `Cursor` that always has a line ready, so it proves the guard exists and NOT the silent case;
  the silent case is proven on real machines, below.
- **PROVEN ON TWO REAL MACHINES, with the actual code path.** A far `serve` stayed up 36 seconds
  while an invitation was open, where the first cut died in under one; a reply written on the far
  host after the dashboard was already running reached the local pane wearing its envelope; and
  removing the invitation ended the far process while the dashboard kept running. The far registry
  was substituted through a wrapper on `bin`, because `serve_argv` carries no `--registry` — the
  same substitution the outbox leg's proof used, and the only part not exercised as shipped.
- **A PUSHED FRAME IS BOUNDED PER LINE (`MAX_SERVE_LINE`),** not only by count. `read_line` is
  unbounded and the writer is on another machine: one enormous line, or a line with no newline at
  all, would grow the dashboard's heap. An over-long or truncated frame ends the channel, like any
  frame the client cannot read.
- **CLOSED BY THE NEXT ENTRY** — this shipped with nothing reading `reply-invites/`, so for a
  while no nonce was checked by anybody. The collector and that check landed as ONE change,
  because the collector is the first thing that types a reply into a human's pane.

### A collected reply is authenticated by its invitation, not by the file (2026-12-07)

- **Decision** — `src/bin/pmtui/collect.rs` decides, `src/bin/pmtui/app/replies.rs` delivers. A
  reply a far host offers is typed into a pane ONLY when this dashboard holds an OPEN `ReplyInvite`
  for its token, written when the message went out and carrying a 64-bit nonce. Anything else —
  uninvited, expired, from a host the invitation does not name, or already delivered — is ACKED
  WITHOUT DELIVERY, so the far side stops offering it.
- **Evidence** — an outbox is ordinary agent-writable state on a machine this dashboard does not
  own, so any agent there can plant a file naming any token with `echo` and never touch the CLI.
  Until this landed every parseable outbox file would have been typed into a human's session.
  `OutboxReply::from` is declared by the writer too, so the replier is named from the INVITATION's
  `peer` and the file's own `from` decides nothing.
- **THE ACK COMES AFTER THE PANE, NEVER BEFORE.** The far side re-offers until acked, so a refused
  delivery is simply offered again — while acking first would lose the reply outright. A refused
  gate is therefore not a failure: `send_decision` legitimately refuses for as long as a human is
  attached, a dialog is up or a draft is unsent, which is the common case rather than the rare one.
  A FAILED SEND is handled the same way for the same reason, though it is reported.
- **THE DELIVERED-SET IS KEYED ON `(host, token, at, body)`**, never the token alone. The far
  outbox names its file after the token, so a peer replying twice under one token OVERWRITES the
  first — a token-keyed set would read the second as already-delivered and lose human-written
  prose. That is the same defect the far side's own cache had, one layer up. It lives on the
  DASHBOARD by construction: an ack only goes out once the text is in a pane, and only this process
  knows that.
- **NO ssh ON THE RENDER PATH.** The poll thread collects (`message --outbox --json`) and sends the
  acks the dashboard queues; `refresh` only plans and types. Both extra legs are switched off
  entirely while no invitation is open, which the dashboard answers from local files for free — a
  fleet with no cross-host conversation in flight pays nothing for this existing.
- **Rejected: pruning invitations before planning.** It deleted an expired invitation before `plan`
  could see it, so its reply was never recognised and never acked, and sat on the far host until
  that outbox's own 16-entry cap aged it out. The prune runs AFTER the pass.
- **THE HOST KEY IS THE ssh TARGET ON BOTH SIDES, and getting this wrong DESTROYED a reply.**
  `message --to <peer>@<host>` resolves a host by label OR by ssh target, deliberately — an
  envelope carries the ssh target because the sender cannot know what the recipient calls a
  machine. The invitation recorded WHAT THE AGENT TYPED, and the collector compared it against
  `RemoteHost::display()`, so a message addressed by ssh target against a host with a label was
  answered, collected, read as "came from the wrong host", ACKED (which deletes the far file) and
  reported as delivered to both agents. The ssh target is also the only UNIQUE one: two configured
  entries may share a label, which would let host B answer an invitation issued to host A — the
  `(host, id)` collision again, one layer out. Found by review; two tests pin the direction.
- **A REPLY THE PANE GATE CANNOT EVER TAKE IS DROPPED, not retried for ever.** The retry
  discipline above assumes every refusal becomes satisfiable, which is true of an attached human
  and false of `send_precheck`'s length refusal. `OUTBOX_TEXT_MAX` was `SEND_MAX_BYTES`, so a reply
  of 8087..=8192 bytes was accepted by `--reply`, framed with its ~110-byte envelope, refused at
  2 Hz for an hour, and then acked away by the expiry arm: silent loss, both agents told
  "delivered". Fixed at the WRITE side — the cap is now the gate minus `ENVELOPE_RESERVE`, so the
  far agent is refused where it can still split the reply — and the collector drops anything over
  that cap, since only a planted file or a skewed build can produce one. A compile-time assertion
  holds the arithmetic across the two crates.
- **MOST DROPS ARE SILENT; the over-long one is not.** Every re-offer of a delivered reply is a
  drop, and a far agent replanting one file per poll would otherwise hold this machine's status bar
  at 2 Hz. The over-long arm is the only drop that loses prose a human wrote, so it is worth the
  same exposure.
- **THE COLLECTOR BOUNDS THE COUNT, not just the file.** `OUTBOX_MAX_ENTRIES` is enforced in
  `write_outbox_reply`, which a planted file never goes through, so N files became N megabytes
  parsed per poll AND N sequential blocking ssh acks on the poll thread — a far agent could stall
  its own host's rows for minutes with `echo`. `OUTBOX_ANSWER_MAX`, `OUTBOX_COLLECT_MAX` (64) and
  `ACKS_PER_POLL` (16) bound all three; the leftover acks are re-queued by the next pass.
- **A RESTART RE-TYPES, it does not lose.** `delivered_replies` dies with the process, so a restart
  inside the ack's two-second window delivers one reply twice. Deliberate: the durable record is
  the far outbox, so the only two options are a duplicate turn and a lost one, and re-reading a
  peer's answer costs a turn while losing it costs the conversation.
- **PROVEN ON TWO REAL MACHINES (2026-12-08)** — send, reply, collect and ack, over the real ssh
  with the real CLIs: the far `--reply` returned 0, `--outbox` over ssh returned the reply intact,
  `--ack` reported `dropped` and the next `--outbox` returned `[]`. The invitation recorded the ssh
  TARGET, which is what makes the collector match it, and the reply's own `from` (`helper`)
  DIFFERED from the invitation's `peer` (`agent-manager`) — a live case of the rule that the file's
  self-declared sender decides nothing. NOT proven there: `plan` and the typing into a pane, because
  a dashboard-driven run needs a far session in the DEFAULT registry (`outbox_argv` carries no
  `--registry`) and that means a row in a human's live fleet.
- **Consequence** — `reply-invites/` is now read as well as written, and bounded. The remaining
  limit is the one this cannot close: a reply arrives only while a dashboard is running, which is
  the NAT rather than the design.

### An acceptance test that cannot run here says so, and names what is missing (2026-12-07)

- **Decision** — a tmux acceptance test whose PREMISE the platform cannot satisfy skips with the
  reason, through a probe in `tests/integration/probe.rs`. It does not fail, and it does not
  quietly weaken its own premise to go green. `codex_identity_available`, `linux_proc_available`
  and `deep_paths_available` are the three; the last PROBES the filesystem rather than testing the
  OS name, because the question is whether a path of a few kilobytes can be created.
- **Evidence** — the ignored suite read 57 passed / 13 failed on macOS, identically on `main`, and
  not one failure was a product defect. Nine were reported as a codex cluster and investigated as
  "the submit proof may be broken"; the cause was `fs::copy("/bin/sh", ".../codex")`, which macOS
  SIGKILLs because the copy still identifies as `com.apple.sh` outside a protected path. AGENTS.md
  calls this suite mandatory, and a suite that is structurally 13 red cannot report a regression.
- **THE COPY WAS NOT INCIDENTAL.** `send_keys` chooses its codex arm from `pane_current_command`,
  the pane's real process name, so the stub must BE a binary called `codex`. A shebang script runs
  and reports `sh`; a symlink runs and reports `bash`. Both make the tests fail DIFFERENTLY rather
  than pass, which is why the first fix moved six failures to four rather than to none. The stub is
  one line of C compiled to that name. (Both report `bash` on macOS, where `/bin/sh` IS bash —
  measured under tmux; the earlier wording said `sh` for the script case.)
- **AND IT MUST PUT THE TTY IN RAW MODE,** like the TUI it stands in for. A canonical-mode tty
  delivers a line only under `MAX_CANON` — 1024 bytes on macOS — and the paste-buffer fixtures send
  1000–2400 bytes precisely because the payload is too big to send as keys. Measured in a pane: 900
  bytes read back as 900, 1200 bytes never read at all.
- **Rejected: making the TWO codex-identity tests pass on macOS.** Codex identity is read from
  `/proc/<pid>/fd` and the product says so in source. A macOS implementation is a FEATURE, not a
  test fix, and writing one to turn a test green would be the tail wagging the dog.
- **THE THIRD ONE WAS NOT A `/proc` CASE AT ALL,** and the first draft of this entry said it was.
  `nonblocking_checkpoint` launches a plain `sh` stub, calls `codex_session_id` nowhere, and needs
  `/proc` only inside its own FIXTURE, to read a process start time for a `pid:<pid>@start:<…>`
  handle. The product asks that field for nothing but a nonzero integer
  (`validate_activity_handle`), and macOS can supply the real value through
  `ps -o lstart=` plus `date -j -f`. So the stub is portable now and the test RUNS here; the one
  thing it cannot do without is a `timeout` that reports 124, which stock macOS lacks and the
  probe therefore asks for by RUNNING it rather than looking for the name.
- **Rejected: shrinking the launch-budget test's working directory** to fit a 1024-byte `PATH_MAX`.
  The test measures the tmux command budget from a production-shaped deep path; a shallow one keeps
  the name and loses the meaning.
- **One of the three was mis-attributed by me**, and the lesson is worth keeping: a test named
  `..._for_claude_and_codex` failed in its CLAUDE arm, on a `/proc`-derived activity handle, and I
  filed it under the codex cluster because of its name. Read the arm, not the title.
- **Consequence** — 73 of 73 pass or skip. The three `/proc` tests and the depth test run on CI,
  which is Linux, and announce themselves on a laptop. `settings_update` needed no skip at all: it
  was correct and merely truncated, because the status line shares a row with the keybar and
  macOS's temp prefix is 48 characters where Linux's is 5.

---

## Remote fleet

### The keepalive is the master's, so it goes where the master options go (2026-12-09)

- **Decision** — `multiplex()` carries `ServerAliveInterval`/`ServerAliveCountMax` beside
  `ControlMaster`/`ControlPath`/`ControlPersist`, so EVERY form has them, including the two `-t`
  forms (`attach_argv`, `update_argv`) that bypass `batch()`. `serve_argv` loses the splice that
  used to add them for itself alone, and the `saturating_sub(3)` index arithmetic goes with it.
- **Evidence, and it is the whole point** — `ServerAliveInterval` is implemented in the ssh
  CLIENT'S TRANSPORT LOOP, and a multiplexed SLAVE has no transport: it proxies file descriptors
  over the control socket. So the option does nothing on a slave and everything on the master.
  Before this, only `serve_argv` carried it — and the poll LISTS before it tends the channel, so
  `serve` is essentially never the connection that becomes the master. The keepalive was dead
  configuration. (Reasoned from OpenSSH's structure and `ssh_config(5)` on this machine, not
  measured against a live sshd: standing one up is a listening socket, which a review does not get
  to open.)
- **Rejected** — putting it on `batch()`, which was the first cut of this change. `batch` covers
  nine forms; `attach_argv` and `update_argv` carry `multiplex` WITHOUT it, so either one can
  become the master with no keepalive, and `ControlPersist` counts time with no client connections
  — a 2s poll renews it indefinitely. One keepalive-less master would then govern every one-shot
  slave for the life of the dashboard: verbatim the failure this change exists to stop, through the
  shared master rather than through a thread. "Neither is on a poll thread" was the wrong
  criterion; the right one is "can this form create the master". Found by review.
- **AND THE TRADE-OFF THE FIRST CUT WORRIED ABOUT WAS ILLUSORY.** Withholding the option from the
  human's attach was meant to avoid dropping their session on a network blip — but in the normal
  case that attach is a SLAVE on the poll's master and already dies when that master's keepalive
  fires. The cost is paid either way; withholding it bought only the hole.
- **It does NOT bound a far command that is alive and silent**: sshd answers the probes. Only a
  real deadline closes that, and it needs its own answer — see `docs/review-backlog.md`.
- **Consequence** — a wedged slave is freed when the master's keepalive fires: the master exits,
  the control socket closes, and the slave's read returns. That is precisely the bound
  `run_bounded` cannot provide, since it bounds SIZE and not TIME. The cost of a genuine 90s
  outage is one cold 1.86s handshake afterwards, against an unbounded hang before.
  `every_ssh_form_shares_one_connection` asserts the keepalive in the SAME loop as the multiplexing
  options, over all eleven forms, so the two lists cannot drift — a separate list is what let the
  first cut exclude two forms.

---

### A boot-window test drives the probe cache instead of racing it (2026-12-09)

- **Decision** — `armed_drain_keeps_waiting_through_a_slow_daemon_boot` forces each fresh sample
  with `expire_daemon_cache` and asserts every streak below `DAEMON_DOWN_DISARM_SAMPLES` keeps the
  arm, instead of looping 20 drains and asserting the streak is 1.
- **Evidence** — `DAEMON_PROBE_TTL` is 3s and each drain is a registry load, a config read, a
  ledger read and a tmux probe. On a loaded machine 20 of them outrun 3 seconds, a second sample
  lands, and the test fails — and at 4 samples it would have disarmed, so the whole test depended
  on the timing, not just one assertion. Observed under the full suite. The test's own comment said
  the behaviour it guards exists so an honest give-up does not "become its own false alarm on a
  loaded machine"; the test was that false alarm.
- **Consequence** — it now covers MORE than the loop did: every streak below the bound rather than
  only the first. Red on revert for an edit to the COMPARISON.
- **AND IT GUARDS ITS OWN VACUITY**, because the first cut did not. `2..DAEMON_DOWN_DISARM_SAMPLES`
  is an EMPTY range for any bound of 2 or less, so lowering the CONSTANT skipped the entire body
  and left one assertion standing. Review measured it: with the bound halved the whole 1507-test
  bin suite was green, so nothing in the repo caught it — every sibling test derives its
  expectations from the constant too. A `ran` counter makes that a failure, and
  `the_disarm_window_is_the_nine_seconds_its_doc_promises` pins the tuned number against the
  duration its doc names, which is the only thing that was holding it.

---

### A pane capture keeps the listing's bound — measured, after a change that was reverted (2026-12-09)

- **Decision** — `capture` keeps reading up to `SSH_ANSWER_MAX` (4 MiB). A derived
  `CAPTURE_ANSWER_MAX` of 8.8 MiB was written, reviewed, and REVERTED.
- **Evidence that the premise was wrong** — the row behind the change said a legitimate wide pane
  could exceed 4 MiB, and my own measurement seemed to confirm it at ~45 bytes a cell. Review
  measured REAL panes: htop 1.08, nvim with syntax 0.82, pmtui itself 1.55, `git log -p` 0.28,
  `ls --color` 0.31 bytes per cell. A realistic 1024-column, 50-row pane is about 397 KB — **9.5%
  of the bound it was supposed to exceed**. Full-screen TUIs use the alternate screen, so
  `history_size` is 0 and only `pane_height` lines come back at all. "466 columns reaches the
  bound, which is a wide monitor rather than an attack" was false for any realistic content.
- **AND MY OWN NUMBER WAS MISATTRIBUTED.** 45 bytes a cell came from a fill that also flipped
  bold/italic/underline/reverse/strikethrough every cell. Plain fg+bg truecolor — what the comment
  claimed — is 36.46, reproducible to ±0.05 from 100 to 1024 columns. Nor was 45 a worst case:
  adding underline COLOUR (`58;2`) plus dim/blink/invisible/overline reaches 68.12, so the 8.8 MiB
  bound would still have refused a 541-column pane. The change moved a threshold and did not remove
  the failure class, which is not what its entry claimed.
- **Rejected, therefore** — raising the bound at all. The one content that genuinely costs ~36
  bytes a cell is per-cell-truecolor IMAGE output (chafa-style half-block rendering). That is a real
  case but a narrow one, and raising the bound is the wrong price for it: the `previews` map has NO
  EVICTION, so every capture is held for process life (ten visited remote rows would have gone from
  ~42 MB resident to ~92 MB), and `pane_window` runs `styled_lines` over the WHOLE capture every
  frame on the UI thread — measured at 26.5 ms and ~10 MB of spans for a 9.3 MB capture, against
  31 µs for a realistic one. Doubling the bound doubles a cost that is already ~10x the buffer.
- **And the derivation was arithmetically wrong** — `capture_argv` passes `-S -{lines}` with no
  `-E`, so tmux returns `PREVIEW_LINES + pane_height` lines, not `PREVIEW_LINES`. A 1024x50 pane at
  plain truecolor measured 9,324,250 bytes and would have been refused by the 9,216,000 bound, so
  `CAPTURE_MAX_COLS = 1024` did not deliver 1024 columns — and the compile-time asserts could not
  catch it, because they encoded the same missing term.
- **Consequence** — the honest open items are NOT the bound. They are that `Capture::Unreachable`
  is indistinguishable on screen from a host that is down (the second clause of the original row,
  never addressed), that the preview map never evicts, and that the render path re-parses the whole
  capture per frame. `docs/review-backlog.md` carries all three.

---

### The bound on another machine's answer is on the READ (2026-12-08)

- **Decision** — every one-shot ssh command in `src/remote/fleet.rs` goes through
  `run_bounded`, which spawns the child and reads at most N bytes of its stdout instead of
  calling `Command::output()`. Over the bound is `Err`, which each caller maps onto the "could
  not be asked" it already had: the listing keeps the host's rows, the pane set answers `None`,
  the capture answers `Unreachable`, the outbox collects nothing. The child is KILLED, not
  waited on.
- **Evidence** — `output()` reads until EOF, so the size of the answer was the far side's to
  choose. The per-answer length tests that followed it — `out.stdout.len() >
  OUTBOX_ANSWER_MAX`, whose own doc claimed "a planted directory cannot be read into memory in
  full" — ran once the whole document was already on this heap, so they bounded the serde parse
  and nothing else. Five commands took that shape: the listing, the pane set, the capture, the
  ack and the outbox. The outbox is the one with a named attacker (a planted file never goes
  through `write_outbox_reply`, so `OUTBOX_MAX_ENTRIES` does not apply to it), but all five read
  bytes another machine chose.
  `an_oversized_outbox_answer_is_not_read_to_the_end` is the measurement: the stub writes past
  the bound and then blocks for ever, and the old code waited **30.3s** for an EOF that was not
  coming — a poll thread wedged for as long as the far side cares to hold the pipe. The test
  asserts the elapsed time so that is a FAILURE rather than a hang.
- **Rejected** — bounding only the outbox, which is the row the review raised. The other four
  are the same defect with a less obvious attacker, and leaving them would put "a guard exists
  here" next to four sites where it does not. Review then found three MORE outside `fleet.rs`
  (`app/remote_ops.rs`), and the worst-placed instance of the defect was among them: `--audit` is
  fetched ON THE KEYPRESS, so an unbounded read there lets the far side choose how much of the UI
  THREAD's heap to take — the dashboard stops, not one host's rows. They share the bound through
  `run_delegated`.
- **IT BOUNDS SIZE, NOT TIME, and this entry said otherwise.** `read_to_end` over a `Take` returns
  at EOF *or* at the limit, so a far side that writes UNDER the bound and holds the pipe open
  wedges the caller exactly as `output()` did — measured at 8.25s on a stub that prints one line
  and sleeps. The 30.3s measurement below is of an OVER-bound answer, which is the only case this
  closes. The wedge is older than this change and is NOT fixed here; `batch()` carries
  `ConnectTimeout` but no `ServerAliveInterval` (only `serve_argv` has one), so a half-open channel
  is not torn down either. See `docs/review-backlog.md`.
- **Rejected** — a deadline, for now. A watchdog that kills by pid cannot distinguish a reaped
  child from a reused pid, which is the one thing the worker protocol forbids outright, and a
  non-blocking read loop is a design with its own question (what does a timeout MEAN to
  `pane_gone`?). It deserves its own entry and its own evidence.
- **Consequence** — the OUTBOX bound is a denial surface, which this entry has to say: a planted
  set of files totalling more than `OUTBOX_ANSWER_MAX` (~704 KiB) blocks every legitimate reply
  from that host for as long as it sits there, silently, because the `Err` is discarded and no ack
  is ever queued to clear it. That is unchanged from the old post-`output()` length test, and it is
  the price of refusing rather than truncating.
- **Rejected** — truncating to the bound instead of refusing. Every caller reads a SHORT answer
  as a fact: a pane set missing a name says that session's pane is gone, which blanks a live
  preview, and that is the failure this module has already shipped twice.
- **Consequence** — `run_bounded` sets `stdin` to null, which `output()` did implicitly and
  `spawn()` does not — an ssh that inherited the dashboard's stdin would read the human's
  keystrokes. One bound, `SSH_ANSWER_MAX` (4 MiB), covers the commands whose honest size is "a
  screen or a listing"; the outbox keeps `OUTBOX_ANSWER_MAX`, derived from what a legitimate
  outbox can hold.
- **ONLY THE LISTING CAPTURES STDERR**, and that is a correctness choice rather than a saving.
  A captured pipe needs a reader thread, and that thread can only end at EOF — which is not ours
  to guarantee: `kill` reaches the DIRECT child only, so a backgrounded descendant holds the write
  end and a `join` waits for as long as it lives. Review measured 20.2s. Everything except the
  listing now runs with `Stdio::null()`, so there is no pipe, no thread and nothing to join; the
  listing's reader hands its bytes over a channel read with a 500ms bound.
- **AND THAT READER KEEPS THE TAIL, NOT THE HEAD** (`spawn_stderr_tail`). `short_error` shows the
  LAST non-empty line, because ssh's first lines are a banner rather than the reason — so a
  `take(STDERR_MAX)` kept exactly the wrong end, and past the bound the host row showed a partial
  line from the middle of the stream with ssh's real reason discarded. Review measured a row
  reading `noisy-banner-lin`. It is the same end-keeping rule the audit reader follows
  (`keep_newest`, never `truncate`). It also reads to EOF rather than stopping at the bound,
  because stopping closed the pipe and SIGPIPE'd a chatty-but-working far side mid-answer, losing
  the document it was printing.

---

### A remote host's rows are read-only except attach and a delegated send

- **Decision** — `src/remote/`: `host.rs` owns every command line and the quoting, `fleet.rs`
  polls, `view.rs` turns a listing into a row. Pause, restart, remove, rename, the dial, the
  cadence, `f` and `v` all REFUSE on a remote row and name the host. The gate is
  `ProjectView::host` (`src/view/mod.rs:100`), read in the ACTION and never in the key handler,
  because every verb is reachable by key, pointer and keybar chip.
- **Evidence** — the far pmd is the sole writer of its own `state.json`, so reaching across ssh
  to write `control.json` would put two processes on a one-writer file. It is cheap because
  `session_name(id, root)` is pure and `message --list --json` already reports both, so no
  remote file is read and no remote command is added — verified against a real host where the
  computed `pm-prototypes-4ec0c3a9` answered `has-session`.
- **Rejected** — an ssh-prefixed `TmuxDriver`: its thirty-odd methods each append their own
  `Command::arg`s and ssh re-splits words on the far side, so a prefix corrupts any argument
  containing a space — and `send-keys -l -- <agent prose>` makes that remote code execution, not
  a quoting bug. Also rejected: ssh on the render path (one handshake outlasts a frame);
  dropping a host's rows when it is unreachable (that reads as sessions that ended); and a
  cadence fallback, which printed THIS machine's default as that host's heartbeat. `hosts` in
  `pmtui.json` stays hand-edited, because a `SettingKind` is one value plus one `Gesture` and an
  ssh target belongs in `~/.ssh/config` with its port, user and `ControlPersist`.
- **Consequence** — one poll thread per host; a frame reads the last answer; an unreachable host
  KEEPS its last rows. A remote row draws no cadence (`cadence_s` is always `None`). Enter
  attaches via a real `ssh -t`. `docs/SPEC.md` §2 "Scope" previously excluded "a remote control
  plane"; shipping this moves that line, and this entry is the reason it moved.

### A remote row's prompt is local and only the WRITE is delegated (2026-12-05)

Supersedes the "read-only except attach" entry above for `s` and `c`.

- **Decision** — `App::begin_send` and `App::begin_cadence_edit` open their field for a remote
  row WITHOUT reading the local registry: the send target is built from the view plus the root
  the listing carries, and the cadence field opens on `SessionSummary::cadence_s`. The submit
  halves were already delegated (`deliver_remote`, `delegate_if_remote(&["--cadence", …])`).
- **Evidence** — both openers resolve the row through `Registry::load(&self.registry_path)` and
  bail with `"<id> is gone from the list"` when it is absent, which a remote row always is. So
  the delegating submit branches were UNREACHABLE: `s` and `c` on a remote row answered "gone
  from the list" while the code that would have handled them sat below. Caught by writing one
  test per gate site (`src/bin/pmtui/tests/remote_gates.rs`), which is why the file drives every
  site rather than a sample.
- **Rejected** — gating the keys instead: every verb is reachable by key, pointer and keybar
  chip, so a key-level gate leaves two ways in. Also rejected: falling back to this machine's
  `DEFAULT_CADENCE_S` for the field's opening value — that printed OUR default as that host's
  heartbeat, the same defect the entry above rejected for the row's state line.
- **Consequence** — `SessionSummary` gained `cadence_s`, so a remote row DOES draw a cadence now
  (the line above's "always `None`" no longer holds). `UiMode::EditingCadence::root` is unused on
  the remote path; the submit delegates before reading it.

### A listing is identified by both its keys, not by deserializing (2026-12-05)

- **Decision** — `remote::fleet::parse_document`'s `Listing` requires BOTH `registry` and
  `sessions`. Neither carries `serde(default)`. `message --list --json` always prints both
  (`render_list_json`), and its failure document prints neither.
- **Evidence** — with either defaulted, ANY json object deserialized as
  `Listing { registry: None, sessions: [] }`, so the poll took the `Ok` arm and CLEARED that host's
  rows — the exact outcome the module exists to prevent ("an unreachable host KEEPS its last
  rows"). Measured in CI: a stub `ssh` that answered every invocation with a `pmtui session`
  result document had the poll thread wipe a seeded snapshot, failing three dashboard tests that
  pass locally because the race goes the other way. A host answering `--list` with a failure
  document, a usage document, or an ssh banner that happens to be json would have done the same in
  production.
- **Rejected** — identifying the listing by its exit code: a zero exit with junk is already
  handled separately (`"unreadable listing"`), and ssh's exit code is the remote command's, which
  an old pmtui sets to 2 for a usage error it still prints json for. Also rejected: fixing only
  the test's stub — the stub found a production defect, so the stub now answers both forms and the
  parser is strict.
- **Consequence** — `parse_document` returns `Some` only for a real listing, so a host that
  answers anything else is an ERROR with its rows intact. `src/remote/tests/fleet.rs`'s
  `junk_is_not_an_empty_fleet` now holds five non-listings, including the two documents this
  product itself prints.

### A remote send is gated by the far host, never by the local pane (2026-12-05)

- **Decision** — `App::plan_send` returns `SendPlan::Send` immediately for a target whose row
  carries a `host`, skipping the local probe and the chat-lock check. `App::deliver` returns
  `Result<Option<String>>` so the HOST'S words become the status line; `receipt` is the local
  gate's wording and a remote send never passed through it.
- **Evidence** — `send::probe` asks THIS machine's driver, which reports a pane on another machine
  dead, so every remote submit answered "no agent running — press Enter to open one" and the
  `deliver_remote` branch below was unreachable. The chat lock is worse than useless there: it
  reads `ProjectPaths::for_session(&t.root, &t.id)` under a root that is not this machine's.
- **Rejected** — probing the far pane from here: that is ssh on a keypress path, and the far
  `pmtui session --message` already runs the SAME `send_decision` under the far `input.lock`, so a
  local probe could only disagree with the authority. Nothing is weakened: an attached human or a
  pmd nudge over there still refuses, with exit 3 carried back.
- **Consequence** — a refused remote send surfaces as an error, never as a success. A new local
  gate added to `plan_send` must sit BELOW the remote arm or it will refuse every remote send.

### A remote attach hands the window size back first (2026-12-05)

- **Decision** — `RemoteHost::attach_argv` runs `tmux set-option -t <session> window-size latest`
  before `attach-session`, as one ssh invocation with an unquoted `;` between two
  individually-quoted commands.
- **Evidence** — that host's own pmtui fits the agent's window to its preview with
  `resize-window`, which flips tmux to `window-size manual` and LEAVES it there. Measured on the
  real devbox: the window was 100x150 with `window-size=manual` while the attaching client was
  160x45, so the composer sat about a hundred rows below the screen and the human could neither
  see nor control what they typed. After the fix, 150x41 and `window-size=latest`, composer
  visible. This is the invariant `AGENTS.md` already stated for every LOCAL attach path; the
  remote one was written without it.
- **Rejected** — resizing from the dashboard before queueing the attach: the size wanted is the
  size of the terminal the human is about to be in, which only the far tmux learns when the client
  arrives. `window-size latest` is tmux answering that for itself.
- **Consequence** — a new remote command that attaches must carry the same prefix. The `;` and the
  `|| true` are the only unquoted shell in that script, and a test pins that.

### A delegated pause writes both switches and ends the agent (2026-12-06)

- **Decision** — `session_ops::pause` does all three writes (registry `enabled`, the session's
  `config.autonomy`, the pane) and is the ONE implementation, called by the dashboard's `p` and by
  `pmtui session --pause`. It is idempotent, and reports the two best-effort halves beside the
  registry outcome rather than failing on them.
- **Evidence** — `--pause` called `set_enabled`, which is the registry half alone (its own doc says
  so). `docs/decisions.md`'s "`p` writes both switches" already states "Neither switch alone is
  enough" — so a delegated pause left the far agent running with autopilot still armed, and
  `session_ops::describe` gave it the SAME word the local three-part pause uses, which made the two
  indistinguishable to a human. Found by an independent reviewer agent.
- **Rejected** — leaving the CLI registry-only and renaming its outcome: the dashboard delegates
  `p` to it, so the key would mean two different things depending on which machine the row is on.
  Also rejected: keeping two implementations — that is precisely the drift `session_ops` exists to
  prevent, and the wording had already drifted.
- **Consequence** — `--pause` now needs the row's root and a driver, so it sits with the
  root-bearing verbs; a row with no root answers "is gone from the list" rather than half-pausing.

### The value guard tests this surface's flags, not a leading dash (2026-12-06)

- **Decision** — `session_cli::KNOWN_FLAGS` lists every argument the surface accepts, and a value
  is refused only when it IS one of them.
- **Evidence** — the guard existed because `--rename --json` once stored the literal name
  `"--json"`, and it tested `v.starts_with("--")`. But `--message`, `--rename` and `--answer`
  carry human prose delegated from the dashboard: typing `--force a rebuild` into the composer on
  a remote row answered `usage_error` with `--message needs the message text`, while the identical
  text on a LOCAL row was delivered. Reproduced against a scratch registry before and after.
- **Rejected** — a `--` terminator: it needs parse support on both sides and a human would still
  have to know about it. The flag list is the thing the guard was actually about.
- **Consequence** — a new argument must be added to `KNOWN_FLAGS` in the commit that parses it, or
  the guard stops protecting it. A test asserts every listed flag is still refused as a value.

### A send is routed by its target's host, never by its id (2026-12-05)

- **Decision** — `send::SendTarget` carries `host: Option<String>`, resolved once when the field
  opens, and `plan_send`/`deliver_remote` read it. `App::remote_host_of` is gone. The stop check
  in `plan_send` and the answer overlay in `prompts.rs` key on `(host, id)` from ONE view.
- **Evidence** — an id is not unique across a fleet: the same project checked out on two machines
  gives two rows the same id, which `tests/remote_gates.rs` already knew for the SELECTION ("two
  machines can hold the same session id"). `remote_host_of(&t.id)` matched on id alone, and
  `plan_send` returned `SendPlan::Send` the moment it answered `Some` — so pressing `s` on the
  LOCAL row skipped `send_decision`, the pane probe, the attached-human gate, the unsent-draft
  gate and the chat lock, and the delivery then picked whichever row the list held first. Found by
  an independent reviewer agent reading this diff; the local gates are exactly what AGENTS.md's
  "Pane input" section exists to protect.
- **Rejected** — keying the lookup on `(host, id)` but leaving it a lookup: the target already
  resolves everything else ONCE at open precisely so a selection change cannot re-target the send,
  and a lookup at delivery reintroduces that. Also rejected: treating a host-bearing target with
  no matching row as local — the far host is the authority on whether that session exists, and
  falling back to a local pane of the same name is the defect.
- **Consequence** — a target naming a host is delegated even when no row matches its id; the far
  host answers "no such session". Any new field on `SendTarget` must be decided at open, not
  derived at delivery.

### Every ssh form shares one connection (2026-12-05)

- **Decision** — `host::multiplex` adds `ControlMaster=auto`, `ControlPath=<dir>/%C` and
  `ControlPersist=300` to every ssh invocation, including the attach. `RemoteFleet` creates the
  directory. `POLL_INTERVAL` 5s → 2s and `PREVIEW_TTL` 4s → 700ms followed.
- **Evidence** — measured against a real dev desktop: `ssh … true` took **1.86s** cold and
  **0.10s** over a held-open master, three runs each. Every poll, every preview fetch and every
  delegated keypress paid the cold number, which is what a human reported as lag — and it also
  forced the TTLs up, so a remote transcript was 4s stale where a local one is 400ms.
- **Rejected** — forwarding the far tmux socket with `ssh -L` and running a local `tmux -S`
  client: tmux's protocol passes FILE DESCRIPTORS over that socket (`SCM_RIGHTS`, the client hands
  the server its tty), and ssh forwards a byte stream and drops ancillary data, so the client
  cannot hand over a terminal. It would also couple the two tmux versions. Also rejected FOR NOW:
  one long-lived `pmtui` on the far side over a single ssh pipe — the right end state, and it
  could push instead of being polled, but it is a wire protocol with versioning, lifecycle and
  reconnection to own, and multiplexing already buys 18x.
- **Consequence** — the first call per host still pays a handshake. `%C` is ssh's own hash, so one
  socket per (user, host, port) and no socket named after text a human typed. A UNIX socket
  address is ~104 bytes, and ssh FAILS the connection on a longer path, so `control_path` refuses
  over 90 and `multiplex` then returns nothing at all: slower beats broken.

### A pane this dashboard cannot resize is wrapped (2026-12-05)

- **Decision** — `reflow_line_cols` wraps a remote pane's rows to `preview_text_cols` instead of
  truncating them, chosen by `v.host.is_some()`. Wrapping happens inside `pane_window`, BEFORE the
  tail/scroll window.
- **Evidence** — the far session's window was **184 columns** (that dashboard fits it to its own
  preview) against a 95-column preview here, so `clamp_line_cols` cut every row and took Claude's
  box-drawing with it — reported as "weird character". A local pane does not have this problem
  because `fit_agent_pane` resizes it to the budget first.
- **Rejected** — resizing the far window: it belongs to that machine's dashboard, which re-fits it
  on every frame its own preview draws that row, so the two would flap. Also rejected: truncating
  on grapheme boundaries only — it stops the halved characters but still loses the right-hand side
  of every row, which is most of a 184-column transcript.
- **Consequence** — a remote transcript costs more vertical room (a 184-column rule becomes two
  rows). `want` counts SCREEN rows, so wrapping must precede the window or the tail overflows its
  region.

### A frame after a foreground child repaints twice (2026-12-05)

- **Decision** — `restore_tui` writes `RESET_INHERITED_MODES` (both character sets back to ASCII,
  the scroll region back to full, the cursor shown) before its clear, and
  `with_terminal_handoff` arms `session::took_the_terminal`, which the run loop consumes to clear
  once more before the NEXT draw.
- **Evidence** — reproduced after Ctrl+Q from a remote attach: the dashboard came back dropping
  characters at intervals ("test" read as " est") and showing a row as `paused [S]` while the host
  reported `enabled=true, autopilot, needs you` — so stale cells, not state. `restore_tui`'s own
  clear is not enough because a child's last bytes can still be in the tty's queue and land on the
  fresh frame, and ratatui then writes only the cells it believes CHANGED.
- **Rejected** — clearing on every frame (a full repaint per frame, for one frame's problem), and
  a flag on `App` (a dozen sites hand the terminal over and any one could forget it; the terminal
  is process-global as the flag now is).
- **Consequence** — one extra full repaint per handoff. `RESET_INHERITED_MODES` is for modes pmtui
  never SETS, so its own `Enable*`/`Disable*` pairs cannot undo them; add to it rather than to
  `suspend_tui`'s symmetry.

### A listing carries each decision, not just that one exists (2026-12-05)

- **Decision** — `SessionSummary` carries `stops`, so `message --list --json` reports each open
  decision's question and options. `remote_view` passes them through, which gives a remote row the
  preview's Stops block and lets `s` open Answer. The answer is delegated to
  `pmtui session --answer <text> --stop <id>`, with `resolve_answer` run on the DASHBOARD side.
- **Evidence** — a remote row read `NEEDS YOU` and blocked the human with nothing to act on
  (user: *"the prototype display needs you and it block me, but our host doesn't display those
  information for me to select as well"*). `needs_you` is a boolean; the question lived only in
  the far ledger.
- **Rejected** — resolving the answer on the far side: only the dashboard knows whether the human
  meant the text they typed or the option they highlighted, and that precedence is already
  `resolve_answer`'s. Also rejected: a new published stop type — `state::Stop` is already the
  display projection, so the one thing it lacked (`needs_attach`) was added to it instead, as the
  single field there that no file writer sets.
- **Consequence** — `OpenStop::requires_attach` is now the ONE predicate for "only the pane can
  settle this", read by the dashboard, the projection and the listing. A pane dialog still refuses
  remotely, which is why that flag is on the wire at all.

### A takeover recheck retries before it forces (2026-12-05)

- **Decision** — `confirmed_dashboard_takeover`'s post-prompt recheck uses
  `wait_for_lock(.., FORCE_TRIES)` rather than a single `claim`.
- **Evidence** — the old pmtui can exit cleanly between the clean-handoff wait timing out and the
  force prompt being answered, and a single non-blocking attempt landing in that window reports a
  free lock as held — then SIGTERMs a process that is already gone. Reproduced as a flake in this
  file's own `startup_handoff_rechecks_a_naturally_released_lock_before_force`: three failures in
  about six full-suite runs, each one reaching the `unreachable!` force callback. Ten consecutive
  green runs after the change.
- **Rejected** — making the test tolerant: it was reporting a real single-shot race, the same one
  `lease::acquire_with_retry` documents ("a contended attempt is not proof of a live owner").
- **Consequence** — the recheck's error context names the wait, not the claim, and a test asserts
  on that wording.

### A session's pane-touching verbs take an injected driver (2026-12-05)

- **Decision** — `session_cli::SessionDeps` carries `driver: &dyn Fn(&str) -> Box<dyn Driver>`,
  built from `--socket`. `real_driver` is the production one; `main.rs` passes it.
- **Evidence** — `--remove` and `--message` constructed `TmuxDriver::with_socket` inline, so the
  only way to reach either arm was a real tmux server. They were the two largest uncovered
  regions in the file (the gate measured it at 80% of regions), and the ignored integration
  suite cannot cover them because the per-file gate aggregates only the unit suites plus the
  `enter_routing` and takeover profiles.
- **Rejected** — covering them from `tests/integration/`: that would make the gate's number
  depend on which profiles `tests/coverage_test.sh` happens to aggregate. The seam is the same
  one `TmuxDriver::tmux` and `RemoteHost::ssh_bin` already are.
- **Consequence** — a new pane-touching verb must take the dep rather than build a driver.

---

### A remote attach declares UTF-8 rather than trusting the far locale

- **Decision** — `attach_argv` passes tmux's `-u`, before the subcommand.
- **The bug the human reported** — "when I enter the remote session, the icon or glyphs doesn't
  display correctly. It displays `__` instead."
- **Cause** — `ssh host -- cmd` runs a NON-LOGIN shell. A host that exports `LANG` from its login
  profile therefore hands tmux nothing: on the devbox, `locale charmap` is `ANSI_X3.4-1968` and
  `LANG`/`LC_ALL`/`LC_CTYPE` are all empty over `ssh … --`, while `zsh -l -c 'echo $LANG'` answers
  `C.UTF-8`. The client does send them (`ssh -G` shows `sendenv LANG`), but that sshd has no
  `AcceptEnv`, so `SendEnv` is a no-op. tmux decides UTF-8 ONCE at startup from `LC_ALL`/`LC_CTYPE`/
  `LANG` (or `$TMUX` being set), so `CLIENT_UTF8` stays unset and `tty_check_codeset` runs its
  underscore path: `new.data.size = gc->data.width; memset(new.data.data, '_', new.data.size)` —
  ONE UNDERSCORE PER COLUMN, so a width-2 glyph arrives as exactly `__`. Box drawing degrades to
  DEC ACS (`lqqqk`) instead, which is why the report named icons rather than everything.
- **Why only pmtui's attach** — a hand-typed `ssh devbox` then `tmux attach` gets a LOGIN shell and
  its `C.UTF-8`, so glyphs are fine. That asymmetry is what identified the non-login shell.
- **Evidence** — reproduced with no ssh at all, two tmux clients on scratch sockets against one
  glyph pane, `TMUX` unset (load-bearing: with `$TMUX` set tmux assumes UTF-8 and the repro
  passes with the fix reverted):

      no locale, no -u          no locale, with -u
      lqqqqqqqk                 ┌───────┐
      x _ _ _ _ x               │ ◐ ○ ● ✻ │
      __ auto  _ warn  _ ok     ⏵⏵ auto  ⚠ warn  ✓ ok

- **NOT `capture_argv`** — `capture-pane -p` writes grid bytes to stdout and never reaches
  `tty_check_codeset`, so the PREVIEW was always correct over the same ASCII-locale ssh. That is
  the one fact that separates this from a far-side encoding problem.
- **NOT the local attach** — `TmuxDriver::attach_command` inherits pmtui's own environment, which
  is UTF-8 or the ratatui dashboard would be unreadable before any attach. A second `-u` would be
  another place to keep true for no measured defect.
- **Rejected: forwarding the locale** (`SendEnv`, or prefixing `LANG=…` into the remote command).
  `SendEnv` is a no-op against an sshd with no `AcceptEnv`, and hard-coding a locale name guesses
  at what exists on the far host. `-u` needs nothing from the far side.
- **Residual risk** — `-u` forces UTF-8 output on a terminal whose locale denies it. The only
  terminal it reaches is the one already drawing `┌ ◐ ✻` for the dashboard, so a client it would
  hurt cannot have got this far.
- **Consequence** — the test asserts `'-u' 'attach-session'` as a PAIR. `-u` is a tmux global flag
  and tmux rejects it after the subcommand, and a bare `contains("-u")` also matches the
  `set-option` half of the script, so it would pass with the flag in a place that does not work.

### A stop id carries a uuid, because every other component can match across machines

- **Decision** — `marker.rs` mints `stop-{project_id}-{i}-{report_generation}-{now}-{uuid}`.
  `job_engine/stops.rs` already minted with one; this was the path that did not.
- **Why** — a stop id is how an answer reaches the question it answers, and `submit_answer`
  resolves the row from the SELECTION, which `refresh` can move while the answer field is open.
  An equal id is then the one thing that would let the wrong session accept the answer. Every
  component could match across two machines: `project_id` is the project's folder name, so the
  collision case — one project on a laptop and a devbox — makes it identical BY DEFINITION; `i` is
  0 for a first stop; `report_generation` is a per-session count that starts equal; and `{now}` is
  only seconds. Two namesakes blocking in the same second minted the same id.
- **THE MIGRATION WORRY WAS WRONG, and checking it is what made this a small change.** I reported
  that the format is persisted and would need a migration. It does not: a stop id is an OPAQUE
  STRING everywhere — `keys.rs`, `session_ops.rs`, `app/prompts.rs`, `job_engine/stops.rs` and
  `marker.rs` all compare it with `==`, and nothing in production splits, strips, parses or
  prefix-matches one. So old persisted ids keep matching themselves and new ones simply carry a
  longer tail. Had any reader derived meaning from the shape, this would have been a different
  change; that was worth establishing rather than assuming either way.
- **AND IT CANNOT BREAK IDEMPOTENCY**, which was the sharper risk: if the same report were
  disposed twice, today's id would be IDENTICAL within one second, and a uuid would mint a second
  id for one stop. It cannot be — `marker_already_disposed` dedups the exact atomic marker
  revision, and `report_generation` increments on every accepted report, so an id is minted once
  per (report, stop index).
- **Consequence** — five tests asserted the exact id. They now pin the stable PREFIX, or take the
  minted id from the ledger and assert everything else names THAT one, which is the stronger
  claim. `scenarios.rs` strips a trailing `-<uuid>` (shape-checked, 8-4-4-4-12 hex) from a
  recording so a scenario can still state its expectation exactly.
  `two_same_named_sessions_blocking_in_one_second_mint_different_stop_ids` drives the real
  disposer twice with the clock PINNED, so it fails when the uuid is removed rather than asserting
  a format string.
- **STILL OPEN** — `UiMode::Answering` carries no `(host, id)`, so the answer still follows the
  selection and this uuid is what makes that safe rather than a captured key. That is the
  "a prompt is local" family; see the `(host, id)` entry above.
### A peer is addressed by `id@host`, and the envelope must say where the sender IS

- **Decision** — `pmtui message --to <id>@<host>` delivers to a session on another machine,
  through the SAME `pmtui session --message` delegation and the same `shq` quoting the dashboard's
  `s` uses on a remote row. `host` is a label from the sender's own `pmtui.json`, resolved through
  `settings_path(registry)` — which `message_cli` can already derive, so this needs no dashboard.
  A bare `<id>` keeps meaning "in my own fleet", unchanged.
- **THE ENVELOPE WAS THE REAL BUG, and it is the `(host, id)` family again.** `message::envelope`
  prints `reply with: pmtui message --to {from}`, and `from` is a bare session id. Sent ACROSS
  machines that instruction is not merely useless — it is the collision: the recipient runs
  `--to pmtui`, which resolves in the RECIPIENT's registry, so if that machine happens to hold a
  session of the sender's name the reply goes to the WRONG SESSION, on the right machine, with no
  error. Exactly the shape that made `d` purge a local namesake. So a cross-host envelope names
  the sender as `id@host` or it must not print a reply command at all.
- **AND THE SENDER CANNOT KNOW ITS OWN LABEL ON THE RECIPIENT.** `hosts` is hand-edited per
  machine: this laptop calls the devbox `devbox`, and the devbox has no entry for the laptop at
  all. `RemoteHost::ssh` is the canonical identity and `display()` is only a local label, so the
  envelope carries the SSH TARGET and the address parser accepts either form. When the sender
  cannot name a route home, the envelope says so instead of printing a command that will fail.
- **THE REPLY LEG NEEDS REVERSE SSH, which is a fact about the network and not a design choice.**
  Two-way chat works between mutually reachable hosts. A laptop behind NAT can reach a devbox and
  not the other way about, so that pair is send-only however the code is written. NOT ASSUMED EITHER
  WAY HERE: this machine does listen on 22, and whether the devbox can route to it is the human's
  to answer.
- **Rejected for the reply leg: a mailbox the sender polls.** AGENTS is explicit — "a reply is just
  a send back — no mailbox, no polling, no blocking". A pull would also make a reply arrive only
  while a dashboard runs, and `message` deliberately works with none.
- **Consequence** — the hop ledger is keyed by the FULL address, so six sends to `bot@devbox` do
  not spend the budget for a local `bot`. One extra `--list` round trip per remote send learns the
  far registry path (~0.10s over the held ssh master), rather than assuming the far default, which
  AGENTS warns is wrong for a host on a non-default registry.

### An absent pane outranks the capture that was kept for a failed read (2026-12-07)

Answers "A remote capture and a remote listing both fail by keeping what they had (2026-12-04)",
which stands as written — this entry bounds WHEN the keeping applies.

- **Decision** — in `render_preview`'s remote arm the `gone` guard is tested BEFORE the kept text
  (`src/bin/pmtui/render/preview/mod.rs`). The far tmux listing its sessions without this one is an
  ANSWER; the keeping exists for a FAILED READ, which is a different thing.
- **Evidence** — reported against a real paused remote row. `blackbolt` on the devbox read
  `enabled: false` with `pm-blackbolt-3289e252` absent from `tmux -L pmd ls`, and the dashboard
  still drew its whole conversation under a `blackbolt · live` title. The arms ran
  `Some(text) => PreviewLog::Pane(text)` first, so `gone` was reachable only by a row that had
  NEVER captured — every one of the three existing `gone` tests passes with the bug present,
  because none of them seeds a capture first. Verified with a scratch registry and a private tmux
  socket against the same real host afterwards: the title is `blackbolt · open` with "no agent
  running there — press Enter to resume it", while the genuinely live `prototypes` row on the same
  poll still renders its transcript.
- **The scrutinee still runs.** `remote_pane_log` is what kicks the background fetch off, so the
  guard is an arm and NOT a short-circuit above the `match` — otherwise a row whose pane came back
  would stop re-fetching until the next poll's set contradicted `gone`. This is why the arm is
  `_ if gone` rather than a wrapping `if`.
- **AND `pane_gone` NOW ORDERS ITS TWO SOURCES BY AGE, NOT BY KIND** — which the arm order forced,
  and is the larger half of this entry. Review found the first cut shipped a worse bug than it
  fixed: `pane_gone` returned `!panes.contains(session)` from the poll's set whenever one existed,
  and promoting that to authority over a successful capture declares LIVE panes dead in two
  ordinary states. (1) The set is KEPT across a failed poll (`HostSnapshot::panes` says so in its
  own doc; `AGENTS.md` claimed the opposite until today and was simply wrong), and the far `pmtui`
  answering `--list` and the far `tmux` answering `capture-pane` are DIFFERENT PROGRAMS — a host
  mid-update fails the first while the second is perfect, so the set can be arbitrarily stale while
  the capture is current. (2) Even a FRESH set predates any pane started since it was taken, which
  is every resume, restart and fork, so for up to one `POLL_INTERVAL` (2s, against `PREVIEW_TTL`'s
  700ms) an enabled row read "no agent running there — its host has not started it" immediately
  after its host started it. Both are now decided by comparing the two answers' ages.
- **AND THAT NEEDED A SECOND CLOCK, which a second review caught before merge.** The first
  recency cut compared the capture's `at` against the snapshot's `fetched`, and those are not the
  same kind of thing: `at` is the `PREVIEW_TTL` RETRY clock, stamped on every attempt INCLUDING a
  failure, while `fetched` is a success stamp. Worse, `slot.gone = matches!(outcome, NoPane)` ran
  unconditionally, so one `Capture::Unreachable` ERASED an established refusal, kept the old text,
  and re-stamped the clock — and `pane_gone` read that as "present, as of now". An ordinary ssh
  outage (lid closed, VPN drop, a reaped `ControlPersist` master) therefore redrew a dead pane's
  transcript for as long as it lasted, which is THE REPORTED BUG, restored. So `PreviewSlot` now
  carries `answered_at`, stamped only by `Text`/`NoPane`; `Unreachable` changes no answer at all;
  and `pane_gone` reads `answered_at`, never `at`. The fold is split out as `apply_capture` so the
  discipline is testable without a real ssh — an outage is unreachable from a seeded slot, which
  is why the first cut's own test could not see it.
- **BOTH STAMPS ARE NOW TAKEN WHEN THE COMMAND IS SENT**, not when it returns. Review found case
  (2) only REDUCED otherwise: a round trip is ~0.1s warm but up to `CONNECT_TIMEOUT_S` (8s) cold,
  so a set taken BEFORE a pane existed could still land with a newer completion stamp than the
  capture that had already seen the agent. Dating each answer from the ask makes every "gone"
  claim the conservative one.
- **Evidence for that half** — read from the code and pinned by test, not from a live two-host
  run: `a_later_capture_overrides_a_pane_set_that_never_saw_the_session` FAILS against the
  set-first form, `an_unreachable_capture_moves_only_the_retry_clock` and
  `an_answer_is_dated_from_when_it_was_asked` both FAIL against the unconditional fold, and
  `a_capture_newer_than_the_pane_set_still_renders_the_running_agent` holds the frame. Each was
  checked by reverting its own production change. The old
  `a_polled_pane_set_answers_before_any_seeded_preview` named a precedence by KIND, so it is
  renamed to `a_later_pane_set_overrides_an_earlier_capture` rather than kept — the behaviour it
  described is the bug. `seed_panes_for_test` now stamps `fetched`, because a set with no stamp is
  an answer no reader counts; review confirmed by experiment that this changes no pre-existing
  assertion and kills no stale path (no test could produce a stale snapshot).
- **Rejected: reading the listing's `live` flag instead.** It is computed from `$TMUX` on the far
  side, which `batch()`'s ssh never has, so it arrives `false` for every row — the mistake the
  2026-12-04 entry already records.
- **Rejected: a freshness/staleness gate on the pane set alone** (ignore the set when
  `slot.error.is_some()` or it is stale). It fixes case 1 and NOT case 2, since there the set is
  fresh and successful and still predates the pane. Ordering by age covers both with one rule.
- **Consequence** — `gone` is now load-bearing for what the human SEES, not only for choosing an
  empty message. A pane set alone may never declare absence; the reader supplies the caution, as
  `App::refresh` does with `is_none_or`. Anything that makes the pane set authoritative again
  reintroduces both cases above. And note which guards actually protect this: of the four "silence
  is not death" guards, only the EXIT-CODE TEST feeds `pane_gone` — `refresh`'s `is_none_or`, its
  discard of a set matching no session, and `remote_view`'s `session_live` seed all feed
  `session_live`, which `pane_gone` never reads. An earlier draft of this entry and of `AGENTS.md`
  claimed all four, which would have let a later reader think the preview was covered by guards
  that do not touch it.
- **STILL OPEN** — `pane_gone` reads `slot.panes` raw, so it does NOT apply `refresh`'s discard of
  a set that names none of that host's sessions (the mistyped-socket and name-skew cases). The two
  readers of one field can therefore disagree. Unreachable in practice today because `panes_argv`
  and `capture_argv` share one socket, so a wrong socket fails the capture too — but the honest
  form is one accessor applying the discard, used by both.

### A far row's working comes from the far side's pane (2026-12-07)

- **Decision** — `message --list` builds its tmux driver from `$TMUX` OR, failing that,
  `DEFAULT_SOCKET`, and classifies each live session's own pane to fill `working`. Only `Busy` is
  evidence of work; an idle-looking pane stays `null`; a pane that is gone is `false`.
- **Evidence** — reported by a human: "when it was executing sth, i don't see green status".
  Measured on their own devbox session mid-turn — the wire said `state=fresh`, `live=false`,
  `working=null`, while the pane plainly showed `Bloviating... (28s)`. TWO independent reasons, and
  both had to go: the session has no `.project-state` directory AT ALL (pmd never drove it, so the
  engine hook's turn-end signal file does not exist and `working` can only ever be `null`), and the
  listing had NO DRIVER over ssh because it read `$TMUX`, which `batch()`'s ssh never sets. So
  neither source could answer, and `display::status_category`'s remote arm — correctly — refuses to
  draw the loud glyph on "not known".
- **IT COSTS NO EXTRA ssh.** The far host is where the pane is local, so the classification rides
  the ONE listing call the poll already makes. Fixing it on the near side would have meant a
  capture per row per poll over the wire, which is the thing `src/remote/` exists to avoid.
- **ONE CAPTURE WAS NOT ENOUGH, AND THAT SHIPPED BROKEN IN v0.3.7.** The human reported the glyph
  still wrong after the fix, and they were right: CLAUDE KEEPS ITS COMPOSER BOX ON SCREEN FOR THE
  WHOLE TURN, so `classify_pane_styled` reads a STREAMING claude pane as Idle. "Only Busy counts"
  is therefore correct for codex, which paints an explicit banner, and useless for claude — the
  engine the bug was reported against. What separates streaming from idle is MOVEMENT above the
  prompt row, so the listing takes TWO captures `ACTIVITY_RECHECK` apart and reports `true` when
  `idle_fingerprint` moved. That function hashes only above the last prompt row, so the composer
  and the footer's own clock and context counter cannot fake work. ONE SLEEP FOR THE WHOLE FLEET,
  not one per row. Verified on a real claude session: `true` while it worked, `null` when idle.
  A fixture that cleared and redrew gave a FALSE POSITIVE, and it was the FIXTURE — every frame
  entered scrollback, so the capture genuinely moved; a real TUI redraws in place.
- **ONLY `Busy` COUNTS FOR A SINGLE CAPTURE, and the asymmetry is the rule.** A single capture cannot confirm idle —
  claude leaves its bare prompt visible through a silent tool call, which is why the dashboard
  needs two byte-stable captures — so reading one quiet frame as `false` would be the mirror of the
  defect `status_category` already carries a warning about, where "not known" was read as running
  and stamped the loud glyph on a pane dead for an hour. `merge_activity`'s
  `IdleUnconfirmed => Some(true)` is therefore WRONG here and is not reused: it is sound only with
  the dashboard's stability gate behind it.
- **Rejected: adding `--socket` to `message --list`** — for a reason this entry first OVERSTATED,
  and review corrected on both counts. An un-upgraded far pmtui answers exit 2, which makes
  `fetch_document` return `Err`; the poll then sets `slot.error` and LEAVES `slot.sessions` in
  place, so that host's rows FREEZE and go `stale` rather than vanishing — they only empty on a
  cold start that never listed successfully. Nor is it silent: `HostSnapshot::trouble` puts the far
  side's own usage error on the status line. So the consequence was real but smaller than written.
- **AND THE SKEW-FREE FORM WAS NOT `--socket` AT ALL.** An `env PMTUI_SOCKET=<socket>` prefix on
  `list_argv` has ZERO skew — an older build ignores an unknown variable — and `serve_argv` already
  prefixes `env` inside `batch`, so the pattern exists. Until that lands, a host whose pmd owns a
  non-default socket still reads `working: null` while the SAME dashboard's `capture_argv` reaches
  the right server, which is an inconsistency worth naming rather than leaving as "exactly as well
  off as before".
- **A CORPSE IS NOT LIVE, and leaving that out reintroduced the exact false green this file warns
  about.** The first cut computed `live` from `is_alive` alone. Under `remain-on-exit` a pane whose
  process has exited still LISTS and still shows its last frame, so a capture reads Busy, and
  nothing ages `working` out — the row would draw the loud glyph on a dead process indefinitely.
  `Driver::pane_dead` says so in its own doc: consult it BEFORE trusting a capture. `live` now
  takes both, mirroring `App::refresh`, and `FakePane::corpse` pins it.
- **A FROZEN MARKER MUST NOT OUTRANK A WORKING PANE,** or the reported bug survives in another
  shape: `status_category` tests `needs_attention()` BEFORE the Standard arm, so a far session
  genuinely mid-turn but holding a stale `needs-you.json` renders `needs you`, never goes green,
  and is counted on its header as needing a human it does not need. `run_list` applies the same
  correction `refresh` does. Found by review; the measured session was `fresh`, which is why the
  first fix looked complete.
- **THE COST IS NOT ONLY "no extra ssh".** One capture is ~14ms, so a 10-session fleet adds ~0.14s
  to a `--list` that already runs ~20 execs — an agent calling it once per wake will not notice.
  But the POLL runs every 2s per host for ever, whether anyone is looking, so a 10-session host now
  carries ~5 extra tmux execs a second per watching dashboard. New load on a host that runs pmd and
  sessions but no dashboard of its own.
- **AND `attached` NOW CROSSES ssh,** which was always false before. That makes `f`'s attach
  refusal work for a remote row (an improvement) and makes its BUSY refusal reachable locally
  rather than delegated — including when the far claude box holds a human's unsent draft, which
  `claude_draft_in_box` reads as Busy. `fork_refusal`'s own comment says "BUSY MEANS THE HOST SAID
  SO", and the host now does say so, so the behaviour is what that comment specifies; it had simply
  been unreachable. `SessionSummary::attached`'s doc, which said a remote row never shows the
  chip, is no longer true.
- **AND A STALE GREEN COULD OUTLIVE AN OUTAGE — FIXED (2026-12-08).** `HostSnapshot` keeps a failed
  poll's sessions by design, `refresh` rebuilds remote views from that kept listing every tick, and
  `remote_view` copies `working` verbatim — so a host that became unreachable mid-turn kept its
  loud glyph for the whole outage, qualified only by the `stale` chip, which is the first thing a
  narrow terminal truncates. `refresh` now drops `agent_working` to `None` when
  `HostSnapshot::is_stale`. `None` IS THE ANSWER, not `false`: not known is neither idle nor dead,
  and `session_live` keeps its safe-side seed, so this does not call the row offline — the same
  distinction the four "silence is not death" guards rest on. The boundary is `STALE_AFTER`, so a
  kept answer is trusted exactly as long as the status line does not yet say `stale`. Within a
  REACHABLE host the transition was always clean: the far `run_list` recomputes from scratch and
  the row leaves the running bucket inside one `POLL_INTERVAL`.
- **Verified over real ssh**, laptop to devbox, against real tmux: a busy pane reports
  `live=true working=true` where the installed build could only say `working=null`; an idle pane
  reports `working=null`; and the two halves of the fix are pinned by separate tests, each checked
  by reverting its own half.
- **Consequence** — `live` on the wire is now usually correct, which is NOT licence to read it:
  `remote_view` still seeds `session_live: true` and ignores it, and that guard is what stops ssh
  silence being read as death.

### A blank capture is no evidence of work, on the FIRST read as well as the recheck

- **Decision** — `run_list`'s first pass sets `working: Some(true)` only when the capture has
  content AND classifies `Busy` (`src/bin/pmtui/message_cli.rs`). An empty one arms nothing and
  changes nothing, so the row keeps whatever the turn-signal file said — `null` for a Standard row.
- **Why** — two correct rules composed into a false green. `capture_tail_styled` maps a NONZERO
  TMUX EXIT to `Ok("")` (`src/tmux/real.rs`) so the render path can degrade, and `classify_with`
  answers `Busy` for a capture with no content at all (`src/tmux/activity.rs`) so a pane it cannot
  read is never called idle. Read as evidence of WORK, the pair reports a pane that vanished
  between `has-session` and the capture — or one that has not drawn its first frame — as a working
  agent, to every peer calling `--list` and every remote dashboard. The frozen-ledger correction
  then overwrites that row's real `needs you` posture with `working`, so a session that DOES need a
  human stops asking. The recheck pass already carried this guard; the `Busy` arm did not.
- **Found by review**, not by the suite: the same "do not trust a capture" rule the corpse fix
  established, reached through a different door. Pinned by
  `a_listing_does_not_read_a_blank_pane_as_work`, checked by reverting the guard.
- **Rejected** — treating an empty capture as `Some(false)`. A read that failed says nothing in
  EITHER direction, and `null` is the field's word for that.

### The send gate and the listing ask different questions of the same pane (2026-12-08)

- **Decision** — `tmux::pane_is_executing` answers "is the agent working?"; `classify_pane_styled`
  keeps answering "may I type here?". `run_list` calls the first. Executing means: the capture has
  content, there is no dialog, and `classify_with` says `Busy`.
- **A DRAFT IS NOT ONE OF THE EXCLUSIONS**, and the first cut wrongly made it one. The gate checks
  for a draft because typing over a person's half-written message destroys it — but claude keeps its
  composer on screen and QUEUES typed input for the whole turn, so a draft above a streaming
  transcript is the ordinary case, and excluding it called a plainly working agent idle: the very
  symptom this predicate exists to fix, reintroduced in a narrower form. It also bought nothing for
  the idle case, because a drafted box IS an `is_prompt_row`, so an idle drafted pane already
  answers `Idle`. A review established that by deleting the branch and watching every test stay
  green — the branch's only reachable effect was the false negative.
  `a_draft_above_a_streaming_transcript_is_still_work` is what fails if it comes back.
- **Why** — the listing read the GATE's verdict, where a dialog and a human's unsent draft are both
  `Busy` because typing into either destroys something. Neither is work. So a row sitting on a
  permission question — or one whose human typed and walked away — reported a working agent, and the
  frozen-ledger correction then overwrote its real `needs you` with `working`: the row that most
  needed a human was the one that stopped asking.
- **Found by review**, in the same family as the blank capture above and fixed in the same way: the
  empty-capture guard moved INTO the predicate, so one function now owns every "that is not work"
  case and the listing cannot drift from it.
- **Consequence** — a dialog or a draft now arms the 400 ms fingerprint recheck instead of being
  called work. A dialog's screen is static, so it stays `null`; a human typing between the two
  captures is movement and reads as work, which is a narrow and self-correcting wrong answer.

### A liveness test gets a generous deadline, and a conflated bool gets a retry (2026-12-08)

- **Decision** — `a_spawned_poll_fills_its_hosts_snapshot` waits 30s for the poll thread, not 2s,
  and `an_ack_reports_only_what_the_far_side_confirmed` retries its POSITIVE leg five times. Both
  are in `src/remote/tests/fleet.rs`; neither weakens what is asserted.
- **Why** — two DIFFERENT flakes, both found the hard way. The `tests` job went red on the v0.3.9
  release commit while the identical tree passed on its own branch minutes earlier, which is what
  proved it was neither the bump nor the code.
  - The poll test has to get a thread scheduled, forked, exec'd and read inside 2s. A CI box
    running the whole suite under coverage beside real tmux can lose that race on working code. A
    deadline that is too long costs only the time a GENUINELY broken poll takes to be reported; one
    that is too short costs a red build on working code, which is dearer — it teaches the reader to
    re-run rather than to read.
  - `ack_outbox` is `output().is_ok_and(|o| o.status.success())`. That conflation is RIGHT for the
    caller, which re-offers either way, and wrong for a test: `false` carries both "the far side
    refused" and "the spawn failed here", and the far side in this test is a shell script that
    cannot refuse. The negative leg needs no retry, because a nonzero exit is not transient.
- **Rejected** — `ETXTBSY`. It was my first theory, it fits the shape, and it has NO evidence: 25
  local loops of the whole module at 16 threads produced zero failures, and the only spawn errors
  were the expected `NotFound` from the deliberately-missing-binary tests. Recorded so the next
  reader does not re-derive it.
- **Rejected** — re-running until green. The first re-run was REFUSED ("this workflow is already
  running") while another job was in flight, which is worth knowing: a re-run during a live run is
  a no-op, so "I re-ran it" must be checked rather than assumed.

### A host that cannot serve is asked once per invitation, not once per interval

- **Decision** — `serve_channel` returns whether the host is worth asking again, and
  `start_serve_channel` clears the per-host `channel` guard only when it is. A far side that
  REFUSED keeps the guard SET, so no later poll restarts it; `tend_serve_channel`'s
  not-collecting arm frees it when the invitation closes. The discriminator is the one
  `RemoteFleet::pane_gone` already uses: a greeting means it speaks the protocol, otherwise 255 or
  a signal is ssh failing to get there and any other code is the far side refusing.
- **Why** — `collect` is FLEET-WIDE (`set_collecting(!invites.is_empty())`) and `INVITE_TTL_S` is
  3600, so one cross-host message opened a channel against EVERY configured host for an hour. A
  host whose pmtui predates `serve` answers its usage error in milliseconds, the thread ends, the
  guard clears, and the next poll tries again — about 1800 ssh execs per host per invitation, with
  `stderr` discarded and nothing recorded, so entirely invisible. The comment claiming a dropped
  connection is "reconnected rather than hammered" was true only of a far side that had greeted.
- **Why no per-host state** — the latch IS the existing guard, left set. Resetting it when the
  invitation closes costs one probe per conversation, which is the right price for noticing that a
  host has been upgraded.
- **Found by review.** Pinned by `a_far_side_that_refuses_latches_off_but_an_unreachable_one_does
  _not` (exits 2, 127 and 255) and `starting_a_channel_keeps_the_guard_for_a_host_that_refused`,
  checked by reverting the latch.

### A channel thread owns one child, by pid

- **Decision** — `serve_channel` refuses to store into an occupied slot, and its tail takes the
  child back only when the slot still holds the pid it stored.
- **Why** — `end_serve_channel` kills the child and clears the guard but does NOT wait for the
  channel thread, so an orphan can still be between its last line and its tail when the next poll
  starts a channel. The unconditional `slot.take()` then killed the NEW channel's child, and the
  mirror case — the orphan clearing the guard while a live channel held the slot — let the next
  start OVERWRITE a live handle, dropping a `Child` nobody killed or reaped. Neither loses a reply
  (the poll is the fallback and the far outbox is durable), but one costs an interval of latency
  and the other leaves a zombie per occurrence.
- **Found by review.** Pinned by `a_second_channel_refuses_to_overwrite_the_slot`, checked by
  reverting the guard. What is NOT pinned, and says so in the test: that the tail KILLS and WAITS
  rather than merely dropping the handle — a bare `take()` passes every test here.

### A worker-authored file is read like one, and a dial is clamped before it is pinned (2026-12-09)

- **Decision** — `observe_marker` requires a REGULAR FILE and reads at most `MARKER_MAX_BYTES`
  (64 KiB), treating anything else as no marker. `control.json`'s `human_cadence_s` is clamped to
  `[CADENCE_MIN_S, CADENCE_MAX_S]` before `retime` pins it. `session_ops::send_message` reads the
  session's real dial from its own `config.json`, and a refusal on a row NOTHING WILL START is the
  1 family rather than the 3.
- **Why** — `needs-you.json` is written by the WORKER, exactly like `checkpoint.json`, which has
  had these guards by name all along; this read had none of them.
- **AND THE FIFO BLOCKS IN THE OPEN, NOT IN THE READ** — which is why the first cut of this fix
  did not fix it. `O_RDONLY` on a named pipe waits for a writer, so a plain `File::open` wedges
  before any `is_file` test can run. MEASURED on this machine: `timeout 2 head -c1 fifo` exits
  124, and an `O_NONBLOCK` open returns at once. `state::open_unblocking` (hoisted out of
  `checkpoint.rs`, which had it, and now shared) passes `NONBLOCK | NOFOLLOW | CLOEXEC`, and the
  regular-file test is only reachable because of it. pmd then stops sweeping EVERY session it
  drives — one session's file, the whole daemon.
- **THREE READERS, not one.** The sweep's `observe_marker`, its 500 ms fast path
  `marker_revision`, and `parse_report` — which is the DASHBOARD's reader, called inside
  `render_preview` and from `view::read_agent_loop` for every Standard row. A FIFO there hangs a
  FRAME, not a daemon. The first cut guarded one of the three. Found by review.
- **The over-sized and non-regular returns RECORD the revision**, or the fast path re-opens and
  re-reads the same file every 500 ms for ever.
- **The cadence one is about who wins.** `retime` PINS what it is handed and a pinned cadence
  outranks the agent's own proposal, so a one-second value in a hand-edited `control.json` was a
  permanent nudge storm with no way back. Every other consumer clamps.
- **And `driven` was a constant false.** `pmd_drives_row(mode, None)` never says yes, because
  driving is opt-in — so `pmtui session --message` asked the pane the wrong question, told a
  caller "press Enter to open one" about a row pmd was driving, and mapped EVERY refusal to
  ask-again. On an undriven row a dead pane is settled: only a human's `Enter` opens an agent, so
  polling cannot help, which is what this surface's exit table already said. The family is decided
  from the PROBE, not from the refusal's wording, because wording is not a contract.
- **And `driven` means "pmd will ACTUALLY drive this row"** — `enabled` included, because pmd
  skips a disabled one. Without that conjunct a PAUSED Autopilot row was told "pmd starts it" and
  answered ask-again for ever. `send::refusal_is_terminal` is the ONE predicate both surfaces call:
  `message_cli` used to match refusal STRINGS and ignore `driven`, so the two reported different
  exit families for one pane, and a reworded refusal would have moved one of them silently.
- **Evidence** — eight tests. The FIFO one is the sharpest and the honest one: with the old
  `File::open` restored it HANGS rather than failing (`timeout 90` exits 124), which is what the
  product would do. The first cut's test used a DIRECTORY, which `is_file` catches without the
  OPENER ever being the question — so it passed while the hang it claimed to pin was untouched.
  The cadence test fails with `left: Some(1)`; the paused-row one falls to the wrong family when
  the `enabled` conjunct is removed; and `pane_dead` now has its own test, the half where the two
  surfaces used to disagree.

### A read that cannot be read is never an answer (2026-12-09)

- **Decision** — four guards, from the first batch of the review backlog:
  `job_engine::stops`' two dialog paths treat an EMPTY capture as a failed read and keep the stop;
  `tmux::real::submit_proven` refuses to call an empty capture proof of a codex submit;
  `spawn::list_receipt_ids` sorts before it caps; and a DUPLICATE host label refuses a delegated
  verb instead of resolving it with `find`.
- **Why** — one shape, four places: a value that means "could not read" was being read as a fact.
  `capture_tail` maps a nonzero tmux exit to `Ok("")` under a comment saying "diagnostics only, so
  empty is fine", which is true of its other callers and false of these. Reading it as "the prompt
  changed" CLEARED A HUMAN'S ANSWER — the one thing in that path only a person can retype — and
  reading it as "nothing in the composer" reported a codex send as submitted when its bytes never
  went, against the invariant that a failed proof is `SUBMIT_UNPROVEN` and exit 1.
- **The listing one is the same mistake about ORDER.** `.take(MAX_RECEIPTS_LISTED)` ran on the
  `read_dir` iterator, so past the cap the returned set was whatever the directory yielded first —
  and receipts are tombstones that are never removed, so a long-lived project reaches it and
  `spawn --status` can omit a child that just finished, permanently. `MAX_RECEIPTS_SCANNED`
  (16 × the cap) keeps the work bounded; the sort now decides what is returned.
- **And the label one refuses rather than picks, IN ONE RESOLVER.** `RemoteHost::display` is the
  match key, nothing stops two hosts sharing a label, and `find` sent everything aimed at the
  second host's rows to the first — `d` included, which is `--remove --yes` over there.
  `AGENTS.md` already stated the hazard; nothing enforced it. `RemoteFleet::host_by_label` answers
  `None` for 0 OR >1 matches, and all five consumers go through it: `remote_target` (the delegated
  verbs), `deliver_remote` (`s` and `--answer`), `remote_session_root` (`Enter`'s attach and the
  confirmations), `render::preview`'s `remote_pane`, and `message_cli` (no dashboard, so it
  repeats the predicate).
- **FIVE, because the first cut fixed ONE and said the verb was safe.** It closed `remote_target`
  only, leaving `s` — the verb that carries prose a human typed — still delivering to whichever
  host was configured first and reporting it delivered, while this entry claimed the guarantee.
  That combination is worse than the unfixed bug: the next reader trusts the entry. Found by
  review. `a_duplicate_host_label_refuses_the_composer_too` fails on revert by printing the
  `--message 'h'` argv that crossed to the wrong machine.
- **The same empty-capture mistake lived in a THIRD place**, `dialog_advice::apply_dialog_verdict`,
  which recorded `Interrupted` and told the human "the interactive prompt changed before its
  delegated choice returned" — untrue — and discarded the decider run, every reap tick while the
  pane stayed unreadable. It routes into the `Err` arm's honest wording now.
- **A scan cap was the wrong shape for the listing.** The first cut kept a `.take` at 16 × the
  output cap, which moved the non-determinism out by one multiple instead of removing it and
  bounded only VALID receipt names — so the "pathological directory" it claimed to protect against
  was read in full anyway. The function opens no file, so walking the directory costs what
  `read_dir` costs: sort + truncate, no cap. Found by the same review.
- **Evidence** — each is red on revert. The label ones are sharpest: with the guard disabled the
  tests print the `--pause` and `--message 'h'` argv that crossed to the FIRST host.
  `submit_proven` is a pure predicate precisely so the empty arm has a unit test; the proof lived
  inside a method only real tmux could reach, which is why an unreadable capture passed for proof
  for as long as it did. The two `stops.rs` branches have tests now — the first cut shipped with
  NONE, so "red on revert" was not true of that fix when it was claimed.
- **Stated cost** — a pane that is alive and PERMANENTLY blank now keeps its dialog stop open
  where it used to clear it. That is the conservative direction and it is deliberate: a human can
  close a stop, and nothing can retype an answer this path threw away.

## Dashboard rendering

### A padded column is padded in COLUMNS (2026-12-09)

- **Decision** — the Remote-hosts list pads with `pad_cols`, the house helper, instead of
  `{:<width$}`; `render_confirm_create_dir` uses `truncate_left`.
- **Evidence** — the list computed its widths with `text_cols` and then padded the
  column-TRUNCATED result by CHARS, so a double-width label came out `label_w + k` columns wide and
  the final clip took the state word — the one fact the three-column split exists to show.
  Verified on screen at 100x28: an 18-column CJK label, a 6-column ASCII one and a mixed one now
  start their target column at the same screen column, with every state word intact.
- **Consequence** — `truncate_left(dir, 0)` still answers `"…"`, a one-column overflow, exactly as
  the hand-rolled code did. Pre-existing and pinned by `truncate`'s own test.

---

### A wheel tick's "did the selection change?" answer is keyed on `(host, id)` (2026-12-09)

- **Decision** — `board_wheel_column` compares `(view.host, view.id)`, like `open_board_session`
  two functions above it.
- **Evidence** — the id alone is unique within ONE registry, so a tick between two same-id rows in
  one board lane answered `false` while `binding_applies` — which reads `v.host` — had in fact
  changed the card's chips; `event_dispatch` turns that `false` into "keep coalescing", so a queued
  click could land on stale chips. Third shipped instance of the `RowKey` rule.
- **Consequence** — the backlog row named three sites and two were already gone:
  `render/decisions.rs` and `render/turns.rs` both read `render::AuditSource`, which resolves
  `(host, id)`. A row's own claim can go stale between filing and fixing.

---

### The step and job transcript is tailed, not re-rendered whole (2026-12-09)

- **Decision** — `render_transcript_tail(&raw, tail_h)` walks `raw.lines().rev()` and renders only
  what the window can hold, instead of `render_transcript` materialising one `String` per line of
  the entire file on every frame.
- **Evidence** — `preview_log_lines` is called unconditionally from `render_preview` on every draw
  and the `PREVIEW_CAPTURE_TTL` cache covers only the log_src SELECTION, not this arm. Output is
  byte-identical, which is the point and also the limit: NO test at the call site can be red on
  revert, so the change is pinned by an equivalence test over every window size, and the call-site
  test says in its own doc that it is characterization.
- **Rejected** — the row's prescribed "cheap emptiness test on `raw`" for the probe. A log of
  nothing but `system` events renders EMPTY, and a bytes-only test would call that a transcript and
  draw a dash over the honest placeholder. The probe asks for one RENDERED line instead.
- **Consequence** — a log whose whole render is empty is still scanned in full by that probe, so
  the row's "twice per frame" cost survives in that one case. It is bounded in practice: the scan
  starts at the END and stops at the first rendering line, so only an all-empty log pays, and an
  all-empty log is a young and small one.

---

### A row budget is columns, and a chip is reserved first (2026-12-09)

- **Decision** — `render::stops::wrap_clamped` measures its row budget in COLUMNS, accumulated over
  grapheme clusters the way `display::truncate` already does. The `/` switcher reserves the host
  chip BEFORE truncating the identity. `report_debt_backstop` subtracts `human_held_for`, an
  in-memory credit banked when a human detaches.
- **Why (the wrap)** — every caller passes a column budget and draws the result with no wrapping of
  its own, so counting chars overflowed the row by one cell per double-width glyph and ratatui
  CLIPPED the overflow: those characters appeared on NO row at all.
- **A boundary space is a break**, which the char loop got from scanning `chars[..=width]`
  INCLUSIVELY. The first cut of the column loop broke before considering it and cost
  `"one two three"` at width 7 its `"one two"` first row — caught by the test that was already
  there, which is the argument for not rewriting a loop without one.
- **Why (the chip)** — it was reserved out of the ROOT's budget alone, so a long label and id
  saturated that budget to zero and ratatui clipped the END: the chip, which is the only field
  telling two machines' namesakes apart. `overlay_title` states the order for every other overlay.
- **A cluster wider than the WHOLE budget takes its own row and overflows.** Cutting at zero
  pushed an empty row and consumed nothing, so every remaining row was blank and that glyph — with
  everything after it — appeared on no row: the same defect at the narrow end. A review measured
  `wrap_clamped("日本語", 1, 4)` answering `["", "", "", "…"]`. Overflowing is the honest choice at
  a budget that cannot hold the glyph, because the alternative drops text and `wrap_all`'s
  scrolling callers are promised every character.
- **Evidence** — each red on revert. The wrap one fails with `row "日本" is 4 columns in a
  2-column budget`, the stall one by reproducing `["", "", "", "…"]`, and the switcher one is
  located by the label's head so that a revert fails for the right reason — it COUNTS the chip,
  as `AGENTS.md` requires of every host-chip site.

### The reader's bound keeps the NEWEST end (2026-12-08)

- **Decision** — `parse_remote_audit` refuses an answer over `MAX_AUDIT_BYTES` (512 KiB) BEFORE it
  parses, then cuts each list with `keep_newest`, which drains the oldest.
- **Why** — the first cut of this guard used `Vec::truncate`, which keeps the HEAD. These lists are
  oldest-first and the overlay tail-follows, so a far answer over the bound left the OLDEST rows on
  screen under a title reading "older not shown" — the opposite of what it showed, hiding exactly
  the decisions `v` was pressed for. It also made `docs/SPEC.md`'s "keeps the newest" false on the
  one path where a cut is reachable at all. A SECOND review of the fixes found it; the first review
  asked for the bound and I added it with the wrong end.
- **Bytes before lists**, because the cost is the parse: `Command::output` reads the far stdout to
  EOF and serde walks all of it on the UI thread, both before any per-list bound could apply. The
  outbox collector states the same rule, and the comment citing it was overstating what a count cap
  achieved.
- **Still a shortcut, and it says so in source** — the far-authored `question`, `options` and
  `model` reach `Line::raw` unsanitized, as the local ledger's own text already does. The REACH is
  what changed: an agent on another machine now paints into this terminal.
- **Evidence** — `a_far_audit_over_the_bound_keeps_its_newest_entries` fails on "the OLDEST 50
  went" with `truncate` restored, and `a_far_audit_over_the_byte_bound_is_refused` covers the byte
  gate. Both call `parse_remote_audit` directly: it had NO test, which is why the wrong end shipped
  past a green suite.

### The audit overlay's host comes from the MODE, not from the row (2026-12-08)

- **Decision** — `AuditSource` carries the `host` the mode captured, and both overlay titles use
  it. `App::decisions_seen` is keyed on `RowKey`. `session_ops::audit` is where `--audit` lives, so
  it refuses a job row like every write. `parse_remote_audit` truncates every list it READS.
  `remote_audit` is dropped when the overlay closes.
- **Why** — a review of the first cut found eight defects and was right about all of them. Two were
  the `(host, id)` family again: `AuditSource.view` is `None` the moment the row leaves the
  listing, and `refresh` runs every idle tick, so a title taking the host from the row collapsed to
  a bare id WHILE THE BODY WENT ON DRAWING that host's decisions, with a `decider unknown · idle`
  header above them. The mode owns the stash key, so it owns the title. And `decisions_seen` was an
  id-only CACHE KEY — one of the places that rule explicitly covers — so a look at the local
  `alpha` stamped the watermark the far `alpha` read, in both directions.
- **Reproduced on screen**, which is the part worth keeping: with the overlay open, the stub host
  was made to list nothing. The title held `@devbox` and the header said "devbox no longer lists
  this session · the decisions below are the last answer". Reverted to `source.view`, the same
  frame reads `Audit · alpha` over devbox's rows.
  `a_far_rows_overlay_keeps_naming_its_host_after_the_row_leaves_the_listing` COUNTS the chip,
  because a bare `contains` passes with the fix reverted.
- **The reader bounds what it reads.** `AUDIT_MAX` on the writer is a CEILING, not a cut: the
  ledger's own caps are 50 runs, 8 queued, 64 turns and 100 events, all at or under it, so a
  document pmd wrote can never reach it. The copy that works is in `parse_remote_audit` — the
  answer comes from another machine's `pmtui`, resolved off that machine's PATH, and a stale or
  hostile one can say anything. Same rule as the outbox collector: a write-time bound is not a
  control. FOUND WHILE FIXING the review's finding, not by the review.
- **A count must compare like with like.** The Decisions tab merges runs AND decision events, so
  `counted(rows.len(), totals.decider_runs)` printed a bare "130" for 120 runs plus 30 events — a
  real cut, silently — and "105 of 212" for the other shape, two numbers that do not divide. It
  says "· older not shown" instead, from a predicate over both source lists. The Turns tab keeps
  `N of M`, which is like-for-like.
- **Rejected** — nothing. Every finding was real; the four smaller ones (the unreachable host
  reported as needing an update, the queue's uncut total, the retained stash, the stale `truncated`
  claims in `AGENTS.md` and `--help`) are fixed as described.

### `v` on a remote row reads the far host's own ledger (2026-12-08)

- **Decision** — `pmtui session --audit` is a new READ verb that answers `view::SessionAudit`: the
  session's `decider_runs`, `autopilot_events`, `advice_queue` and `turn_trace`, bounded to the
  newest `AUDIT_MAX` (100) of each, plus `AuditTotals` (how many there really were, PER LIST), the
  configured decider engine/model and the ledger's `digest`. `v` on a remote row fetches it with one
  ssh ON THE KEYPRESS, stashes it in `App::remote_audit` keyed on `(host, id)`, and both overlay
  tabs read it through the ONE resolver `render::AuditSource`.
- **Why** — the lists live in the owning host's ledger, which this machine cannot read, so `v`
  could only refuse. The user asked for it directly: *"also when i try to audit, it doesn't work as
  well"*.
- **Not on the poll.** The poll runs every 2s per host; the audit is wanted only while a human is
  reading it, and `DeciderRun` carries the question, the policy and the reason, so a document per
  host per poll would be the largest thing on the wire for nothing. The ssh connection is already
  held open (`host::multiplex`), so one round trip on the keypress is ~100ms.
- **Keyed, not merely stashed.** Two machines can hold the same id and `row_order` sorts local
  first. An unkeyed stash would draw one machine's decisions under the other's title — the
  `(host, id)` family of bugs, this time in what a human READS rather than in a write.
  `a_stashed_remote_audit_is_drawn_only_for_the_row_it_came_from` fails on exactly that when the
  key is dropped.
- **And it removed two of the surviving id-only lookups.** `render/decisions.rs` and
  `render/turns.rs` both did `find(|v| v.id == id)`, safe only because the overlay could not open
  on a far row. `AuditSource` resolves `(host, id)` for the lists AND for the header, so that
  safety is no longer load-bearing.
- **`turn_trace` is in the projection** though the user named only the three decision lists: the
  overlay has two TABS, and a projection feeding one would leave the other silently empty, which
  is the half-fix shape two reviews have already caught in this work.
- **A count cap, not a byte cap** — deliberately, and unlike `spawn::fit_receipt`: nothing refuses
  an over-long audit, so the worst case is a slow frame rather than a document its reader rejects.
  Each tab's title reports ITS OWN cut: the Turns tab as `N of M`, the Decisions tab as a note
  (see the entry above — that tab merges two lists, so a ratio there compared two populations).
- **TWO DEFECTS CAME OUT OF THE LIVE RENDER, not out of a test.** A single document-wide
  `truncated` flag made the Turns tab say `0 (newest only)` while only the decisions were over the
  bound, so the bound is now per-list totals and `truncated()` is derived from them. And
  `audit_header` read THIS machine's `ProjectView`, which for a far row has no decider config and
  an empty digest: the header printed `unknown/(default) · idle` and `disposed 0` directly above
  two real far decisions. The header now reads `AuditSource`, and the engine, model and counters
  cross with the audit. Both were invisible to the unit suite and obvious on screen.
- **Skew** — the wrapper has no `deny_unknown_fields` and every list is `#[serde(default)]`, so a
  fleet mid-upgrade still shows an audit. A host without the verb is told apart by the CONTRACT (a
  document with no `audit` field), never by error wording, because an older pmtui's
  `unknown argument` and a new build's usage error both exit 2.
- **Evidence** — `the_decision_log_comes_from_the_far_host` and
  `an_older_remote_without_the_audit_verb_says_so` drive the real key handler against a stub ssh
  whose document is SERIALIZED FROM THE PUBLISHED TYPE; the first cut of that fixture was
  hand-written JSON whose enums did not match, the whole document failed to parse, and the test
  read that as "the far host has no audit verb". Plus six projection tests and three CLI tests.

### A reply no ack can clear is never collected (2026-12-08)

- **Decision** — `fleet::fetch_outbox` drops every reply whose TOKEN does not parse
  (`ReplyToken::parse`), before the count cap. `message --outbox` still LISTS them, which
  `AGENTS.md` pins.
- **Narrowed after review (same day).** The first cut filtered on `OutboxReply::refusal`, which
  covers three arms, and only ONE of them is unackable. Empty text and text over `OUTBOX_TEXT_MAX`
  have a token that parses, so `collect::plan` matches them to their invitation and the ack deletes
  the far file — the self-healing path. Filtering them here instead left the far side re-offering
  them for ever AND silenced `DROP_TOO_LONG`, the only drop reason a human sees and the one that
  loses prose a human wrote.
- **And `plan` gained the arm the narrowing assumed it had.** A review found it had no empty-text
  arm at all: a whitespace-only reply under an open invitation was DELIVERED, spending one of a
  peer's turns on an envelope with no body. It is now dropped SILENTLY and acked — silently
  because nothing a human wrote is lost, unlike the over-long case. `message --reply` already
  refuses empty text at the write, so such a file is hand-planted, which is exactly the class the
  collector is responsible for. The push leg's filter
  (`serve_cli::scan_once`) is `refusal()`-wide and is left alone: it drops nothing durable, because
  the far outbox keeps the file until the POLL collects and acks it.
- **Why** — a reply whose TOKEN is not a token cannot match an invitation, so `collect::plan` takes
  its forgery arm and queues an ack; the far `--ack` refuses it on `ReplyToken::parse` BEFORE
  touching the directory, so the file survives its own deletion and the next poll lists it again. A
  blocking ssh round trip per poll per planted file, for as long as any invitation is open, with
  nothing on screen. The PUSH leg (`serve_cli::scan_once`) already had this filter.
- **Rejected** — filtering in `run_outbox`, which the reviewer proposed. `AGENTS.md` states the
  opposite as a rule: `--outbox` lists every parseable file, forgeries included, because the nonce
  is checked by the COLLECTOR on the sender's machine. The bound belongs where the reading happens.
- **Evidence** — `an_outbox_reply_whose_token_is_not_a_token_is_never_collected`, red on revert.

### A receipt is bounded by its reader (2026-12-08)

- **Decision** — `write_receipt` sheds `ReceiptWork::touched` until the SERIALIZED document fits
  `MAX_REQUEST_BYTES`, and records the real count in a new `touched_total`, absent when nothing was
  cut. `TOUCHED_MAX` (256) caps the count first, so the ordinary path serializes once.
- **BYTES, NOT ENTRIES, and the first cut got that wrong.** It capped the count at 256 and claimed
  the rest of the document could not reach the limit behind it. A review MEASURED that false: 256
  paths of 174 characters plus a maximal `JobResult` serializes to 67,801 bytes against the 65,536
  cap. `touched` is raw `git diff --name-only` output with no per-entry clamp, and `SUMMARY_MAX` +
  `DETAIL_MAX` (plus the summary copied into `error.message`) already spend ~25 KB, so a monorepo
  with long repo-relative paths still reached the infinite re-dispatch below. Shedding is now a
  halving search against `to_vec_pretty` + a newline — the encoding `write_json_atomic` uses,
  because a cap checked against a different encoding is not a cap.
- **Why** — `read_receipt` refuses anything over `MAX_REQUEST_BYTES`, and `touched` was the
  receipt's ONE unbounded field: every other worker-authored string goes through
  `JobResult::clamped`. A job that commits enough files wrote a receipt its own reader rejects —
  and an unreadable receipt reads as NO receipt, so `settle_without_row` finds `previous = None`,
  `claim && previous.is_none()` holds, and the broker dispatches the same Message as a NEW child.
  The next run writes another oversized receipt, so it never settles. That is the tombstone
  guarantee `spawn/files.rs` states in its own doc — "a cleaned-up request can never be answered
  with a second child" — broken by its own size cap.
- **Evidence** — `a_receipt_with_too_many_touched_paths_is_cut_to_fit_and_says_so`, which now has
  a second leg carrying 256 long paths beside a maximal `JobResult`. With the byte check reverted
  to the count-only cap it fails on "a BYTE-bounded receipt is readable however long its paths
  are"; with the bound removed entirely, on "a receipt this writer produced must be readable".
  Both ARE the defect.
- **Shape** — "keep the answer, name what went", as `JobResult::clamped` and `checkpoint.json`
  already do: a parent must still be able to tell a 3-file job from a 4000-file one.

### A registry write that bypasses the lease gets a contract test, not a list of sites (2026-12-08)

- **Decision** — `edit::apply_cadence_edit`, `spawn_harvest::pin_codex_thread`,
  `spawn_harvest::disable_row` and `spawn_phases::record_worktree` now go through
  `Registry::try_update`, and `tests/repo_contract_test.sh` FAILS if any `.save(` appears outside
  `src/registry` and the test trees.
- **Why** — four hand-rolled `load → mutate → save` paths had accumulated against an invariant
  `AGENTS.md` states and `try_update`'s own doc repeats: the atomic replace stops a TORN file and
  does nothing about a LOST UPDATE, so a leased writer committing between the load and the save had
  its row silently discarded. A review found all four; a list of four sites would rot, so the rule
  is enforced mechanically.
- **Evidence** — the contract test names the file when one site is put back, checked by doing it.
  Zero `.save(` callers remain outside the registry module.

### A swallowed flag must not become the payload (2026-12-08)

- **Decision** — `message_cli::parse` and `spawn_cli::parse` gain the `KNOWN_FLAGS` missing-value
  guard `session_cli` already had: a value that is one of the surface's own flags is a MISSING
  value, tested against the LIST and never against a leading dash.
- **Why** — `pmtui message --to bot --message --json` stored the literal `"--json"` as the message
  and typed it into another agent's pane as its next turn; `pmtui spawn --message --json` dispatched
  it as a child job's whole first turn. `session_cli` learned this from a real incident and its two
  siblings never did — the "one surface knows a rule its sibling does not" pattern the review named
  with five instances.
- **NOT a dash test**, for the reason already recorded on the session surface: `--message` carries
  human prose, and refusing anything beginning with `-` rejects a legitimate message.
- **Evidence** — `a_flag_where_a_value_belongs_is_a_missing_value` on both surfaces, each asserting
  the refusal NAMES the swallowed flag, plus a prose-starting-with-a-dash case that must still pass.
- **And a drift guard, added after review** — `every_value_flag_is_known` holds
  `VALUE_FLAGS ⊆ KNOWN_FLAGS` on both surfaces. The two tables are hand-maintained, and a value
  flag missing from `KNOWN_FLAGS` is precisely the defect above restored silently: the guard cannot
  see it, so it is accepted as the value of the flag before it. Checked by deleting `--ack` from
  the table, which the guard then names. The BOOLEAN half has no such check and cannot easily have
  one — those flags are the `match` arms themselves and nothing enumerates them twice — so it
  keeps the "add a new argument in the same commit that parses it" note the session surface
  already carried.

### Arming autopilot clears the pause (2026-12-08)

- **Decision** — `session_ops::set_tier(.., Tier::Autopilot)` writes `registry.enabled = true` as
  well as the dial. ONE DIRECTION ONLY: `--tier standard` must not resume a paused row.
- **Why** — `pause` writes BOTH switches (`enabled: false` AND the dial back to Standard), so after
  `p` a row is paused and Standard. The dashboard's local `m` captures `paused` and calls
  `set_row_enabled(id, true)` on its way into Autopilot; the DELEGATED path sent only
  `--tier autopilot`, so a far row came back Autopilot-with-`enabled: false` — and `Daemon`'s sweep
  returns on `!p.enabled` BEFORE it reads the tier, so nothing drove it and the status said
  "autopilot on". Found by a repo-wide review of the commit that introduced the delegated goal.
- **Rejected** — refusing the flip on a paused row, which the reviewer proposed and which is also
  defensible. It would make the REMOTE path disagree with the local one, where `m` unpauses; and a
  local-versus-remote divergence is the defect class an earlier review had already caught in this
  same feature. Pausing writes both switches, so arming writes both: the surfaces then agree and no
  new verb is needed.
- **Evidence** — `arming_autopilot_unpauses_the_row_and_disarming_does_not` covers both directions.
  One EXISTING test had to be reordered: its setup paused the row and then set the dial, which this
  change silently undid — the shape of a test that passes while testing nothing.

### The goal is delegated like the dial (2026-12-08)

- **Decision** — `pmtui session --goal <text>` writes `brief.md` on the owning host
  (`session_ops::set_goal`, through `edit::apply_goal_edit`, the ONE write path). On a remote row
  `g` opens the ordinary composer and delegates the save, and `m` INTO autopilot opens the SAME
  composer and delegates the goal and then the dial from one prompt. `UiMode::EditingGoal` carries
  `host`, like every other prompt.
- **Why** — reported by a human: *"when i try to turn on automode for remote devbox, it only turns
  on the mode but doesn't allow me to enter and set the goal"*. Two halves, each defensible alone
  and wrong together. `cycle_tier` delegated `--tier autopilot` and RETURNED, skipping the goal
  prompt the local path runs first; and `g` refused, because `selected_brief` resolves `brief.md`
  out of THIS machine's registry and on an id collision would have written the local namesake's
  file. So a far session could be armed with autopilot and never given a direction from the
  dashboard — the directionless nudge the local path refuses outright, reached by the one route
  that had no gate.
- **THE PROMPT IS LOCAL, THE WRITE IS DELEGATED**, which is the rule four earlier bugs of this
  shape established. The openers must therefore NOT go through `selected_brief`; they build their
  state from the view alone.
- **THE FAR GOAL IS NOT READ**, and that is the one honest limitation. `brief.md` is on the other
  machine and the listing does not carry it, so the composer opens EMPTY and the band says
  "its current goal is not shown here". An empty save still KEEPS what is there, so the hazard is
  replacing a goal you cannot see, not blanking one.
- **An EMPTY `--goal` is a usage error**, unlike the dashboard's empty save. There, empty means
  "leave it alone" because a human can see the field they cleared; over ssh an empty argument is
  far more likely a shell that expanded to nothing, and reporting success for a write that did not
  happen leaves a far session on a stale mandate. On the autopilot path an empty save sends the
  dial alone — which is only safe because of the next bullet.
- **AND `--tier autopilot` REFUSES WITH NO GOAL ON DISK**, checked on the OWNING host, because that
  is the only machine that can read `brief.md`. The first cut of this change did not have it and
  was therefore only HALF a fix: `set_tier`'s doc says the goal check belongs to its callers, and
  this caller had none, so `m` on a remote row with an empty composer still armed autopilot with no
  direction. That is the ORDINARY case, not an edge one — a Standard session's intent goes into its
  launch Message, so its `brief.md` is normally empty, the delegating composer cannot show the far
  goal, and an empty save deliberately sends no `--goal`. The dashboard's local `m` has always
  refused that flip; the CLI now does too, which also closes scripted
  `pmtui session --tier autopilot`. TERMINAL (exit 1), because retrying changes nothing until a
  goal exists. Found by review AFTER this entry's first version claimed the hole was closed.
- **A FAILED GOAL MUST NOT FLIP THE DIAL**, the same rule as the local path: `Delegation::Sent`
  requires exit 0, so a contended far lease (exit 3) is not a write and the dial is not sent.
- **`^X^E` REFUSES on a remote goal.** The editor path ends in a local `brief.md` write, which for
  a far row names nothing here; making it work would need the far file fetched first.
- **Still refusing, and why** — `i` (`directive.md`), `e` and `w` (`config.json`) have no delegated
  verb, and `v` reads a ledger the wire does not carry. `v` is the next one a human will ask for:
  the audit view needs `decider_runs`, `autopilot_events` and `advice_queue`, which `remote_view`
  leaves EMPTY because `ProjectView` is never serialized — so it needs a new published projection,
  not a gate change.

### A far row's glyph follows its host's answer, whatever its tier (2026-12-08)

- **Decision** — `status_category` has a `v.host.is_some()` arm of its own, ABOVE the
  `tier == Some(Standard)` arm: a remote row is running when `agent_working == Some(true)` and idle
  otherwise. The `Standard` arm's `match v.host` is gone, and that arm is now the LOCAL rule only.
- **Why** — the rule "a remote row is running only if its host says so" was real, and lived inside
  the `Standard` arm, so it was reached only for a row whose listing carried `tier: "standard"`.
  `SessionSummary::tier` is an `Option` the far side OMITS when it cannot read a dial, which is
  every session with no `config.json`. Such a row matched NO arm that reads the pane and fell to the
  final `else` — idle for ever, however hard it was working.
- **Evidence** — reported by the human a second time, after v0.3.8 fixed the far side: "the glyphs
  of the remote session on the row doesn't display green when i interact with the session". Measured
  on their own fleet: the far listing was CORRECT (`live: true`, and `working: true` whenever the
  pane showed a banner), and their row carried `tier` absent with `state: "fresh"` — its far state
  directory holds only `outbox`, no `config.json` and no ledger. So the defect was on the NEAR side
  all along, in the dashboard, not in the listing v0.3.8 had just fixed.
- **Proved end to end, A/B, in a real dashboard.** `RemoteHost.ssh_bin` is configurable, so an ssh
  stand-in ran the far command locally against a scratch registry and a scratch tmux socket, with a
  pane showing claude's `esc to interrupt` banner — a far row of exactly the reported shape
  (`tier` absent, `fresh`, live) but `working: true`. Released v0.3.8 drew `○ busybot` under
  `○ 1 idle`; the fixed build drew `● busybot` under `● 1 running`. Same far side, same row, only
  the dashboard binary different.
- **A DRIVEN ROW IS EXCLUDED** (`&& !pmd_drives_row(v.mode, v.tier)`), and that conjunct was MISSING
  from the first cut. Without it a far AUTOPILOT row on a `Monitoring` posture went idle whenever
  its host answered `working: null` — which is not exotic: the engine hook appends on turn
  COMPLETION, so the signal file does not exist for the whole FIRST NUDGED TURN of every session,
  and never exists with the hook off. `tests/chrome.rs` pins the LOCAL answer for exactly that state
  as running ("no turn-end hook ⇒ keep the running default"), so one session would have read `●` on
  its own machine and `○` on the fleet dashboard, beside a state line still counting down to its
  next check-in. Caught by review; I had recorded it as a deliberate improvement, which it was not.
  A driven row keeps the posture arms, so both machines answer alike.
- **NOT KNOWN IS NOT GREEN.** `refresh` blanks a stale host's rows to `None` precisely so an outage
  cannot keep a loud glyph on a row nobody can see, and this arm spends that third state on idle.
- **Rejected** — defaulting an absent tier to `Standard` so the old arm would catch it. The `[?]`
  chip is deliberate (see below), and the glyph must not depend on the dial at all: what the pane is
  doing and who drives it are different questions.

### `[?]` is the honest tier chip for a dial nobody wrote

- **Decision** — `tier_tag(None)` stays `"?"`. An absent `config.json` is reported as unknown, not
  as `[S]`, even though `pmd_drives_row(_, None) == false` makes the BEHAVIOUR Standard.
- **Why** — asked by the human: "what is tier fresh mean? why doesn't it update to S". `fresh` is
  the state word, not the tier; the tier was `[?]` because that session has no `config.json` to
  read. Guessing the dial is the defect `src/daemon/tests/autopilot_gate.rs` exists to prevent: of
  the two ways to be wrong, only one puts keystrokes into a live agent. `[?]` says "press `c`".
- **Open, not fixed** — how a session comes to exist with no `config.json` at all has not been
  investigated. The row works, and its dial is one keypress away, but a created session arguably
  ought to have its default written.

### A session is three lines

- **Decision** — identity line (glyph + name only, never shortened), state line, blank. The
  state line is indented `ROW_DETAIL_INDENT = 4` (`src/bin/pmtui/render/rows.rs:45`) and carries
  the state word, the `[A]`/`[S]` tag, the cadence, the engine, the `user` chip and the age
  flush RIGHT.
- **Evidence** — it used to be one line of four fixed fields. At the 52-column sidebar that row
  stopped SIX columns short of the pane — a 36-column stamp floating in a 45-column field — so
  the right edge was never reached and the ages did not line up to be compared, while a depth-2
  child elided `autopilot-docs` to `autopilot-d…` with those columns sitting empty two fields to
  its right.
- **Rejected** — a band over one content line (it reads as a stripe with air on both sides) and
  a band carrying into the gap (it touches the next session). Leaving the state line out of
  `row_hits` was also wrong: a click on the half of the row carrying the state, cadence and age
  selected nothing, which reads as a list that is not clickable rather than a line that is not a
  row.
- **Consequence** — only the age is admitted against the room left; the state word and the tier
  tag are never shed, which gives the line a floor far under any sidebar the layout hands it.
  The engine yields its columns to the age, because the age changes every tick and the engine
  never does. The cadence is drawn only when `pmd_drives_row`, since a heartbeat on a Standard
  row promises a wake nothing will send. The band and `row_hits` cover both content lines and
  not the blank. `sessions_full_height` must agree item for item. Accepted cost: in the stacked
  tier four sessions no longer fit at 24 rows and the list scrolls — an attention row and the
  selection are still never scrolled out of sight.

### No VERDICT row

- **Decision** — there is no verdict row above the body; the `NEEDS YOU (n)` group is the only
  place needy sessions are named.
- **Evidence** — the row named which sessions need you on the theory that the status bar carries
  only a count. The group inside the SESSIONS pane already lists exactly those sessions in the
  same order, so the row restated its own neighbour, and with a single needy session the same
  fact appeared three times: in the chip, the row and the group.
- **Rejected** — keeping it for the names.
- **Consequence** — the group ordering is load-bearing for discoverability.

### The preview fits the agent's own terminal to the preview's TEXT width

- **Decision** — `fit_agent_pane` (`src/bin/pmtui/app/mod.rs:547`) sizes the agent pane to
  `preview_text_cols` (`src/bin/pmtui/render/preview/log.rs:274`), deduped per
  `(row, cols, rows)`, so the agent wraps its own lines where the text ends.
- **Evidence** — the renderer INSERTS a two-column gutter in front of each captured row, so
  fitting to `inner_w` made every full-width row `inner_w + 2` and pushed its last two columns
  past the border with no gap — which reads as a broken pane rather than a narrow one. Measured:
  `resize_window` flips tmux to `window-size manual`, and a window resized to 70 stayed 70 under
  a 180-column client.
- **Rejected** — cutting lines as the mechanism. `clamp_line_cols`
  (`src/bin/pmtui/render/preview/log.rs:290`) survives as a BACKSTOP only: a pane cannot be
  resized while a human is attached (their client owns the size), so a 200-column row still
  arrives for a 70-column region and is cut at the margin rather than at the rule.
- **Consequence** — one function owns that number, because a row wrapped for one width and drawn
  at another is the same overflow again. Every attach path calls `set_window_size_auto`
  (`src/tmux/real.rs:693`) FIRST, and the run loop forgets the fit so the next frame re-fits.

### Chrome colours come only from theme roles, and `selection_bg` is measured

- **Decision** — add a ROLE in `src/theme.rs` rather than a colour at a render site.
  `selection_bg` (`src/theme.rs:208`) takes `bg.active` when that stands further off `bg.base`
  AND still carries `text.primary` at 4.5:1, else `bg.selection`.
- **Evidence** — across the 39 shipped themes, `bg.selection` alone is a faint band in many
  (1.06:1 against the page in `github-light`); `bg.active` is stronger in 24 but WEAKER in 15,
  so taking it unconditionally dimmed `dracula`, `ayu-dark` and `night-owl`; and nine of those
  24 put row text under the readable floor. Net: 18 stronger, 21 unchanged, none regressed.
- **Rejected** — hue as the selection. An accent as the FILL leaves text at 1.24:1 in
  `catppuccin-mocha`, and an accent as the TEXT on the band fails 4.5:1 in 9 of the first 12
  themes measured: a terminal row has no border or elevation to lean on, and every accent in
  these palettes is a foreground-weight colour.
- **Consequence** — a test walks every theme. Severity is carried by glyph, word and badge as
  well as hue. Repaint the theme's pair over any rect a widget `Clear`s, and read an agent's own
  "default colour" as the theme's. No animated effects: a repaint happens because state changed.

### Attention styles use `REVERSED`, never `.bg()`

- **Decision** — one module (`src/attention.rs`) owns every attention glyph, word, badge and
  style, and reaches backgrounds through `REVERSED` over the 16 named colours.
- **Evidence** — the list's `highlight_style` is applied AFTER row spans, so an explicit
  background flips to inverted text when the row is selected. And `REVERSED` buys area, not
  contrast: Red measures 2.69:1 on Gruvbox.
- **Rejected** — setting a background directly, and leaning on hue alone for severity.
- **Consequence** — severity must also ride on the glyph, the word and the badge.

### The preview mirrors the agent's own ANSI from a delta stream

- **Decision** — `src/ansi/mod.rs` parses only SGR and OSC-8 out of `capture-pane -e`, purely,
  with the style accumulator shared across rows.
- **Evidence** — `-e` is a DELTA stream: style carries across line boundaries, so a per-line
  reset renders wrapped lines white.
- **Rejected** — colour-depth probing: tests would then differ per host.
- **Consequence** — stay pure and never panic on a malformed escape.

### The prose fields are a seam onto `ratatui-textarea`

- **Decision** — `src/bin/pmtui/composer.rs` decides only which library call each key means.
  Only `Enter` (submit) and `Esc` (leave) are intercepted; everything else goes to the library.
- **Evidence** — that is what keeps motions, kills, wrapping and undo from being reimplemented.
  `Shift+Enter` collapses to bare `Enter` under tmux, so three chords are bound for a newline.
  `^X^D` clears through `select_all` + `cut`, the library's own idiom, which makes the clear
  recoverable two ways — `cut` records history (`^u` undoes) and fills the yank buffer (`^y`
  pastes it back).
- **Rejected** — a per-field copy of the clear (every prose buffer can be emptied, so that is
  three copies of one library call), and a clear that cannot be taken back — it would be the one
  key in a composer that can lose typing.
- **Consequence** — the clear chip carries the HIGHEST rank in its scope, so when the bar must
  drop a KEY it goes before `Esc`, the only chip that says how to leave. But the WORDS go first
  for every chip at once: `KEYBAR_LABELS_W = 100` (`src/bin/pmtui/render/keybar.rs:25`), so
  under that width the bar is key-only and a fourth chip costs the composer its labels at 80
  columns. An overlay's key line is SILENTLY dropped if it does not fit its frame — the
  autopilot-goal variant reached 69 columns with `^X^D clear` and vanished whole — so adding a
  chord means re-measuring it.

### A create landing on Autopilot ensures a daemon, and says so first

- **Decision** — `src/bin/pmtui/app/create.rs:317` gates the daemon on the mode AND the tier,
  and the status message leads with the daemon clause.
- **Evidence** — a Standard agent-loop row is undriven BY DESIGN (`pmd_drives_row`), so starting
  a daemon there contradicts the copy telling the human they drive it. `keybar_line` truncates a
  transient status to a third of the bar, so a trailing daemon fragment is the part that is lost.
- **Rejected** — ensuring a daemon on any create.
- **Consequence** — only Autopilot starts a daemon.

### The preview head has a width budget, and the mode is offered first

- **Decision** — `preview_head`'s identity line admits each optional fact against the columns
  left, in the order **mode → waiting age → decision count → engine → cadence**, with
  `clip_to_width` as the backstop so any cut that remains ends in `…`. The badge, the machine chip
  and the control owner are never shed. The SESSIONS row's second line already works this way
  (`project_row_detail`); the head did not.
- **Evidence** — the head had no budget at all: `line1` went straight into `Line::from`, so
  ratatui clipped it AT THE BORDER, mid-word and silently. Measured through
  `scripts/pmtui-dogfood.sh`: at 120 columns `… · claude · autopil`, at 100 `… · ⧗ waiting 3m ·
  1 decisio`. The mode lives in that tail, so at 100 the preview could not say whether pmd was
  allowed to answer for the selected row, while the SESSIONS row one pane left still showed `[A]`.
  After the budget: `· ⧗ waiting 3m · 1 decision · autopilot` at 120 and `· ⧗ waiting 3m ·
  autopilot` at 100.
- **Rejected** — clipping alone, with no shed order. It ends the cut in an ellipsis but still
  loses the mode, so it fixes the symptom and not the defect.
- **Consequence, and the trap worth keeping** — **admission is greedy, so the order facts are
  OFFERED in IS the priority order, and it is deliberately not the draw order.** A first version
  offered the age and the count before the mode; at 110 columns that admitted `2 decisions` (14
  columns) and then refused BOTH the mode (12) and the engine (9), leaving 8 columns unused — the
  comment above it claimed the mode "outranks all four" while the code did the opposite, and the
  full unit suite was green under either order. An independent review caught it. A later change
  that adds a fact to this line must insert it in the admission sequence, not only in the draw
  loop, and `the_preview_head_offers_the_mode_before_the_facts_that_outrank_nothing` is the guard.
- **Also changed, deliberately** — the waiting age and the decision count were one span; they are
  two now, so the `·` between them is `dim` like every other separator on the line instead of
  inheriting the attention hue and bold. A narrow head can therefore show the age with no count,
  which the one-span version could not: the glyph and the stops block below still say what waits.

### The top bar's tail is budgeted; the host warning is reserved, the counts are a prefix

- **Decision** — everything after the daemon chip is admitted against the columns the top-right
  controls leave. A troubled host's warning is RESERVED first and never shed; the counts and the
  socket name are then admitted as a PREFIX of `running · stuck · idle · sock`, cut at the first
  entry that does not fit. `clip_to_width` backstops the line.
- **Evidence** — none of it was budgeted: `top_controls` checks only that the lead plus the
  controls fit, so the tail was truncated wherever the controls' left edge landed. Measured in the
  dogfood fixture: at 120 columns `○ 5 idle` was already cut to `○ 5`, at 110 `● 5 running` to
  `● 5 runn`, and at 80 the running count was a bare `●` with no number. The append order was
  running, stuck, idle, sock, THEN the host warning — so the warning died FIRST, ahead of a dim
  socket name, while `docs/SPEC.md` already said the top bar names an unreachable host. The
  function's own doc comment did not list the warning at all, and the existing test at 140 columns
  says in its comment that "what is under test here is the partition, not the clip boundary" — the
  boundary had never been tested.
- **Rejected** — ordering the warning first and leaving it in the race: it is also the LONGEST
  entry, so wherever the tail is tighter than its 21 columns it loses a race it is first in.
  Reserving is what "must say so" requires. Also rejected: best-fit admission, measured and worse
  than a prefix — at 110 columns it dropped `  · ● 5 running` (15 columns) and admitted
  ` · ○ 5 idle` (11) behind it, so a fleet with five sessions running read as
  `pmd DOWN · ○ 5 idle`. The tally is one fact in three parts and its idle part alone says the
  opposite of the truth; the same reasoning already keeps a countdown off an undriven row.
- **Three things an independent review caught before this shipped**, all measured, all now fixed
  and tested. (1) Folding each entry's `  · ` into its own format string — which is what makes the
  budget charge exactly what it draws — also folded in its STYLE, so the dot before `✕ n stuck`
  came out BOLD in the attention hue and the one before `● n running` green, where every separator
  on this line had been dim. Separators are their own dim `Span` again and the pair is charged.
  (2) The reservation was unconditional but delivery was not: with a need-you chip at 100 columns
  it left two columns, spent the whole tally on them, and drew a bare `…` that named nobody. A
  warning narrower than `WARN_MIN_COLS` is not drawn at all. (3) Only the FIRST troubled host was
  really reserved; hosts 2..n were pushed and then eaten by the clip, so a bar with three
  unreachable hosts said one, and the ellipsis read as that host's name being cut rather than as
  "there are others". It now names the first and counts the rest (`+2`).
- **Consequence** — the tail is monotonic in width: each wider terminal shows a superset, measured
  at 80/100/110 (no tally), 120 (running), 140 (running and idle), 160 (plus the socket). Between
  about 84 and 120 columns the labelled view tabs spend ~40 columns and crowd the tally out
  entirely; `TAB_LABELS_W` was chosen before this tail was budgeted, so revisiting that tier is a
  separate decision with its own measurement, not a side effect of this one.

### The stacked tier reserves preview rows, and the `preview` rule yields to content

- **Decision** — two parts, because one was not enough. `stacked_sessions_height` reserves
  `STACKED_PREVIEW_ROWS = 11` for the preview instead of 7, floored by `STACKED_LIST_MIN_ROWS = 5`
  so the list always keeps a header and both lines of one session. AND the `preview` rule is not
  drawn when its region has only one row: the row goes to the transcript, because a label with
  nothing under it says less than one line of the agent's output.
- **Evidence** — 7 is EXACTLY the preview's chrome (two borders, head, `current`, its own rule, the
  stops rule, one stop), so the transcript got zero rows and the rule labelled an empty region. The
  list is greedy to its full height, so the floor is what a long list actually leaves: on a
  twelve-session fleet at 80 columns, the preview got **7** rows and no transcript at 80x24 — and
  the same **7** at 80x40, so sixteen extra terminal rows bought the pane nothing. Only at 80x60,
  tall enough for the whole list, did it reach 19. After: list 15→11 and preview 7→11 at 80x24,
  list 31→27 and preview 7→11 at 80x40, 80x60 unchanged at list 39 / preview 19.
- **What the floor does NOT promise** — four content rows. It was chosen against a two-row head and
  the head is variable: a forked, human-attached row with a wrapped `status` has a FOUR-row head
  (badge, `fork`, `current`, `next`), and then 11 rows yield ONE transcript row at 80x24, and zero
  at 80x14 and 80x15 — where an independent review measured the original defect coming straight
  back. That is why the rule yields as well: no fixed floor can promise content at every height and
  head shape, so the honest guarantee is that the pane never labels a section it cannot show.
- **Rejected** — the rule fix ALONE, which was the first thing I sized: it stops the pane lying
  without ever showing content. The floor ALONE, which the review disproved at 80x14. And scaling
  the floor as `max(11, body_h / 3)`: it is NOT equivalent, which an earlier draft of this entry
  claimed — the two diverge from `body_h = 36` upward, including at 80x40, where `/3` would buy a
  fourth transcript row. It is rejected for being harder to reason about at the heights that hurt
  (they agree at and below 80x37), not for being identical.
- **Consequence, and the judgement in it** — the content rows are paid for out of the list, one
  session fewer in the 50..96 column band, and the split still favours the list: at 80x40 the list
  takes 27 rows to the preview's 11. The case for it is that the pane's own code calls the log "the
  point of the pane". Whether the tier should divide spare height proportionally instead is a
  separate decision wanting its own measurement.

### A paused row gets its own shape, because its bucket cannot give it one

- **Decision** — `status_glyph` draws `PAUSED_GLYPH` (`⊘`) for a row with `enabled == false`, while
  `status_category` still buckets it as idle. The header tallies call `category_glyph` with a
  bucket directly, so `○ N idle` and its count do not move and a paused row still adds to no call
  to action.
- **Evidence** — paused buckets as idle ON PURPOSE, so it drew the idle `○` in the idle hue, and
  the only things separating "switched off" from "quiet but alive" were the row's dim and the word
  `paused` on its SECOND line. User, scanning the list: *"the color is not that good to know
  whether it is active or pause when you look fast"*. A fast look is line ONE — the glyph and the
  name — and line one said the same thing for both. This is the same rule the stuck bucket already
  has its own entry for: hue alone is no distinction for a colour-blind reader or a theme that
  flattens colours, so the SHAPE has to differ.
- **Rejected** — a new BUCKET for paused, which would move the header counts and make a paused row
  stop being counted as idle; the seam is the row's glyph, not the tally's. `◌` (dotted circle),
  which is one more subtle shape when subtlety is the complaint. And recolouring alone, for the
  reason above.
- **Consequence** — `⊘` stays inside the `●`/`○`/`◐` circle family, so a row still reads as one
  system, and it is one column, the same width class as those three, so no row's width arithmetic
  moves. It reaches the SESSIONS list, the Task board's cards and the preview head together,
  because all three read `status_glyph`. A row whose terminal is gone but which the supervisor
  would still resume keeps `○`: it is quiet, not switched off.
- **Already true, and worth not re-doing** — `row_order` sinks paused rows below live ones already
  ("asked and answered by the human"), so the live set is contiguous. The one residue its comment
  admits is that a live child of a paused parent is drawn last, because the sort places roots and
  the subtree follows.

---

## Updates and self-exec

### A release tag's CI gate is cancelled by the next push to main (2026-12-09)

- **Decision** — after pushing a release tag, merge nothing to `main` WHILE THE TAGGED COMMIT'S CI
  IS STILL RUNNING. Recorded in `AGENTS.md`'s Git section, which is where a reader looks before a
  release. "Until it publishes" was the first wording and is OVER-STRICT: the gate reads the
  check-runs of the TAGGED SHA, so once those conclude a later merge creates check-runs of its own
  and cannot disturb them. Refined by USING the rule to recover v0.3.11, where two PRs were merged
  between the CI success and the release finishing, with the tagged SHA's checks staying
  `success,success` throughout.
- **Evidence** — v0.3.11 failed on it. `release.yml`'s `verify` job polls CI's `verify` check for
  the TAGGED commit, and `ci.yml` declares
  `concurrency: group: ci-${{ github.workflow }}-${{ github.event.pull_request.number || github.ref }}`
  with `cancel-in-progress: true`. On a push to main that group is per-BRANCH, so the next merge
  cancels the tagged commit's in-flight run. Two docs-only merges (#93, #94) cancelled it in turn;
  the gate then read `completed:failure` — a cancellation is not a success — and refused after
  waiting its full `CI_WAIT_SECONDS` of 1200s. Nothing was wrong with the tagged tree.
- **Rejected** — re-tagging. The tag's tree was never the problem, and a second tag for one version
  would leave two refs for one release. Re-running the CI run for the tagged SHA and then re-running
  the release workflow is the recovery, and it needs no history change.
- **Rejected** — keying CI's concurrency per-SHA so a later push cannot cancel an earlier run. That
  would spend a full matrix on every intermediate commit of a merge train, which is what
  `cancel-in-progress` exists to avoid. The ordering rule is cheaper than the compute.
- **Consequence** — a PR's own CI is in a DIFFERENT group (`pull_request.number`), so pushing
  branches and opening PRs during a release is safe. Only a merge to `main` is not. This is also why
  the saved note "a release commit is two lines, merge it at once" is incomplete: merging the release
  PR promptly is right, and continuing to merge afterwards is what breaks it.

---

### `install.sh` is the sole authority on versions

- **Decision** — the `Updates` row runs `install.sh --check` and `--update --if-newer -y` and
  never resolves a release itself. `src/bin/pmtui/update.rs` is pure and owns the readings;
  `src/bin/pmtui/app/updates.rs` is the half that runs the installer.
- **Evidence** — a second answer to "what is newest?" can disagree with the one that installs.
  There are FOUR answers, not three: an installer older than `--check` exits 1 exactly like an
  unreachable GitHub. Telling them apart by error wording shipped a bug — every machine
  installed before this feature was told its network was down. Separately measured:
  `--update --if-newer` returns "Already up to date" before `write_manifest`, whose self-copy is
  skipped anyway because `${BASH_SOURCE[0]}` IS the stored script, so the installer cannot
  repair itself.
- **Rejected** — distinguishing by error text, which belongs to one release. The test is the
  CONTRACT: an installer that answers prints both `current=` and `latest=`, so neither key means
  the question was not understood. Also rejected: a reused download destination — `curl -f`
  leaves the previous file behind, so a failed download could run an earlier one's script.
- **Consequence** — "unreachable" is never "up to date", a tag that cannot be compared is a fact
  and not a verdict, and the installer's marker is named only when it disagrees with `RUNNING`.
  `refresh_self` runs FIRST in `do_update`, unconditionally; `Next::FixInstaller` fetches from
  the installed script's own `REPO=` (so a fork stays a fork), sniffs it with
  `looks_like_installer` (`src/bin/pmtui/update.rs:242` — an error page is a body too), and uses
  a unique destination per fetch, deleted on failure. The installer is resolved through
  `installer_in` (`src/bin/pmtui/app/updates.rs:34`) once into `App::installer_path`. A test
  MUST override `App::repair_url` with a `file://` sentinel, not `None`: one that forgot fetched
  and RAN the live installer against the machine running the suite.

### A replaced binary is no use to a loaded process

- **Decision** — `src/selfexec.rs` is the one place that knows this process's own binary was
  replaced. A successful update re-execs pmtui (`relaunch`, `src/selfexec.rs:61`, carrying
  `args_os`) with the terminal SUSPENDED. Every pmd watches its own executable (`replaced`,
  `src/selfexec.rs:45`) and becomes the new one itself. pmtui never touches pmd.
- **Evidence** — the installer `mv`s, so a rename — a `(dev, ino)` change — is the signal and no
  half-written binary is observable. Exec'ing out of the old alternate screen leaves a screen
  nothing will pop, so the new pmtui builds its own.
- **Rejected** — pmtui restarting the daemons. One pmd owns one socket, so there is no single
  process with authority over all of them, two mechanisms would race for the same singleton
  lock, and each pmd self-refreshing is also what covers daemons this dashboard never started.
- **Consequence** — pmd re-execs BETWEEN sweeps, never while it owns `input.lock` across a paste
  and its Enter. A failed exec keeps it driving on the old image: supervised sessions outrank
  the newest build. An exe that cannot be stat'ed is never "replaced", because a restart loop on
  a permissions error is worse than a stale build. `relaunch_exe` is an injectable field for the
  same reason `installer_path` is: a test that could exec the test binary would replace the
  runner.

---

## Escalation

### Two notification families, decided by mechanism; the dashboard emits OSC

- **Decision** — `src/escalation/`: a notification either RUNS A PROGRAM (`ProgramNotifier`, one
  `Wire` arm per argv) or WRITES BYTES TO A TERMINAL (`OscNotifier`). The program family shares
  one body of delivery code; each delivery is a detached thread whose failure LATCHES that
  transport off. OSC 777 (`src/escalation/transport.rs:417`) is emitted by pmtui
  (`src/bin/pmtui/app/needy_notify.rs`, end of `refresh`).
- **Evidence** — every notifier program can block, each for its own reason: `notify-send` on a
  synchronous D-Bus call, `cmux` on a per-attach TCP relay that keeps accepting connections
  while refusing to answer its auth challenge. The daemon loop is single-threaded. OSC 777 is
  MEASURED against cmux: OSC 9 and OSC 99 emitted the same way produced nothing. It is
  terminated by ST (`ESC \`) rather than BEL because the sequence that actually raised a
  notification was typed by hand into a cmux tab and ended in ST — both terminators are valid
  and most terminals take either, so this is a measured default over an untested one. The same
  bytes written into another process's pts were silently dropped, and a tmux server between the
  writer and the surface swallows the sequence (measured with `allow-passthrough on`, from an
  agent pane).
- **Rejected** — a PATH probe before registering a program transport: a program the machine does
  not have is a spawn error, which is not transient, so the latch already warns once and then
  costs nothing. pmd as the OSC emitter: a pmd this pmtui started has its stderr in `pmd.log`,
  and an inherited terminal fd would corrupt the live frame. `DEFAULT_TRANSPORTS`
  (`src/escalation/transport.rs:200`) as all of them: the integration suite launches the real
  `pmd` binary, so on by default every test that drove a session to an escalation fired a real
  notification into the developer's own terminal and spawned a `cmux` that can hang 15 s.
  Opt-in costs one flag; a flag on every pmd launch site costs more and missing one is silent.
  Also rejected: `advise::sanitize_control_bytes` for the escaping — its doc restricts it to
  harness-quoted worker text for a different reason.
- **Consequence** — transports are asked for by name (`pmd --notify log,cmux,osc`), and an
  unknown name is a usage error naming itself, because a transport that was asked for and
  silently skipped makes every missing notification look like that transport failing. The OSC
  notifier writes its own stderr and only when that is a terminal. Notification is
  edge-triggered and seeded silently in `App::new` (`refresh` runs several times a second), and
  excludes `Stuck` — it can flap, and one notification per flap teaches the human to ignore all
  of them — and paused rows, which are not loud on screen either. Agent-authored text is escaped
  locally where it enters the sequence: `0x07` would terminate it early, `0x1b` would start
  another, and `;` would shift the body out of its slot.

---

## Daemon and job engine

### The ledger's two prose lines are capped, and the staleness streak compares the stored form (2026-12-09)

- **Decision** — `dispose_report` stores `last_status`/`last_plan` through `cap_detail`, like every
  sibling copy of the same text, AND the FO-1 stale-plan comparison reads the STORED form.
- **Evidence** — they were the only worker-authored strings the ledger kept unbounded, while the
  feed capped at 2000 chars, the turn trace at 240, the decider audit at 400 and a status line at
  200. These two carry the highest recurring cost: `persist_run` rewrites the ledger on every
  `BUSY_RECHECK_S` hold and `compose_nudge` renders them verbatim into every heartbeat, re-injecting
  them into the agent's own context on each wake.
- **The backlog row's premise was WRONG and the fix deviates from it.** The row said the streak
  compares the raw report fields so capping at store time could not affect it, and prescribed
  capping storage alone. That would have BROKEN the streak: `cap_detail` one-lines
  unconditionally, so a stored `"wire it then test"` could never equal a raw `"wire it\nthen
  test"`, and no multi-line prose could ever accrue staleness again. Found by review of the fix,
  not of the row.
- **Consequence** — two statuses longer than the cap that differ only past it now compare EQUAL, so
  the streak can accrue on genuinely changed prose. That needs a >2000-char status and is the
  accepted cost of bounding. On upgrade, a ledger holding an uncapped value mismatches once and
  resets the streak to 0; it self-heals on the next report.
- **AND `situation.status` IS CAPPED TOO**, which was not in the row. `marker_already_disposed`
  compares it against the RAW `report.status`, so the two forms must not both be live — that reader
  is reached only with no `last_marker_revision`, which `dispose_report` always sets before writing
  a situation. Anything that ever writes a situation without a revision turns this into a duplicate
  escalation; the field's own doc names that reader.

---

### One parser, one usage-error exit code (2026-12-09)

- **Decision** — pmd's main parser returns `CliAction::UsageError` for a missing or unparseable
  flag value, so it exits 2 like an unknown argument instead of 1 through `Result`. The help
  sentence now covers the whole binary rather than Doctor alone.
- **Evidence** — one parser answered 1 and 2 for two kinds of usage error, while
  `parse_doctor_args` beside it already returned `UsageError` for a missing value. The HELP line
  claiming "usage errors exit 2" sat in a Doctor-scoped sentence, so the EXTERNAL contract was
  ambiguous and the internal inconsistency is what justified the change — not the help text, which
  was widened to match rather than cited as the reason.
- **Consequence** — review reported the same inconsistency in pmtui's own parser. MEASURED FALSE:
  `pmtui --registry`, `pmtui --socket`, `pmtui --bogus` and `pmtui spawn --nope` all exit 2 and all
  print the usage document, because `parse_dashboard_args`' `anyhow` error is wrapped into a
  `spawn_cli::UsageError` before it reaches `main`. Only pmd had the split.

---

### The nudge takes the checkpoint path it is given (2026-12-09)

- **Decision** — `LoopNudgePromptInput` carries `checkpoint_path`, filled from
  `ProjectPaths::checkpoint()`, instead of the renderer rebuilding it as
  `marker_path.with_file_name("checkpoint.json")`.
- **Evidence** — `ProjectPaths` owns that filename. The two agreed only because `needs_you()` is a
  sibling of `checkpoint()`, and the firewall tests assert the rendered PROSE rather than the
  path's provenance — so moving the checkpoint would have silently named the agent a path
  `pmd checkpoint` cannot read, with every test still green.
- **Consequence** — no emitted byte changes, so no test here can be red on revert; what the new
  test pins is that the renderer uses its argument. Its 8th parameter would have tripped
  `too_many_arguments`, so the constructor is gone and callers use a struct literal — named fields
  at a call site being what that lint is for. A lint suppression bought by a byte-neutral change is
  not worth having.

---

### One persistent agent per session, nudged by a metronome

- **Decision** — `src/job_engine/`: the agent is born once and nudged via `send_keys`; it is
  never respawned per wake. Two decoupled clocks: the 500 ms liveness sweep and the ledger
  cadence.
- **Evidence** — the engine is split one file per concern for this reason.
- **Rejected** — a machine `Done`. Done is human-only (`docs/SPEC.md` §7 "Who Decides, and
  Safety").
- **Consequence** — no machine declares a project done.

### A report written before an answer was delivered is deferred

- **Decision** — `src/job_engine/marker.rs:620`: if the newest of `{answered, nudged}` is an
  answer, an answer is owed and undelivered, so the report is uninformed and is deferred.
- **Evidence** — only a NUDGE tells the agent anything, so a report written before that nudge
  cannot know about the answer.
- **Rejected** — testing `pending_context` alone (a decider auto-approval is legitimately new),
  and matching on question text — the agent rewords a re-raised decision. Also rejected:
  dropping the report. `Ok(None)` defers it, and the nudge delivers it.
- **Consequence** — deferred, never dropped.

### Conversation anchoring resolves ledger id, adopted seed, or a fresh mint

- **Decision** — `src/job_engine/session.rs:202`, with a one-shot resume-then-create fallback
  for a dead seed.
- **Evidence** — this is reached ONLY when the tmux session is not alive, which is what makes
  "cid present AND `resume_unconfirmed`" prove the prior resume died.
- **Rejected** — a repeatable create.
- **Consequence** — clear the flag after that one create, or a live conversation gets
  re-created.

### Turning autopilot on clears both brakes

- **Decision** — `src/bin/pmtui/edit.rs:226` re-arms the park and clears the awaiting-report
  watermark, so the next sweep drives the row.
- **Evidence** — two independent brakes exist, `Monitoring{until}` and
  `nudged_at_report_generation`. Releasing only the park makes pmd look sooner and then re-park
  for `DEFAULT_STALL_BUSY_S` (1800 s).
- **Rejected** — clearing the watermark on a CADENCE change: a new interval is not permission to
  interrupt work in flight.
- **Consequence** — the two brakes must be cleared together, and only by the autopilot switch.

### pmtui acts by writing files; spawning pmd is the one exception

- **Decision** — `src/bin/pmtui/main.rs`: pmtui acts by writing `.project-state/` files, one
  module per concern, and only Autopilot may spawn a detached pmd.
- **Evidence** — `state.json` is pmd's ledger, and pmd is its sole writer.
- **Rejected** — pmtui writing a ledger anywhere.
- **Consequence** — `m` parks the driving and keeps the conversation; `p` puts the whole session
  down.

---

## Worker launch and the codex identity

### A job's argv is the one-shot shape, in Auto mode, with `PMTUI_*` unset

- **Decision** — `src/worker/launch.rs:166`.
- **Evidence** — `PermissionMode::Auto` is the only posture that works unattended: under
  `acceptEdits` every Bash call is DENIED, so a job asked to build reports failure having run
  nothing. A job's pane inherits the tmux server's env, which inherited the dashboard's, so
  without the unset a job publishes spawn requests as the dashboard's session.
- **Rejected** — reusing the managed-session environment.
- **Consequence** — the argv must keep unsetting the managed-session variables.

### The persistent REPL launches with no prompt, and splits create from resume

- **Decision** — `src/worker/launch.rs:272`: Auto permission mode, with a create-vs-resume split
  per engine.
- **Evidence** — `--session-id` CREATES and ERRORS if the id exists, so a relaunch or an adopted
  seed MUST use `--resume`. Without Auto mode the first tool call raises an in-pane dialog
  nobody answers, which classifies Busy and ends as a bogus "wedged" Stuck.
- **Rejected** — one launch shape for both cases.
- **Consequence** — never create on a known id.

### A consult gets its own argv

- **Decision** — `src/worker/supervisor.rs:65`: a fully qualified model id, `--bare`, and a
  shell `timeout`, rather than reusing the stream-json worker builder.
- **Evidence** — `--model` must be a FULLY QUALIFIED id: a short or wrong one is ignored
  SILENTLY and bills at the ambient model. There is no `--max-turns` on this CLI, so the clock
  is the only always-applying bound. argv[0] is `env`, so a missing `claude` is exit 127, not a
  spawn error.
- **Rejected** — reusing the worker builder, and dismissing an exit 127 as "the spawn would have
  failed" — that hides a real bug.
- **Consequence** — the timeout is the bound; keep the model id qualified.

### Codex reports its conversation id; the wire key is kebab-case

- **Decision** — codex is told no conversation id. Its `notify` hook's `agent-turn-complete`
  payload carries one, and the launch greps it into `ProjectPaths::codex_conversation_id`
  (`src/worker/launch.rs:618`). `src/state/codex_identity.rs` owns the one UUID contract
  (`UUID_ERE`, shared with the hook's `grep`).
- **Evidence** — the legacy notify payload is re-serialized as `UserNotification` with
  `rename_all = "kebab-case"`, so the key is `thread-id` — NOT the snake_case internal
  `HookEventAfterAgent`. A fixture written from the wrong struct once pinned a pattern the real
  hook could never match and shipped green.
- **Rejected** — a worker-authored `conversation_id` on codex: it would outrank the engine and
  could name another session's conversation. Also rejected: reading a running engine's own files
  — `/proc` scraping is Linux-only and races the engine's startup.
- **Consequence** — the writer and the reader share one regex so they cannot drift. The grep
  matches a whole UUID layout and `head -n1` lands before the agent-controlled fields, and the
  capture is sequenced with `;` so it can never break the turn byte. pmd reconciles the id on
  EVERY tick, not only at relaunch, so a live session is never left with an empty ledger for a
  claim to win. An id arrives only after the first completed turn, and one that does not parse
  is "not known yet" — never an argument.

### `checkpoint.json` bounds fail differently, and the agent is told which

- **Decision** — over the whole-file limit the reload is refused. A single over-long list keeps
  its oldest entries and names what went under `dropped`. An over-long ACTIVITY list is refused
  outright.
- **Evidence** — refusing the whole file cost a session its entire continuity for ONE item past
  a list cap, while refusing files of 2 KB against a 64 KiB budget.
- **Rejected** — dropping an activity silently: each activity is a handle to detached work, so
  dropping one orphans a process.
- **Consequence** — the stated caps and the enforced constants are held together by a test.

---

## The decider boundary

### The hard floor stays ASCII, and does not fold homoglyphs (2026-12-09)

- **Decision** — NO NFKC folding, and no case folding beyond `to_ascii_lowercase`. The floor matches
  an ASCII English marker list against ASCII segments. A Cyrillic or full-width spelling
  (`pаssword` with Cyrillic letters, a full-width spelling) will never hit, and that is accepted.
- **Evidence** — the floor is a HEURISTIC NET FOR HONEST TEXT, not an access control, and its own
  module doc says the direction it fails in: "Over-triggering here costs one escalation to a human,
  which is the direction this floor is supposed to fail in." `classify_dialog` reads a PANE CAPTURE
  — text drawn by the agent's own harness or by a tool it ran — so an agent that wanted to avoid the
  floor would simply phrase the question without the marker. Homoglyphs are not the cheap path, so
  folding them buys nothing against anyone who is actually trying.
- **And a miss is not an approval.** It degrades to the read-only decider, which is itself bounded:
  its verdict is an INDEX into the harness's own options, supervisor-authored text is rejected on
  any control byte, and every failure returns `Err(Refusal)` and escalates. So the cost of a missed
  marker is "an LLM looked at it first", not "it was approved".
- **Rejected** — adding `unicode-normalization`. The crate carries `unicode-segmentation` and
  `unicode-width` and NO normalization crate, so this is a new dependency bought for a threat the
  design does not have. Folding would also change what ordinary text matches, which is a real
  behaviour change with no evidence behind it.
- **Kept, by contrast** — stripping invisible characters, which is a different case and was done:
  those hide an ASCII marker from an ASCII list in text a human cannot see, with no second spelling
  involved. See "an invisible character does not break a marker", below.
- **Consequence** — the rustdoc on `segments` states the ASCII-only property, so a reader auditing
  the floor is not left to infer it. A marker wrapped across two pane rows stays invisible too, for
  an unrelated structural reason, and keeps its own row.

---

### An invisible character does not break a marker (2026-12-09)

- **Decision** — `segments` drops invisible characters before splitting (`is_invisible`: the soft
  hyphen, zero-width space and joiners, the LTR/RTL marks, the bidi embeddings and overrides, the
  word joiner and invisible operators, and the BOM).
- **Evidence** — none of them is alphanumeric, so each one SPLIT a token: a zero-width space inside
  `password` gave `pass` + `word` and the floor, which matches a segment exactly, saw neither. That
  hides an ASCII marker from an ASCII list using a character a human cannot see in the pane, and it
  is the one gap in this floor's ASCII-only matching that ASCII text can reach.
- **Rejected** — a `Default_Ignorable_Code_Point` property test. It would pull a Unicode table into
  a crate with no other use for one; these are the characters that survive a copy-paste into a
  terminal.
- **Rejected, separately** — NFKC folding, which would also catch the homoglyph and full-width
  spellings (Cyrillic `pаssword` with Cyrillic letters, or a full-width spelling). A marker written
  in another script can never match an ASCII list whatever the splitter does, so folding is a real
  behaviour change this floor has no evidence for. `docs/review-backlog.md` carries the open
  question.
- **Consequence** — stripping GLUES rather than separates, so a zero-width space inside `dropdown`
  leaves the single token `dropdown` and still does not hit `drop`, which is what the segment rule
  is for. An ordinary space beside an invisible one is still a separator.

---

### An acronym runs into the word after it, and the hard floor matches a segment (2026-12-08)

- **Decision** — `advise::preflight::segments` splits at a second boundary: an uppercase
  character with an uppercase predecessor AND a lowercase successor starts a new segment. So
  `AWSCredentials` is `AWS` + `Credentials`.
- **Evidence** — the splitter's own comment said "camelCase / ACRONYMWord boundary" while only
  the camelCase hump was implemented, so every uppercase character in `AWSCredentials` had an
  uppercase predecessor, nothing split, and the one segment lowercased to `awscredentials` —
  which matches neither `credential` nor `credentials`. The floor matches a segment EXACTLY (that
  is what keeps `author` from hitting `auth`), so a marker inside such a run was invisible.
  `hard_floor_hit_in` is the only lexical guard for a native terminal dialog, whose question is
  pane-scraped and routinely carries an identifier. The existing test built only a camelCase
  probe, so the claim in the comment went unmeasured.
- **AND A TOKEN THAT SPLIT IS EMITTED WHOLE AS WELL**, which is what keeps the boundary from
  COSTING coverage. It cannot tell a marker's own last letter from the first letter of a following
  word, so on its own it cut `PERMISSIONs` to `PERMISSIO` + `Ns` and the floor STOPPED seeing
  `permissions` — and the same for every caps-spelled inflection the marker list deliberately
  spells out: `TOKENs`, `SECRETs`, `MIGRATIONs`, `PUSHed`, `MERGEd`, `DEPLOYed`, `ADMINistrator`.
  Review measured all of them over ~70 inputs against a replica of the real function. That is a
  STRICT LOSS on a guard whose stated failure direction is over-triggering, so the first cut of
  this change was net worse than no change. Emitting the whole token restores every one, and it
  can only ADD a hit: a whole token reaches the floor only when it split, and a token that equals
  a marker never splits.
- **Rejected** — substring matching, which is what the segment rule exists to avoid.
- **Consequence** — the split fires only when a lowercase FOLLOWS the capital, so a bare
  acronym stays whole (`AWS` is one segment). Over-triggering costs one escalation to a human.
  The floor is ASCII-ONLY — the guards are `is_ascii_uppercase`/`is_ascii_lowercase` while the
  token loop is Unicode, so a non-ASCII capital glues a token and a homoglyph spelling can never
  match. The marker list is ASCII English, so that is a property of the whole design rather than
  of this boundary; `docs/review-backlog.md` carries it.

---

### The LLM decider boundary is structural, not a prompt instruction

- **Decision** — `src/advise/`: pure functions enforce the boundary. The verdict is an INDEX
  into the harness's own options.
- **Evidence** — an index makes hallucinated option text unrepresentable. Supervisor-authored
  text is REJECTED on any control byte, while harness-quoted worker text is sanitized.
- **Rejected** — a retry or a canned fallback: every failure returns `Err(Refusal)` and
  escalates.
- **Consequence** — `decide_kind` stays byte-pure (`Tier`, `StopKind`, `RiskClass` only), and
  the worker nudge is derived only from agent-authored inputs and fixed protocol structure.

---

## Shipped skills

### Three skills compose, none repeats another, and all are in STE100

- **Decision** — `skills/` holds the shipped text, embedded by `src/skills.rs` and installed
  into a project root at launch. `agent-manager-worker` is the heartbeat, `pmtui-spawn` is one
  dispatch, `agent-manager-coordinator` is the standing loop. Every skill is written in
  Simplified Technical English (ASD-STE100): one instruction per sentence, 20 words at most, no
  metaphor, no em-dash aside; a technical name is kept and DEFINED on first use.
- **Evidence** — the coordinator skill predates `--session`, so it told a coordinator that a
  conversational part "is not ready to dispatch" — true only of a job, which cannot be asked
  anything — and its collect step read `spawn --status` alone, where a session child sits at
  `ready` for as long as it lives. In the JOB vocabulary that means "still running", so the loop
  would have waited for a result that never comes: the one mistake the whole exit-code surface
  is shaped to prevent. STE100 is not a style preference — the reader is an LLM reading a
  procedure, and the files had drifted into 40-word sentences with stacked clauses.
- **Rejected** — restating the spawn skill's outcome vocabulary in the coordinator (two copies
  drift; a test asserts it does not). A word blocklist in the linter: that is judgement, and
  judgement belongs in review, so `src/skills/tests/plain_language.rs` enforces only sentence
  length and the em dash, across all six.
- **Consequence** — the star topology survives as a stated DECISION rather than a fact: a job
  could not be reached at all (no `ManagedEnv`), a session child can, and the reason to keep
  results flowing through the hub is that nobody watches two children talking. When a rule's
  wording changes, the test that pins it changes in the same commit.

### A delegated write means two writer PROCESSES, and only the answers inbox gets a lease

- **Decision** — `answers.json` is written under `lease::write_lock_path` across its whole
  read-modify-write (`state::try_append_answer`), and a contended inbox is the RETRYABLE family.
  `config.json` and `control.json` are deliberately LEFT unleased. `lease::registry_write_lock_path`
  is renamed `write_lock_path`: the lock was always keyed by the protected file's path alone, and
  the registry is no longer the only file that needs one.
- **Evidence** — "one pmtui owns a registry" is about DASHBOARDS, not processes. A dashboard
  delegating a verb runs a second pmtui process on the owning host (`pmtui session --answer`), so
  that host now has two writers of the same file. `append_answer`'s own doc comment asserted the
  opposite — "pmtui is the sole writer of `answers.json` ... so rewriting the pruned set here is
  race-free" — which stopped being true the moment `--answer` shipped. The loser of the race drops
  a human's typed prose with nothing on screen to say so, and the pruning rewrite means the whole
  file, not one entry, is at stake.
- **Rejected** — leasing `config.json` too. Three of its five read-modify-writes span a human
  prompt (`m` into Autopilot asks for the goal and writes on submit, `src/bin/pmtui/app/
  autopilot.rs`), so the lease would be held across a keystroke-paced wait — a lease that can be
  held for a minute is worse than the update it protects. `control.json`'s two writes are tight,
  but both losses are VISIBLE and recoverable: a dropped `human_cadence_s` leaves the old cadence
  drawn on the row, and a dropped `wake_generation` bump means the session waits for its normal
  cadence, so the human presses the key again. A lost answer is neither.
- **Consequence** — a new writer of `answers.json` goes through `append_answer`/`try_append_answer`,
  never through `read_json_or` + `write_json_atomic`. Any future delegated verb that writes
  `config.json` or `control.json` re-opens the rejection above, and the measurement it needs is
  whether that write can be made prompt-free.

### The post-handoff repaint is what fixes the Ctrl+Q screen, measured by removing it

- **Decision** — the repaint in `session::restore_tui` plus the run loop's
  `session::took_the_terminal()` clear is the mechanism behind "after Ctrl+Q the dashboard came
  back wrong". The competing explanation — an ssh `ControlPersist` master left in pmtui's process
  group, holding its terminal — is REFUTED, so multiplexing gets no credit for that fix.
- **Evidence** — both halves measured on 2026-12-06, because the two changes shipped in one commit
  and neither could be credited by reasoning. (a) A master established exactly as `remote::host`
  establishes one, by an `ssh -t` client running on a real tty (`/dev/ttys003`, pgid 2306), persists
  as `pid 2481, ppid 1, pgid 2481, tty ??`: its own session, reparented to init, controlling
  terminal RELEASED. It can neither write pmtui's terminal nor receive its terminal signals.
  (b) `tests/integration/terminal_handoff.rs` drives a real pmtui in a real pane, hands the
  terminal to an `$EDITOR` that clears the screen, prints a marker and leaves `ESC ) 0`,
  `ESC [ 2;10 r` and `ESC [ ? 25 l` set. It passes as shipped; with the reset and both clears
  removed it fails on the dashboard's OWN chrome being absent from the frame — the screen stays as
  the child left it, which is the "cannot interact further" report exactly.
- **Rejected** — leaving the attribution open. The honest cost of not knowing is that a later
  change can "simplify away" whichever half was load-bearing; one of the two had to be named by
  experiment, and removing a candidate is cheaper than reproducing a remote attach.
- **Consequence** — the ssh master needs no `setsid` wrapper, no process-group handling and no
  cleanup on exit; `host.rs` stays a command builder. Before touching `restore_tui` or the run
  loop's clear, run that acceptance test — it fails on exactly that regression, and it needs no
  remote host.

### A remote pane's liveness comes from the capture's exit code, never from the listing's `live`

- **Decision** — what an empty remote preview says is chosen by `RemoteFleet::pane_gone`, which
  reads the exit code of the `capture-pane` the preview already runs: `0` is text, `255` or a
  signal is an unreachable host, and any other code is the far tmux answering "no such session".
  The listing's `SessionSummary::live` is NOT read for this. An enabled row whose pane is gone is
  told its host has not started it; only a PAUSED one is told to press Enter.
- **Evidence** — `message_cli::run_list` takes its driver from `$TMUX`, so `live` is computed only
  when the lister has a pane of its own. `RemoteHost::list_argv` runs through `batch()`: a
  non-interactive `ssh host -- pmtui message --list --json`, which has no `$TMUX`. Measured
  against the real dev desktop: ten rows, every one `live: false`, including `prototypes` whose
  pane was visibly rendering its transcript in the dashboard at that moment. The first version of
  this fix read `live` and so told every running remote session it was not running; its two tests
  passed only because the fixture hand-wrote `"live":true`, a value real ssh output cannot emit.
  An independent review caught it, and the measurement above is what settled it.
  The Enter advice was wrong for the same arm: `app::enter` delegates `--resume` only when
  `!v.enabled`, so an enabled row's Enter attaches — to a session that is not there.
- **Rejected** — passing `--socket` to the far `message --list` so it could answer truthfully: a
  host running an older pmtui would reject the unknown flag, and the whole listing — every row from
  that host — would vanish rather than one field being wrong. Also rejected: one
  `has_session_argv` probe per row per poll, which is N ssh round trips every two seconds for a
  fact the capture already carries.
- **Consequence** — `live` stays in the published summary (it is truthful for a reader inside
  tmux) with that limit in its doc comment. Nothing else in the remote path may read it. A future
  "is it live" need over ssh must come from a command whose exit code answers, not from a field.

### The answers lock sits in agent-writable space, and that is not a new exposure

- **Decision** — `answers.json.write.lock` stays beside the file it protects, inside
  `.project-state/sessions/<seg>/`, which is writable by that session's own agent
  (`purge.rs` states this). It is not moved outside, and the lease is not weakened.
- **Evidence** — an agent holding that `flock` would make every human answer to it spend the 2s
  budget and refuse. But `state::read_json_or` propagates a parse error, so the same agent can
  already deny its own answer channel by writing one invalid byte into `answers.json`: the append
  fails before any lock exists. The lock adds a second way to do what was already possible, not a
  new class of exposure. Raised by an independent review, which was right about the mechanism.
- **Rejected** — keying the lock off the registry path to get it out of that directory:
  `append_answer` is given a `ProjectPaths` and nothing else, and threading the registry through
  the state layer to defend against a threat that already has a cheaper route is cost without a
  gain. Also rejected: proceeding unlocked after the budget, which restores the lost update in
  exactly the case the lock exists for.
- **Consequence** — if a session's own agent ever becomes a trust boundary worth defending here,
  the fix is the whole directory, not this one file. `lease::try_acquire` opens with
  `create(true).write(true)` and follows symlinks; nothing is ever written through that handle.

### `r` is delegated, and the launch it needs became a free function

- **Decision** — `pmtui session --restart` exists, and the dashboard's `r` on a remote row is
  delegated to it. `session_ops::restart` is the ONE implementation: it refuses an unstartable row,
  proves a live codex conversation, ends the pane, clears the chat lock, and then either wakes pmd
  (for a row pmd drives, because that launch is pmd's) or launches the agent itself. The launch
  moved out of `App` into `src/bin/pmtui/launch.rs` (`start_undriven`, `seed_conversation_id`,
  `effective_conversation_id`) so a CLI with no dashboard runs exactly what `n`, `Enter` and `r`
  run.
- **Evidence** — the human asked for `r` and `f` on a remote row rather than the refusals. The
  obstacle `AGENTS.md` recorded ("restart and fork need a `Pmd` or the spawn broker, and a core
  taking six injected dependencies is the App method with extra steps") turned out to be four
  values, not six: a driver, a `ManagedEnv`, `claude_home` and a registry path — all of which a
  CLI builds from `--registry` and `--socket`. Two of the three paths need no pmd at all: a driven
  row's relaunch is a `control.json` wake, and an undriven row's is the shared launch.
  `tests/integration/session_restart.rs` proves it against real tmux — two restarts, the pane's pid
  changes, and both launches carry the SAME conversation id — and fails when the launch is skipped.
- **Rejected** — cycling pmd from the CLI the way the dashboard's `r` does. The dashboard stops pmd
  so it cannot nudge a dying pane; a CLI stopping another machine's daemon to restart one row is a
  far bigger act than the verb promises, and pmd's own next sweep is what relaunches a driven row
  anyway. Also rejected: a `wait_pane_gone` guard after `terminate`. I added one on the theory that
  `kill-session` returns before the session is destroyed and the relaunch would read `AlreadyAlive`
  — then traced it and found `terminate=Ok` with `is_alive=false` immediately. The failure was my
  test restarting before the first engine had written its argv. A guard with no measurement behind
  it is exactly what this file exists to prevent, so it went.
- **Consequence** — `launch.rs` is now the one place a session is started outside pmd. A second
  copy of it would mean a remote restart that mints a conversation where the local one resumes.
  `r` no longer appears in the refusal lists.

### A confirmation is LOCAL, so it may not read the local registry either

- **Decision** — `ConfirmTarget` (`app/remote_ops.rs`) resolves the selected row for a confirmation
  on either machine: from the registry for a local row, from the fleet's own listing for a remote
  one. `begin_delete` and `begin_restart` both use it.
- **Evidence** — written as a test first, and it failed: `d` on a remote row answered "alpha is
  gone from the list" and never opened its confirmation, so a remote session could not be closed
  from the dashboard at all — even though `remove_project` had delegated `--remove --yes` correctly
  since v0.3.0. This is the FOURTH bug of the shape the remote invariants name: a prompt that is
  built from state only this machine has. The far tmux name is computed from the listing's root
  (`session_name` is pure) and is unused on the delegated path, so a host that has not answered yet
  still confirms.
- **Rejected** — giving the confirm state an `Option<host>` instead: the handler below it already
  routes by `ProjectView::host`, and a second copy of "which machine" is how the two drift.
- **Consequence** — any new confirmation goes through `confirm_target`. A remote-gates test exists
  for both keys.

### `f` is delegated too, and a fork is a SESSION verb rather than a spawn request

- **Decision** — `pmtui session --fork` branches a session's conversation into a new Standard
  session ON THAT HOST, and the dashboard's `f` on a remote row is delegated to it.
  `src/bin/pmtui/fork_core.rs` is the one implementation, shared with the dashboard's own `f`. The
  view-level refusal still runs LOCALLY first, for either machine. The outcome line names the
  child, because the id is the point of the verb and the caller cannot see the row.
- **Evidence** — the alternative was the spawn surface (`pmtui spawn`), which is where sessions are
  normally created. It is the wrong one: a spawn request is claimed by the dashboard's spawn
  BROKER, so a fork through it would need a dashboard running on the far host, while
  `pmtui session --fork` does the work itself. A fork is also an action ON an existing session —
  it reads that session's live pane under that session's input lock — which is exactly what the
  session surface is for. The refusal `f` used to give ("needs the spawn broker there") named a
  dependency the delegated form does not have.
- **Rejected** — forking locally from a remote source's conversation id. A fork must read the
  SOURCE'S LIVE PANE (a Standard codex session's only record of its rollout is its own process),
  hold that session's `input.lock` for the whole wait, and launch the child beside it. None of
  that is possible from another machine.
- **Consequence** — `fork_core::fork` returns a typed `ForkRefusal` whose `retryable` flag is the
  CLI's 3-vs-1 split: a contended input lock, an attached human and a source still mid-turn are
  ask-again; a missing conversation, a ledger/registry disagreement and an unprovable child
  identity are not. `tests/integration/session_fork.rs` holds the whole contract against real
  tmux, and fails when the child's row is published with the source's conversation id instead of
  its own. `f` leaves the refusal lists; only `v` remains.

### The local `r` is still a second restart implementation, and that is recorded rather than implied

- **Decision** — `session_ops::restart` is what `pmtui session --restart` runs, and therefore what
  a REMOTE row's `r` runs. `App::restart_agent` keeps its own body for a LOCAL row. The doc
  comments, `AGENTS.md` and the commit that claimed "one implementation behind both" were wrong,
  and they now say what is true instead.
- **Evidence** — an independent review grepped it: no `session_ops::restart` call exists in the
  dashboard's local path, and the two had already drifted — the codex refusal reads
  "…; agent left unchanged" locally and "… — not restarted, so the conversation is still in its
  pane" remotely; the local path cycles pmd while the core wakes it; the local path passes
  `claude_home` to the resume probe and the core passes `None`; `start_after_lifecycle_key` skips
  the launch when the pane is already alive and the core launches unconditionally. That is the
  exact failure mode the shared-core rule exists to prevent, caught one commit after it shipped.
- **Rejected** — folding `restart_agent` onto the core in the same breath as the review fixes. It
  is a 153-line method with its own tests pinning the pmd cycle and its status wording, and the
  honest sequence is: stop claiming otherwise, fix the behaviour the review found wrong, then
  unify under its own tests. Also rejected: deleting the claim without recording the drift, which
  would leave the next reader to rediscover it.
- **Consequence** — the next change here folds `restart_agent` onto `session_ops::restart`, with
  the dashboard keeping only `ensure_daemon` for a driven row (which is also how it satisfies the
  core's new "nothing would bring it back" refusal), the status line and the refresh. Until then,
  a fix to one restart path must be applied to both.

### A restart's exit family comes from the outcome, not from the call

- **Decision** — `Restarted::outcome` maps a finished restart to the 0/3/1 families: a pane that
  could not be ended, or a relaunch that failed, is NOT `done`. A contended per-session
  `driver.lock` is the 3 family. `session_ops::restart` also refuses BEFORE touching the pane when
  nothing would relaunch the row: a driven row that is paused (pmd reconciles enabled rows only),
  or one whose host has no pmd holding `lease::daemon_lock_path`.
- **Evidence** — the review found `--restart` answering exit 0 with `changed: true` while the pane
  was dead and nothing was running: `Restarted.done` was hard-coded `Done::Changed`, so a
  `NotStarted` launch, a failed `terminate` and a lost `driver.lock` race all reported success. And
  the driven arm wrote a `wake_generation` bump without asking whether any pmd would read it — on a
  host with no pmd (pmd is optional, and the remote listing works without one) `r` killed the agent
  and said "pmd was woken to start it". The refusal this branch deleted ("`r` needs a `Pmd` there")
  was right about that one case.
- **Rejected** — starting a pmd from the CLI to make the driven arm work. Starting a daemon on
  another machine is a bigger act than the verb promises; the dashboard does it locally through
  `ensure_daemon` because a human pressed a key there. Also rejected: returning the failure as a
  `Refusal` from `restart` itself — the pane is already gone by then, and the caller must still be
  able to say so.
- **Consequence** — a script may branch on `--restart`'s code again: 0 means an agent is running,
  3 means ask again, 1 means it is not coming back by itself. A test holds every arm of
  `outcome` and both pane-untouched refusals.

### `restart_agent` is folded onto the core, and `pmd_ready` is the caller's answer

- **Decision** — `App::restart_agent` now calls `session_ops::restart`, so the claim made two
  entries above is true: ONE implementation behind the dashboard's `r` (local and remote) and
  `pmtui session --restart`. The dashboard keeps only what a dashboard alone can do — stop pmd for
  a driven row so it cannot nudge during teardown, start it again, and write the status line. The
  "will anything relaunch this" question became a `pmd_ready` parameter rather than a probe inside
  the core.
- **Evidence** — the two surfaces genuinely differ in CAPABILITY, which is why the answer belongs
  to the caller: the dashboard may start a pmd, because a human pressed a key on this machine, and
  it does (`ensure_daemon`); the CLI may only probe the daemon lease, because starting a daemon on
  somebody else's machine is a bigger act than `--restart` promises. A probe inside the core would
  have forced the dashboard to satisfy it by starting pmd BEFORE the teardown it wanted pmd stopped
  for. 153 lines of `restart_agent` became about 60, and the codex wording, the resume-vs-create
  probe and the launch now have exactly one copy.
- **Rejected** — passing a `&dyn Fn() -> bool` so the core could ask lazily: the answer is known
  before the call at both sites, and an injected closure here buys nothing but a lifetime.
- **Consequence** — four tests moved to the SHARED wording ("… — not restarted, so the
  conversation is still in its pane" replaces "agent left unchanged", and a Standard restart's
  status no longer says "pmd left running" but carries no pmd fragment at all, which is the same
  fact stated positively). A fix to a restart now lands in one place.

### The restart confirmation says what will happen to THIS row

- **Decision** — the confirm overlay's restart line is chosen by whether pmd drives the selected
  row: "Stops pmd, ends the agent + chat panes, restarts pmd." for a driven one, "Ends the agent +
  chat panes and starts the agent again." for any other. `render_confirm` takes a `driven` flag,
  read from the LISTING (`confirm_row_is_driven`), so a remote row answers for its own machine.
- **Evidence** — found by pressing `r` on a Standard row in a real dashboard, which is the only
  place that line is ever read: it promised a pmd cycle over an action that never touches pmd —
  `pmd_drives_row` is false for a Standard row by design, and `restarting_a_standard_row_leaves_
  the_shared_daemon_alone` exists to keep it that way. The existing overlay test asserted
  "Stops pmd" against its own STANDARD fixture, so the lie was pinned by a passing test.
- **Rejected** — dropping the pmd sentence entirely. It is the part a human most needs on an
  Autopilot row: `r` there stops the daemon that drives every other Autopilot session, and the
  dialog is where that is disclosed.
- **Consequence** — a test holds both wordings against both tiers. The one-line rule for this
  overlay stands: its prose is measured against the 60 columns the frame gives the body (58 and
  55 here), because a wrap mid-phrase has shipped before.

### One predicate owns "this terminal is gone", and it is never true for a remote row

- **Decision** — `render::terminal_known_gone(v)` is `v.host.is_none() && !v.session_live`, and the
  four places that judged a row by its liveness flag now go through it: `row_offline`, the Task
  card's OFFLINE cue, the Standard row's running-vs-idle bucket, and `fork_refusal`'s "still
  working" gate. A remote row's terminal is UNKNOWN, never known-gone.
- **Evidence** — the user reported it on their own fleet: "prototypes report wrong status while
  prototypes is still running fine … it mentions terminal offline". The devbox reported
  `enabled: true, tier: autopilot, state: monitoring, working: true` — and `live: false`, because
  the far `message --list` computes `live` from `$TMUX` and an ssh command has none. `row_offline`
  read that flag, so every working remote session landed under PAUSED / OFFLINE wearing the offline
  cue. This is the SECOND bug from the same false flag (the first declared a running session's
  preview dead), and both were hidden by one test fixture that hand-wrote `"live":true`, which no
  real host can emit — that fixture now carries `false`, like the wire.
- **Rejected** — setting `session_live: true` for a remote row in `remote::view`: it would read as
  "the pane is up", which is a lie in the other direction, and a genuinely dead far pane would
  then look alive. Also rejected again: making the far side answer truthfully (a `--socket` on
  `message --list` breaks an older host's whole listing) or probing `has-session` per row per poll
  (N round trips every two seconds for a fact the preview's own capture already carries).
- **Consequence** — AGENTS.md's rule "NEVER read the listing's `live`" now has one enforcement
  point instead of four honour-system call sites. A new reader of `session_live` must go through
  `terminal_known_gone` or state why it is exempt. Verified on the real fleet: `prototypes` sits
  under AUTOPILOT as `monitoring [A] @devbox` with its live transcript, and the nine genuinely
  paused rows stay paused.
- **Also checked, and left as a stated limit** — `attached` is `live && has_clients`, so it is
  false over ssh too: a remote row never shows the attach chip, and `fork_refusal`'s local
  "a human is attached" arm never fires for one. That is an OMISSION, not a false claim, and the
  far host's own gate still refuses a send or a fork into an attached pane — so the cost is one
  wasted round trip, not a wrong action. Recorded on the field itself. `working` and
  `working_confirmed` are fine: `working` is read from the engine's turn-end signal FILE, which
  crosses ssh, and `working_confirmed` already documents itself as false from a one-shot read.

### "Not known idle" is not busy, and "not known gone" is not running

- **Decision** — a question about a REMOTE row is answered from what its host SAYS, never from the
  absence of a signal. `fork_refusal` refuses only on `agent_working == Some(true)`;
  `display::status_category` calls a remote Standard row running only on `Some(true)`. A local row
  keeps its own rule byte for byte, because its pane is this machine's to see.
- **Evidence** — the first cut of the offline fix routed both through `terminal_known_gone`, which
  is false for a remote row — so `!terminal_known_gone(..) && working != Some(false)` became
  "refuse unless positively idle". `working` is `None` for every Standard row and every
  non-Monitoring run (`view::read_agent_loop`), so `f` was refused on nearly every remote row with
  "still working; fork once it is idle" — a message no human action clears. Measured on the real
  fleet: a PAUSED remote row said exactly that; after the fix the same keypress delegates and the
  host answers with its own reason, and its failed fork discarded its staged row (the far listing
  still shows ten sessions, no leftovers). The same inversion made every remote Standard row wear
  the running glyph forever, which AGENTS.md forbids by name — and that call site had no bug behind
  it at all: the reported row was on autopilot and never took that arm. An independent review found
  both; I had changed more than the symptom needed.
- **Rejected** — reverting `display.rs` to `!session_live`: that calls a working remote row idle,
  the mirror of the bug being fixed. The host's own signal is the only thing that crosses.
- **Consequence** — four more fixtures that hand-wrote `"live":true` now carry `false`, so no test
  rests on a value the wire cannot emit. Two gaps stay recorded rather than fixed: an UNSELECTED
  remote row with a dead pane still shows its host's last state (only the preview's own capture
  knows, and only for the selected row), and `attached` remains an omission. The reviewer also
  noted `row_offline`'s SPEC sentence was now false for a remote row; `docs/SPEC.md` says so.

### A row's host chip is a ladder, and an overlay truncates the id before it

- **Decision** — the `@host` chip on a row's state line is built by `render::host_chip` as the
  WIDEST form that fits: the configured label as given, then the same without any `user@`, then its
  first dot-separated component, then a TAIL-KEEPING `truncate_left`. Its budget reserves
  `ROW_AGE_COL_W`, and below `HOST_CHIP_MIN` (8) it is EMPTY. Every overlay that acts on a session
  names the host through `render::overlay_title`, which truncates the ID to that overlay's own
  budget FIRST and appends the chip after it.
- **Evidence** — the user reported "when we manage the UI, I don't see we have indication on which
  session that is". The chip existed but was admitted only if the WHOLE configured label fit:
  `if left >= w`. An unlabelled devbox target is
  `me@dev-dsk-me-1a-0b1c2d3e.us-west-2.example.com` — 54 columns against roughly 22 left on
  a 36-column sidebar — so the test was false and the chip was silently dropped for EVERY remote
  row in their fleet of ten. Rendered against the live host before and after on a scratch socket:
  before, the state line read `paused [S]` and named no machine; after,
  `paused [S] @dev-dsk-me-1a-0b1c2d3e  9w`.
- **Three defects in my own first cut, all found by an independent review rather than by a test** —
  (1) the chip was given `left - ROW_AGE_COL_W` but the last rung was `truncate(.., w.max(1))`, so
  at a 24-column terminal (4 columns left) it drew a bare `…` and spent the reserve anyway; a floor
  of 3 still drew `@…e8`, hence 8. (2) `managed_id` decorated the id and left each overlay to
  truncate the result against its own hand-counted 18–28 column budget, which put the host at the
  TAIL: `pmtui-9a2adb90 @d…` for an ordinary id and `my-long-session-name-he…` — no machine at all
  — for a folder-name id, defeating the whole point. Every fixture used a five-column id, so no
  test could see it. (3) the decorated id was also passed into the rename overlay's
  `current: {}` line, which reports the display NAME beside a note saying an empty save restores
  the id, so it misreported both.
- **Rejected** — shortening unconditionally to the first component: that mangles a label a human
  chose (`box.invalid` → `box`) and turns an IPv4 literal into a different machine (`10.0.0.5` →
  `10`). Head-truncating the last rung: every box in a fleet shares its prefix and differs in a
  trailing hash, so the head is the one part they have in common. Making `RemoteHost::display`
  return the short form: it is the MATCH KEY three delegation sites and the preview look a host up
  by, and two targets can share a short name — a collision there routes `--remove` to the wrong
  machine.
- **Consequence** — the host chip is shed only when it cannot name a machine, so AGENTS.md's row
  budget has a third near-fixed item. Five renderers gained a `host: Option<&str>` parameter rather
  than taking a pre-decorated string; a future overlay must do the same, not re-decorate. The
  MODEL PICKER is deliberately not covered: `begin_model_pick` reads the LOCAL registry and refuses
  a remote row before the picker opens, which is the "a prompt is local, the write is delegated"
  family — fix that gate before adding a chip there. A test that an overlay names its host must
  COUNT occurrences (two, one being the row behind it): a bare `contains` passed with the fix
  reverted, and an adjacency match on `{id} @host` fails for the long id that mattered.

### The list is grouped by MACHINE, ordered by last active, and state is on the row

- **Decision** — a section of the SESSIONS list is the machine a session lives on: this one first,
  then each host by name, derived from the rows present (`row_groups`). Inside a section the order
  is NEEDS-ATTENTION first, then most-recently-active, with a never-reported row last. The retired
  sections were urgency (`NeedsYou → Autopilot → Standard → Paused`); a session's state is now
  carried by its own state word and hue, plus a `· N need you` count on its machine's header. The
  host is named in three places — that header, the preview head of the selected row, and any
  overlay that acts on the session — never on the row.
- **Evidence** — the user asked for it after running a ten-session fleet on one devbox: the four
  urgency sections scattered one machine's sessions across all of them and answered "what is wrong"
  rather than "whose box is this". The host and activity keys fall out of the standard orderings,
  which is why they are spelled as they are: `Option<String>` puts `None` before `Some`, so local
  sorts above remote for free, and `Reverse(Option<Epoch>)` puts the largest timestamp first and
  `None` last. Rendering it against that fleet — not a test — caught the row's `@host` chip becoming
  27 columns of repetition on each of ten rows under a header that already said it, having evicted
  the engine and the cadence; dropping it brought both back (`needs you [A] · claude  2h`).
- **"AN ATTENTION ROW IS NEVER SCROLLED OUT OF SIGHT" WAS NEVER IMPLEMENTED** — and the first cut of
  this entry cited it as the reason a needy-first sort key was unnecessary, which was false twice
  over. `ls.select` is the list's only scroll control and ratatui scrolls to the SELECTION alone.
  The old urgency sections put a needy row at the top of the LIST, which is not the screen: with the
  selection below it, it scrolled away then too. Measured after review: eight sessions in the
  15-row stacked tier, selection on the last row — the needy row AND its section header are off the
  top, with needy-first sorting in place. A viewport shorter than the distance between two rows
  cannot hold both, so the claim is unachievable in general. `docs/SPEC.md` said MUST and now says
  what the code does; `AGENTS.md` carries the negative result so it is not re-added.
- **Rejected, and declined again later** — COLLAPSING THE PAUSED TIER to one line per machine
  ("9 paused, newest gpubox 1w", expandable). Offered after seeing a fleet that is nine paused
  rows out of ten, where about 27 of 30 lines are dormant; declined. Do not re-propose it as an
  idea - it has been looked at with the real fleet in view. Also moot: defaulting an unlabelled
  host's display name to the hostname's first component, since a LABEL is the intended mechanism
  and setting one gives `@devbox` immediately.
- **Rejected** — leaving the order purely by activity. The user asked for last-active, but a needy
  row with a stale `last_activity` sorted LAST in its section, which is the opposite of the
  product's one job; needy-first inside the machine is one `then_with` and costs nothing. Also
  rejected: an offset nudge to force a needy row on screen — a second scroll authority fighting
  `ls.select`, for a guarantee a short viewport cannot keep. And rejected: leaving the chip on the
  row for a section scrolled past its header — the preview head answers that for the row the human
  is on, at no cost in list columns.
- **Consequence** — the needy COUNT is the accounting that replaced the `NEEDS YOU` group, so
  `group_header` sizes its tail FIRST and the machine name is what shortens. BOTH ARMS must honour
  the budget: the first cut left `THIS MACHINE (n)` a fixed literal, so at `MIN_W` ratatui clipped
  the count off the one section every user has, and routed the host arm through `host_chip`, which
  returns EMPTY below its floor, so a narrow remote section read `" (3)"` and named no machine. The
  header now uses `truncate_left(host_name(..))`, which has no floor. Verified by render at 28, 34
  and 44 columns against a real host: the count survives all three; at 28 the name is down to `@…`,
  which still distinguishes a remote section from `THIS MACHINE`, and that is the floor accepted.
  Lineage also became unconditional in practice — a spawn happens on its parent's machine, so the
  two are never in different sections, and `row_depth`'s "ancestor outside the group" arm is now
  reachable only from registry data a spawn cannot produce. `RowGroup`, `ROW_GROUPS` and
  `Posture::sort_rank` are gone; `row_group` is `v.host.as_deref()`.
- **A NEW INSTABILITY, recorded not fixed** — `last_activity` moves a row to the top of its machine
  every time its agent writes state, which is every poll. The old posture key changed rarely. The
  `refresh` keep-the-selected-id guard protects the cursor, but `j` then `Enter` can still land on a
  row the eye did not pick. Needy-first blunts it for the rows that matter. If this bites, the fix
  is a sort epoch that only re-ranks on a cadence, not a change of key.

### A paused row does not want a human, and one predicate says so

- **Decision** — `render::row_wants_you` is `v.enabled && v.posture.needs_attention()`, and it is
  the ONE predicate behind the section header's `· N need you` count, `row_order`'s attention key
  and the row's loud glyph.
- **Evidence** — found by rendering the merged machine-grouped list against the real ten-session
  fleet, not by a test. `pmtui-codex` is PAUSED with a frozen `needs you` posture, so the new
  attention key lifted it to the top of its machine — above `gpubox`, which had moved eight weeks
  more recently — and the header read `2 need you` when only one row could be acted on.
  `display::status_category` has excluded a paused row from the status bar's needy chip since it was
  written, on the stated ground that "that count is a call to action about what is live", so the
  header was contradicting the bar two rows above it. The old `row_group` enforced the same
  precedence explicitly (`if !v.enabled { Paused }` came FIRST, commented "an explicit pause remains
  authoritative even if the frozen posture still needs attention"); the machine grouping dropped
  that arm and the precedence went with it.
- **Rejected** — counting a paused row and dimming it. The count is a call to action; a number a
  human cannot act on is worse than a smaller true one. Also rejected: reading the posture through
  `status_category`'s bucket numbers — a `u8` bucket is not a predicate, and the two would drift.
- **Consequence** — the header's count and the status bar's now derive from predicates that agree by
  construction. The row itself still says `paused` with its frozen question in the preview, so
  nothing is hidden. A test pins it and was checked by dropping the `v.enabled` conjunct.

### The poll asks the far tmux which panes exist, in a second plain invocation

- **Decision** — each poll makes TWO ssh calls over the one held master: the
  `message --list --json` listing (`list_argv`) and `tmux -L <socket> list-sessions -F
  '#{session_name}'` (`panes_argv`). Only a ZERO exit from the second is an answer.
  `HostSnapshot::panes` holds the set (`None` = could not be asked) and is replaced on EVERY
  successful poll; `App::refresh` resolves `None` as PRESENT and writes the result onto each remote
  row's `session_live`. `render::terminal_known_gone` is therefore `!v.session_live` for a remote
  row too, and `remote_view` seeds that field `true` rather than copying the wire's `live`.
- **Evidence** — this retires "NEVER TRUE FOR A REMOTE ROW", which existed because the ONLY signal
  was the listing's `live`, computed from `$TMUX` on the far side and so `false` for every row that
  crossed ssh; reading it told the user's `prototypes` it was offline while it was monitoring and
  mid-turn. The preview's capture was the honest answer but only for the SELECTED row, so an
  unselected remote row whose pane had died sat on "loading from the host…" for as long as it was
  looked at. Verified against the real host: `prototypes` draws `needs you`, and `gpubox` — paused,
  no pane — now reads "no agent running there — press Enter to resume it" instead of "loading".
- **ONE ROUND TRIP WAS THE FIRST DESIGN AND IT COST THREE DEFECTS**, all found by review, none
  visible to a green suite. Appending `list-sessions` to the listing behind a printed marker meant:
  a compound remote line, which needs a POSIX shell — `shq`'s escaping is itself csh-incompatible,
  so `sh -c` does not rescue it and a host whose login shell is tcsh answered `Unmatched` and lost
  EVERY row; the exit status of `a; b && { c; }` is the GROUP's, so a host with no `pmtui` exited 0
  and `short_error`'s `command not found` — the one thing the host column exists to show — was
  discarded; and a protocol separator sharing stdout with AGENT-AUTHORED session names and prose,
  which let a far agent name a session after the marker and truncate the listing. A second
  invocation over the held master is about 0.10s against a 2s poll: the handshake is the expensive
  part and `multiplex` already paid it, so the optimisation bought nothing and cost all three.
- **FOUR PLACES REFUSE TO TURN SILENCE INTO "EVERY PANE IS DEAD"**, which is the whole safety
  argument. Only a zero exit is an answer. `refresh` resolves an unknown set as present.
  `remote_view` defaults the field to present, so a remote view built anywhere but `refresh` cannot
  read as dead. And a set that matches NONE of that host's sessions is DISCARDED: ten sessions do
  not die at once, so a set naming none of them means the question went elsewhere — a `socket`
  mistyped in the hand-edited `pmtui.json` that happens to have a live server of its own, or a
  `tmux` that printed something else. Its cost is one real case: the LAST live session on a host
  dying reads as not known until another appears.
- **Rejected** — KEEPING the last pane set when a poll could not ask. That was the first cut and the
  safety direction is backwards: the rows are replaced every poll and the kept set is not, so a
  session that appeared since is absent from it and reads `offline` — the exact bug class this
  module has shipped twice. `unwrap_or(true)` is where the caution belongs. Also rejected: trusting
  a non-zero tmux exit as "no server, so every pane is gone" — true in principle, indistinguishable
  in practice from "tmux is not installed" or "ssh could not get there".
- **Consequence** — `display::status_category` gained a remote arm for a known-gone terminal: the
  header counted such a row `● running` while the row drew `○ offline`, because the arms below read
  a posture the FAR ledger froze and a turn-end signal that is `None` for every remote row. A local
  row keeps its own rule, since a missing local pane already arrives as
  `agent_working == Some(false)`. RECORDED NOT FIXED: the pairing is NAME-based — `refresh` computes
  `tmux::session_name` locally and compares it to names the far tmux printed. It round-trips today
  (both sides hash the stored root and sanitise identically), but any future change to
  `session_names.rs` becomes a fleet-wide false `offline` against a host that has not upgraded. The
  skew-proof form is for the far host to report its own name through `SessionSummary`'s one
  constructor, treating an absent field as not known.

### A paused row sorts below the live ones in its machine

- **Decision** — `row_order`'s keys inside a machine are: needs-attention, then ENABLED, then most
  recently active. The pause test is `enabled`, not `row_wants_you`, so a row paused mid-question
  is not lifted back up.
- **Evidence** — seen on the real fleet after the machine grouping landed: activity alone put a
  session paused a week ago above a live one that last moved a month ago, which reads as a ranking
  of attention while `paused` means nothing is going to move it again. ASKED AND ANSWERED BY THE
  HUMAN rather than decided here: the request was "organize by last active", needs-attention-first
  was already one deviation from that, and a second one is theirs to make. A test pins all three
  tiers and was checked by removing the key.
- **Rejected** — nothing real, and the first draft of this entry claimed otherwise. It said
  "`row_wants_you` for the sink" was rejected; `row_wants_you` IS `enabled && needs_attention`, so
  that is a byte-for-byte duplicate of key 1 and a no-op `then_with`. The pause-authority property
  credited to this key is delivered entirely by key 1's `enabled` conjunct, which the previous entry
  already settled — this key is irrelevant to it. The misattribution was repeated in five places and
  mattered under this repo's own rule: the next reader was told key 2 was load-bearing for pause
  authority and would have left key 1 alone on that basis, which is backwards.
- **THE TIERS DESCRIBE ROOTS, NOT EVERY ROW, and that is a REGRESSION this introduced.**
  `push_descendants` emits a root's children immediately after it with no tier test, so the sink
  places a row's ROOT and the subtree follows. Measured in-repo: a needy child of a PAUSED parent is
  drawn LAST in its machine with this key and second without it — and the previous entry calls the
  attention key "the whole implementation" of "a row a human must act on is never one they must go
  looking for". Reachable today by pausing a coordinator whose children still run, since a pause
  does not cascade. The mirror holds too: a paused child of a live parent is drawn ABOVE running
  rows. `a_paused_parent_drags_its_needy_child_to_the_bottom` pins both so the next reader meets
  them deliberately. ASKED AND ANSWERED: "a child belongs with its parent, and the status bar still
  counts the needy one". So lineage stays the stronger rule and the tiers describe roots — the
  recommendation on the table was to rank a parent by the most urgent session in its subtree, and it
  was declined. The fleet-wide `◐ N need you` in the status bar is what makes such a child findable,
  which is the same safety net the retired `NEEDS YOU` section's count was replaced by. Do not add a
  `row_order` key to change this without new evidence of a human missing a session: it is settled.
- **Consequence** — the order inside a machine now has three tiers rather than two for ROOTS, and
  `docs/SPEC.md` says so. The fleet this was found on cannot demonstrate it: it holds one live
  session, which is needy and therefore first anyway, and nine paused ones that keep their activity
  order among themselves. The unit test is the evidence, not a capture.

### The task lanes read most-wanted first

- **Decision** — `BoardColumn::ALL` is `NeedsYou, Working, Autopilot, Pending, Paused`. It was
  `Paused, NeedsYou, Pending, Autopilot, Working`.
- **Evidence** — seen while using the dashboard against a real fleet of nine paused sessions and one
  needy one: `2` opened on `PAUSED 9` and the session asking for a human was the SECOND lane, off
  the left of a narrow terminal's window.
- **WHAT THIS BUYS IS THE OPENING FRAME, NOT A GUARANTEE — and the first draft of this change said
  otherwise in four places.** `sticky_window_start` windows on the SELECTED lane, so a narrow board
  pages in BOTH directions: one `l` into `PAUSED` scrolls `NEEDS YOU` off the screen, and this
  change's own `board_viewport.rs` tests pin exactly that. The claim "the lanes that want a human
  survive a narrow terminal" was written into `docs/SPEC.md` as a normative guarantee, plus
  `README.md`, `docs/GUIDE.md` and two code comments; review falsified it with one keypress. All
  five now say the board OPENS on that order, which is true because the selection starts at index
  0 — and even that is not a guarantee, since `arrange_lineage` can put a paused parent carrying a
  needy child first.
- **Why it drifted** — `docs/SPEC.md` scoped "shows what needs attention first" to the SESSION view
  and said nothing about these lanes, so the two views were free to disagree. The spec now states
  the lane order and the paging direction.
- **Rejected** — sorting lanes by how many cards each holds. It moves the lane a human learned the
  position of, and a board whose columns reorder under you is worse than one whose first column is
  occasionally empty.
- **Consequence** — `tests/integration/ui_gallery.rs` walked to `PENDING` with one `l` press. It now
  loops, because horizontal navigation skips EMPTY lanes and the number of presses is therefore not
  a constant: a single `l` landed in `WORKING` and the settle wait then timed out on a pane that was
  in fact correct.

### A task card does not repeat its own name

- **Decision** — the card's summary row draws `work_summary` or nothing, and the row takes ZERO
  height when there is none.
- **Evidence** — the summary used to fall back to the row's LABEL, which the card's own title bar
  already carries, so every session without a task title printed its name twice. Seen on a real
  fleet where no session had one — which is the common case, since a title comes from `--title` or
  the create form. Reserving the two rows regardless was the first fix and only traded the
  duplication for two blank rows, so the constraint collapses instead.
- **Consequence** — NOT a shorter card. `CARD_ROWS` is still 9 and the last constraint is
  `Min(0)`, so the two rows move to the bottom of the card and the lane still fits the same number.
  Review caught this entry claiming otherwise, and the code comment claiming the blank rows were
  gone: they are drawn, just relocated. What is fixed is the duplication, which was the defect.

### The status bar and the row agree about a dead pane

- **Decision** — `status_category` buckets a row whose terminal is KNOWN gone as idle, on either
  machine. The local arm also requires `agent_working == Some(false)`.
- **Evidence** — the UI gallery's own 120x32 frame: `active-build` and `working-tests` drew
  `○ offline` while the bar said `● 2 running · ○ 8`. The `Running | Working | Monitoring` arm reads
  the POSTURE alone, and an agent-loop ledger freezes `Running` when its pane dies, so the bar
  counted work that had already stopped. After the fix the same frame reads `● 0 running · ○ 10`.
  `an_offline_row_is_never_counted_as_running` pins `row_offline` and `status_category` together and
  was checked by reverting the arm.
- **Why the remote-only form was there** — the previous entry argued a local row always arrives with
  `agent_working == Some(false)` from `merge_activity`, so the general form would only churn
  fixtures. The first half is right and is exactly what the local conjunct now tests; the conclusion
  was wrong, because the POSTURE arm below never consults that field.
- **Rejected** — dropping the local conjunct, so liveness alone decides. It re-buckets every fixture
  that leaves `agent_working` unset: measured at 8 failures across `board`, `chrome`, `display` and
  `rows`, and the first repair (defaulting the shared `view()` helper to `session_live: true`) moved
  the breakage to 8 DIFFERENT tests, including `fork_refusal` refusing `f` on a paused card. The
  conjunct is what `refresh` actually produces for a missing pane, not a second opinion about
  liveness.

### A task card names its own machine, and the dial yields to it

- **Decision** — the card's metadata line is `@host · folder · engine · dial`, the host is admitted
  FIRST, and each part after it is admitted only if it still fits. So a narrow card sheds the dial
  and keeps the machine.
- **Evidence** — asked for directly: *"The UI on task doesn't display useful information about host.
  I think we should have sth useful to understand where the coding session coming from similar to 1
  Session. we should sort them by host as well"*. The first implementation admitted the host LAST,
  after the folder, and was measured against the real devbox fleet: the 28-column `NEEDS YOU` card
  showed `@devbox · claude · auto` while every 26-column `PAUSED` card showed only
  `claude · standard` — `claude · standard` is 17 columns and leaves 9, and the chip needs 10 with
  its separator. The paused lane is where a real fleet keeps most of its rows, so the feature was
  absent exactly where it was needed. Found by using it, not by a test.
- **Why the card and not the section header** — a lane is a STATE, not a place. The rail can keep the
  host OFF a row because its SECTION carries it (that is its own decision, measured at 27 columns of
  repetition); the board has no host sections to inherit from, so the card is the only place the
  question can be answered.
- **Why not the card title** — the title bar has the room, and `overlay_title`'s shape was the
  obvious model. Rejected because it truncates the ID to pay for the chip: at 26 columns the id
  budget falls from 16 to 8, so `SoundTroopers` becomes `SoundTr…`. Identity is the one thing a row
  or card never shortens.
- **Rejected** — a row of its own on the card. There are spare rows only while a card has no task
  title, and the cards that HAVE one are the ones a human reads first.
- **THE BUDGET IS DYNAMIC, and the first version's fixed 18 columns was a second bug of the same
  shape.** Review measured it against the real UNLABELLED devbox target: `@…me-1a-0b1c2d3e` took
  18 of a 26-column paused card and the ENGINE went out with the dial, so a codex session was
  indistinguishable from a claude one. Nothing on the card, the lane or the cue names the engine, so
  it is the worst thing on that line to lose. The chip's budget is now what is left after the
  engine, capped at 18, which is what makes the ladder shorten a long target instead of evicting
  anything. The earlier measurement missed it because this machine's `pmtui.json` LABELS the host,
  and an 8-column `@devbox` left room for everything —
  `a_long_unlabelled_host_never_costs_the_engine` reproduces the unlabelled case at five lanes and
  fails on the fixed budget.
- **Consequence** — losing the DIAL costs little, but less than the first draft of this entry
  claimed: `AUTOPILOT` and `PAUSED` name it in their lane header, and `NEEDS YOU` and `WORKING` do
  NOT — their cues are `ACTION REQUIRED` and `IN PROGRESS`. Those are also the two lanes whose cards
  are widest, so the dial survives there in practice.
- **Consequence** — sorting needed NO code: the lanes filter `App::projects`, which `refresh` sorts
  with `row_order` (host first) and THEN runs `arrange_lineage` over — lineage reorders only within
  one host's group, so the grouping survives. `a_lane_draws_its_cards_in_projects_order` renders a
  board and pins the half the board owns; the first version of that test sorted a local vec and
  asserted `row_order` sorts by host, which pinned nothing.

### The UI gallery launched its panes after writing its registry

- **Decision** — `launch_gallery_panes` runs BEFORE `seed_gallery`, and the settle gate reads the
  state WORD (`offline [A]`) rather than the `○` glyph.
- **Evidence** — every row in every captured frame read `offline`, including the five whose panes the
  fixture really launches. A debug dump proved the names, socket and registry roots all matched and
  the panes were present on the agent socket for the whole run. The cause is that liveness is
  recomputed only on an IDLE tick — `after_input` suppresses it after a key, because it shells
  `tmux has-session` per project — and the registry was written first, so the one refresh that
  loaded the rows saw zero panes and baked `session_live: false` in. Every gate after it was
  satisfied by the frame already on screen, so the dashboard was never quiet for 500ms again.
  Verified both ways: a 1200ms sleep after the launch fixes it, and so does swapping the two calls.
  The product is NOT at fault — reproduced by hand outside the fixture, one row with one pane reads
  live — and a user cannot reach it, because any state-changing action refreshes itself and any
  500ms of quiet repairs the view.
- **Why it went unseen** — `await_pane("the settled fleet")` tested for `\u{25cb} <id>`, and `○` is
  ALSO the glyph an OFFLINE row draws. The predicate was already true on the dead frame, so it
  returned on its first poll and proved nothing — and, by returning instantly, denied the dashboard
  the idle tick it needed. A gate that cannot fail is worse than no gate: this one made a broken
  fixture look verified for every capture in the gallery's life.
- **Consequence** — the gate is renamed for what it PROVES, which review had to narrow twice: no
  DRAWN DRIVEN row is dead. `[A]` is the necessary discrimination, because the three never-launched
  `pending-*` rows legitimately read `offline [S]`; that leaves `hands-on` — launched but
  `Tier::Standard` — uncovered, and the later `PENDING 4` gate does not cover it either, since a
  MISSING pane yields `agent_working == Some(false)` at once and lands it in PENDING exactly as a
  settled one does. Only rows the viewport draws can be read at all, so at 80x24 two launched `[A]`
  rows are below the fold. Enough to catch this bug; not enough to call the fleet settled.
- **Consequence** — nothing in the gallery can catch a pane that dies MID-RUN, because after the
  first good refresh the key-driven chain still never idles; a future state that must be observed
  mid-run needs a gate that can fail. The walk to `PENDING` was a fresh instance of the same
  mistake — it stopped when the WORD "PENDING" appeared anywhere, which a 120-column board draws
  while the selection is still in `AUTOPILOT` — and now stops on a SELECTED Pending card, the same
  read its gate makes, with a settle after each press because the capture lags the keypress.
  `PENDING_MEMBERS` had to be corrected for either read to mean anything: it listed `monitoring`,
  which is seeded `Tier::Autopilot` and therefore never in that lane, so both the walk and the gate
  would accept a selection in the WRONG lane. Three CI round trips found these in turn, because the
  gallery runs a size matrix and only 120x32 was ever run here — run `--sizes 80x24,120x32`.

### A dashboard test builds its fleet without a poll thread

- **Decision** — `RemoteFleet::idle_for_test` builds the fleet with no poll thread, and the 18
  fixtures that built one directly use it. `App::new` is the only PRODUCTION caller of `spawn`;
  `src/remote/tests/fleet.rs` calls it 14 times on purpose, which is where the polling path is
  tested, so do not read this as "no test spawns".
- **Evidence** — `remote_gates::a_remote_row_says_loading_until_its_capture_answers` failed one CI
  run (47791007900) and passed the next two, with no change between them. The mechanism is a
  precedence, not a coincidence: `pane_gone` reads the poll's `HostSnapshot::panes` BEFORE the seeded
  preview, so once the thread answered, its set decided. And the set it wrote was GARBAGE, not
  absent: `stub_ssh` answers `*--list*` with the listing and EVERYTHING ELSE — `panes_argv`
  included — with its one-line session document at exit 0, so `panes` became a non-empty set
  containing no session name and `pane_gone` was true for every row. A test asserting "nothing is
  known yet" therefore held only while the thread had not answered. The fixture's own comment said
  "seeded as well as polled, so a test never waits on the thread", which named the hazard and then
  dismissed it. `a_polled_pane_set_answers_before_any_seeded_preview` now pins the precedence.
- **IT WAS NOT ONE FLAKE BUT THREE, all of the same shape — found by review, not by CI.** Each
  asserts a state that exists only while `!probed`, and `probed` is set on FAILURE too, before the
  match: `settings.rs`'s `the_host_list_draws_each_host_with_its_state` wants `connecting`,
  `remote_gates.rs`'s `a_composer_needs_the_host_to_have_answered` and `remote_ops.rs`'s
  `a_host_that_has_not_answered_yet_is_not_guessed_at` want "has not answered yet". All three were
  protected only by `CONNECT_TIMEOUT_S` outlasting them. Two more tests get STRICTER: the garbage
  pane set made `pane_gone` true regardless of their own `seed_pane_gone_for_test`, so
  `a_remote_row_whose_far_tmux_refused_the_pane_says_so_rather_than_loading_forever` and
  `an_enabled_remote_row_with_no_pane_is_not_told_to_press_enter` passed with their seed deleted.
- **Also** — a spawned fleet runs REAL ssh from a unit test, and the live case is not the obvious
  one. FOUR fixtures used `RemoteHost::new("devbox")`, which is whatever the running machine's
  `~/.ssh/config` says; measured here, there is no `Host devbox` alias and the name does not
  resolve, so it fails at resolution and costs nothing. The one that reached the network is
  `settings.rs`'s `RemoteHost::new("192.168.1.40")`: a private LAN address, where ssh attempts a
  real TCP connect and blocks for the whole 8s `CONNECT_TIMEOUT_S` on any machine — and answers
  instantly on a LAN that has a device there, which is what made its `connecting` assertion fragile.
  So "latent, not active" belongs to `devbox` and NOT to that one; the first draft of this entry had
  it the wrong way round.
- **STILL OPEN, and not fixed here** — `RemoteFleet::add` spawns a poll thread of its own, so
  `settings.rs`'s `the_hosts_row_adds_a_target_through_its_field` and
  `a_host_can_be_relabelled_retargeted_and_removed` still send real ssh to `box.invalid` and
  `other.invalid` through `App::add_host`. Harmless (the names cannot resolve) but it is the same
  shape, and closing it needs an injection point rather than a constructor.
- **Rejected** — waiting for `probed` before asserting. It makes the test depend on the thread it
  should not have, and the "not known yet" state is exactly the one that disappears once the thread
  answers, so there is no instant at which a wait would leave it true.
- **Consequence** — 18 fixtures stop spawning a thread each, AND THAT COST COVERAGE: those threads
  were covering the poll's SUCCESS arm by accident, so `remote/fleet.rs` fell from 95.9% regions to
  94.0% — under the 95% per-file gate, which would have failed CI. Measured both ways with
  `cargo llvm-cov` before and after a stash. `a_spawned_poll_fills_its_hosts_snapshot` now tests
  that arm ON PURPOSE, with a stub `ssh` and a bounded wait, and the file is back at 95.6% regions /
  96.2% lines. THOSE FIGURES ARE COMPARATIVE ONLY: this machine has no `rustup`, so `cargo-llvm-cov`
  reads profiles with Homebrew LLVM rather than the LLVM rustc wrote them with, and the absolute
  numbers disagree with CI's — `tests/coverage_test.sh` exits 1 here while the same script is green
  in CI on the same commit. Use the local run to compare two trees with one tool, never against the
  95% bar. Incidental coverage from a racy fixture is the thing being traded away here, and the
  trade is only sound because the replacement is deliberate.

### The four local prompts refuse a remote row, and name the host

- **Decision** — `selected_brief` (`g`), `selected_directive` (`i`) and `begin_model_pick` (`e`/`w`)
  each call `refuse_if_remote` before anything else, so the refusal names the host and points at
  `Enter` or at running pmtui over there.
- **Evidence** — THIS IS A WRONG-MACHINE WRITE, not a bad status line, and the repo already wrote
  down the premise: `refresh` keys the selection on `(host, id)` with the comment *"Two hosts can
  hold a session with the same id … following the id alone could land the cursor on a different
  machine's session"*. All three helpers then looked the session up by `p.id == id` against THIS
  machine's registry. With no local namesake the human saw `<id> is gone from the list`, which names
  the wrong reason; WITH one, the overlay opened on the local session and a save wrote its
  `brief.md`, `directive.md` or `config.json` from the remote row's selection. Proven rather than
  argued: `a_local_session_sharing_the_remote_rows_id_is_not_edited_instead` seeds a local `alpha`
  beside the remote `alpha`, and with the gates reverted the status is `ready` — the goal overlay
  OPENED on the namesake.
- **`AGENTS.md` ASKED FOR THIS** — "NOT the model picker — `e`/`w` read the LOCAL registry and
  refuse a remote row before it opens, which is the 'a prompt is local' family, so fix that gate
  before adding the chip there." So the behaviour was already decided and only the gate was missing.
  That is the OVERLAY bullet; the "FOUR bugs of exactly that shape have shipped" sentence is in a
  DIFFERENT bullet and a different failure mode — those four defeated a DELEGATING submit with a
  local lookup, and these five have no delegation to defeat. The first draft of this entry merged
  the two.
- **AND IT CORRECTS AN EARLIER ENTRY OF THIS LOG.** The entry above ("AN OVERLAY THAT ACTS ON A
  SESSION NAMES ITS HOST") states in the present tense that "`begin_model_pick` reads the LOCAL
  registry and refuses a remote row before the picker opens". That was NOT true when written and is
  true only now. This log is append-only, so it is said here rather than there.
- **THE REFUSAL TAKES A NOUN, and the first draft handed it a sentence.** `refusal` formats
  `"{what} belongs to {host} — …"`, while `what` on these helpers is the fragment their other
  messages use ("g edits a session's goal"), so the live fleet printed "i sets a session's directive
  belongs to devbox". Caught by pressing the key on a real remote row, not by the suite — the test
  asserted only that the host was NAMED, which the broken fragment satisfied, and now asserts the
  whole phrase. `refuse_if_remote` still does not say in its own signature that it wants a noun
  phrase, which is why the next gate will reach for `what` again.
- **THREE HELPERS, FOUR KEYS** — the first attempt gated `selected_brief` and `begin_model_pick` and
  was INCOMPLETE: `i` does not go through `selected_brief`, it has its own copy in
  `selected_directive`. The test caught it; a gate per key would have missed it, and a gate per
  helper is what the shape actually needs.
- **Rejected** — delegating these the way `p`, `d`, `R`, `m`, `c`, `s`, `r` and `f` are. There is no
  `pmtui session` verb for a goal, a directive or a model, so delegation would mean designing three
  new ones; and `AGENTS.md` already chose refusal for `e`/`w`. Refusal is also honest: the far
  dashboard owns those files.
- **THE PREVIEW WAS THE WORST SITE AND HAS NO KEY.** `render_preview` ran the same id-only lookup,
  so a namesake made the frame read the LOCAL marker, ledger and checkpoint, draw the LOCAL pane's
  transcript under a head chipped `@devbox`, and `fit_agent_pane` RESIZE that session's tmux window
  (flipping it to `window-size manual`, the hazard `attach_argv` exists to undo). `j`/`k` or a click
  is enough, so no gate in an action could catch it; it is gated on `v.host.is_none()` at the
  lookup. LIVE, not hypothetical: `personal-wiki` exists on this machine AND on the devbox, both
  `agent_loop`. Both are Standard today, so `g`/`i`/`e` hit their dial refusal first — but `w` has
  NO tier gate, so `w` on that remote row was rewriting the local session's `worker_model`.
  PROVEN IN A TEST, NOT ON THAT PAIR: driving the real fleet with both rows present showed the same
  frame either way, because the devbox `personal-wiki` does not arrive as `Mode::AgentLoop` in the
  view, so `loop_entry` was `None` regardless. The reproduction is
  `the_preview_of_a_remote_row_ignores_a_local_namesake`, which seeds the local session's
  `needs-you.json` with a sentinel status: with the gate reverted the frame draws
  `current  LOCAL-NAMESAKE-MARKER` under a head chipped `@devbox`. The FIRST version of that test
  asserted the remote arm's wording instead and passed with the gate reverted — `preview_log_source`
  reaches the same "no agent running there" for a dead local pane.
- **THE CHIPS WOULD HAVE LIED.** Four of these keys published a chip on a remote row and now always
  refuse, and `w` published on EVERY remote row at every tier — a clickable promise, which
  `Applies`'s own doc forbids. `Applies::LocalAutopilot` and `LocalAgentLoop` are new variants
  rather than a conjunct on the shared ones BECAUSE `c` and `r` share those and ARE delegated: a
  blanket gate would have hidden two working chips. `v` had the same defect before this change and
  is fixed with them.
- **Consequence** — `g` and `i` still refuse an UNDRIVEN row FIRST, which is why both new tests set
  the remote row to Autopilot: on Standard the dial's refusal fires before the host's and the
  registry lookup is never reached. `e`'s gate sits ABOVE its dial check (it reads the tier from the
  local `config.json`), so a remote STANDARD row answers "why not here?" two different ways: `e`/`w`
  name the host, `g`/`i`/`c` name the dial. Not uniform, and not worth forcing.
- **STILL OPEN at the time of this entry, same family** — `begin_task_create`, `open_board_session`,
  `choose_switch_result`, the switcher's label and `preview_capture`. All of them are closed by the
  next entry; `agent_pane_fit` turned out to need nothing. See "A row is named by `(host, id)`".

### A row is named by `(host, id)`, never by its id alone

- **Decision** — `RowKey = (Option<String>, String)`, and it is the only way to name a row.
  `delegate_for_id`, `UiMode::Confirming`, `UiMode::Renaming`, `UiMode::EditingCadence`,
  `ConfirmTarget::Remote`, `remove_project`, `restart_agent`, `select_project_index`,
  `confirm_row_is_driven`, `SwitchItem`, the board's click targets, the quick-switcher's commit,
  `message_drafts`, `needy_notified` and `PreviewCapture` all carry it; the create form's prefill
  takes only a LOCAL selection. `refresh` already kept the selection this way, and
  `select_project_index` — the function a click and a switch actually commit through — did NOT.
- **THE DESTRUCTIVE ONE WAS `delegate_for_id`, and the first draft of this change stopped one
  function short of it.** It took an id, and `row_order` leads with `a.host.cmp(&b.host)` where
  `None < Some(_)`, so on a collision it found the LOCAL row every time — never intermittently —
  read `host: None`, and answered "not remote" with no status at all. Every delegated verb then ran
  its LOCAL path: `p` paused the namesake and killed its agent, `R` restarted it, `m` and `c` wrote
  its `config.json` and `control.json`, `--answer` and `Enter`-on-paused and `f` did nothing
  silently, and `d` purged the namesake's `.project-state/sessions/<seg>/`, deleted its resume
  marker and dropped it from this registry — while the remote session went untouched and its row
  stayed on screen. Unrecoverable local state loss with no warning. `confirm_target` KNEW the host
  and `UiMode::Confirming` discarded it, so the action re-derived it from the id; `SendTarget`
  carries a host for exactly this reason. Live on this machine, where `personal-wiki` exists both
  locally and on the devbox. `a_delegated_verb_on_a_collision_reaches_the_host_and_not_the_namesake`
  reports `status: "ready"` and a `false` return with the pair reverted.
- **Evidence** — an id is unique within ONE registry, and a remote row brings its own, so
  `position(|v| v.id == id)` took the FIRST match — the local row on a collision. Live on this
  machine: `personal-wiki` exists locally AND on the devbox. Consequences, in order of how quietly
  they happened:
  - `preview_capture` was keyed by id alone, so two rows sharing one shared the entry and a LOCAL
    pane's text could be served as the remote row's preview. For a local-vs-remote collision this
    still needs a local entry to produce the view that stamps the cache; between TWO REMOTE HOSTS it
    needs none at all, which is the sharper statement and also the case `host_of` gets actively
    wrong.
  - `open_board_session` selected the local row when a remote CARD was clicked, so the next verb
    acted on a session the human had not picked.
  - `choose_switch_result` did the same from `/`, and `begin_switcher` labelled the remote row with
    the LOCAL namesake's directory — the one column that tells two same-named sessions apart, saying
    the wrong thing about the one you were about to choose.
  - `begin_task_create` seeded the create form's engine, worker model and DIRECTORY from the local
    namesake. Visible before submit, so the least harmful of the five.
- **`agent_pane_fit` NEEDED NO CHANGE, and the review's list said it did.** `fit_agent_pane` is only
  called inside the `loop_entry` arm, which the previous change gated on `v.host.is_none()`, so its
  key can only ever hold local ids — and those are unique within one registry. Adding a host there
  would have been dead complexity defended by a comment nobody could falsify. Checked the one caller
  rather than implementing the list as handed over.
- **AND A FIFTH REVIEW FOUND THE ENUM ITSELF HALF-DONE.** `delegate_for_id` built its status from
  the far `detail` and then returned `Sent` WITHOUT EVER READING THE EXIT CODE. Exit 3 is the far
  registry lease contended — "ask again under the SAME arguments; nothing was written" — and 1, an
  older pmtui's 2 and ssh's own 255 did not do the verb either; all four read as "removed", so
  `remove_project` discarded the row's unsent draft under a status line saying the removal had not
  happened. `Sent` is gated on `Some(0)` now, which is what `deliver_remote` five lines away had
  always done ("saying 'sent' for a refused send is the one outcome that must never happen here").
  It was the ONE remote caller not following that rule. The hole affected every delegated verb;
  `d` is only where it currently cost something, so any future post-delivery cleanup elsewhere
  would have inherited it silently. `a_far_side_failure_keeps_the_draft_it_did_not_deliver` uses a
  stub ssh that answers a well-formed document and exits 3.
- **`pending_fork` HAD THE SAME NO-KEY SHAPE as `pending_attach_loop`**, and it carries the row
  now. `f` queues, the next frame draws "forking", `run_pending_fork` runs it — a whole frame for
  `refresh` to clamp the selection onto a namesake on the other machine. There is deliberately no
  production `fork_selected` any more: reading the selection in the action IS the bug, and the
  surviving `fork_selected` is `#[cfg(test)]`.
- **THE REVIEW'S DIRECTION FOR THAT ONE WAS WRONG, and checking beat accepting it.** It described a
  queued REMOTE row drifting onto the local namesake and forking THIS machine. But `request_fork`
  delegates a remote row IMMEDIATELY and never queues it, so `pending_fork` only ever holds a local
  row — the reachable path is the mirror: queued LOCAL, selection lands on the remote namesake, and
  the fork is sent to the FAR host under a gesture aimed at this one. Confirmed by revert, which
  delegated `--fork` to devbox. The fix closes both directions; the test pins the reachable one and
  says so.
- **`Binding::applies` said "Only consulted for `Scope::Normal`" and that was false** —
  `scope_chips` consults it for `Scope::Board` too, which is the line the Board `v` fix rests on.
  A doc that denies the mechanism its own fix depends on is how the next change reverts it.
- **Checked and NOT changed, from the same review:** every `Refused` site sits above the
  `Command::new`, so nothing was attempted either side; `restart_agent`'s `initial_message_retries`
  and pmd cycle sit BELOW its remote return, so a far-side failure costs nothing locally;
  `tidy_empty_state_dirs` is in `session_ops` and correctly runs only on the local path; no twin
  pending field re-resolves a row (`pending_remote_attach` carries built argv, `pending_send` a
  `SendTarget`, `pending_chat`/`pending_create_chat` their own labels); and of the five local-only
  verbs only `v` has a binding outside `Scope::Normal` — all 82 bindings were enumerated.
- **Rejected** — making `ProjectView::id` carry the host, or interning a composite id string. Both
  would put the host into every log line, status message and file path that an id reaches, and the
  id is what the far machine knows the session as. The pair stays a pair.
- **AND THE WARNING WAS SILENCED BY THE SAME DEFECT.** `host_of` resolved the dialog's host chip by
  id, so a delete confirmation for the devbox row rendered `Delete personal-wiki?` with NO machine
  named — reading identically to a local delete, which is the one moment a human most needs the
  host. `confirm_row_is_driven` had it too, so the restart dialog promised a pmd cycle from the
  LOCAL row's mode and tier. Both take the pair now. `host_of` survived the first cut for the two
  overlays whose mode carried no host (`Renaming`, `EditingCadence`), since passing them
  `(None, id)` would have dropped the chip from a legitimate remote rename. Once those modes
  gained a host (below), its only callers left were `g` and `i`, which REFUSE a remote row — so it
  could only ever return `None`, and it is DELETED rather than kept as a lookup with a shortcut
  comment defending it. The two call sites pass `None` and say why.
- **`select_project_index` WAS ALREADY REACHABLE — `j`/`k` reach it through `move_sel`**, so the
  claim that this change exposed it was wrong. It compared ids alone, so moving between two
  machines' rows of one name read as "unchanged" and `reset_selection_context` never ran — the
  previous row's `detail_scroll`, its `detail_max` and an auto-open armed on it all carried over,
  for anyone who pressed `j` across the section boundary. `PreviewCapture.host` therefore
  stays LOAD-BEARING: it is what kept the stale scroll from also serving the previous machine's
  transcript, and both keys are needed.
- **THE FIRST FIX OF THIS ENTRY WAS ITSELF INCOMPLETE, and review reproduced the data loss on it.**
  `delegate_for_id` answered `false` for "no such row" exactly as for "this row is local", and
  `remove_project` reads `false` as "do it here" — so a far row that left the listing between the
  confirmation and `y` sent `d` down the LOCAL path with the REMOTE id, and `session_ops::remove`
  found the namesake in this registry and purged it. Only a local registry ENTRY is needed, not a
  local row: that function reads the registry, not `App::projects`. The status line said
  `removed alpha`, indistinguishable from a successful delegation. A remote key with no row now
  returns `true` with "gone from <host>'s list", which leaves `(None, id)` untouched so every local
  path is unaffected. `a_remote_row_that_left_the_listing_never_falls_back_to_the_namesake` holds it.
- **AND THE THIRD REVIEW FOUND THE SAME CLASS ONE LAYER UP, IN `R` AND `c`.** `UiMode::Renaming`
  and `UiMode::EditingCadence` carried no host, so `submit_rename` and `submit_cadence_edit`
  re-read `self.selected_view()` to decide whether to delegate — and `refresh` runs on every idle
  tick while a prompt is open, CLAMPING the selection onto a neighbour when the far row leaves the
  listing (`app/refresh.rs`). The local namesake sorts immediately before the remote one, so the
  clamp lands on it: `Registry::update` then renamed THIS machine's session under the remote id,
  and the cadence write materialised a `.project-state/sessions/<local-seg>/control.json` for a
  session the human never touched. Reproduced as `renamed alpha to ZZDRIFTED`. Both modes now
  carry `host: Option<String>` and the submit delegates on the host THE PROMPT CAPTURED — the same
  separation `UiMode::Confirming` already has, and the reason `SendTarget` has always had one.
  `a_prompt_opened_on_a_remote_row_never_writes_this_machine_when_the_selection_drifts` loops over
  both verbs, replaces `App::projects` with only the namesake while the field is open, and asserts
  the local entry is untouched.
- **THE SWITCHER NAMES THE MACHINE TOO.** `SwitchItem` already carried the host for the commit, but
  the result row drew only `label · id · root`, so two machines' rows of one name read as two
  identical lines at the moment of choosing between them. `render::host_chip` is reserved out of
  the row BEFORE the root (the root is the long field and yields), the same discipline
  `group_header` uses for its needy count. AGENTS' "an overlay that acts on a session names its
  host" covers this overlay; it was the one that did not.
- **FOUR MORE SITES CAME OUT OF THE SAME REVIEW**, and none was a selection: the composer band
  re-looked-up its label and chip by id while `SendTarget` already carried the host (it now reads the
  target); `message_drafts` was keyed by id, so a draft written for one machine opened in a send
  aimed at the other and closing the remote row discarded the local namesake's text;
  `needy_notified` was keyed by id, so a local needy row SWALLOWED the devbox row's escalation
  entirely — a notification nobody ever saw; and `host_of_row` re-derived a host the mode already
  held, returning `None` for a vanished row and so dropping the chip at the exact moment the race
  above needed it. It is deleted; the overlay reads `host` from the mode.
- **AND A FOURTH REVIEW FOUND THREE MORE, ONE OF THEM CREATED BY THE SECOND FIX.** Making
  `delegate_for_id` answer `true` for a remote key with no row stopped `d` purging the namesake,
  but `remove_project` reads that one `true` as "it was removed" and runs the whole delegated
  branch — which DISCARDS the row's unsent composer draft. So a far row that merely left one poll
  deleted prose the human had typed, under a status line saying nothing happened; against AGENTS'
  "drafts clear only after successful delivery or removal". The answer is `Delegation`, a THREE-way
  outcome: `Local` (do it here), `Sent` (it reached the host), `Refused` (a remote row, nothing
  attempted — no row, host unconfigured, or host silent). Collapsing `Local` with `Refused` caused
  the first bug and collapsing `Sent` with `Refused` caused this one, which is the argument for
  three arms rather than a second bool. Every other caller asks `is_remote()`.
- **A QUEUED ATTACH LOCKED WHATEVER WAS SELECTED WHEN IT DRAINED.** `pending_attach_loop` carried
  only the tmux pane name, and `pending_attach_context` re-derived the `ProjectPaths` from
  `selected_view()` plus an id-only registry lookup — a frame later, because
  `drain_armed_first_chat` queues from inside `refresh` and `drain_events` runs before
  `drain_terminal_requests`. One `j`, or a `refresh` clamp, and the attach took the LOCAL
  NAMESAKE's `input.lock` and wrote its attach-intent marker while handing the terminal to the
  queued pane: the pane the human was typing in was left UNLOCKED for pmd, which is the one
  invariant AGENTS calls absolute. It also deferred an idle session's wakes, and for a drifted-to
  row with no local entry it dropped the attach entirely while blaming a row never involved. The
  field is `(id, session)` now — `pending_create_chat` beside it already carried its own label for
  this reason. PRE-EXISTING, not introduced here; the existing test
  `attach_requests_resolve_the_selected_registry_entry_and_report_missing_rows` CODIFIED the old
  behaviour in its name, and is rewritten rather than kept.
- **The Board keybar kept `v Audit` on a remote row.** The Normal-scope `v` moved to
  `Applies::LocalAutopilot` in the previous change and the Board-scope one did not, so the Board
  bar published a clickable chip for a key that can only refuse. The existing pin reads only the
  NORMAL bar. Both are `LocalAutopilot` now.
- **`submit_answer` is the prompt that still reads the selection, and it is deliberate.** It takes
  the id, host, stop and mode from ONE `selected_view()` read so they cannot name different
  machines, but it then called `delegate_if_remote`, which reads the selection AGAIN — a fourth
  read. It delegates on the captured pair now. The residual exposure is the stop id, and that is a
  real inconsistency worth naming: `src/job_engine/marker.rs` mints `stop-{project_id}-{i}-{gen}-
  {now}` with NO uuid while `stops.rs` includes one, and `project_id` is identical on both machines
  in a collision — so two namesakes blocking in the same second at the same generation and index
  mint the same stop id. NOT FIXED HERE: the id format is persisted and matched in the ledger, so
  changing it needs its own change with migration evidence.
- **Rejected: widening `UiMode::Answering` to carry `(host, id)`** like `Renaming` and
  `EditingCadence`. The one-read capture plus the captured-pair delegation closes the same hole for
  one line instead of a mode change and ~30 test call sites, and the stop-id guard it rests on is
  the thing actually worth fixing.
- **Rejected: a comment explaining why `create.rs` and `forking.rs` are safe.** Review found their
  comments claimed "the row is necessarily local", which is true of the ID but says nothing about a
  remote NAMESAKE sorting ahead of it — they were safe only because `row_groups` emits this machine
  first. Both now say `view.host.is_none() && view.id == id`, which is shorter than the comment and
  survives a future "group by host" preference.
- **Consequence** — `RowKey` exists because clippy refused the bare tuple in `board_hits`
  ("very complex type"), and the alias is better: it gives the concept one name and one place to
  explain why an id alone is not an address. SIX tests in `src/bin/pmtui/tests/remote_gates.rs` pin
  the family — the delegated verb, the vanished remote row, the drifting prompt, the draft and the
  escalation, the click and the switch, and the create prefill with the capture cache — plus
  `two_machines_sharing_one_id_are_told_apart_by_their_chip` in `tests/switcher.rs`. EACH was
  checked by reverting its own production change. Three of those
  assertions were VACUOUS in the first draft — the switcher's root (every root is empty under
  `app_with`'s `/nonexistent` registry), the create form's dir (it defaults to the cwd, not empty)
  and the capture cache (a hand-written `depth: 0` never matches a geometry-derived key). Each was
  caught by reverting the production change and watching the test pass anyway.

### A skill names the cross-host address its command accepts

- **Decision** — `pmtui-message` documents `id@host` beside the bare id, the `--reply <token>`
  form a cross-host envelope asks for, and the one-hour invitation. `pmtui-spawn` and the
  coordinator state that no command hands WORK to another machine, and route such a part to the
  human through the marker.
- **Evidence** — the address was in `--help` alone. An agent working from the skill sent a bare
  id to a devbox peer, read the refusal as "cross-host is unsupported", and repeated that to its
  human, who corrected it twice. A skill is what an agent reads first, so a capability absent from
  it is absent in practice.
- **Rejected** — leaving it to `--help`: nothing tells an agent to read help for an address form
  it does not know exists. And "ask a peer on that machine for the work", which the first draft
  said: the peer's own `pmtui-message` skill tells it not to run a command or change a file
  because a peer asked, so the advice steered agents into a path built to refuse. In the
  coordinator it also left a request with no result in `in_progress`, which nothing ever retires.
- **Consequence** — `spawn` is still local only, and an agent has no way to put work on another
  machine. That is a missing feature, not a skill gap: a cross-host spawn is its own change.

### `^X^E` on a far goal returns its text to the field, rather than refusing

- **Decision** — `^X^E` in the goal composer of a row on another machine opens `$EDITOR` on the
  buffer, and the drain (`BriefEditTarget::RemoteSession`) puts the result back INTO the goal
  field and runs `submit_goal_edit` — the same submit `Enter` runs, so it delegates `--goal`, and
  after `m` the dial, in that order. An empty or all-comment save sends nothing and, from `m`,
  arms nothing. The `Applies::LocalOverlay` chip gate and the key line's far-row variant are gone.
- **Evidence** — a human steering a devbox session hit "$EDITOR cannot reach devbox" and asked
  for the chord. The refusal's reason was that the editor path ended in a write to THIS machine's
  `brief.md`; returning the text to the field removes that write instead of the chord. It is the
  pattern `s` already used (`finish_pending_send` puts the text into the field and submits).
- **Rejected** — fetching the far `brief.md` to seed the editor: no verb reads it, and the
  composer already opens empty and says so. A separate delegating write in the drain: a second
  route to `--goal` would have to repeat the empty-save, goal-before-dial and failed-goal-no-dial
  rules the field's submit owns.
- **Consequence** — the remote goal composer and its editor cannot disagree on what is sent,
  because there is one submit. `docs/SPEC.md` also stopped listing the goal among the controls
  that refuse; that line was stale since `g` was delegated on 2026-12-08.

### A status line names a session by its label, and the id stays in the CLI

- **Decision** — every dashboard status line names a session by `App::shown_name(host, id)`, the
  label the list, titles and overlays draw. Wording built where only the id is known
  (`session_ops`, which the CLI's JSON `detail` shares; a far host's `detail`; `send.rs`'s receipt)
  is renamed at the dashboard's boundary by `naming::lead_with_name`, which swaps a LEADING whole-
  word id. A line about a row gone from the list keeps the id. The CLI and JSON are unchanged.
- **Evidence** — the 100x28 gallery: selecting the row drawn as `Release Gate` printed
  `selected needs-review`, an id the screen never showed. About 110 sites across 15 files did the
  same. The human chose this scope over fixing only the switcher.
- **Rejected** — threading a display name through `session_ops`: its wording is the JSON
  `detail` agents read, and an agent addresses a session by id. Substituting at render time: the
  status is plain text by then, and a blind replace would rename an id inside an unrelated word.
- **Consequence** — a test of a status line MUST use a row whose label differs from its id and
  assert the id is ABSENT. Every existing fixture had label == id, which is why no test failed
  when the sites were converted and why none would catch a site reverting.

### `n` creates a session on another host through `session --create`, sharing one create core

- **Decision** — the create form has a Host row (shown only when `pmtui.json` names a host,
  defaulting to the selected row's machine and that row's far folder). A remote host delegates
  `pmtui session --create '<CreateSpec JSON>'`; that host's pmtui runs `create_core::create`, the
  same core `n` now uses locally, then starts a Standard row with `launch::start_undriven`. The
  document's `id` is the new row's. The far directory must already exist; a refusal keeps the form
  open with every field intact.
- **Evidence** — a human pressing `n` on a devbox row got a LOCAL session. Only the owning host may
  write its registry, so the only correct route is that host's own pmtui, as for every other
  delegated verb. A real-binary run against a stub-ssh second fleet created the far row with its
  tier and goal while this machine's registry stayed empty.
- **Rejected** — flags per field (`--goal`, `--message`, `--tier` are already verbs, so the parser
  would need a create mode); a far `mkdir` (no one there to confirm it, and the local dashboard's
  offer would make the folder on the wrong disk); the far side starting a pmd for an Autopilot row
  (a CLI on somebody else's machine may probe for one, never start one — the `--restart` rule);
  a spawn request (that needs a dashboard running on the far host).
- **Consequence** — `CreateSpec` is a wire format: `deny_unknown_fields`, so an older far host
  refuses a field it cannot honour. A far pmtui that cannot read the request answers a
  `"command":"session"` document with `state: "usage_error"` (no `--create` yet, or a spec field it
  lacks); this build only sends a spec it wrote itself, so the dashboard reads THAT STATE as
  version skew and says "needs a pmtui update" — by the contract, never by the wording. A far pmtui
  that predates `session` entirely is told apart the usual way (no such document). Model choices
  still come from THIS machine's CLI catalog.
- **Consequence, from review** — a create seeds its state dir BEFORE the registry push, so a
  contended lease (exit 3, "nothing was written") or an id another pmtui took meanwhile used to
  leave an orphan dir; both now purge it, and the id is re-checked under the lease. A
  not-started far agent points at `r`, never Enter, which attaches on an enabled far row.
### The rules move to `docs/DESIGN.md` and `docs/INTERFACES.md`; AGENTS.md keeps the short list

- **Decision** — the long invariant sections and Code Organization move word for word to
  `docs/DESIGN.md`; the Spawn, Message and Session command surfaces, with their exit-code tables,
  move to `docs/INTERFACES.md`. `AGENTS.md` keeps how to develop here plus a short "Invariants That
  Bite" list, each bullet linking to the section that states the full rule. All three files carry a
  Table of Contents in the style of `docs/SPEC.md`.
- **Supersedes** — "AGENTS.md carries rules; the evidence lives here", which rejected moving the
  invariants out because a file nothing auto-loads is a file an agent chooses not to read. That
  risk is answered by the short list: the rules that stop data loss are still in the auto-loaded
  file, and each names where its detail lives. The module map (this file's charter) and the
  exit-code tables (the `ready` entry above) now live in `docs/DESIGN.md` §9 and
  `docs/INTERFACES.md`.
- **Why** — the human: "I feel like the AGENTS.md looks complicate then necessary. For the part
  that related to design and interfaces, we should have a file under docs. and in AGENTS.md, we can
  link them."
- **Evidence** — `AGENTS.md` went from 890 lines to 243. A script compared the old file
  against the union of the three new ones: every backticked identifier and every ALL-CAPS phrase is
  present, and every old line is present verbatim except renumbered headings, the reworded
  invariants preamble and three cross-references turned into links. A fresh reviewer found no lost
  rule and five over-broad summary bullets, which were corrected.
- **Rejected** — trimming the rules while moving them: the previous restructure showed that an
  edit for brevity drops constraints, so the move is verbatim and pruning is a separate change.
- **Consequence** — a changed rule is edited in `docs/DESIGN.md` or `docs/INTERFACES.md`; a
  short-list bullet in `AGENTS.md` changes only if the rule it summarises changes.
