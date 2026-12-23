//! Is the agent blocked on a terminal decision? [`classify_dialog`] recognizes a
//! numbered dialog block and extracts its question, choices, selection mode and
//! current state. This module never answers one; the driver must actively prove a
//! delegable menu reacts to navigation before any submit key is sent.

/// Whether a recognised dialog is a positively identified goal-choice UI or must
/// stay with the human.
///
/// `HumanOnly` is the default. A dialog becomes `DelegableChoice` only when its
/// footer explicitly says Enter selects an option and the current selection marker
/// was captured. Permission, command-approval, trust, and unknown dialog chrome
/// therefore fail closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneDialogClass {
    DelegableChoice,
    HumanOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneDialogMode {
    Single,
    Multiple,
}

/// A BLOCKING interactive dialog detected on a pane: the decision the agent is
/// waiting on, the choices it offered, and the minimum metadata required to move
/// its selection safely. Extracted (never answered) by [`classify_dialog`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneDialog {
    /// The question line verbatim, trimmed (e.g. `Do you want to create hello.txt?`).
    pub question: String,
    /// The numbered choices in the order drawn, stripped of the `❯` selection
    /// marker and the `<n>. ` prefix (e.g. `["Yes", "Yes, allow all edits during
    /// this session (shift+tab)", "No"]`).
    pub options: Vec<String>,
    /// Zero-based option carrying the live `❯`/`›` marker. `None` when the
    /// capture did not contain a marker; such a dialog is always human-only.
    pub selected_index: Option<usize>,
    /// Radio-style single choice or checkbox-style multi selection.
    pub mode: PaneDialogMode,
    /// Checked pane-option indices for [`PaneDialogMode::Multiple`].
    pub checked_indices: Vec<usize>,
    /// Whether the dialog's own chrome positively identifies it as a delegable
    /// choice rather than a permission, trust, or unknown prompt.
    pub class: PaneDialogClass,
    /// Stable hash of the nearby heading and lines between the question and options. This
    /// captures account, command, and similar authority-bearing context without persisting it
    /// in human-facing stops.
    pub context_hash: u64,
    /// The rows the question CONTINUES FROM, in draw order — see [`wrapped_question_rows`].
    ///
    /// Carried because the floor cannot read the hash. [`PaneDialog::question`] holds only the row
    /// the scan anchored on, and the marker may sit in any row above it.
    pub wrapped_from: Vec<String>,
}

impl PaneDialog {
    /// The text the authority floor must see: every row of the question, then the question.
    ///
    /// NOT `question` alone, which is what shipped. A wrapped `Shall I publish the release to the
    /// / production registry?` left `publish` in the discarded head row, so
    /// `hard_floor_hit_in(&dialog.question, ..)` found nothing and an `AutoFlow` session answered a
    /// publish dialog from the decider instead of escalating it. The floor is a safety gate, so it
    /// reads the whole question or it is not a gate.
    ///
    /// AND NOT ONE ROW ABOVE, which is what the first cut of this fix did. A question is however
    /// many rows the pane width makes it: at 48 columns the example above needs THREE, and reading
    /// one left `publish` out again. Worse, a 40-column pane put `production` in the one row that
    /// was read, so the gate looked closed while it was passing on where the words happened to
    /// land. Measured by an independent review with this function's own example sentence.
    ///
    /// The decider's consult reads this too (`dialog_advice`); a person reads
    /// [`PaneDialog::display_question`] instead.
    pub fn authority_text(&self) -> String {
        if self.wrapped_from.is_empty() {
            return self.question.clone();
        }
        let mut text = self.wrapped_from.join(" ");
        text.push(' ');
        text.push_str(&self.question);
        text
    }

