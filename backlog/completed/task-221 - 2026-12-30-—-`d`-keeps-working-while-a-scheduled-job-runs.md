---
id: TASK-221
title: 2026-12-30 — `d` keeps working while a scheduled job runs
status: Done
assignee: []
created_date: '2027-01-02T11:04:41Z'
labels:
  - journal
dependencies: []
ordinal: 221000
workflow_history:
  - at: '2027-01-02T11:04:41Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — a dashboard that tries to broker and finds the lease held writes
`<registry>.spawn-broker.yield`; `pmtui broker --drain` reads it after each refresh and exits,
releasing the lease. A broker a person started themselves ignores it. The drain's exit now
distinguishes `Drained`, `Contended` and `HandedOver`.

**Why** — draining fixed the idle case only. The lease is held for a process life, so a drain
harvesting an hour-long job blocked a dashboard opened meanwhile and `d` on that row was refused for
the length of the run — the half of the owner's request that #247 did not deliver.
→ `docs/decisions.md`, "a drain yields the broker lease to a dashboard that wants it".

**Evidence** — `cargo test` 3448 passed 0 failed; real-tmux 82 passed 0 failed; coverage from wiped
profiles green; fmt, clippy, contract, install and audit clean. Five mutations, each killed by a
named test: a headless broker asking (it must not), the staleness window, the withdrawal on
acquiring, the drain ignoring the request, and the write-failure arm that coverage caught. The read
site is after `refresh` on purpose, so the lease is never dropped mid-harvest or between a claim and
its launch; `pmtui-codex` named both windows.

NOT VERIFIED: no test runs a real dashboard and a real drain as two processes. Each half is tested
at its seam, and the pid check that makes a request "somebody else's" cannot be exercised by a
single-process test — it is written directly instead. `pmtui-codex` reported a live two-process
hand-over at `Ready` with exactly one launch, which is evidence for the long-job case and not for
every phase.

**Follow-ups** — a drain starts and exits `Contended` once per backoff window while a job runs with
a dashboard open. Avoiding it means pmd probing the broker lock, which races a real broker's acquire
and which `--remove` also holds without being a servicing broker, so the churn is the cheaper of the
two: one short-lived process a minute, only during a run.
<!-- SECTION:FINAL_SUMMARY:END -->
