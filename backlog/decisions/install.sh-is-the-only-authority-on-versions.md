---
id: decision-392
title: install.sh is the only authority on versions
date: '2027-01-02T12:03:19Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A second version resolver disagreed with the installer, and a test with no sentinel ran the live installer on the test machine.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
The dashboard learns versions only by running install.sh, never by resolving a release itself, and treats an unreachable or unparseable answer as a fact rather than as up to date. A test must override the repair URL with a file:// sentinel.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

