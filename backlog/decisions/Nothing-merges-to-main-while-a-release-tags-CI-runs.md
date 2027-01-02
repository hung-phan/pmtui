---
id: decision-393
title: Nothing merges to main while a release tag's CI runs
date: '2027-01-02T12:03:20Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
The next push to main cancelled the tagged commit's run, and the release gate read that cancellation as a failure.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
After a release tag is pushed, no merge lands on main until that commit's CI has concluded. Recovery is to re-run that CI and then the release workflow, never to re-tag.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

