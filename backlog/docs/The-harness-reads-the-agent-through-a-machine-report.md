---
id: doc-3
title: The harness reads the agent through a machine report
created_date: '2027-01-02T12:03:51Z'
labels:
  - design
---
The worker overwrites one decision marker per wake with a monotonic machine report, and the harness parks it as blocked, monitoring or working from that file alone. A single-writer ledger carries monotonic counters, a bounded decisions slice and a current situation snapshot, with a machine-readable raw log and a sparse human-facing decision file written on the same path.
