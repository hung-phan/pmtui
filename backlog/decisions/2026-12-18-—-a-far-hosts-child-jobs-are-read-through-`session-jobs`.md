---
id: decision-172
title: 2026-12-18 — a far host's child jobs are read through `session --jobs`
date: '2027-01-02T10:57:11Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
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
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

