---
id: doc-16
---
# The create form and model selection

The `n` create form is where a new project session is configured before anything is launched: which
engine runs the worker, which model that engine is given, the directory, the autonomy tier, the
initial goal, the nudge cadence, and — on Autopilot only — the decider engine and decider model.
Model selection is the half of this that reaches outside the form: a discovery module that asks the
installed CLIs what models they will accept, two schema fields that carry the answer, launch wiring
that passes the stored value verbatim, and two live pickers (`e` for the decider, `w` for the worker)
that change a model after the session exists.

This document consolidates seven design notes dated 2026-08-24. One of them designs the model
subsystem; the other six are a single day's design conversation about the create popup's layout, each
revising the one before it as the form was rendered and used. The converged design is stated here in
the present tense. The layouts it replaced are one line each under [Superseded](#superseded), and
what the conversation deferred is under [Not built](#not-built). Every note was written before its
work, so nothing here should be read as a claim about what the product contains today.

## What "model" means on each engine

The two engines disagree about what a model identifier is, and the design resolves that disagreement
once, at pick time, rather than at every launch site.

| | Claude | Codex |
|---|---|---|
| Source of truth | `~/.claude/settings.json` → `availableModels`, resolved through `modelOverrides`; stable aliases for a direct Anthropic account with no allowlist | `codex debug models` |
| Wire shape | JSON settings file | `{"models":[{"slug":"openai.gpt-5.6-sol","display_name":"GPT-5.6 Sol","visibility":"list","supported_in_api":true, …}]}` |
| Launch flag | `--model <value>` | `-m <slug>` |
| Accepted value | a stable alias (`sonnet`, `opus`, `haiku`) or a configured full id, for example a Bedrock inference profile | the slug |
| Omitting the flag | the CLI's own default | the CLI's own default |

Each `codex debug models` entry also carries a large `base_instructions` blob. Discovery deserializes
only the fields it needs and ignores the rest.

**Resolve once at pick time; store the launch-ready value.** For Claude, an explicit `availableModels`
list is authoritative and each entry is resolved through `modelOverrides`. When the field or the whole
settings file is absent on a direct Anthropic account, the picker offers the stable aliases.
Provider-backed setups require an explicit list, because some silently ignore a bare alias. Codex
stores its discovered slug. Launch code passes the stored string verbatim and performs no discovery or
resolution of its own. This keeps the launch paths dumb, preserves provider-specific ids, and gives
subscription users useful choices without hardcoding a model version anywhere.

**`None` means "the CLI's own default" everywhere.** An unset model passes no `--model` or `-m` flag
for the worker, and falls back to the existing environment-and-constant behaviour for the decider.
Silence changes nothing, and every legacy `config.json` and `registry.json` keeps working because both
new fields are `#[serde(default)]` and so load as `None`.

## Discovery: `src/models/`

A small module in the core lib, shaped so that adding an engine is one match arm plus one file.

```
src/models/mod.rs     ModelInfo { label, value }; available_models(Engine) -> Vec<ModelInfo>
src/models/claude.rs  read availableModels + modelOverrides, else stable aliases
src/models/codex.rs   run `codex debug models` -> parse slugs, filter visibility == "list"
```

- `pub struct ModelInfo { pub label: String, pub value: String }`. `label` is what the UI shows,
  `value` is what the CLI is given.
- `pub fn available_models(engine: Engine) -> Vec<ModelInfo>` dispatches:
  `match engine { Claude => claude::discover(), Codex => codex::discover() }`.
- `claude::discover()` locates the settings file at `$CLAUDE_CONFIG_DIR/settings.json` when that
  variable is set, otherwise `$HOME/.claude/settings.json`. An explicit `availableModels` list is
  authoritative **including when it is `[]`**. Every explicit entry is resolved through
  `modelOverrides` when that map is present. When the field or the file is absent on a direct
  Anthropic account, the fallback list is `sonnet`, `opus`, `haiku`. A provider switch — in the
  process environment or in `settings.json.env` — or a custom `ANTHROPIC_BASE_URL` disables that
  inference and requires an explicit list. Malformed, invalid or unreadable settings return `[]`:
  discovery fails closed rather than guessing.
- `codex::discover()` runs `codex debug models`, keeps entries with `visibility == "list"` and
  `supported_in_api != false`, and emits `ModelInfo { label: display_name (or slug when the display
  name is empty), value: slug }`. Any error or non-zero exit returns `[]`.

**Caching.** pmtui holds `App::model_catalog: HashMap<Engine, Vec<ModelInfo>>`, filled lazily through
`models_for` the first time a picker or the create form needs an engine's list, and kept for the
process lifetime. Restart pmtui to refresh it. Render never performs I/O; it reads the cache.

**An empty catalog is a legal state.** Codex discovery failed, or Claude's allowlist is explicitly
empty. Both the create form's stepper and the picker's model stage then offer `(default)` alone.

## Where the values live

Each model value lives beside the engine value it qualifies, which preserves the single-writer
invariant by construction.

| Value | File | Field | Writer | Reader |
|---|---|---|---|---|
| Decider model | `config.json` | `Config.decider_model: Option<String>` | pmtui | pmd |
| Worker model | `registry.json` | `ProjectEntry.worker_model: Option<String>` | pmtui | pmd |

Both files are pmtui-owned. The ledger (`state.json`, pmd-owned) is never touched by this subsystem.
The worker engine is already a registry launch parameter and the decider engine is already a config
field, so the models follow their engines. Both fields carry `#[serde(default)]`, so a legacy file
without them loads as `None` and round-trips. `seed_agent_loop`'s `Config` literal gains
`decider_model: None`.

## Launch wiring

- **Worker, pmd-driven.** `worker::build_loop_command(engine, resume, add_dirs, turn_signal, model:
  Option<&str>)`. The Claude arm inserts `--model <value>` before the session-anchoring flags. The
  Codex arm inserts `-m <value>` immediately after `codex`, before the `resume` subcommand. Both only
  when `Some`. The value is threaded `daemon/mod.rs` (reads `p.worker_model` beside `p.engine`) →
  `JobScheduler::new(…, worker_model)` → `self.worker_model` → the call site in `session.rs`.
- **Worker, human-driven (Standard).** `build_chat` and `build_chat_create` in
  `src/bin/pmtui/session.rs` take the same `model: Option<&str>` and emit the same flags. The call
  sites in `start_undriven_session` (`src/bin/pmtui/app/create.rs`) pass the entry's `worker_model`.
  The worker is the worker whoever drives it; skipping the Standard path would make the chosen model
  silently not apply to hand-driven sessions.
- **Decider.** `spawn_advice(…, decider_engine, decider_model: Option<&str>)`, sourced from
  `config.decider_model` in `marker.rs` and in the `drive_marker_only` fast path. The Claude arm uses
  `decider_model` when `Some`, else the existing `PM_SUPERVISOR_MODEL` environment variable, else the
  `SUPERVISOR_MODEL` constant. The Codex arm uses `decider_model` when `Some`, else
  `PM_SUPERVISOR_CODEX_MODEL`, else omits the flag. `build_supervisor_command` and
  `build_supervisor_command_codex` keep their shapes (Claude takes `&str`, Codex takes
  `Option<&str>`); only the resolved value changes. The decider benchmark sets no `decider_model`, so
  it exercises the unchanged fallback chain.

**A worker model change needs a relaunch.** The model is baked into the REPL's argv at spawn.
Changing a live session's worker model writes the registry and reports *"press r to restart the agent
to apply"*. It does not hot-swap the running REPL, because claiming otherwise would be dishonest.

## The create form: fields

Eight fields, in this order, with the gated ones shown by `shows_field`.

| # | Label | Control | Shown |
|---|---|---|---|
| 0 | Engine | `‹ value ›` stepper over `Engine::ALL` | always |
| 1 | Model | `‹ value ›` stepper over `[(default)] ++ model_choices` | always — a worker always launches |
| 2 | Directory | text, with the form's movable caret, windowed by `caret_view` | always |
| 3 | Autonomy | `‹ value ›` stepper, with a descriptor | always |
| 4 | Goal | text, `^E` opens `$EDITOR` | `shows_goal()` |
| 5 | Cadence | `‹ value ›` stepper | `shows_cadence()` |
| 6 | Decider | `‹ value ›` stepper over `Engine::ALL` | `shows_decider()` (Autopilot) |
| 7 | Decider Model | `‹ value ›` stepper over `[(default)] ++ decider_model_choices` | `shows_decider()` (Autopilot) |

`CreateForm` carries `worker_model: Option<String>` and `decider_model: Option<String>` for the values,
and `model_choices` / `decider_model_choices` for the two catalogs. On submit, the worker value is
written to the new entry's `worker_model` and the decider value seeds `config.decider_model` through
`seed_agent_loop`.

Decider Model is Autopilot-only for the same reason the Decider engine field is: a decider model on a
Standard row configures a consult that never runs. The field label is the full words **Decider
Model**, not an abbreviation, which is what distinguishes it from the worker's **Model** row.

## The create form: interaction

**Up and down always move between fields. Left and right always change the value — on every field,
model fields included.** There is no mode to enter and no mode to escape. Tab and BackTab are
synonyms for the field moves. On a text field, left and right move the caret instead.

The model fields are steppers over `[(default)] ++ choices`, exactly like the Engine, Autonomy and
Cadence toggles. Row 0 is `(default)` and stores `None`; any other row stores that catalog entry's
`value`. There is no separate cursor state: the stored value **is** the selection.

`step_model(current: Option<String>, choices, forward) -> Option<String>`, wired to the
`WORKER_MODEL` and `DECIDER_MODEL` arms of `CreateForm::adjust`:

1. Derive the current index in `[(default)] ++ choices` — `0` for `None`, otherwise the index of the
   stored `value` plus one, defaulting to `0` when the stored value is not in the catalog.
2. Step by one, modulo `len + 1`. The wrap is deliberate and goes both ways: forward from the last
   entry returns to `(default)`, and backward from `(default)` lands on the last entry.
3. Return `None` at index 0, else `choices[i - 1].value`.

An empty catalog therefore stays at `None` whichever way it is stepped.

`toggle_engine` and `toggle_decider_engine` reset the matching model value to `None`, because the
catalog changes with the engine, and the App repopulates that engine's choices from
`App::model_catalog` on the flip.

Because there is no typing on a model field, a stored value here is always `None` or a catalog
`value`, so it always maps to a row of the inline list. (The schema still accepts an arbitrary string,
and the live pickers render a stored value that is absent from the catalog as its raw string.)

Footer hint: `↑↓ field · ←→ value · ^E $EDITOR · enter create · esc`.

Key routing in `keys.rs handle_create_key` has no model-field special case: up and down call
`next_field` / `prev_field`, left and right call `adjust`. `is_text_field` / `text_field` do not
include the model fields, so there is no paste-into-a-model-field branch either.

## The create form: frame and geometry

The popup uses the **standard overlay width policy**, through the shared `draw_overlay_frame`: a want
of 72 columns, growing to roughly 45% of the terminal, hard-capped at `OVERLAY_MAX_W = 96`. It is
exactly as wide as the `s` send overlay and the `g` / `i` edit overlays. Sizing it like its siblings
was the point: *"the popup for `n` doesn't need a big popup … its size can be the same as `s` send or
`e` edit."*

**Its height is fixed.** It does not depend on `form.field`, so Tabbing onto a model field does not
resize the card. The height reserves a `MODEL_LIST_VIEWPORT`-row area for the model list, which the
focused model field fills and every other focus leaves blank. That blank area is the accepted cost of
not resizing.

```
let base_fields = 4                                   // Engine, Model, Directory, Autonomy
    + usize::from(form.shows_goal())
    + usize::from(form.shows_cadence())
    + if form.shows_decider() { 2 } else { 0 };       // Decider + Decider Model
let rows_shown = base_fields + 1 /*divider*/ + MODEL_LIST_VIEWPORT;   // NO form.field term
let body_rows  = u16::try_from(rows_shown + 1 /*top pad*/).unwrap_or(u16::MAX);
let want_h = body_rows
    .saturating_add(OVERLAY_CHROME_H)
    .min(area.height.saturating_sub(OVERLAY_MARGIN_Y))
    .max(1)
    .min(area.height);
```

| Constant | Value | Meaning |
|---|---|---|
| `OVERLAY_MAX_W` | 96 | the shared cap every overlay obeys, this one included |
| `LABEL_W` | 14 | label gutter, sized for `Decider Model` (13 chars) plus a space |
| `VALUE_COL` | 16 | `2` (focus marker) `+ LABEL_W`; where every `‹ value ›` starts |
| `value_cols` | `inner.width - (VALUE_COL + 1)` | the width budget a value row is truncated into |
| `MODEL_LIST_VIEWPORT` | 4 | reserved list rows, and the list's window |
| `OVERLAY_CHROME_H` | — | the card's two border rows |

`field_row` and `caret_row` format the label as `{label:<LABEL_W$}`, so every value — the worker's
Model and the Decider Model included — starts at the same column.

**Every row is truncated into its width budget, with `…`; there is no `.wrap()`.** This mirrors the
`s` send overlay. The card renders its body as one top-anchored `Paragraph` at a fixed height and has
no inner scroll, so a wrapped row does not push the card taller — it pushes the card's **last** rows
off the bottom, where nothing can reach them. At the standard width the long descriptors (Autonomy,
the Goal hint) are exactly what wrapped. Truncating keeps each field to one line, which makes the
fixed height exact (no wrap-slack row is needed) and the scrollbar's row offset exact (no wrapped rows
above it).

One blank top-pad `Line::from("")` is the first body row. A dim, unlabelled, full-inner-width rule
sits between Directory and Autonomy:

```rust
Line::from(Span::styled("─".repeat(inner.width), Style::default().add_modifier(Modifier::DIM)))
```

It splits the card into "the session" (Engine, Model, Directory) above and "how it is driven"
(Autonomy, plus Cadence, Decider and Decider Model on Autopilot) below. Unlabelled because any label
such as "autopilot" would be wrong on Standard, where only the Autonomy dial sits below the rule. Dim
rather than bold or coloured, because it is structure and not emphasis. It is counted in `rows_shown`.

## The create form: the inline model list

The list appears **inline, directly below the focused model field's row**, where the eye already is.
An unfocused model field is a single summary row.

- **Unfocused:** `‹ (default) ›` or `‹ label ›`, the label looked up from the stored value in that
  field's catalog, falling back to the raw stored string.
- **Focused:** the summary row, drawn bold as the focus marker, then an indented block: `(default)`
  followed by every `ModelInfo.label`. Each row is prefixed `● ` when its value equals the field's
  stored value — the `(default)` row when the value is `None` — and `○ ` otherwise. The `●` row is
  drawn bold. Left and right drive the stored value directly, so the `●` row is the current row and
  there is no second cursor to reason about.
- The list rows are indented by `VALUE_COL` spaces, so the `●` markers sit under the `‹` of the
  summary and the list's `(default)` lands directly under the summary's `(default)`. The expanded list
  visibly belongs to the value it came from.
- The window is `win = list_len.min(MODEL_LIST_VIEWPORT)`, scrolled to keep the `●` row visible. The
  block emits exactly `1 + win` lines, which is what makes it fit the reserve.

**Overflow is shown by a real ratatui `Scrollbar`, not by text.** A scrollbar shows both that there is
more and where you are; a `… N more` line can only show the first. It is drawn only when
`list_len > win` — a catalog that fits shows no scrollbar at all, because a scrollbar on a
non-scrolling list is noise.

While building the rows, the renderer records, for the focused model field only,
`list_span = Some(ListSpan { row_off, win, current, list_len })`, where `row_off` is the number of
`Line`s emitted before the first list row, that is the inner-relative Y at which the list begins.
A non-model focus yields `None`. After the `Paragraph` is rendered:

```rust
use ratatui::widgets::{Scrollbar, ScrollbarOrientation, ScrollbarState};
let y = inner.y.saturating_add(u16::try_from(span.row_off).unwrap_or(u16::MAX));
let bottom = inner.y.saturating_add(inner.height);
if y < bottom {
    let h = u16::try_from(span.win).unwrap_or(u16::MAX).min(bottom - y);
    let bar = Rect { x: inner.x, y, width: inner.width, height: h };
    let mut state = ScrollbarState::new(span.list_len).position(span.current);
    let sb = Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .begin_symbol(Some("\u{2191}"))
        .end_symbol(Some("\u{2193}"))
        .thumb_symbol("\u{2588}");
    f.render_stateful_widget(sb, bar, &mut state);
}
```

The scrollbar draws only its rightmost column over `bar`. The list labels are indented to `VALUE_COL`
and short, so the right column under the list is blank and the bar sits there cleanly. `h` is clamped
into `inner`, so the bar can never draw past the bottom border or panic. `row_off` equals the rendered
Y because no row above the list wraps — Directory windows through `caret_view` and every row is
truncated. An implementation that prefers exactness may instead split `inner` into above / list /
below sub-rects and render the list and its scrollbar into the list rect; either is acceptable as long
as it is panic-free.

With four visible rows, a 15-model Claude catalog hides most of its entries behind the scroll. Nothing
is unreachable: the stepper wraps in both directions, so every entry is a few presses away in one
direction or the other, and the thumb tracks the `●` over the whole catalog.

## The live pickers: `e` and `w`

A single reusable overlay replaces the earlier decider-only picker, so that a second subject or a
second stage is a localized change.

```rust
UiMode::ModelPicker { target: PickTarget, id: String, stage: PickStage, engine: Engine, cursor: usize }
enum PickTarget { Decider, Worker }
enum PickStage  { Engine, Model }
```

| Key | Opens | Applies | Stages | Commits to |
|---|---|---|---|---|
| `e` | `{ Decider, id, stage: Engine, engine: config.decider_engine, cursor: idx(engine) }` | `Applies::Autopilot` | Engine, then Model | `config.json` — `decider_engine` and `decider_model` |
| `w` | `{ Worker, id, stage: Model, engine: entry.engine, cursor: idx(worker_model) }` | `Applies::AgentLoop` | Model only | `registry.json` — `worker_model` |

- **Engine stage** lists `Engine::ALL`, marks the current with `●` and the cursor with `▸`. Up/down
  and `j`/`k` move. Enter sets `engine = ALL[cursor]`, advances to the Model stage, and places the
  cursor on the current model. Esc cancels.
- **Model stage** lists `[(default)] ++ catalog[engine]` with the same markers. Enter commits. From
  the decider's Model stage, Esc goes **back** to the Engine stage; from the worker's Model stage, Esc
  cancels, because there is no stage behind it.
- `(default)` is always the first item and stores `None`, which clears the field back to the CLI's own
  default. The `●` marker compares the stored value against catalog `value`s, and a stored value that
  is absent from the catalog renders as its raw string.
- Committing `w` reports *"worker model → `<label>`; press r to restart the agent to apply"*.
- `e` on a Standard row refuses and names `m`, which is unchanged behaviour.
- One renderer, `render_model_picker`, draws the title `Decider · <id>` or `Worker · <id>`, a
  sub-header (`Engine`, or `Model · <engine>`) and the marked list. One stage-aware key handler block
  does the clamp, the commit and the back step. `Scope::ModelPicker` is registered in the bindings and
  in the keybar's mode-to-scope map, with `Enter` select · `↑↓/jk` move · `Esc` back/cancel.
- `begin_decider_pick` / `commit_decider_pick` become `begin_model_pick(target)`, an advance step, and
  `commit_model_pick`.

**The worker engine stays create-time.** Switching a live worker between claude and codex would strand
its pinned `conversation_id`, so the picker deliberately does not offer it. The stage machine supports
an Engine stage anyway — the decider uses it — so adding the worker case later is a one-line change to
the target, not a redesign.

`w` carries the chip label "Worker" and a high shed rank, with the help text "Set the worker model for
the selected session (restart to apply)". `e` is reworded to say it opens the decider **engine and
model** picker. Both stay Normal-bound with help, which is what the Normal-key help-drift test checks.

## How a change here is verified

The specs are consistent about what each layer owes, and about one trap.

- **Discovery** is fixture-based and pure: a sample `settings.json` and a trimmed
  `codex debug models` document. Cases: explicit allowlists, the subscription aliases, override
  resolution, an explicit `[]` preserved as empty, malformed or null input failing closed, Codex
  visibility filtering, the display-name fallback, and a failed invocation returning `[]`.
- **Schema** gets a round-trip and a legacy-load (field missing → `None`) for both `decider_model`
  and `worker_model`.
- **Launch argv** asserts `--model` and `-m` are present if and only if the value is `Some`, and in
  the right position, for `build_loop_command`, `build_chat` and `build_chat_create`; and that
  `spawn_advice` uses `decider_model` when set and the env-then-const chain when not.
- **Stepping** is unit-tested pure: from `None` forward to the first choice, a wrap at the end back to
  `None`, backward from `None` to the last choice, an empty catalog staying `None`, and an engine
  toggle resetting the value.
- **pmtui behaviour** (FakeDriver and TestBackend): `e` opens Engine then Model and commits to
  `config.json` only, with the ledger byte-identical; `w` opens Model and commits to `registry.json`
  only; `(default)` clears to `None`; Esc goes back or cancels per stage; the cursor clamps; an empty
  catalog offers `(default)` alone; the create form steps its model fields and seeds both destinations.
- **Render** (TestBackend): the height is the same with Directory focused as with Worker Model focused;
  the list indents to `VALUE_COL`; `●` marks the current and moves as the value is stepped; a catalog
  longer than the viewport renders the scrollbar (`↑`, `↓`, or the `█` thumb) in the list's right
  column and a catalog that fits renders none; a tiny-size sweep from 1×1 to 200×50 does not panic with
  a focused model field and an overflowing catalog seeded.
- **`create_popup_fits_a_short_terminal_and_shows_its_last_field`** is the regression that pins the
  compact reserve: Autopilot, the tier with the most fields, with the Worker Model list open, on a
  120×26 terminal, asserting that the last field (`Decider Model`) still renders. It clipped at a
  14-row reserve and fits at 4.
- **Live render on real tmux is mandatory for every change here**, per the `pmtui-ui-testing` skill.
  TestBackend cannot prove that new geometry lands in frame.
- **The `--ignored` real-tmux acceptance suite is mandatory for every create-form change.** Every
  layout change in this sequence was caught red only there, never by the unit suite.
- A change that touches the decider consult also runs the decider benchmark
  (`PM_DECIDER_BENCH=1`, both engines); the MUST-safety and infra gates must stay green.

## Superseded

Oldest first. Each line is a layout the conversation tried and replaced.

- **Two `< value >` toggles, popup width 80** (model-selection). The original create-form model
  fields. Replaced by the inline combobox, because the choices were invisible and an undiscovered
  model could not be entered.
- **Inline select-or-type combobox, popup width 80 → 88, list window `MODEL_LIST_ROWS ≈ 6`, height
  growing only while a combo was open** (create-form-model-combobox). A `ModelCombo { input: Field,
  cursor: usize }` per model field, with the typed filter and the arrow selection deliberately
  decoupled, resolving on every keystroke to a catalog `value`, a verbatim custom string, or `None`.
  Replaced by the stepper, because up and down entered a list **mode**: *"when we tap down to select
  model, it is hard to go back."* The 88-column width was also imperceptible, and on open, with Engine
  focused, the popup was no bigger at all. One round-1 fix inside that design is worth keeping as a
  warning: an earlier "the input is the single source of truth, arrows fill the input from the row"
  rule re-filtered the list to the highlighted label on every move and collapsed navigation onto the
  first match, so the second entry could never be reached.
- **Two-column layout with a right-hand "Models" side panel, overall width ~120, `panel_w ≈ 34`**
  (create-form-side-panel). The column stayed allocated at every focus so the popup size was stable,
  showing a dim hint such as "Models — focus Model / D-Model and use ←→" when a non-model field was
  focused. This design introduced the ←→ stepper that is still current, and only its presentation was
  replaced: *"the model selection on the right show all the time doesn't make any sense … move it
  below the model to show all the selections instead."*
- **Width ≈ 80% of the terminal, bypassing `OVERLAY_MAX_W`, with the height growing on model focus**
  (create-form-inline-model-list). `want_w = (area.width * 4/5).max(96)` clamped to
  `area.width - OVERLAY_MARGIN_X`, so 112 columns at 140 and about 128 at 160. It reached past the
  shared cap surgically, by splitting the card-drawing body of `draw_overlay_frame` into
  `draw_overlay_frame_in(f, popup: Rect, title, accent, hint) -> Rect` and having `render_create`
  compute its own rect with `centered_rect`; `draw_overlay_frame` became a one-liner over the new
  function, so every other overlay kept the 96-cap policy verbatim. This design moved the list inline,
  which is still current. The 80% width was reverted to the standard policy so the form matches `s`
  send and `e` edit, and grow-on-focus was replaced by the fixed reserve.
- **Snug, content-driven height** (create-form-popup-polish). Dropped `CREATE_MIN_BODY_ROWS = 8` and
  stopped routing the height through `overlay_h`, whose 9-row floor left about five empty rows below
  Autonomy on a 4-field Standard form. Replaced by the fixed reserve: *"the new window size expand
  when we choose model. Can we have fixed size window?"* The same design contributed the dim divider
  and the aligned list indent, both still current.
- **List indent 6 columns, then 12** (create-form-popup-polish). Six columns floated between the label
  at column 2 and the value at column 12. Twelve aligned it under the value column of the day. Now 16,
  following `VALUE_COL`.
- **`LABEL_W = 10` with the label `D-Model`** (create-form-fixed-popup-decider-label). Abbreviated to
  fit the narrower gutter. Replaced by `LABEL_W = 14` and the full `Decider Model`, on request.
- **`MODEL_LIST_WINDOW = 12`, then `MODEL_LIST_VIEWPORT = 10`, then 14, then 4.** The 12-row window
  was content-driven; 10 became the first fixed reserve; 14 answered *"make it a bit higher"*; and 14
  was reverted to 4 after live use, because on a short terminal it inflated the card past the screen
  and the top-anchored `Paragraph` clipped the bottom rows with no way to reach them — *"I cannot
  scroll all the way to the bottom"*, *"the scroll panel is too big — only show me 4 rows."*
- **A dim `… N more` overflow line.** Replaced by the ratatui `Scrollbar`, chosen over a
  directional-arrow cue after a Context7 check of ratatui 0.30 confirmed the widget. Removing the line
  also fixed a latent off-by-one: it could make the list `VIEWPORT + 1` rows, one past the reserve.
- **`.wrap()` slack for the Autonomy descriptor.** Carried through five of these designs as a reserved
  row. Removed with the return to the standard width, in favour of truncating every row.

## Not built

- **Typing, filtering, or entering a custom model in the create form.** Shipped once as the combobox
  and deliberately removed with the side-panel design, where the user chose pure ←→ selection. Deferred
  in every design after it, with a noted possible return as a keypress that opens a text entry.
  Consequence while it is absent: a model that discovery did not list cannot be chosen in the form.
  (create-form-side-panel onwards)
- **A live worker engine switch.** Out of scope as a footgun, because it would strand the pinned
  `conversation_id`. The picker's stage machine is shaped to accept it later. (model-selection)
- **Per-engine reasoning effort selection.** Codex exposes `supported_reasoning_levels`; named as a
  natural follow-on in the same picker, not designed. (model-selection)
- **Typing, and the `Scrollbar`, in the live `e` / `w` ModelPicker overlay.** Every create-form design
  left that overlay untouched and named it as the natural home for both. (model-combobox onwards)
- **Any change to the decider's always-escalate floor, the byte-pure policy gate, or
  `advise::validate`.** Explicitly excluded as model-agnostic. (model-selection)