    /// The text the FLOOR reads: [`PaneDialog::authority_text`], plus the same rows welded with NO
    /// space between them.
    ///
    /// EACH JOIN IS WRONG ON ITS OWN, and the backlog row called that a choice between two wrong
    /// answers. It is not a choice. A space rebuilds a WORD-boundary wrap and hides a mid-word one
    /// (`Shall I pub` / `lish the change now?` joins to `Shall I pub lish …`, and the floor sees no
    /// `publish`); no space rebuilds the mid-word wrap and welds every word-boundary one
    /// (`…release to the` + `production registry?` gives `theproduction`). The floor is a one-way
    /// safety gate that must OVER-READ — that is already why it reads every row rather than the
    /// question alone — so it takes the UNION: a marker in EITHER reconstruction closes it. The
    /// cost is a gate that can close on a word no pane ever showed, which is the safe direction.
    ///
    /// Only the floor gets this. The decider's consult still reads `authority_text`, which has to
    /// stay a sentence someone can act on.
    /// → `docs/decisions.md`, "a mid-word wrap closes the floor too".
    pub fn floor_text(&self) -> String {
        if self.wrapped_from.is_empty() {
            return self.question.clone();
        }
        let mut text = self.authority_text();
        text.push(' ');
        for row in &self.wrapped_from {
            text.push_str(row.trim());
        }
        text.push_str(self.question.trim());
        text
    }

    /// The question as a PERSON should read it: the anchor row joined to the rows it continues,
    /// ONLY when they read as one sentence, else the anchor row alone.
    ///
    /// One sentence means: walking up from the anchor, every row starts in lowercase (it continues
    /// the sentence) until one starts in uppercase (it starts it). Any other row aborts the join: a
    /// chip row (`☐ Formatter`), a tool heading (`● Write(hello.txt)`), a `>` banner or a rule. So
    /// does a lowercase anchor with nothing above it that starts a sentence, such as a bare
    /// `git push now?`, and an uppercase "start" with more words above it. NARROWER THAN [`PaneDialog::authority_text`], which must over-read for the
    /// floor, and which would otherwise put rows above the dialog into a stop other agents read.
    pub fn display_question(&self) -> String {
        let starts = |row: &str, case: fn(char) -> bool| row.chars().next().is_some_and(case);
        // The trust recognisers cut their anchor out of the MIDDLE of a row, so the rows above
        // it were never part of that sentence.
        let trust = [CODEX_TRUST_QUESTION, CODEX_TRUST_FOLDER_QUESTION]
            .contains(&self.question.to_ascii_lowercase().as_str());
        if trust || !starts(&self.question, char::is_lowercase) {
            return self.question.clone();
        }
        for (taken, row) in self.wrapped_from.iter().rev().enumerate() {
            if starts(row, char::is_uppercase) {
                let from = self.wrapped_from.len() - taken - 1;
                // MORE WORDS ABOVE THE "START" means a capital mid-sentence stopped the walk early
                // (`… to the` / `External Auditors and` / `delete it?`). A partial join reads as
                // whole while missing its subject, which is worse than the plain fragment.
                if from > 0 && starts(&self.wrapped_from[from - 1], char::is_alphabetic) {
                    break;
                }
                let mut text = self.wrapped_from[from..].join(" ");
                text.push(' ');
                text.push_str(&self.question);
                return text;
            }
            if !starts(row, char::is_lowercase) {
                break;
            }
        }
        self.question.clone()
    }

    pub fn identity_fingerprint(&self) -> u64 {
        let mut hash = self.context_hash;
        hash = hash_text(hash, &self.question);
        for option in &self.options {
            hash = hash_text(hash, option);
        }
        hash = hash_text(
            hash,
            match self.mode {
                PaneDialogMode::Single => "single",
                PaneDialogMode::Multiple => "multiple",
            },
        );
        hash = hash_text(
            hash,
            match self.class {
                PaneDialogClass::DelegableChoice => "delegable",
                PaneDialogClass::HumanOnly => "human_only",
            },
        );
        for checked in &self.checked_indices {
            hash = hash_text(hash, &checked.to_string());
        }
        hash
    }

