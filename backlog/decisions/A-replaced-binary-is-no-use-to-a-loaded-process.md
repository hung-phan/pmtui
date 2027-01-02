---
id: decision-51
title: A replaced binary is no use to a loaded process
date: '2027-01-02T10:54:56Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Updates and self-exec" group in `docs/decisions.md`.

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
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

