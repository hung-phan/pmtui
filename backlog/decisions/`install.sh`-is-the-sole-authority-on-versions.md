---
id: decision-52
title: '`install.sh` is the sole authority on versions'
date: '2027-01-02T10:54:57Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Updates and self-exec" group in `docs/decisions.md`.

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
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