    pub fn dashboard_answerable(&self) -> bool {
        self.class == PaneDialogClass::DelegableChoice
            && self.selected_index.is_some()
            && (self.mode == PaneDialogMode::Single || self.checked_indices.is_empty())
            && !self
                .options
                .iter()
                .enumerate()
                .any(|(index, option)| self.options[..index].contains(option))
    }
}

/// Whether a terminal option represents a concrete selection rather than opening a
/// free-text or chat sub-flow. Every automated or dashboard-driven choice path shares
/// this predicate so meta options remain attach-only.
pub fn dialog_option_is_concrete(option: &str) -> bool {
    let lower = option.trim().to_ascii_lowercase();
    ![
        "type something",
        "something else",
        "chat about this",
        "provide another",
        "provide your own",
        "enter another",
        "another response",
        "different answer",
        "enter a response",
        "write a response",
        "free text",
        "custom answer",
        "write your own",
        "specify another",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
        && !lower.starts_with("other")
}

/// How many trailing non-empty lines [`classify_dialog`] scans for a dialog block.
///
/// 24: a dialog is the LAST thing drawn (it replaces the input box and its footer), so this only
/// needs headroom for a long option list and a wrapped footer inside the caller's 40-line capture.
const DIALOG_TAIL_LINES: usize = 24;

/// A dialog must offer at least this many numbered options before it is reported.
/// Ordinary transcript prose that happens to end in `?` cannot clear this bar, and
/// a real permission dialog always offers at least yes/no.
const DIALOG_MIN_OPTIONS: usize = 2;

/// How many lines of interleaved CONTEXT may sit between a dialog's question and the first of its
/// numbered options.
///
/// claude puts them adjacent; codex prints the command it wants to run in between (`Environment:
/// local`, `$ awk …`), so a strict-adjacency scan found zero options and the pane sat `Busy` until
/// the 30-minute stall backstop fired a misleading `Stuck`. 2 is what the capture needs; 4 leaves
/// headroom for a wrapped command without letting a question reach an unrelated numbered list
/// further down the pane. The `Esc to cancel` footer below the options is still the main guard.
pub(super) const DIALOG_MAX_QUESTION_GAP: usize = 4;

/// Recognise a BLOCKING interactive dialog on a `capture_tail` snapshot and extract what the human
/// must decide. `None` for every other pane. Pure, panic-free, and deliberately independent of
/// [`classify_pane`](super::classify_pane): a dialog pane classifies `Busy` (no bare prompt), so
/// without this the harness re-parks until the stall backstop fires a misleading `Stuck`.
///
/// ALL THREE parts are required, in this order, inside the tail window:
///   1. a line ending in `?` that is not itself a numbered option,
///   2. below it — after at most [`DIALOG_MAX_QUESTION_GAP`] lines of context —
///      [`DIALOG_MIN_OPTIONS`]+ numbered options (`<n>. <text>`, the selected one led by `❯` or
///      `›`), with deeper-indented continuation lines folded into the option they wrap,
///   3. below the options, a footer offering `Esc to cancel`.
///
/// Dropping any of the three lets ordinary prose through, and a false dialog escalates a session
/// that is working fine. Scanning BACKWARDS returns the LOWEST block, i.e. the live dialog rather
/// than an older one still on screen.
///
/// The trust dialogs are PHRASE-ANCHORED EXCEPTIONS ([`classify_codex_trust_dialog`],
/// [`classify_claude_trust_dialog`]) run only on a window these rules already declined, so the
/// general rules stay exactly as narrow as they are.
pub fn classify_dialog(capture: &str) -> Option<PaneDialog> {
    let non_empty: Vec<&str> = capture.lines().filter(|l| !l.trim().is_empty()).collect();
    let start = non_empty.len().saturating_sub(DIALOG_TAIL_LINES);
    // `saturating_sub` keeps `start <= len`, so the slice cannot be out of range.
    let window = &non_empty[start..];
    for q in (0..window.len()).rev() {
        let question = window[q].trim();
        // (1) A question line — and not a numbered option that happens to end in `?`.
        if !question.ends_with('?') || dialog_option_text(window[q]).is_some() {
            continue;
        }
        // (2) The numbered options beneath it, after at most DIALOG_MAX_QUESTION_GAP
        // lines of interleaved context (claude has none; codex prints the command).
        let collected = collect_dialog_options(window, q);
        if collected.options.len() < DIALOG_MIN_OPTIONS {
            continue;
        }
        // (3) The `Esc to cancel` footer, BELOW the option block.
        if let Some((footer_offset, footer)) = window[collected.end..]
            .iter()
            .enumerate()
            .find(|(_, l)| l.to_ascii_lowercase().contains("esc to cancel"))
        {
            let footer = footer.to_ascii_lowercase();
            let footer_is_live_tail = collected.end + footer_offset + 1 == window.len();
            let mode = if collected.checkbox_count == collected.options.len()
                && collected.submit_control
            {
                PaneDialogMode::Multiple
            } else {
                PaneDialogMode::Single
            };
            let structurally_complete = match mode {
                PaneDialogMode::Single => collected.checkbox_count == 0,
                PaneDialogMode::Multiple => true,
            };
            let class = if collected.selected_index.is_some()
                && footer.contains("enter to select")
                && footer_is_live_tail
                && structurally_complete
                && !permission_like(question, &collected.options)
            {
                PaneDialogClass::DelegableChoice
            } else {
                PaneDialogClass::HumanOnly
            };
            return Some(PaneDialog {
                question: question.to_string(),
                options: collected.options,
                selected_index: collected.selected_index,
                mode,
                checked_indices: collected.checked_indices,
                class,
                context_hash: dialog_context_hash(window, q, collected.start),
                wrapped_from: wrapped_question_rows(window, q)
                    .into_iter()
                    .map(str::to_string)
                    .collect(),
            });
        }
    }
    classify_codex_trust_dialog(window).or_else(|| classify_claude_trust_dialog(window))
}

/// Content anchors that identify authority-changing prompts even if a future CLI
/// renders them with the same navigation footer as an ordinary question. These are
/// intentionally narrow, measured permission phrases; unknown wording remains
/// human-only unless it also clears the positive choice-chrome test.
fn permission_like(question: &str, options: &[String]) -> bool {
    let question = question.to_ascii_lowercase();
    if question.contains("would you like to run the following command?")
        || question.contains("do you trust the contents of this directory?")
        || question.contains("do you trust the files in this folder?")
        || question.contains("trust this folder?")
    {
        return true;
    }
    options.iter().any(|option| {
        let option = option.to_ascii_lowercase();
        [
            "allow all edits during this session",
            "allow always",
            "allow once",
            "don't ask again",
            "do not ask again",
            "tell claude what to do differently",
            "tell codex what to do differently",
        ]
        .iter()
        .any(|marker| option.contains(marker))
    })
}

/// The numbered option block below the question at `window[q]` → the options in draw
/// order, and the index of the first line AFTER the block (where a caller looks for a
/// footer). Empty options mean there is no block within
/// [`DIALOG_MAX_QUESTION_GAP`] lines.
///
/// Shared by both recognisers in [`classify_dialog`] rather than copied, so the one
/// phrase-anchored exception cannot drift from the general rule it is an exception to.
struct CollectedOptions {
    options: Vec<String>,
    start: usize,
    end: usize,
    selected_index: Option<usize>,
    checked_indices: Vec<usize>,
    checkbox_count: usize,
    submit_control: bool,
}

fn collect_dialog_options(window: &[&str], q: usize) -> CollectedOptions {
    let mut i = q + 1;
    while i < window.len()
        && i < q + 1 + DIALOG_MAX_QUESTION_GAP
        && dialog_option_text(window[i]).is_none()
    {
        i += 1;
    }
    let start = i;
    let mut options: Vec<String> = Vec::new();
    let mut selected_index = None;
    let mut checked_indices = Vec::new();
    let mut checkbox_count = 0usize;
    let mut submit_control = false;
    while i < window.len() {
        if let Some(option) = dialog_option(window[i]) {
            if option.selected {
                selected_index = Some(options.len());
            }
            if let Some(checked) = option.checked {
                checkbox_count += 1;
                if checked {
                    checked_indices.push(options.len());
                }
            }
            options.push(option.text.to_string());
        } else if !options.is_empty()
            && checkbox_count > 0
            && window[i].trim().eq_ignore_ascii_case("submit")
        {
            submit_control = true;
            break;
        } else if !options.is_empty() && !dialog_block_boundary(window[i]) {
            // A WRAPPED option: codex breaks a long choice onto deeper-indented
            // continuation lines. Fold it back into the choice it belongs to —
            // without this the run STOPS at the wrap, so the human is shown a
            // truncated option and every choice below it is silently dropped.
            if let Some(last) = options.last_mut() {
                last.push(' ');
                last.push_str(window[i].trim());
            }
        } else {
            break;
        }
        i += 1;
    }
    CollectedOptions {
        options,
        start,
        end: i,
        selected_index,
        checked_indices,
        checkbox_count,
        submit_control,
    }
}

fn dialog_block_boundary(line: &str) -> bool {
    let trimmed = line.trim();
    let lower = trimmed.to_ascii_lowercase();
    trimmed.is_empty()
        || lower.contains("esc to cancel")
        || lower.starts_with("press enter to")
        // codex 0.179's footers: "enter confirm · esc skip", "enter continue · esc back".
        || (lower.starts_with("enter ") && lower.contains("esc "))
        || trimmed
            .chars()
            .all(|c| matches!(c, '─' | '━' | '═' | '-' | ' '))
}

/// codex's startup trust question, VERBATIM (lowercased for a case-insensitive match) — the anchor
/// the one exception in [`classify_dialog`] turns on. Captured live from `codex 0.146.1.355`.
///
/// A whole sentence naming directory trust is what makes matching it MID-LINE safe: no structural
/// rule is relaxed, so no prose can back into a dialog verdict. It is the only string in this
/// module matched as CONTENT rather than chrome, so [`FIXTURE_CODEX_DIALOG_TRUST`] is the tripwire
/// for codex rewording it.
pub(super) const CODEX_TRUST_QUESTION: &str = "do you trust the contents of this directory?";
const CODEX_TRUST_FOLDER_QUESTION: &str = "trust this folder?";
/// codex's hook-trust prompt, shown after folder trust. A short phrase, not a sentence, so it
/// counts only as the WHOLE line (its heading), never mid-line in agent prose.
const CODEX_HOOKS_REVIEW: &str = "hooks need review";
const CLAUDE_TRUST_QUESTION: &str =
    "quick safety check: is this a project you created or one you trust?";

/// Recognise codex's startup trust dialog on a window whose general rules ([`classify_dialog`])
/// already found nothing.
///
/// It blocks the FIRST launch in any directory codex has not seen and no approval or sandbox flag
/// skips it (all three measured). It draws no prompt and no busy marker, so [`classify_pane`] reads
/// it `Busy` and the session sits until the stall backstop reports a misleading "wedged" `Stuck`.
///
/// Two guards, and the anchor does the work: a line CONTAINING [`CODEX_TRUST_QUESTION`] (mid-line
/// is the point — that `?` is mid-paragraph, which is why general clause 1 cannot see it), then
/// [`DIALOG_MIN_OPTIONS`]+ options within [`DIALOG_MAX_QUESTION_GAP`] lines via the same
/// [`collect_dialog_options`]. Deliberately NO footer requirement: the anchor is already
/// dialog-only text, so a footer check buys nothing against prose and adds a way to MISS the
/// dialog when codex reflows it. Recognising is all this does; a human makes the trust decision.
fn classify_codex_trust_dialog(window: &[&str]) -> Option<PaneDialog> {
    // Backwards, like the general scan and for the same reason: the LOWEST match is the
    // live dialog, not an older one still visible further up the transcript.
    for q in (0..window.len()).rev() {
        let trimmed = window[q].trim();
        let lower = trimmed.to_ascii_lowercase();
        let Some((at, anchor)) = [
            CODEX_TRUST_QUESTION,
            CODEX_TRUST_FOLDER_QUESTION,
            CODEX_HOOKS_REVIEW,
        ]
        .into_iter()
        .filter_map(|anchor| match anchor {
            CODEX_HOOKS_REVIEW => (lower == anchor).then_some((0, anchor)),
            _ => lower.find(anchor).map(|at| (at, anchor)),
        })
        .min_by_key(|(at, _)| *at) else {
            continue;
        };
        let collected = collect_dialog_options(window, q);
        if collected.options.len() < DIALOG_MIN_OPTIONS {
            continue;
        }
        // Report the QUESTION alone, not the wrapped paragraph it leads: the human reads
        // it as a one-line stop. `to_ascii_lowercase` is byte-for-byte length-preserving,
        // so the match offsets are valid char boundaries in the original too; `get`
        // keeps that panic-free regardless of what codex ever paints.
        let end = at + anchor.len();
        let question = trimmed.get(at..end).unwrap_or(trimmed);
        return Some(PaneDialog {
            question: question.to_string(),
            options: collected.options,
            selected_index: collected.selected_index,
            mode: PaneDialogMode::Single,
            checked_indices: Vec::new(),
            class: PaneDialogClass::HumanOnly,
            context_hash: dialog_context_hash(window, q, collected.start),
            wrapped_from: wrapped_question_rows(window, q)
                .into_iter()
                .map(str::to_string)
                .collect(),
        });
    }
    None
}

/// Recognise Claude's startup workspace trust dialog on a window whose general rules already found
/// nothing. Like the codex trust dialog, this is human-only: a person decides whether project-local
/// files may influence the agent before any ordinary Message can be sent.
///
/// Every anchor must sit where the live dialog draws it (`FIXTURE_CLAUDE_DIALOG_TRUST`): the two
/// options within [`CLAUDE_TRUST_MAX_SPAN`] rows below the question, the words `Security guide`
/// somewhere in the text between the question and the options, and the `Enter to confirm` footer within
/// [`DIALOG_MAX_QUESTION_GAP`] rows after them. Four literal anchors scattered over a transcript
/// that merely shows the dialog's text are not the dialog.
fn classify_claude_trust_dialog(window: &[&str]) -> Option<PaneDialog> {
    for q in (0..window.len()).rev() {
        let trimmed = window[q].trim();
        let lower = trimmed.to_ascii_lowercase();
        let Some(at) = lower.find(CLAUDE_TRUST_QUESTION) else {
            continue;
        };
        let below = &window[q + 1..window.len().min(q + 1 + CLAUDE_TRUST_MAX_SPAN)];
        let options = collect_claude_trust_options(below, q + 1);
        if options.options.len() < DIALOG_MIN_OPTIONS {
            continue;
        }
        // The rows between question and options READ AS ONE TEXT: newer Claude ends a sentence with
        // the link, and a narrow pane can wrap it mid-phrase. → `docs/decisions.md`, "Claude's
        // trust dialog is recognised in its "adds skills" layout".
        let between = window[q + 1..options.start]
            .iter()
            .map(|line| line.trim())
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase();
        let has_security_anchor = between.contains("security guide");
        let footer_rows =
            &window[options.end..window.len().min(options.end + DIALOG_MAX_QUESTION_GAP)];
        let has_enter_footer = footer_rows.iter().any(|line| {
            line.trim()
                .eq_ignore_ascii_case("Enter to confirm · Esc to cancel")
        });
        if !has_security_anchor || !has_enter_footer {
            continue;
        }
        let end = at + CLAUDE_TRUST_QUESTION.len();
        let question = trimmed.get(at..end).unwrap_or(trimmed);
        return Some(PaneDialog {
            question: question.to_string(),
            options: options.options,
            selected_index: options.selected_index,
            mode: PaneDialogMode::Single,
            checked_indices: Vec::new(),
            class: PaneDialogClass::HumanOnly,
            context_hash: dialog_context_hash(window, q, options.start),
            wrapped_from: wrapped_question_rows(window, q)
                .into_iter()
                .map(str::to_string)
                .collect(),
        });
    }
    None
}

/// How many rows below its question the Claude trust dialog may draw its options. The live dialog
/// draws them 8 rows below; the margin covers a wrapped paragraph on a narrower pane.
const CLAUDE_TRUST_MAX_SPAN: usize = 14;

/// The trust dialog's two options in `lines`, which start at row `offset` of the window; `start`
/// and `end` are WINDOW indices, as every other option producer returns them. The options must be
/// adjacent rows: anything between them is not this dialog.
fn collect_claude_trust_options(lines: &[&str], offset: usize) -> CollectedOptions {
    let mut options = Vec::new();
    let mut selected_index = None;
    let mut start = offset;
    let mut end = offset;
    for (row, line) in lines.iter().enumerate() {
        let mut rest = line.trim_start();
        let selected = rest.starts_with('❯');
        if let Some(after_marker) = rest.strip_prefix('❯') {
            rest = after_marker.trim_start();
        }
        let label = rest.trim();
        if !matches!(label, "No, exit" | "Yes, I trust this folder") {
            if options.is_empty() {
                continue;
            }
            break;
        }
        if options.is_empty() {
            start = offset + row;
        }
        if selected {
            selected_index = Some(options.len());
        }
        options.push(label.to_string());
        end = offset + row + 1;
    }
    CollectedOptions {
        options,
        selected_index,
        start,
        end,
        checked_indices: Vec::new(),
        checkbox_count: 0,
        submit_control: false,
    }
}

/// How many continuation rows a question may have. A 40-column pane fits roughly 150 characters in
/// four rows, which is past any question either CLI writes; the cap is what stops an unpunctuated
/// run of prose above the dialog being read as part of it.
const DIALOG_MAX_WRAP_ROWS: usize = 4;

/// The row above the question, for the dialog's IDENTITY only.
///
/// DELIBERATELY NOT the floor's rule, which is [`wrapped_question_rows`]. This one takes a single
/// row and accepts a finished sentence, because that is what it has always hashed: a codex command
/// or an account line above the question is exactly the authority-bearing context
/// [`dialog_context_hash`] exists to fold in. Widening it would move every dialog's identity, and a
/// stop parked by an older build reconciles by that hash (`stops.rs`), so this stays put.
///
/// Declined when the row is a numbered option, a block boundary, or a question of its own — the
/// last because a redrawn dialog leaves the PREVIOUS question directly above this one.
fn dialog_heading<'a>(window: &[&'a str], question: usize) -> Option<&'a str> {
    let heading = question
        .checked_sub(1)
        .and_then(|index| window.get(index))?;
    (dialog_option_text(heading).is_none()
        && !dialog_block_boundary(heading)
        && !heading.trim().ends_with('?'))
    .then_some(heading.trim())
}

