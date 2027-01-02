---
id: decision-22
title: >-
  `restart_agent` is folded onto the core, and `pmd_ready` is the caller's
  answer
date: '2027-01-02T10:54:26Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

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
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

