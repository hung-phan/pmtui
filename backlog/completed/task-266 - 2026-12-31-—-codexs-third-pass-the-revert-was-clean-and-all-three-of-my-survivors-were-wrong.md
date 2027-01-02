---
id: TASK-266
title: >-
  2026-12-31 — codex's third pass: the revert was clean, and all three of my
  survivors were wrong
status: Done
assignee: []
created_date: '2027-01-02T11:05:26Z'
labels:
  - journal
dependencies: []
ordinal: 266000
workflow_history:
  - at: '2027-01-02T11:05:27Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
`pmtui-codex` confirmed `fcae279` safe on the reverted guards — ENOENT and a stale socket each gave
exit 1, one row, a `Ready` receipt, intact state and clean checkout, with an identical live pane pid
before and after. Then it found three things wrong with what I had KEPT, and I had argued for all
three.

1. **A regression I introduced.** I made the broker check `/proc` for the yield requester's pid and
   called it a safe hint because a wrong answer only makes the asker retry. There is no asker left
   to retry: a CLI publishes its request and EXITS before the broker next samples. Four real
   removals 650ms apart all returned 3 while the holder kept its lease. On macOS, with no `/proc`,
   not even a persistent dashboard could satisfy the predicate — handover stopped existing. Fixed by
   deleting the predicate and making the ASKER wait: publish, then `acquire_with_retry` for a
   bounded window, then remove its own request either way. That also answers the abandoned-marker
   problem the predicate was invented for, where it belongs.
2. **The stale-binary hint never fired once.** `current_exe()` does NOT strip the kernel's
   ` (deleted)` marker, which I asserted it did in the function's own doc comment. So the second
   stat failed, the comparison answered "cannot tell", and the sentence was always empty.
   Reproduced here with a real child executable: `current_exe()` returned
   `".../victim3 (deleted)"` against running inode `33943674`. My unit test asserted the `false`
   arm — the only one a test runner can reach — and I read its green as coverage of the feature.
   Now `readlink` is parsed, the logic is split so every arm is reachable, and the composition is
   verified in a replaced child: `false` before, `true` after.
3. **The `off` chip.** Reversing swaps a pair rather than improving one, so the ratio is unchanged:
   2.999:1 selected on `catppuccin-mocha`, 1.439:1 on `rose-pine-moon`, under 4.5:1 on 36 of 39
   themes. I had measured the first number myself and talked past it by pointing at the product's
   other weak chips — which argues those are weak, not that this is legible. `state_off()` is now
   the row's ordinary ink with BOLD and no fill, which on a selected row is exactly the pair every
   other cell of that row already uses. The em dash, the readable task ink and the untouched
   enabled row all stood.

Three times in one session I defended a guess with reasoning and codex refuted it with a running
process. The pattern is the same each time: I claimed a wrong answer was harmless by looking at the
read rather than at the system around it.

→ `docs/decisions.md`, "the asker waits, rather than the holder guessing who asked", "a check whose
true arm no test can reach is a check nobody has run", and "a reversed chip swaps a pair, it does not
improve one".
<!-- SECTION:FINAL_SUMMARY:END -->
