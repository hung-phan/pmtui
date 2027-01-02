---
id: decision-195
title: >-
  2026-12-19 — codex names a session on its own thread, and that thread is not
  the session
date: '2027-01-02T10:57:38Z'
status: accepted
---
## Context

<!-- SECTION:CONTEXT:BEGIN -->
- **Decision** — the codex `notify` hook rejects the whole payload of codex's own title turn, by
  matching the title prompt in `$0` and exiting 0 before anything is written. Both halves are
  skipped: no id, and no turn byte. The hook EXTRACTS the first input message and tests that string
  alone (`first_input_message_expr`): it must open with codex's sentence and go on to contain the
  newline-delimited `\n\nUser prompt:\n`, with a `*` between them spanning only the character budget,
  which codex may retune (`title_turn_patterns`, `src/worker/launch.rs`).
- **Evidence** — codex titles a conversation by running a SEPARATE thread with its own
  `thread-id`, and that thread fires `agent-turn-complete` like any other. Unfiltered it did two
  wrong things at once: it wrote a FOREIGN id over the session's identity, and it appended a
  second turn byte for one human turn. The id is the costly half — pmd reconciles the hook's id on
  every tick, so a restart inside that window resumes a conversation with no rollout file at all.
- **Rejected** — filtering on `client`, on `type`, or on the shape of `last-assistant-message`: on
  codex 0.179 the title payload carries `client: "codex-tui"` and the same `type`, `cwd` and key set
  as a real one, and the message body is agent-reachable text. Rejected too: a codex config switch —
  0.179's TUI config has `terminal_title` and no thread-title toggle, and the internal
  `thread_source: "thread_title"` tag is not part of the `UserNotification` shape, so a hook-side
  filter is the only available lever. Rejected too: accepting the extra turn byte as harmless —
  turn bytes feed `turn_signal_health` and `agent_loop_working`.
- **AN UNANCHORED MATCH WAS MEASURED WRONG.** The first version matched the sentence ANYWHERE in
  `$0`, and the `case` word is the whole payload — including `last-assistant-message` and the rest
  of `input-messages`, which the AGENT writes. A review ran it: a payload whose
  `last-assistant-message` merely NAMED the prompt ("Because launch.rs matches Generate a concise,
  single-line task title in the payload") wrote neither the id nor the turn byte. The likeliest
  victim is a session working on THIS repository, where the sentence lives in `launch.rs` and in
  `docs/`, and on a first turn that costs the session its identity outright. Hence the anchor.
- **THE ANCHOR'S SHAPE IS MEASURED, NOT ASSUMED.** A payload captured off a live codex 0.179 on
  2026-12-18 is COMPACT, so `"input-messages":["` is contiguous and may be anchored to:
  `{"type":"agent-turn-complete","thread-id":"01a28d94-…","turn-id":"…","cwd":"…",`
  `"client":"codex_exec","input-messages":["Reply with the single word ok"],"last-assistant-message":"ok"}`.
  Those verbatim bytes are now a fixture (`CAPTURED_PAYLOAD`), because every other fixture here is
  hand-written from codex's source and a hand-written fixture is what shipped this feature broken the
  first time.
- **THE TITLE PAYLOAD ITSELF IS NOW CAPTURED, AND IT MOVED THE DESIGN TWICE.** Logging `$0` ahead of
  the guard during the gate's own launch produced codex 0.179's real title payload
  (`CAPTURED_TITLE_PAYLOAD`). Two things in it were not what this entry first claimed. Its
  instructions end `\n\nUser prompt:\n` before the human's text, so the pattern can require BOTH ends
  of the template instead of only the opening — which closes the one false positive the anchor still
  had, a first prompt that merely OPENS with codex's sentence. And the title landed SECOND, after the
  real turn, so the foreign id overwrote a good one and STAYED; an earlier note here said it lands
  near the start of the first turn, which is one ordering of a race, not the rule.
- **A GREEN GATE IS NOT PROOF, AND TWO ROUNDS OF PEER REVIEW WERE NEEDED TO SAY SO HONESTLY.**
  Replacing the guard's `case` body with `:` was first run once, reported `turns: Some(2)`, and was
  written up here as live proof. Rerun, the SAME mutation PASSED — the title's notify can arrive
  after the gate reads the byte count. So the gate now waits up to `SETTLE` (45s) for a second byte
  and fails the moment one appears: guarded it passes in 50.7s, with the guard disabled it fails in
  6.2s. THAT IS STILL ONLY A BOUNDED CHECK. A reviewer then delayed the disabled guard's title arm by
  60s and had it leave a marker: the marker was there, so the title really fired, and the gate PASSED
  in 50.67s anyway. No wait proves the ABSENCE of an asynchronous event; it only bounds it.
- **So the proof and the net are different artifacts, deliberately.** What proves the pattern rejects
  codex's real title payload is the unit test firing those CAPTURED BYTES, which is deterministic.
  What the live gate proves is the wire contract — that codex's own payload reaches the hook and
  yields an id the readers accept. `turns == Some(1)` is the regression net around both, and it is
  documented as a net at the assertion itself so nobody promotes it later.
- **Consequence** — a false positive now needs a first prompt that opens with codex's sentence AND
  goes on to contain the newline-delimited delimiter, in that same first message. The guard still
  matches a codex prompt string, so it needs
  re-checking when codex changes that prompt, and the two failure directions are both silent: loose
  over-matches and loses a turn, tight under-matches and lets the id bug back. Both key spellings are
  accepted, as the id grep already does. Five tests hold it, all firing the real argv: codex's
  CAPTURED title payload, a captured real turn, an agent that merely names the prompt, a person
  ASKING for a title, and the snake_case migration case.
<!-- SECTION:CONTEXT:END -->

## Decision

<!-- SECTION:DECISION:BEGIN -->
<!-- SECTION:DECISION:END -->

## Consequences

<!-- SECTION:CONSEQUENCES:BEGIN -->
<!-- SECTION:CONSEQUENCES:END -->

