---
id: TASK-93
title: 2026-12-10 — `n` can create a session on another host
status: Done
assignee: []
created_date: '2027-01-02T11:02:31Z'
labels:
  - journal
dependencies: []
ordinal: 93000
workflow_history:
  - at: '2027-01-02T11:02:32Z'
    status: Done
---

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
**What changed** — `src/bin/pmtui/create_core.rs` holds the one create (`CreateSpec`, `create`),
extracted from `finish_create` with no behaviour change. `pmtui session --create <spec JSON>`
(`session_ops::create`) runs it on the owning host and starts a Standard row there. The create
form gained a Host row (`CreateForm::HOST`, appended at 9, drawn first, hidden with no hosts),
defaulting to the selected row's machine and folder; `submit_remote_create` delegates and keeps
the form open on any refusal. `host::create_argv` joins the every-form multiplex test. SPEC,
AGENTS.md (Session Command Surface, remote writes) and decisions updated.

**Why** — a human pressed `n` while looking at a devbox session and got a local one.

**Evidence** — 5 core tests, 5 `session_cli` tests (no `--id`, a bad spec keeps
`"command":"session"`, the new id in the document, a Standard create launches once with the
right `ManagedEnv`, a missing directory is exit 1 and writes nothing), 5 dashboard tests; the
dashboard ones red-on-revert on the submit hook and the default host. Real binary: `session
--create` on a scratch registry created `proj (Far Work)`; a scratch dashboard whose host's
`ssh_bin` ran a second scratch fleet opened `n` on `Host < fakebox >` in the far row's folder,
and Autopilot + a goal created the far row (`autonomy: autopilot`, `brief.md` = the goal) with
this machine's registry untouched. An independent review then found: a contended lease or
a raced id left an orphan state dir (exit 3 claims nothing was written), "Enter starts it" on a
far row where Enter attaches, an older far pmtui's `unknown argument "--create"` shown raw instead
of "needs a pmtui update", a shared host label reported as "no longer configured", and gaps in
usage text, GUIDE and gate-test placement. All fixed, each with a red-on-revert test. CI's coverage gate then failed `create_core.rs`
(92.2/90.0/93.9): its refusal paths had no test, and a second name check after `precheck` was
unreachable. That check is gone, the leased push is `register` so a taken id is testable, and
six more tests cover each refusal. Not run here: coverage and the ignored suite (no `rustup`); the
devbox session that usually runs them had no agent running.

**Follow-ups** — `remote::tests::fleet::a_preview_lands_and_is_then_cached` failed once in the full
suite at load ~25 (a 2s window on a background stub capture) and passed 5/5 alone; it is untouched
here. A real two-machine run over ssh; the new row is not auto-selected (it appears on
the next poll), unlike a local create.
<!-- SECTION:FINAL_SUMMARY:END -->
