---
id: decision-361
title: A job's outcome and its files have separate authority
date: '2027-01-02T12:02:47Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
A valid result was streamed while the job was still running, and the earlier rule deleted the running job's working tree under an attached client.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
A finished job publishes its outcome from its wrapper's own exit signal, and only that signal proves it finished; a result line streamed into the log does not. Its row, log and checkout are pruned only after a server reports the session gone.
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

