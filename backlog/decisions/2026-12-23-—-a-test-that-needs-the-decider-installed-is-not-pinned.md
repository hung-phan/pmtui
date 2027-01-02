---
id: decision-258
title: 2026-12-23 — a test that needs the decider installed is not pinned
date: '2027-01-02T10:58:56Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
**Decision.** `set_decider_binary_available` PINS its answer, and the probe's fresh re-check honours
the pin. The one test that wants a real `PATH` walk clears it explicitly.

**Evidence.** CI failed three probe tests that passed on this machine:
`a_latched_decider_earns_one_probe_after_the_cooldown_and_recovers_on_a_verdict`,
`a_probe_refused_about_a_different_decision_still_spends_its_cooldown` and
`an_unconsultable_decision_does_not_spend_the_probe`. The cause is the probe fix itself: a probe
re-checks the binary and BYPASSES the cache, so the fixture seeding `advise_binary = Some(true)`
(`setup_with`) no longer covered that path, and `binary_on_path` walks the real `PATH` for `claude`.
This devbox has `claude` at `~/.toolbox/bin`; CI has none, so the probe was refused, `latch_off`
stamped a fresh `latched_at`, and all three assertions moved at once.

**Reproduced and fixed, both measured.** `PATH=/usr/bin:/bin cargo test --lib
job_engine::tests::fallback` hides `claude` and reproduces EXACTLY those three failures and no
others; with the pin they pass, and the whole suite passes under the same restricted `PATH`.

**Why a pin rather than `PATH` interposition.** `env::set_var` is process-global and this suite runs
in parallel, which is why `PATH` interposition was already refused for
`a_probe_rechecks_the_decider_binary_instead_of_trusting_a_cached_no`. That test is the one place
that genuinely wants a real walk, so it clears the pin in one line and keeps asserting real
behaviour; every other fixture becomes hermetic.

**What this says about the earlier claim.** The probe fix was reported as mutation-verified, and it
was — but mutation testing asks whether a test fails when the code is wrong, not whether it passes
for the right reason. These three passed because of a binary on the developer's machine. That is the
FOURTH test this session that looked like coverage it did not have, and the only one caught by CI
rather than by review or by me.

**AND THE PIN REPLACES THE PATH WALK, NOT THE CACHING.** The first cut short-circuited ahead of both
branches, which made the cache path DEAD whenever a fixture pinned — and every fixture pins. The
coverage gate caught it as `supervisor.rs functions=94.44%` (regions 95.02%, lines 96.35%), which
localised to the `get_or_insert_with` closure. It was a design error before it was a coverage one:
the pin stands in for the ENVIRONMENT, while whether an answer is cached or re-read is this method's
own logic, and a test suite must still cover it. Found by re-reporting from the 34 surviving
`.profraw` files after the script deleted its report, and deduping instantiations across the two
crate hashes — 34 of 36 functions.

**Rejected.** Making `binary_on_path` injectable through a trait, as `doctor` does. Right in the
long run and much larger: the doctor's `Host` trait exists because that module probes a dozen
environment facts, while the scheduler probes one bool.

---
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

