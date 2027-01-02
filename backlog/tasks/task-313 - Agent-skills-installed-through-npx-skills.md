---
id: TASK-313
title: Agent skills installed through npx skills
status: Done
assignee: []
created_date: '2027-01-02T12:03:48Z'
labels:
  - milestone
dependencies: []
ordinal: 12000
workflow_history:
  - at: '2027-01-02T12:03:49Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The worker, decider, coordinator, spawn, message and schedule skills are published from the repo and installed with npx skills, so pmtui no longer writes copies into projects, and pmd doctor reports which are installed. Skill text is embedded with include_str!, so agents see a change only after a release, and cargo test enforces short plain sentences on every shipped skill.
<!-- SECTION:FINAL_SUMMARY:END -->
