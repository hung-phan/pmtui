---
id: decision-336
title: a completion nobody can see is not a completion
date: '2027-01-02T11:00:38Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01, from a backlog row that said two Scheduler tests fail on every macOS run and called
both of them test bugs. One was. The other was the only thing reporting a product defect, and the
row's prescribed fix for it — and my own first fix — are both refuted here.

**What the row said, and what is actually true.** `an_edited_task_returns_to_the_form_flattened…`
compared a stored folder against a bare `dir.path()`, and `resolve_folder` canonicalizes every
folder it stores, so on macOS — where a `tempfile` directory is under `/var/…` whose real path is
`/private/var/…` — the EXPECTATION was wrong and the product was right. `folder_of` canonicalizes
it. That half is a test bug and is fixed.

The second is not. REPRODUCED ON LINUX by nesting the test's folder under that platform's own shape,
`private/var/folders/zz/abcdefghij0123456789`:

```
│  > Folder  piQjXWJ/private/var/folders/zz/abcdefghij0123456789/al…   │
│            …XWJ/private/var/folders/zz/abcdefghij0123456789/alpha/   │
```

`/alpha/` is on the CANDIDATE line. The Folder row ends `…/al…` and carries no ghost at all.
`form_row` asked `caret_view(cols)` for the WHOLE field and then offered the ghost
`room = cols - text_cols(view.left)` — and `caret_view` fills whatever width it is given, so once
the value is longer than the field there is nothing left. The inline completion therefore vanishes
on ANY deep folder path, on every platform; macOS only makes it certain, because its temp and home
roots are long.

**Two fixes refuted, one of them mine.** "Widen the frame" cannot reach it: the overlay is a FIXED
72 columns (`draw_overlay_frame(f, area, 72, …)`), so a wider pane does not widen the field. And my
own first attempt — slice the whole line instead of 60 characters — passed locally ONLY because a
short Linux temp path leaves room for the ghost, and the capture above refutes it.

**Chosen.** Reserve the ghost's room BEFORE windowing the value: `caret_view(cols - reserved)`,
where `reserved` is the ghost's width capped at half the field so a long suggestion cannot squeeze
out the text a human is typing.

**AND THE TEST MUST READ THE BUFFER BY ROW.** `screen_text` concatenates every cell with NO newline,
so the whole screen is one string and `lines()` yields one element. My first version of this test
asserted against that and PASSED WITH THE FIX REVERTED — the candidate list satisfied it while the
ghost was absent. That is also why the original test used an arbitrary 60-character window: it is
the only way to bound to a row without newlines. The replacement reads `buf[(x, y)]` row by row, and
fails on `…/al…` with the reservation removed.

**Consequence.** The backlog row records both refutations, and says explicitly not to weaken the
assertion to "`/alpha/` appears somewhere in the frame" — the candidate list already satisfies that
with the feature broken, so it would tick the row and ship the defect.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

