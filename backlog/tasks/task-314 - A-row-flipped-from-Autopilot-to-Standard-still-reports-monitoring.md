---
id: TASK-314
title: A row flipped from Autopilot to Standard still reports monitoring
status: In Progress
assignee:
  - '@claude'
created_date: '2027-01-02T12:04:20Z'
updated_date: '2027-01-02T12:05:43Z'
field_updated_at:
  status: '2027-01-02T12:05:43.958Z'
  assignee: '2027-01-02T12:05:43.958Z'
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
- [ ] #1 On a Standard row with no open stops, a marker whose state is monitoring no longer yields Posture::Monitoring
- [ ] #2 A marker whose state is blocked still yields Posture::NeedsYou on a Standard row
- [ ] #3 An unreadable marker does not demote the row, and only a NotFound on symlink_metadata counts as absent
- [ ] #4 cargo test passes with the pinned test the_agents_own_monitoring_report_survives updated to the new behaviour
<!-- AC:END -->
