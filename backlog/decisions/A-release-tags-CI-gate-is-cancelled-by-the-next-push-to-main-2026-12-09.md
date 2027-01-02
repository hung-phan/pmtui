---
id: decision-53
title: A release tag's CI gate is cancelled by the next push to main (2026-12-09)
date: '2027-01-02T10:54:58Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Updates and self-exec" group in `docs/decisions.md`.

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
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

