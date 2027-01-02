---
id: decision-380
title: A child lands its own commit and never forces git
date: '2027-01-02T12:03:06Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A forced or stashed checkout can destroy work the human has not committed, which is why each child integrates its own work.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A job commits on its own worktree and lands that commit onto the branch checked out when it started, only while that checkout is clean and attached; otherwise it leaves the commit on its branch and says so. It never stashes, resets, cleans, force-pushes or deletes locks, and uncommitted work is never deleted to tidy up.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

