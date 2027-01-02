---
id: decision-8
title: A dashboard test builds its fleet without a poll thread
date: '2027-01-02T10:54:12Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
From the closed "Shipped skills" group in `docs/decisions.md`.

- **Decision** — `RemoteFleet::idle_for_test` builds the fleet with no poll thread, and the 18
  fixtures that built one directly use it. `App::new` is the only PRODUCTION caller of `spawn`;
  `src/remote/tests/fleet.rs` calls it 14 times on purpose, which is where the polling path is
  tested, so do not read this as "no test spawns".
- **Evidence** — `remote_gates::a_remote_row_says_loading_until_its_capture_answers` failed one CI
  run (47791007900) and passed the next two, with no change between them. The mechanism is a
  precedence, not a coincidence: `pane_gone` reads the poll's `HostSnapshot::panes` BEFORE the seeded
  preview, so once the thread answered, its set decided. And the set it wrote was GARBAGE, not
  absent: `stub_ssh` answers `*--list*` with the listing and EVERYTHING ELSE — `panes_argv`
  included — with its one-line session document at exit 0, so `panes` became a non-empty set
  containing no session name and `pane_gone` was true for every row. A test asserting "nothing is
  known yet" therefore held only while the thread had not answered. The fixture's own comment said
  "seeded as well as polled, so a test never waits on the thread", which named the hazard and then
  dismissed it. `a_polled_pane_set_answers_before_any_seeded_preview` now pins the precedence.
- **IT WAS NOT ONE FLAKE BUT THREE, all of the same shape — found by review, not by CI.** Each
  asserts a state that exists only while `!probed`, and `probed` is set on FAILURE too, before the
  match: `settings.rs`'s `the_host_list_draws_each_host_with_its_state` wants `connecting`,
  `remote_gates.rs`'s `a_composer_needs_the_host_to_have_answered` and `remote_ops.rs`'s
  `a_host_that_has_not_answered_yet_is_not_guessed_at` want "has not answered yet". All three were
  protected only by `CONNECT_TIMEOUT_S` outlasting them. Two more tests get STRICTER: the garbage
  pane set made `pane_gone` true regardless of their own `seed_pane_gone_for_test`, so
  `a_remote_row_whose_far_tmux_refused_the_pane_says_so_rather_than_loading_forever` and
  `an_enabled_remote_row_with_no_pane_is_not_told_to_press_enter` passed with their seed deleted.
- **Also** — a spawned fleet runs REAL ssh from a unit test, and the live case is not the obvious
  one. FOUR fixtures used `RemoteHost::new("devbox")`, which is whatever the running machine's
  `~/.ssh/config` says; measured here, there is no `Host devbox` alias and the name does not
  resolve, so it fails at resolution and costs nothing. The one that reached the network is
  `settings.rs`'s `RemoteHost::new("192.168.1.40")`: a private LAN address, where ssh attempts a
  real TCP connect and blocks for the whole 8s `CONNECT_TIMEOUT_S` on any machine — and answers
  instantly on a LAN that has a device there, which is what made its `connecting` assertion fragile.
  So "latent, not active" belongs to `devbox` and NOT to that one; the first draft of this entry had
  it the wrong way round.
- **STILL OPEN, and not fixed here** — `RemoteFleet::add` spawns a poll thread of its own, so
  `settings.rs`'s `the_hosts_row_adds_a_target_through_its_field` and
  `a_host_can_be_relabelled_retargeted_and_removed` still send real ssh to `box.invalid` and
  `other.invalid` through `App::add_host`. Harmless (the names cannot resolve) but it is the same
  shape, and closing it needs an injection point rather than a constructor.
- **Rejected** — waiting for `probed` before asserting. It makes the test depend on the thread it
  should not have, and the "not known yet" state is exactly the one that disappears once the thread
  answers, so there is no instant at which a wait would leave it true.
- **Consequence** — 18 fixtures stop spawning a thread each, AND THAT COST COVERAGE: those threads
  were covering the poll's SUCCESS arm by accident, so `remote/fleet.rs` fell from 95.9% regions to
  94.0% — under the 95% per-file gate, which would have failed CI. Measured both ways with
  `cargo llvm-cov` before and after a stash. `a_spawned_poll_fills_its_hosts_snapshot` now tests
  that arm ON PURPOSE, with a stub `ssh` and a bounded wait, and the file is back at 95.6% regions /
  96.2% lines. THOSE FIGURES ARE COMPARATIVE ONLY: this machine has no `rustup`, so `cargo-llvm-cov`
  reads profiles with Homebrew LLVM rather than the LLVM rustc wrote them with, and the absolute
  numbers disagree with CI's — `tests/coverage_test.sh` exits 1 here while the same script is green
  in CI on the same commit. Use the local run to compare two trees with one tool, never against the
  95% bar. Incidental coverage from a racy fixture is the thing being traded away here, and the
  trade is only sound because the replacement is deliberate.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

