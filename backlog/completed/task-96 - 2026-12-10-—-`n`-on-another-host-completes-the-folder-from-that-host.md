---
id: TASK-96
title: 2026-12-10 — `n` on another host completes the folder from that host
status: Done
assignee: []
created_date: '2027-01-02T11:02:34Z'
labels:
  - journal
dependencies: []
ordinal: 96000
workflow_history:
  - at: '2027-01-02T11:02:35Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed**
- New read verb `pmtui session --complete-dir <path>` (`session_cli.rs`). It answers
  `path_complete::DirCompletion`, which is now serde.
- New ssh form `RemoteHost::complete_dir_argv`.
- `App::tend_far_dir_completion` and `parse_far_completion` in `app/remote_ops.rs`, called from
  `finish_frame`.
- `CreateForm::far_completion_wanted` and `apply_far_completion`.
- Docs: SPEC, DESIGN, INTERFACES and GUIDE.

**Why** — the human saw no path completion when `n` aimed at the devbox.

**Evidence**
- New tests: `tests/far_dir_complete.rs` (11) and two `session_cli` tests. fmt, clippy and
  `cargo test` pass.
- Real binary against a stub-ssh second fleet: `pro` listed the far `projects/` and `prose/`,
  `proj` drew the ghost, and `→` descended into the far `projects/`.
- NOT run here: the coverage gate and the ignored real-tmux suite (CI runs them), and a real
  devbox, which needs this build installed there first.

- An independent review found that a far `read_dir` on a hung mount held the only ask slot for
  good. Fixed with `FAR_ASK_MAX`, and the test for it fails with the limit removed. The review
  also tightened the reader (an absolute base; no bidi, zero-width, `.`, `..` or over-long names)
  and corrected stale "the one READ verb" claims.

**Follow-ups** — run it against the devbox once it runs this build.
<!-- SECTION:FINAL_SUMMARY:END -->
