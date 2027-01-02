---
id: TASK-30
title: 2026-12-06 — The host chip was never drawn, so no row said where it lived
status: Done
assignee: []
created_date: '2027-01-02T11:01:28Z'
labels:
  - journal
dependencies: []
ordinal: 30000
workflow_history:
  - at: '2027-01-02T11:01:29Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `render::host_chip` picks the widest form of a host label that fits (label, then
without `user@`, then the first dot component, truncating last) and the chip is never shed; its
budget reserves the age column. `render::managed_id` names the host in every overlay that ACTS on a
session: both confirmations, the cadence, rename, goal and directive fields, the composer band and
the answer title.

**Why** — the user could not tell which machine a session was on. The chip was already built, but
admitted only if the whole label fit, and an unlabelled devbox target is 54 columns against about
22 left on a real sidebar — so it was dropped for every one of their ten remote rows.

**Evidence** — rendered against the live host on a scratch socket. Before: `paused [S]`, no
machine. After: `paused [S] @dev-dsk-me-1a-0b1c2d3e  9w`. The first cut let the chip take the
whole line and the AGE disappeared, which the same capture showed, so the age column is now
reserved out of the chip's budget.

**And then a review found three more, none of which a test could see.** My overlay naming was
backwards: it decorated the id and left each overlay to truncate the result against its own
hand-counted 18–28 column budget, so the host sat at the TAIL and was the first thing cut —
`pmtui-9a2adb90 @d…` for an ordinary id, and no machine at all for an ordinary folder-name id,
which is the bug the change exists to fix. Every fixture used a five-column id. The id is now
truncated FIRST and the chip appended after (`render::overlay_title`), five renderers take the host
as their own parameter, and the test uses a 25-column id and COUNTS the chip, because `contains`
passed with the fix reverted and an adjacency match fails for a truncated id. The reserve was also
being spent anyway — the ladder's last rung was `truncate(.., w.max(1))`, which draws a one-column
`…` even from a zero budget, measured at a 24-column terminal — so the chip is now empty below
`HOST_CHIP_MIN`. And the decorated id had leaked into the rename overlay's `current:` line, which
reports the display NAME. The last rung now keeps the TAIL: this fleet's boxes all begin
`dev-dsk-me-` and differ in a trailing hash.

**Follow-ups** — the bigger half of the request is still open: group rows by host, order by last
active, and replace the four urgency sections with a compact status line plus colour. Three
AGENTS.md invariants have to be retired or re-homed for that — grouping by urgency, `NEEDS YOU`
being the only place needy sessions are named, and an attention row never being scrolled out of
sight.

---
<!-- SECTION:FINAL_SUMMARY:END -->
