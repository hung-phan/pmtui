---
id: decision-295
title: >-
  2026-12-30 — an install invalidates a displaced backup, because only the
  installer knows
date: '2027-01-02T10:59:43Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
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
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