/// Every row the question wrapped FROM, nearest last, so joining them in order rebuilds it.
///
/// A question is however many rows the pane width makes it, so this walks up rather than taking
/// one. It stops at the first row that cannot be a continuation:
///
/// - a numbered option or a block boundary, which belong to the dialog's own chrome;
/// - a row ending in `?`, which is a previous question left by a redraw; or
/// - a row ending in `.`, `!` or `:`, because a wrap never breaks after a finished sentence.
///
/// THAT LAST RULE IS WHAT KEEPS PROSE OUT, and it is why this cannot be `dialog_heading`. The
/// window has already dropped blank rows, so "the row above" is the nearest non-empty row however
/// far above — an agent's own `I reset the worktree before measuring.` sat there and put `reset` in
/// front of the floor, which closes the gate on a harmless menu. A closed gate is not free: it
/// persists `dashboard_answerable = false`, so the human must attach to tmux to answer. Measured on
/// real claude and codex shapes by an independent review.
fn wrapped_question_rows<'a>(window: &[&'a str], question: usize) -> Vec<&'a str> {
    let mut rows = Vec::new();
    let mut at = question;
    while rows.len() < DIALOG_MAX_WRAP_ROWS {
        let Some(above) = at.checked_sub(1).and_then(|index| window.get(index)) else {
            break;
        };
        let trimmed = above.trim();
        if dialog_option_text(above).is_some()
            || dialog_block_boundary(above)
            || trimmed.ends_with(['?', '.', '!', ':'])
        {
            break;
        }
        rows.push(trimmed);
        at -= 1;
    }
    rows.reverse();
    rows
}

