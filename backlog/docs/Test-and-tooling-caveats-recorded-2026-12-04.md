---
id: doc-1
title: Test and tooling caveats recorded 2026-12-04
created_date: '2027-01-02T10:53:54Z'
labels:
  - caveat
---
These apply to every entry above and are the honest state of verification on this machine.

- `cargo audit` could NOT run: `cargo-audit` is not installed here.
- `tests/coverage_test.sh` could NOT run: `cargo-llvm-cov` is not installed here.
- 2 lib test failures and 4 dashboard test failures are PRE-EXISTING on macOS, not caused by this
  session's work: `setsid` is absent on darwin; one test uses an invalid-UTF-8 filename that APFS
  rejects; and a flaky takeover-lock test was measured failing 2 of 6 runs at HEAD.
