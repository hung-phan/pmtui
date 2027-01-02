---
id: TASK-53
title: 2026-12-08 — the cross-host reply leg, proven on two real machines
status: Done
assignee: []
created_date: '2027-01-02T11:01:51Z'
labels:
  - journal
dependencies: []
ordinal: 53000
workflow_history:
  - at: '2027-01-02T11:01:52Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What was proven** — laptop to devbox, over the real ssh, with the real CLIs and no fixtures:

1. **The send.** `message --to agent-manager@devbox` from this session delivered over ssh; the
   envelope and its reply token arrived in the far pane's composer and the turn SUBMITTED. The
   invitation it left behind records `me@dev-dsk-…amazon.com` — THE ssh TARGET, which is the
   review fix proven on real data: the old writer recorded the label `devbox`, and the collector
   compares ssh targets, so this exact reply would have been dropped and ACKED AWAY.
2. **The reply.** The far side answered with `message --reply <token>` and exit 0.
3. **The collection.** `message --outbox --json` over ssh returned that reply with its token,
   text, `at` and `from` intact.
4. **The ack.** `message --ack <token>` over ssh reported `dropped`, and the next `--outbox`
   returned `[]` — the file is gone from the far host.

**One real-data illustration of a rule.** The reply declared `from: helper` while the invitation
names `peer: agent-manager`. The collector labels the envelope from the INVITATION, so this arrives
as `agent-manager@<host>` — which is who was actually messaged. `OutboxReply::from` is
writer-declared and decides nothing, and here is a live case where the two differ.

**What this does NOT prove.** The collector's `plan` and the typing into a local pane were exercised
with fixtures, not here: a dashboard-driven end-to-end needs a far session in the devbox's DEFAULT
registry, because `outbox_argv` carries no `--registry`, and creating one in a human's live fleet is
not mine to do. These runs used an explicit `--registry` on a scratch session, which stands in for
exactly that one argument.

**A path trap worth knowing.** `--reply` writes under `PMTUI_STATE_DIR` while `--outbox` derives the
directory from the registry, and `ProjectPaths::for_session` appends an FNV hash to the segment
(`helper-21d3cc2d`). A hand-set `PMTUI_STATE_DIR` without that hash writes a reply no collector will
ever find — the first attempt here reported `delivered` and listed nothing.
<!-- SECTION:FINAL_SUMMARY:END -->
