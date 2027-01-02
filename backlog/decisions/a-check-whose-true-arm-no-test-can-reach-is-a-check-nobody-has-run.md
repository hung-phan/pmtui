---
id: decision-327
title: a check whose true arm no test can reach is a check nobody has run
date: '2027-01-02T11:00:26Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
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
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

