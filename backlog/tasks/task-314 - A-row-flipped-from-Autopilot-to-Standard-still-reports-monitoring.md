---
id: TASK-314
title: A row flipped from Autopilot to Standard still reports monitoring
status: Done
assignee:
  - '@claude'
created_date: '2027-01-02T12:04:20Z'
updated_date: '2027-01-02T12:10:32Z'
field_updated_at:
  status: '2027-01-02T12:10:32.896Z'
  assignee: '2027-01-02T12:05:43.958Z'
  content: '2027-01-02T12:10:32.896Z'
labels: []
dependencies: []
priority: high
type: bug
ordinal: 13000
workflow_history:
  - at: '2027-01-02T12:04:21Z'
    status: To Do
  - at: '2027-01-02T12:05:43Z'
    from: To Do
    status: In Progress
  - at: '2027-01-02T12:10:32Z'
    checked: {ac: [1]}
  - at: '2027-01-02T12:10:32Z'
    checked: {ac: [2]}
  - at: '2027-01-02T12:10:32Z'
    checked: {ac: [3]}
  - at: '2027-01-02T12:10:32Z'
    checked: {ac: [4]}
  - at: '2027-01-02T12:10:32Z'
    from: In Progress
    status: Done
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Reported from the dashboard: after the dial moves a session from Autopilot to Standard, the row
keeps reporting `monitoring`. It should read `working` or `idle`, because `monitoring` means the
agent parked itself for a timed wake and nothing wakes a Standard row — `pmd_drives_row` is false
for it, so the nap it is waiting out never ends.

Evidence from the live fleet: the `prototypes` session's `config.json` flipped to standard at
1797399662, and its `needs-you.json` still says `state: monitoring, next_check_s: 3600`, written at
1797663140 — three days AFTER the flip. The agent reported a park while already on Standard.

The agent's own words are not lost when the park is dropped: the preview's `current` line shows the
marker's own `status` text either way.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 On a Standard row with no open stops, a marker whose state is monitoring no longer yields Posture::Monitoring
- [x] #2 A marker whose state is blocked still yields Posture::NeedsYou on a Standard row
- [x] #3 An unreadable marker does not demote the row, and only a NotFound on symlink_metadata counts as absent
- [x] #4 cargo test passes with the pinned test the_agents_own_monitoring_report_survives updated to the new behaviour
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed as #342 (58193a1). On a Standard row with no open stops a monitoring or working marker no longer sets the posture; blocked still raises needs-you and an unreadable marker still keeps the posture, absence being NotFound from symlink_metadata alone. Measured: prototypes reads state=fresh in message --list --json where it read monitoring. cargo build/fmt/clippy/test all green (1575+55+2043+21); both guards mutation-checked. Decision recorded as decision-410.
<!-- SECTION:FINAL_SUMMARY:END -->
