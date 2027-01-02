---
id: TASK-7
title: 2026-12-04 — Settings → Host updates
status: Done
assignee: []
created_date: '2027-01-02T11:01:05Z'
labels:
  - journal
dependencies: []
ordinal: 7000
workflow_history:
  - at: '2027-01-02T11:01:06Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — One `Act` row in Settings that runs the published `install.sh --update
--if-newer -y` on each configured host over ssh, sequentially, on the real terminal.

**Why** — Multi-host support means multiple installs of pmtui, which drift. Updating each by hand
over ssh is the toil the row removes.

**Evidence** — Runs on the real terminal rather than capturing output, so a host's ssh prompt
(passphrase, host-key confirmation) reaches the human instead of hanging invisibly. Sequential for
the same reason: interleaved prompts from parallel ssh are unanswerable. `install.sh` stays the
single version authority — the row resolves no release itself, consistent with how the local
`Updates` row already works.

**Follow-ups** — No per-host result summary; the human reads the installer's own output as it goes.

---
<!-- SECTION:FINAL_SUMMARY:END -->
