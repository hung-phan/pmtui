---
id: decision-334
title: a theme sweep must read nothing through the global it is sweeping
date: '2027-01-02T11:00:35Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
2027-01-01, correcting a claim I made in "a chip is measured per theme, or it is not a chip" (same
day) TWICE, hours apart. That entry's figures and its design stand; its statement that the per-theme
assertion is race-proof does not.

**What was wrong.** `theme::apply` sets a PROCESS-WIDE theme and `cargo test` runs the two
all-themes sweeps in parallel, so any SEQUENCE of global reads can straddle the other sweep's
switch.

- First version tallied counts across iterations. Not reproducible: 30 for `brand` under a full
  suite, 29 when filtered.
- Second version split the pure rule out (`chip_field_against`), read the two backgrounds into
  locals, and asserted against those. I wrote "both of its sides read the same global at the same
  moment" in the doc comment. They are TWO READS, not one — and worse, the HUES are global reads as
  well, taken a moment after the backgrounds. So the comparison mixed one theme's hue with another
  theme's background: measured `catppuccin-frappe` computing "clears" from 1.59:1 and 1.15:1, three
  failures in twenty-five runs.

**Chosen.** The sweep reads NOTHING through the global. Each theme is `load`ed and its colours taken
off the instance, `selection_bg`'s own rule applied to those colours rather than to the active
theme's. There is no atomic multi-read through that API, so the fix is not to read it.

This also stops the sweep perturbing every other test that reads a colour, which it had been doing
all along — `every_theme_selection_band_is_no_weaker_and_no_less_readable` has the same shape and
the same latent flake, and is the other half of the pair that was racing.

**Evidence, by the same protocol both times and with every run's log kept.** Before: 3 failures in
25 lib runs. After: 0 in 25. The first attempt's numbers are not comparable, because I deleted its
logs and so cannot say which test failed in the one run that did — the exact mistake
`docs/review-backlog.md`'s version-probe row warns about, made again while fixing something else.

**Consequence.** A test that sweeps themes asserts per theme, keeps its totals in prose, AND reads
its colours off a loaded `Theme` rather than through `apply`. A second test pins the only thing the
pure rule cannot: that the live reader agrees with it on the active theme.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

