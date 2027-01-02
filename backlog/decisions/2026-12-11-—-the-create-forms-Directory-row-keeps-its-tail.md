---
id: decision-160
title: 2026-12-11 — the create form's Directory row keeps its tail
date: '2027-01-02T10:56:57Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — an unfocused Directory value that does not fit is cut from the LEFT
  (`truncate_left`), so the row reads `…/T/.tmpQ3isQs/proj` rather than
  `/private/var/folders/n5/8gxjmw055rz39xj0q06k6nbm…`. A focused one is unchanged: it windows on
  the caret. Other rows still cut from the right.
- **Why** — found in the gallery's `task-create` at 80 and 100 columns: the cut hid the folder
  name, which is the part that says where the session will run. The switcher and `truncate_left`'s
  own note already make the same call for a path.
- **Evidence** — `an_unfocused_long_directory_shows_its_folder_name` fails on a revert; the gallery
  draws the folder name at both sizes.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