fn dialog_context_hash(window: &[&str], question: usize, options_start: usize) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    if let Some(heading) = dialog_heading(window, question) {
        hash = hash_text(hash, heading);
    }
    window[question + 1..options_start]
        .iter()
        .fold(hash, |hash, line| hash_text(hash, line.trim()))
}

fn hash_text(mut hash: u64, text: &str) -> u64 {
    for byte in text.bytes().chain(std::iter::once(0xff)) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}

/// A numbered dialog option line (`❯ 1. Yes` / `   3. No` / codex's `› 1. Yes,
/// proceed (y)`) → its bare text, with the selection marker, the leading whitespace
/// and the `<n>. ` prefix gone. `None` for anything else — including a plain numbered
/// content line such as the diff row `  1 hi` (no `.` after the number).
pub(super) fn dialog_option_text(line: &str) -> Option<&str> {
    dialog_option(line).map(|option| option.text)
}

struct ParsedDialogOption<'a> {
    text: &'a str,
    selected: bool,
    checked: Option<bool>,
}

/// As [`dialog_option_text`], plus whether this row carries the live selection
/// marker. Kept private so callers cannot accidentally parse a choice without
/// also applying [`classify_dialog`]'s full shape and footer checks.
fn dialog_option(line: &str) -> Option<ParsedDialogOption<'_>> {
    let mut rest = line.trim_start();
    // The currently-selected option carries a marker; the rest are padded. claude
    // draws `❯` U+276F, codex draws `›` U+203A — and without the codex marker its
    // selected choice fell through to the digit test (the marker is not a digit),
    // returned `None`, and took the whole option block with it, so `classify_dialog`
    // never fired on a codex approval dialog at all.
    let selected = rest.starts_with(['❯', '›']);
    if let Some(after_marker) = rest.strip_prefix(['❯', '›']) {
        rest = after_marker.trim_start();
    }
    // `<n>` — at least one ASCII digit, then a literal `.`, then the text.
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 {
        return None;
    }
    let text = rest[digits..].strip_prefix('.')?.trim();
    let (text, checked) = if let Some(text) = text.strip_prefix("[✔]") {
        (text.trim(), Some(true))
    } else if let Some(text) = text.strip_prefix("[ ]") {
        (text.trim(), Some(false))
    } else if let Some(text) = text
        .strip_prefix("[x]")
        .or_else(|| text.strip_prefix("[X]"))
    {
        (text.trim(), Some(true))
    } else {
        (text, None)
    };
    if text.is_empty() {
        None
    } else {
        Some(ParsedDialogOption {
            text,
            selected,
            checked,
        })
    }
}
