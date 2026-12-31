//! The real driver: every tmux operation as a `tmux(1)` subprocess against a
//! private server socket. The shell-quoting, the exit-code wrapper script and the
//! exact-match target anchors sit here with it because they exist only to build
//! those command lines — and getting an anchor's form wrong is how every nudge
//! silently failed once already.

use anyhow::{Context, Result, bail};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::clock::Epoch;

use super::dialog_keys;
use super::driver::{Driver, Killed, StepHandle};
use super::launch::{LaunchError, LaunchOutcome, ManagedEnv};
use super::orphan_client;

const CODEX_DRAFT_MATCH_CHARS: usize = 32;

/// Whether the bottom-most Codex composer still contains the payload we just sent, read from a
/// styled (`capture-pane -e`) capture.
///
/// Codex echoes submitted prompts with the same `›` lead, so the LAST such row is the live
/// composer; after submission it returns to a rotating placeholder, drawn dim where typed text is
/// plain, so a dim draft is the placeholder whatever its words.
///
/// A bracketed paste may show only a line's leading part, so any payload line's PREFIX counts. A
/// literal send is one line that codex wraps onto indented continuation rows, so there the draft
/// must be the WHOLE message (compared without whitespace, since a wrap drops the space at a word
/// break): a prefix would match the placeholder — `Write tests` is a prefix of `Write tests for
/// @filename` — and press Enter on an empty composer until the send failed.
pub(super) fn codex_draft_visible(capture: &str, text: &str, pasted: bool) -> bool {
    let lines = crate::ansi::styled_lines(capture);
    let rows: Vec<String> = lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect()
        })
        .collect();
    let Some(at) = rows
        .iter()
        .rposition(|row| row.trim_start().starts_with('›'))
    else {
        return false;
    };
    let draft = rows[at]
        .trim()
        .strip_prefix('›')
        .map(str::trim)
        .unwrap_or_default();
    if draft.starts_with("[Pasted Content ") {
        return true;
    }
    if super::send_gate::placeholder_drawn(&lines[at]) {
        return false;
    }
    if !pasted {
        let continuation = rows[at + 1..]
            .iter()
            .take_while(|row| row.starts_with(' ') && !row.trim().is_empty());
        let shown: String = std::iter::once(draft)
            .chain(continuation.map(String::as_str))
            .flat_map(str::chars)
            .filter(|ch| !ch.is_whitespace())
            .collect();
        let wanted: String = text.chars().filter(|ch| !ch.is_whitespace()).collect();
        return !wanted.is_empty() && shown == wanted;
    }
    text.lines().map(str::trim).any(|line| {
        let prefix: String = line.chars().take(CODEX_DRAFT_MATCH_CHARS).collect();
        !prefix.is_empty() && draft.starts_with(&prefix)
    })
}

/// Did that capture PROVE the draft was submitted?
///
/// AN UNREADABLE CAPTURE PROVES NOTHING. `capture_tail_styled` maps a nonzero tmux exit to
/// `Ok("")`, so asking `codex_draft_visible` alone answered "no draft showing" — i.e. SUBMITTED —
/// for a pane it could not read at all, and a send whose bytes were never submitted reported
/// success. The rule is the opposite: a failed proof is `SUBMIT_UNPROVEN` and exit 1, because the
/// bytes are in the box and only a person can clear them.
///
/// A codex pane that submitted still draws its composer, so empty here is a failed read and never
/// a quiet success.
pub(super) fn submit_proven(capture: &str, text: &str, pasted: bool) -> bool {
    !capture.trim().is_empty() && !codex_draft_visible(capture, text, pasted)
}

/// POSIX single-quote escaping so arbitrary argv/paths survive the shell.
pub(crate) fn shq(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for c in s.chars() {
        if c == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(c);
        }
    }
    out.push('\'');
    out
}

/// The largest shell command one interactive launch may hand `tmux new-session`, in bytes after
/// shell quoting.
///
/// tmux sends a command's whole argument list to the server as ONE message, capped by its 16 KiB
/// `MAX_IMSGSIZE` less the header: measured on tmux 3.6a, 16,300 bytes launched and 16,330 failed.
/// That message also carries the session name, cwd, size flags and the `-e` env pairs, so 12 KiB
/// leaves about 4 KiB for them.
pub const LAUNCH_COMMAND_MAX_BYTES: usize = 12 * 1024;

/// How [`Driver::send_keys`] says its submit proof failed: the text was pasted and every Enter it
/// is allowed left it in the composer.
///
/// A CONST because this is the one send error that is NOT transient — the bytes are in the box and
/// only a person can clear them — so a caller must be able to tell it from every other failure.
/// `pmtui message` keys on it to answer 1 rather than 3.
pub const SUBMIT_UNPROVEN: &str = "the composer still held the message";

/// The shell command [`TmuxDriver`] runs for an interactive `argv`: every argument
/// single-quoted ([`shq`]) and space-joined. [`LAUNCH_COMMAND_MAX_BYTES`] bounds its length.
pub fn launch_command(argv: &[String]) -> String {
    argv.iter().map(|a| shq(a)).collect::<Vec<_>>().join(" ")
}

/// The size a DETACHED agent pane is created at (`new-session -x/-y`): a detached session with no
/// client uses tmux's `default-size` (80x24) and `capture-pane` returns exactly that, so the
/// preview under-filled its panel. Tunable per run via `PM_AGENT_COLS`/`PM_AGENT_ROWS`.
///
/// Deliberately NOT `window-size manual`: `-x/-y` sets only the INITIAL detached size, so a human
/// who attaches still gets tmux's resize-to-my-terminal. The preview renders without wrap, so a
/// pane WIDER than the preview clips its right edge.
/// The binary a launch argv actually runs: `argv[0]`, or, behind an `env` prefix (Claude launches
/// as `env -u CLAUDECODE claude …`), the first word after its `-u NAME` and `NAME=VALUE`
/// arguments. `env` is always on PATH, so checking it would never report a missing agent. An
/// `env` with nothing after its arguments runs `env` itself.
pub(super) fn launched_binary(argv: &[String]) -> &str {
    let first = argv.first().map_or("", String::as_str);
    if Path::new(first).file_name() != Some(std::ffi::OsStr::new("env")) {
        return first;
    }
    let mut rest = argv[1..].iter();
    while let Some(word) = rest.next() {
        if word == "-u" {
            if rest.next().is_none() {
                break;
            }
        } else if !word.contains('=') {
            return word;
        }
    }
    first
}

/// Whether `bin` names an executable a pane could run, searching `path` when one is given and this
/// process's own `PATH` otherwise. A walk rather than `sh -c 'command -v'`, because the search PATH
/// and the PATH that finds `sh` are not the same PATH once the caller supplies one.
///
/// FAIL-OPEN on an unreadable `PATH`: "I could not read PATH" is not evidence that a program is
/// absent, and answering "not installed" made `launch_interactive` refuse launches that
/// `job_engine`'s identical probe (which fails open) went ahead with. One question, one answer.
pub(super) fn resolves_on_path(bin: &str, path: Option<&str>) -> bool {
    let supplied = path.map(std::ffi::OsString::from);
    match supplied {
        Some(path) => crate::which::on_path(bin, Some(&path)),
        None => crate::which::on_env_path(bin),
    }
    .or_unknown()
}

pub(super) fn pane_dimension(value: Option<&str>, dflt: u16, floor: u16) -> u16 {
    value
        .and_then(|value| value.trim().parse::<u16>().ok())
        .filter(|value| *value >= floor)
        .unwrap_or(dflt)
}

fn agent_pane_size() -> (u16, u16) {
    const DEFAULT_COLS: u16 = 200;
    const DEFAULT_ROWS: u16 = 50;
    let cols = std::env::var("PM_AGENT_COLS").ok();
    let rows = std::env::var("PM_AGENT_ROWS").ok();
    (
        pane_dimension(cols.as_deref(), DEFAULT_COLS, 20),
        pane_dimension(rows.as_deref(), DEFAULT_ROWS, 5),
    )
}

/// The wrapper that always records the child's exit code atomically, even when
/// the child calls `exit N` (the child runs as a separate process).
///
/// The worker's combined output is `tee`'d so it lands **both** in `{log}` (read
/// by `capture_codex_session_id_from_log`) and on the tmux pane (tee's stdout),
/// letting a human `tmux attach` and watch a live wake. The exit code is still
/// the COMMAND's, never `tee`'s: `echo $? >{done}.code` runs immediately after
/// `{cmd}` *inside* the group, so it captures `{cmd}`'s status before `tee` (the
/// pipe's last stage) can overwrite `$?`. That echo is redirected to a file, so
/// it never leaks into the log/pane. The final commit keeps the ENOSPC guard: if
/// `{done}.code` couldn't be written, `code` is empty → `printf '%s' ""` → empty
/// signal → the daemon treats it as an orphan/timeout (same as today).
pub(super) fn wrapper_script(command: &[String], done: &Path, log: &Path) -> String {
    let cmd = command.iter().map(|a| shq(a)).collect::<Vec<_>>().join(" ");
    let done_q = shq(&done.to_string_lossy());
    let log_q = shq(&log.to_string_lossy());
    // Dependency note: the pane-tee adds a runtime dependency on `tee` (and `cat`).
    // If `tee` is absent or dies early, the piped command hits SIGPIPE and every
    // worker reports exit 141 (Failed). Both are coreutils/busybox-standard, so the
    // risk is low, but it's flagged here since this is the daemon's most load-bearing
    // snippet.
    format!(
        "#!/bin/sh\n\
         {{ {cmd}; echo $? >{done_q}.code; }} 2>&1 | tee {log_q}\n\
         code=$(cat {done_q}.code 2>/dev/null)\n\
         rm -f {done_q}.code\n\
         printf '%s' \"$code\" >{done_q}.tmp && mv -f {done_q}.tmp {done_q}\n"
    )
}

/// tmux resolves `-t` by exact match, then prefix match. Session names are
/// `pmd-<id>-<seq>`, so `pmd-web-2` would prefix-match a *different* project's
/// live `pmd-web-2-0` — masking a crash and cross-killing a sibling. Prefixing
/// the target with `=` forces exact match. (`new-session -s` needs no anchor.)
pub(super) fn exact(session: &str) -> String {
    format!("={session}")
}

/// The same exact-match anchor for the subcommands that take a **pane** target.
///
/// tmux rejects the bare `=<name>` form for a pane target (`can't find pane:
/// =<name>`, measured on tmux 3.6a), because `=` anchors a *session* name and a
/// pane target wants `session:window.pane`. `=<name>:` — exact session, its
/// active window/pane — is accepted and still refuses prefix matches, so it
/// keeps the anti-cross-talk guarantee `exact()` exists for.
///
/// Which form each subcommand we use needs:
/// - PANE form (`=<name>:`): `send-keys`, `paste-buffer`, `capture-pane`,
///   `display-message` — it resolves its target like a pane, and the bare
///   session anchor is answered with exit 0 and no output.
///   → `docs/decisions.md`, "`display-message` takes the pane form"
/// - session form (`=<name>`): `has-session`, `list-clients`, `kill-session`,
///   `attach-session`.
///
/// Getting this wrong is silent-ish and expensive: every `send_keys` returned
/// `Err`, `JobScheduler::nudge` read that as a transient error and re-parked
/// without consuming a continuation, so an idle agent was never actually typed
/// into and autopilot made no progress at all.
pub(super) fn exact_pane(session: &str) -> String {
    format!("={session}:")
}

/// Is this `kill-session` stderr a session that is ALREADY GONE rather than a failure to end one?
///
/// `terminate` is idempotent by contract, so every "there is nothing there" wording must land
/// here. The socket case is the one that bit: on a server that was never started tmux says
/// `error connecting to <socket path> (No such file or directory)` — no server means no session,
/// so a restart on a host whose tmux is not up was reporting "could not stop the agent" and
/// (since the exit family became honest) failing the whole verb.
pub(crate) fn session_already_gone(stderr: &str) -> bool {
    stderr.contains("can't find session")
        || stderr.contains("no sessions")
        || server_never_answered(stderr)
}

/// The half of [`session_already_gone`] where NOBODY ANSWERED: no server at that address, or the
/// socket is unreachable. Idempotence still wants these to be a success, and a DESTRUCTIVE caller
/// still must not act on them — `pmtui-codex` reproduced a removal that deleted a live child's
/// checkout through this exact arm. → [`crate::tmux::Killed`].
pub(crate) fn server_never_answered(stderr: &str) -> bool {
    stderr.contains("no server running") || stderr.contains("error connecting to")
}

/// The markers a bound mutation prints. BOTH BRANCHES PRINT ONE, so no classification rides on a
/// MISSING marker: `BOUND` means the expected server ran the true branch, `MISMATCH` means another
/// server ran the false one, and neither means nothing readable answered at all.
const BOUND: &str = "pmbound";
const KILLED: &str = "pmkilled";
const MISMATCH: &str = "pmmismatch";
/// Prefix of the bound pane-pid reading, which tmux renders EMPTY for a pane that is not there.
const PANE_PID: &str = "pmpid:";

/// The `if-shell -F` condition that is true ONLY on the server whose `<pid>:<start_time>` is
/// `expected`, and `None` when that is not two NUMBERS.
///
/// Both fields are parsed for the reason [`parse_server_identity`] parses them — an identity that
/// cannot be read is unverifiable — and for a second one here: this is interpolated into a tmux
/// FORMAT, where an unvalidated `#{` would rewrite the test it is supposed to be bound by.
pub(super) fn only_on_server(expected: &str) -> Option<String> {
    let (pid, started) = expected.split_once(':')?;
    pid.parse::<u64>().ok()?;
    started.parse::<u64>().ok()?;
    Some(format!(
        "#{{&&:#{{==:#{{pid}},{pid}}},#{{==:#{{start_time}},{started}}}}}"
    ))
}

/// Is this a session name that can be embedded in a tmux COMMAND STRING? The `if-shell` branches are
/// parsed by tmux, not by a shell, so a name carrying a quote or a `;` would re-split the branch and
/// aim it somewhere else. [`session_name`](super::session_name) only ever produces this set, so an
/// outlier is REFUSED rather than quoted: a refusal keeps a row, a mis-parse kills the wrong target.
pub(super) fn plain_name(session: &str) -> bool {
    !session.is_empty()
        && session
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// SIGTERM to the process GROUP named by one tmux `#{pane_pid}` reading, bound or not: the pane runs
/// the step wrapper (`sh`) and the agent is its child, so the GROUP is what reaches the agent. An
/// unreadable or impossible pid means no pane, which is the outcome a stop request wanted anyway.
fn term_group(session: &str, raw: &str) -> Result<()> {
    let Some(pid) = raw
        .trim()
        .parse::<i32>()
        .ok()
        .filter(|pid| *pid > 1)
        .and_then(rustix::process::Pid::from_raw)
    else {
        return Ok(());
    };
    match rustix::process::kill_process_group(pid, rustix::process::Signal::TERM) {
        Ok(()) => Ok(()),
        // Gone between the query and the signal: the job stopped on its own.
        Err(rustix::io::Errno::SRCH) => Ok(()),
        Err(error) => bail!("SIGTERM to {session}'s process group ({pid:?}): {error}"),
    }
}

/// What one bound kill proved, from its MARKERS rather than its exit code.
///
/// MEASURED on 3.6a, twice on two machines: a wrong `start_time` prints the mismatch marker at
/// **rc 0** with the target still ALIVE, so rc 0 alone is not an answer and a kill must require rc 0
/// AND the positive marker. A `BOUND` marker with no `KILLED` is the EXPECTED server itself
/// reporting that the kill found nothing — `can't find session: <name>` at rc 1 — which is this
/// launch's own absence, proven in the same connection rather than by a second listing. It binds the
/// SERVER INCARNATION only: it does not distinguish a same-named session recreated on that server.
///
/// AND ABSENCE MUST STILL NAME THE TARGET, exactly as the unbound [`Driver::terminate`] requires.
/// `pmtui-codex` reviewed the first version of this function and found it read EVERY non-`KILLED`
/// outcome after `BOUND` as absence: a command sequence that stopped for any other reason proves
/// only WHO ANSWERED, never that the session was gone, and `AlreadyGone` satisfies
/// [`Killed::kill_is_settled`], so `drop_row` would then delete files on the strength of an
/// ambiguous reply. Binding the kill was supposed to ADD evidence, not license a weaker reading of
/// it than the path it replaces. → `docs/decisions.md`, "a bound kill still has to name its absence".
pub(super) fn classify_bound_kill(
    ok: bool,
    stdout: &str,
    stderr: &str,
    expected: &str,
    session: &str,
) -> Killed {
    let said = |marker: &str| stdout.lines().any(|line| line.trim() == marker);
    if said(BOUND) {
        if ok && said(KILLED) {
            return Killed::Confirmed;
        }
        // TWO WHOLE DIAGNOSTICS, AND ONLY TWO, BOTH MEANING "NOT ON THE SERVER THAT ANSWERED".
        // `BOUND` already proves WHICH server answered, which is why this may accept
        // `no current target` at all — a wording naming no session, which the UNBOUND path must
        // send to a listing to find out whose it was. Attribution is what binding adds; it does not
        // widen what counts as absence, and it does not loosen how the wording is read.
        //
        // MATCHED AS WHOLE LINES, NOT SUBSTRINGS. `pmtui-codex` re-reviewed the substring version
        // against upstream 3.6a `cmd-find.c` and measured both wordings on a private server: a
        // target named `pm-live` would have accepted an absence reported for `pm-live-old`, because
        // the name is a PREFIX, and any diagnostic merely mentioning `no current target` would have
        // counted — including in a SUCCESS response that never printed `KILLED`. Hence the `!ok`
        // requirement: these are failure diagnostics, so a success that did not kill is not one.
        // → `docs/decisions.md`, "a bound kill still has to name its absence".
        let whole_line = |want: &str| stderr.lines().any(|line| line.trim() == want);
        let names_this_session = whole_line(&format!("can't find session: {session}"));
        if !ok && (names_this_session || whole_line("no current target")) {
            return Killed::AlreadyGone;
        }
        return Killed::Unconfirmed {
            detail: format!(
                "{expected} answered for {session} but proved neither a kill nor an absence ({})",
                stderr.trim()
            ),
        };
    }
    Killed::Unconfirmed {
        detail: if said(MISMATCH) {
            format!("another tmux server answers that socket, not {expected}")
        } else {
            format!(
                "nothing identified as {expected} answered ({})",
                stderr.trim()
            )
        },
    }
}

/// A tmux I/O failure during an interactive launch, with its whole cause chain. Ambiguous by
/// construction: once liveness cannot be read, nothing proves whether our argv started.
fn probe_error(error: anyhow::Error) -> LaunchError {
    LaunchError::Probe(format!("{error:#}"))
}

/// Real driver: shells out to the `tmux` binary. `socket` pins a private tmux
/// server (`tmux -L <socket>`) so the daemon never collides with the user's
/// sessions and "no server running" is a normal, non-error state.
#[derive(Debug, Clone)]
pub struct TmuxDriver {
    pub tmux: String,
    pub socket: Option<String>,
}

impl Default for TmuxDriver {
    fn default() -> Self {
        Self {
            tmux: "tmux".to_string(),
            socket: None,
        }
    }
}

impl TmuxDriver {
    /// Driver pinned to a private tmux server socket (`tmux -L <socket>`).
    pub fn with_socket(socket: impl Into<String>) -> Self {
        Self {
            tmux: "tmux".to_string(),
            socket: Some(socket.into()),
        }
    }

    /// A `tmux [-L <socket>]` command with the server socket applied.
    ///
    /// Deliberately does NOT pass `-f`: driver servers source the user's own `~/.tmux.conf`
    /// so an attach looks and behaves exactly like their normal tmux. (A headless
    /// `new-session -d` whose config runs a plugin manager can wedge; that is handled after
    /// the fact by the orphan sweep + leftover cleanup rather than by overriding the config.)
    fn base(&self) -> Command {
        let mut c = Command::new(&self.tmux);
        if let Some(s) = &self.socket {
            c.arg("-L").arg(s);
        }
        c
    }

    fn pane_current_command(&self, session: &str) -> Result<Option<String>> {
        let out = self
            .base()
            .arg("display-message")
            .arg("-p")
            .arg("-t")
            .arg(exact_pane(session))
            .arg("#{pane_current_command}")
            .output()
            .context("run tmux display-message #{pane_current_command}")?;
        if !out.status.success() {
            return Ok(None);
        }
        let command = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Ok((!command.is_empty()).then_some(command))
    }

    pub(super) fn send_dialog_key_names(&self, session: &str, keys: &[&str]) -> Result<()> {
        if keys.is_empty() || keys.len() > 64 {
            bail!(
                "invalid dialog key count {} for session {session}",
                keys.len()
            );
        }
        if self.pane_in_mode(session)? {
            bail!("cannot select a dialog while session {session} is in a tmux mode");
        }
        let target = exact_pane(session);
        let status = self
            .base()
            .args(["send-keys", "-t", &target])
            .args(keys)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .context("run tmux send-keys (dialog keys)")?;
        if !status.success() {
            bail!("tmux dialog keys failed for session {session}");
        }
        Ok(())
    }

    /// Every session name, or empty when the server is unreachable.
    pub fn list_sessions(&self) -> Vec<String> {
        let out = self
            .base()
            .arg("list-sessions")
            .arg("-F")
            .arg("#{session_name}")
            .output();
        match out {
            Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::to_owned)
                .collect(),
            // No server, no sessions, or tmux unrunnable — all "nothing to reap" here.
            _ => Vec::new(),
        }
    }

    /// The socket name this driver is pinned to (for recording in `session.json`).
    pub fn socket(&self) -> Option<&str> {
        self.socket.as_deref()
    }

    /// Bind bare `Ctrl+q` to detach on this private server. Server-global,
    /// idempotent and best-effort; the normal prefix-d fallback remains.
    pub fn ensure_detach_key(&self) {
        let _ = self
            .base()
            .arg("bind-key")
            .arg("-n")
            .arg("C-q")
            .arg("detach-client")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    /// Whether `bin` is resolvable on this process's PATH.
    fn binary_on_path(&self, bin: &str) -> bool {
        resolves_on_path(bin, None)
    }

    /// The `PATH` panes on this socket search, or `None` when nothing can be read: no server is
    /// running yet, or its global environment names no `PATH`.
    ///
    /// A pane inherits the tmux SERVER's global environment, which belongs to whichever client
    /// first started that server. That is not always ours: `self.tmux` may be a wrapper that
    /// exports its own `PATH` before exec'ing tmux. So a running server's `PATH` is the only
    /// authority available here.
    ///
    /// IT IS NOT WHAT THE PANE SEARCHES, THOUGH. tmux runs a pane's command through `$SHELL -c`,
    /// and a shell rc that rewrites `PATH` — zsh sources `~/.zshenv` on every invocation — is
    /// applied after this. So this answer is an upper bound on what a pane can find, which is the
    /// direction [`Self::pane_resolves`] needs.
    /// → `docs/decisions.md`, "a pane's PATH is its shell's, not the server's".
    fn server_path(&self) -> Option<String> {
        let out = self
            .base()
            .arg("show-environment")
            .arg("-g")
            .arg("PATH")
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .find_map(|line| line.strip_prefix("PATH=").map(str::to_string))
    }

    /// Whether a pane on this socket could run `bin`. `true` whenever that is unprovable, because
    /// refusing a launch the pane would have run is worse than reporting its exit afterwards.
    fn pane_resolves(&self, bin: &str) -> bool {
        match self.server_path() {
            Some(path) => resolves_on_path(bin, Some(&path)),
            None => true,
        }
    }

    /// A foreground `tmux attach-session` command for `session`. The caller runs
    /// it with the terminal's real stdio (after suspending the TUI) so the user
    /// gets the normal claude/codex terminal; on detach control returns. Detach
    /// with a bare `Ctrl+q` (bound in `launch_interactive`), or the built-in
    /// `prefix d` fallback — both leave the session (and its agent) running.
    pub fn attach_command(&self, session: &str) -> Command {
        let mut c = self.base();
        c.arg("attach-session").arg("-t").arg(exact(session));
        arm_parent_death(&mut c);
        c
    }
}

/// Tie the attach client's life to the pmtui that spawned it.
///
/// [`TmuxDriver::attach_interactive`] waits on the attach as a CHILD, so pmtui cannot exit normally
/// while it lives. Abnormal death is the hole: on `SIGKILL` the child is reparented to init and
/// keeps holding the tmux client, and every [`Driver::has_clients`] reader then sees a human who is
/// gone — pmd defers every tick and `s` refuses, both silently. `PR_SET_PDEATHSIG` makes the KERNEL
/// deliver `SIGHUP` when the parent goes, the only agent that can act once pmtui is already gone.
///
/// The `getppid` recheck closes the fork-to-prctl race: the signal fires only on a death AFTER it
/// is armed, so an already-reparented child fails the exec instead of becoming the orphan this
/// prevents. Both calls are raw syscalls, which `pre_exec` requires — it runs in the forked child,
/// where touching an allocator or a lock held at fork would deadlock. Linux only; darwin keeps the
/// pre-existing behaviour.
#[cfg(target_os = "linux")]
fn arm_parent_death(c: &mut Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: the closure runs between fork and exec and calls only `prctl` and `getppid` —
    // two raw syscalls that allocate nothing and take no locks.
    unsafe {
        c.pre_exec(|| {
            rustix::process::set_parent_process_death_signal(Some(rustix::process::Signal::HUP))?;
            if rustix::process::getppid() == Some(rustix::process::Pid::INIT) {
                return Err(std::io::Error::other(
                    "the dashboard exited before the attach was armed",
                ));
            }
            Ok(())
        });
    }
}

/// No parent-death signal on this platform: behave exactly as before. See the Linux version for
/// what is being given up.
#[cfg(not(target_os = "linux"))]
fn arm_parent_death(_c: &mut Command) {}

/// What a FAILED `observe_server` learned, read out of tmux's own stderr.
///
/// WHY THE TEXT. tmux exits 1 for "there is no server here" and for "I could not ask", and nothing
/// but the message separates them. The distinction is load-bearing for removal: a dead server
/// proves the terminal is gone, and an unaskable tmux proves nothing. tmux has no translations, so
/// its own wording is a stable signal — but it is still a STRING, so anything unrecognised stays
/// `Unasked`, which is the answer that refuses.
///
/// shortcut: the two forms tmux 3.x prints. Revisit if a tmux release renames them, which a failing
/// `a_dead_socket_answers_that_no_server_is_there` would catch.
/// → `docs/decisions.md`, "a dead server is an answer, not a silence".
pub(super) fn server_absence(stderr: &str) -> crate::tmux::ServerAnswer {
    use crate::tmux::ServerAnswer;
    let gone = stderr.contains("no server running on")
        || (stderr.contains("error connecting to")
            && (stderr.contains("No such file or directory")
                || stderr.contains("Connection refused")));
    if gone {
        ServerAnswer::NoServer
    } else {
        ServerAnswer::Unasked
    }
}

/// The `ID:<pid>:<start_time>` line out of a tmux format response, or `None` when it is absent or
/// not two NUMBERS. An identity that cannot be read is UNVERIFIABLE, which is not the same as a
/// mismatch and must never compare equal to anything.
///
/// BOTH PARTS ARE PARSED AS NUMBERS, not merely checked for being non-empty. A tmux that does not
/// populate `#{start_time}` renders it EMPTY, so the line arrives as `ID:1234:` — and a shape check
/// that only required two parts around a colon let that through as `"1234:"`, which then compares
/// EQUAL to itself and attests on a pid alone. Pid reuse is exactly what the start time is here to
/// rule out. Found twice independently: by a mutation that deleted both filters and broke no test,
/// and by `pmtui-codex` reading the same line.
/// → `docs/decisions.md`, "a socket path is an address, not a server process".
pub(super) fn parse_server_identity(text: &str) -> Option<String> {
    let id = text
        .lines()
        .find_map(|line| line.strip_prefix("ID:"))
        .map(str::trim)?;
    let (pid, started) = id.split_once(':')?;
    // `u64` both: a pid and a unix second are non-negative, and anything else is not this format.
    pid.parse::<u64>().ok()?;
    started.parse::<u64>().ok()?;
    Some(id.to_string())
}

impl Driver for TmuxDriver {
    fn spawn_step(
        &self,
        session: &str,
        cwd: &Path,
        command: &[String],
        done_signal: &Path,
        log: &Path,
    ) -> Result<StepHandle> {
        if command.is_empty() {
            bail!("spawn_step: empty command");
        }
        let signal_dir = done_signal
            .parent()
            .context("done_signal has no parent directory")?;
        std::fs::create_dir_all(signal_dir)?;
        if let Some(p) = log.parent() {
            std::fs::create_dir_all(p)?;
        }
        // Clear any stale signal so we never read a previous run's exit code.
        match std::fs::remove_file(done_signal) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e).context("clear stale done-signal"),
        }
        let wrapper = signal_dir.join(format!("{session}.run.sh"));
        std::fs::write(&wrapper, wrapper_script(command, done_signal, log))
            .with_context(|| format!("write wrapper {}", wrapper.display()))?;
        let cmd_str = format!("sh {}", shq(&wrapper.to_string_lossy()));
        // `-P -F` SO THE LAUNCH ITSELF NAMES ITS SERVER. Asking afterwards is a second observation,
        // and between the two the address can be answered by a different process — which is the
        // whole defect this identity exists for. Measured on 3.6a: `-P -F` on `new-session` prints
        // the format for the session it just made, and `#{pid}`/`#{start_time}` there are the
        // SERVER's. → `docs/decisions.md`, "a socket path is an address, not a server process".
        let made = self
            .base()
            .arg("new-session")
            .arg("-d")
            .arg("-s")
            .arg(session)
            .arg("-c")
            .arg(cwd)
            .arg("-P")
            .arg("-F")
            .arg("ID:#{pid}:#{start_time}")
            .arg(&cmd_str)
            .stderr(Stdio::null())
            .output()
            .context("run tmux new-session")?;
        if !made.status.success() {
            bail!("tmux new-session failed for session {session}");
        }
        Ok(StepHandle {
            session: session.to_string(),
            done_signal: done_signal.to_path_buf(),
            log: log.to_path_buf(),
            server: parse_server_identity(&String::from_utf8_lossy(&made.stdout)),
        })
    }

    /// Launch a **persistent, interactive** session running `argv` in `cwd`
    /// (no exit-code wrapper — the human drives it and attaches later), with every
    /// [`ManagedEnv::vars`] pair applied as `new-session -e KEY=VALUE`. Idempotent:
    /// if the session is already alive it is left as-is ([`LaunchOutcome::AlreadyAlive`]).
    ///
    /// Fails with an actionable error when the engine binary isn't on PATH, and
    /// re-checks liveness after creating the session so an engine that exits
    /// immediately (e.g. a crash on startup) surfaces instead of a silent no-op. Each
    /// failure is classified by whether tmux had already been handed our argv
    /// ([`LaunchError::proven_not_started`]).
    fn launch_interactive(
        &self,
        session: &str,
        cwd: &Path,
        argv: &[String],
        env: &ManagedEnv,
    ) -> std::result::Result<LaunchOutcome, LaunchError> {
        if argv.is_empty() {
            return Err(LaunchError::EmptyArgv);
        }
        if self.is_alive(session).map_err(probe_error)? {
            self.ensure_detach_key();
            return Ok(LaunchOutcome::AlreadyAlive);
        }
        let bin = launched_binary(argv);
        // Two lookups, because ours is the cheap one and is right whenever pmtui/pmd started the
        // server itself. A pane on a server somebody else started searches THAT server's PATH, so
        // only its answer may refuse the launch.
        if !self.binary_on_path(bin) && !self.pane_resolves(bin) {
            return Err(LaunchError::NotOnPath(bin.to_string()));
        }
        let cmd_str = launch_command(argv);
        // Refused here with the reason, rather than as tmux's bare exit 1 (its own "command too
        // long" goes to the stderr this driver discards). The budget bounds the command string
        // only, as before; the `-e` pairs share the headroom left for the working directory.
        if cmd_str.len() > LAUNCH_COMMAND_MAX_BYTES {
            return Err(LaunchError::CommandTooLong {
                session: session.to_string(),
                bytes: cmd_str.len(),
            });
        }
        // Size the DETACHED pane up front so the dashboard preview shows a full-width agent
        // (tmux's default is 80x24 — see `agent_pane_size`). `window-size` stays `latest`, so
        // attaching later still resizes to the human's real terminal.
        let (cols, rows) = agent_pane_size();
        let mut command = self.base();
        command
            .arg("new-session")
            .arg("-d")
            .arg("-s")
            .arg(session)
            .arg("-c")
            .arg(cwd)
            .arg("-x")
            .arg(cols.to_string())
            .arg("-y")
            .arg(rows.to_string());
        // The session's own environment (tmux 3.0+), so the agent knows which managed session
        // it is in without the driver guessing it.
        for (key, value) in env.vars() {
            command.arg("-e").arg(format!("{key}={value}"));
        }
        let status = command
            .arg(&cmd_str)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .context("run tmux new-session (interactive)")
            .map_err(probe_error)?;
        if !status.success() {
            // A concurrent creator (another pmtui on the same socket) may have won
            // the race: if the session now exists, that's fine — attach to it.
            if self.is_alive(session).map_err(probe_error)? {
                self.ensure_detach_key();
                return Ok(LaunchOutcome::AlreadyAlive);
            }
            return Err(LaunchError::NewSessionFailed(format!(
                "tmux new-session failed for interactive session {session}"
            )));
        }
        // The command runs inside the pane; a missing/crashing engine tears the
        // (only) pane down immediately, destroying the session. Catch that here.
        if !self.is_alive(session).map_err(probe_error)? {
            // The server exists now, so its `PATH` is finally readable. A pane that could never
            // have resolved the engine never ran our argv, which is a PROVEN pre-start failure
            // rather than the ambiguous "it started and died".
            if !self.pane_resolves(bin) {
                return Err(LaunchError::NotOnPath(bin.to_string()));
            }
            return Err(LaunchError::ExitedAfterStart(format!(
                "interactive session {session} exited immediately (did {bin:?} fail to start?)"
            )));
        }
        self.ensure_detach_key();
        Ok(LaunchOutcome::Started)
    }

    fn ensure_detach_key(&self) {
        TmuxDriver::ensure_detach_key(self);
    }

    fn attach_interactive(&self, session: &str) -> Result<()> {
        self.attach_command(session)
            .status()
            .with_context(|| format!("attach tmux session {session}"))?;
        Ok(())
    }

    fn codex_session_id(&self, session: &str, cwd: &Path) -> Result<Option<String>> {
        #[cfg(target_os = "linux")]
        {
            let out = self
                .base()
                .arg("display-message")
                .arg("-p")
                .arg("-t")
                .arg(exact_pane(session))
                .arg("#{pane_pid}")
                .output()
                .context("run tmux display-message #{pane_pid}")?;
            if !out.status.success() {
                bail!("cannot inspect Codex process: tmux session {session} is unavailable");
            }
            let raw = String::from_utf8_lossy(&out.stdout);
            let pane_pid = raw.trim().parse::<u32>().with_context(|| {
                format!("invalid pane pid {:?} for session {session}", raw.trim())
            })?;
            super::codex::session_id_from_proc(Path::new("/proc"), pane_pid, cwd)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (session, cwd);
            bail!("exact Codex session discovery requires Linux /proc")
        }
    }

    fn resize_window(&self, session: &str, cols: u16, rows: u16) -> Result<()> {
        // Best-effort: a dead/missing session (or a server that just went away) is not an
        // error worth propagating — the pane is fit again the next time it exists. Only a
        // failure to SPAWN tmux at all bubbles up. `resize-window` sets `window-size manual`
        // as a side effect; `set_window_size_auto` undoes that before an attach.
        let _ = self
            .base()
            .arg("resize-window")
            .arg("-t")
            .arg(exact(session))
            .arg("-x")
            .arg(cols.to_string())
            .arg("-y")
            .arg(rows.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .context("run tmux resize-window")?;
        Ok(())
    }

    fn set_window_size_auto(&self, session: &str) -> Result<()> {
        // `window-size` is a SESSION option, and set-option rejects the `=name` exact anchor
        // for its target ("no such window: =name") — unlike resize-window/has-session which
        // take it. So target the session by its plain (full, unique) name here.
        let _ = self
            .base()
            .arg("set-option")
            .arg("-t")
            .arg(session)
            .arg("window-size")
            .arg("latest")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .context("run tmux set-option window-size")?;
        Ok(())
    }

    fn clear_history(&self, session: &str) -> Result<()> {
        // A PANE command, so the `=name:` pane anchor (`exact_pane`) — same target form as
        // capture-pane. Best-effort: a dead/missing session is not worth an error.
        let _ = self
            .base()
            .arg("clear-history")
            .arg("-t")
            .arg(exact_pane(session))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .context("run tmux clear-history")?;
        Ok(())
    }

    /// The inherent `TmuxDriver::socket` accessor, through the trait, so a caller holding
    /// `&dyn Driver` can record which server a child was launched on.
    fn socket(&self) -> Option<&str> {
        self.socket.as_deref()
    }

    /// ITS OWN SINGLE `has-session`, deliberately not routed through [`Self::liveness`]. Two
    /// callers in thirty want the distinction; the rest ask this on a render loop, and delegating
    /// made every negative answer pay for a second tmux call. It also moved the cause chain of an
    /// unrunnable tmux from `has-session` to `list-sessions`, which
    /// `a_tmux_that_cannot_run_is_an_ambiguous_probe_error` caught.
    fn is_alive(&self, session: &str) -> Result<bool> {
        let status = self
            .base()
            .arg("has-session")
            .arg("-t")
            .arg(exact(session))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .context("run tmux has-session")?;
        Ok(status.success())
    }

    /// ONE COMMAND SEQUENCE, so the option is in force the moment the server exists.
    ///
    /// `start-server` creates it when nothing is there; on a default server that would exit again at
    /// once with no sessions, which is why `set-option` rides the same connection rather than a
    /// second one. Idempotent: on a server that is already up it only re-sets the option.
    /// Measured on 3.6a: the pair leaves a live server that answers `display-message -p`.
    fn keep_server_answering(&self) -> Result<()> {
        let out = self
            .base()
            .arg("start-server")
            .arg(";")
            .arg("set-option")
            .arg("-s")
            .arg("exit-empty")
            .arg("off")
            .output()
            .context("run tmux start-server and set-option exit-empty")?;
        if !out.status.success() {
            bail!(
                "tmux could not keep the server answering: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        Ok(())
    }

    /// ONE CONNECTION, carrying the answering server's identity AND the listing.
    ///
    /// `display-message -p` first because it answers on a live but EMPTY server, where
    /// `list-sessions` exits 0 with zero lines — so the identity is unconditional rather than riding
    /// on a row that may not exist. The two run as one tmux command sequence, so they cannot report
    /// about different servers; a second query would be a second observation.
    ///
    /// A `has-session` fast path is deliberately ABSENT. A positive answer from it is not identity
    /// proof, and this probe exists to be the thing a destructive step may rely on.
    /// → `docs/decisions.md`, "a socket path is an address, not a server process".
    fn observe_server(&self, session: &str) -> Result<crate::tmux::ServerAnswer> {
        use crate::tmux::ServerAnswer;
        let out = self
            .base()
            .arg("display-message")
            .arg("-p")
            .arg("ID:#{pid}:#{start_time}")
            .arg(";")
            .arg("list-sessions")
            .arg("-F")
            .arg("S:#{session_name}")
            .output()
            .context("run tmux display-message and list-sessions")?;
        if !out.status.success() {
            return Ok(server_absence(&String::from_utf8_lossy(&out.stderr)));
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let identity = parse_server_identity(&text);
        let present = text
            .lines()
            .filter_map(|line| line.strip_prefix("S:"))
            .any(|name| name == session);
        Ok(ServerAnswer::Answered { identity, present })
    }

    fn capture_tail(&self, session: &str, lines: usize) -> Result<String> {
        let out = self
            .base()
            .arg("capture-pane")
            // capture-pane takes a *pane* target, so it needs the `=name:` form —
            // see `exact_pane` for why the bare `=name` anchor is rejected here.
            .arg("-t")
            .arg(exact_pane(session))
            .arg("-p")
            .arg("-S")
            .arg(format!("-{lines}"))
            .output()
            .context("run tmux capture-pane")?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            // Session likely gone. EMPTY IS NOT "NO DIALOG": a caller that classifies this must
            // test for empty itself, because a nonzero exit and a blank pane are the same value
            // here. `job_engine::stops` read it as a changed pane and discarded a human's answer.
            Ok(String::new())
        }
    }

    /// A deliberate FULL COPY of [`TmuxDriver::capture_tail`]'s body plus `-e`, so the
    /// classification-critical original stays byte-for-byte untouched. Without `-e` tmux strips
    /// every escape sequence from the capture.
    fn capture_tail_styled(&self, session: &str, lines: usize) -> Result<String> {
        let out = self
            .base()
            .arg("capture-pane")
            // capture-pane takes a *pane* target, so it needs the `=name:` form —
            // see `exact_pane` for why the bare `=name` anchor is rejected here.
            .arg("-t")
            .arg(exact_pane(session))
            .arg("-p")
            // `-e`: keep the cell grid's colours/attributes as SGR escapes.
            .arg("-e")
            .arg("-S")
            .arg(format!("-{lines}"))
            .output()
            .context("run tmux capture-pane -e")?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            // Session likely gone. EMPTY IS NOT A READING: `submit_proven` must test for it,
            // because a nonzero exit and a blank pane are the same value here — and a codex pane
            // that submitted still draws its composer, so blank means the read failed.
            Ok(String::new())
        }
    }

    /// SIGTERM to the pane's process GROUP, not just its pid: the pane runs the step wrapper (`sh`),
    /// and the agent is its child, so signalling the group is what reaches the agent itself. The
    /// terminal is left alone — the caller kills it on a later frame if this was not enough.
    fn request_stop(&self, session: &str) -> Result<()> {
        let out = self
            .base()
            .arg("display-message")
            .arg("-p")
            .arg("-t")
            .arg(exact_pane(session))
            .arg("#{pane_pid}")
            .output()
            .context("run tmux display-message #{pane_pid}")?;
        if !out.status.success() {
            // No pane means nothing to stop, which is the outcome the caller wanted.
            return Ok(());
        }
        term_group(session, &String::from_utf8_lossy(&out.stdout))
    }

    /// ONE CONNECTION THAT ONLY HANDS OUT A PID ON THE EXPECTED SERVER. The pid and the signal are
    /// still two steps — nothing can bind a kernel signal to a tmux server — but the READ that
    /// chooses the target is bound, which is the half a replaced socket could redirect.
    fn request_stop_bound(&self, session: &str, expected: Option<&str>) -> Result<()> {
        let Some(expected) = expected else {
            return self.request_stop(session);
        };
        let Some(condition) = only_on_server(expected).filter(|_| plain_name(session)) else {
            bail!("cannot bind a stop of {session} to tmux server {expected}");
        };
        let out = self
            .base()
            .arg("if-shell")
            .arg("-F")
            .arg(condition)
            .arg(format!(
                "display-message -p {BOUND} ; display-message -p -t '{}' '{PANE_PID}#{{pane_pid}}'",
                exact_pane(session)
            ))
            .arg(format!("display-message -p {MISMATCH}"))
            .output()
            .context("run tmux if-shell display-message #{pane_pid}")?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        if !stdout.lines().any(|line| line.trim() == BOUND) {
            bail!(
                "nothing identified as tmux server {expected} answered for {session}: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        let Some(raw) = stdout
            .lines()
            .find_map(|line| line.trim().strip_prefix(PANE_PID))
        else {
            return Ok(());
        };
        term_group(session, raw)
    }

    fn terminate(&self, session: &str) -> Result<crate::tmux::Killed> {
        let out = self
            .base()
            .arg("kill-session")
            .arg("-t")
            .arg(exact(session))
            .output()
            .context("run tmux kill-session")?;
        if out.status.success() {
            return Ok(Killed::Confirmed);
        }
        let stderr = String::from_utf8_lossy(&out.stderr);
        // SILENCE FIRST, THEN ABSENCE. Both are `Ok`, because `terminate` is idempotent by contract
        // and a restart on a host whose tmux is not up must not fail — `session_already_gone` is
        // still the predicate that decides that, unchanged, and its four measured wordings are still
        // pinned by `a_kill_session_on_a_server_that_is_not_there_is_not_a_failure`. What is new is
        // that the silence half is SEPARATED OUT before it, so a destructive caller can tell "nothing
        // answered" from "a server answered and had nothing". That is the whole fix.
        if server_never_answered(&stderr) {
            return Ok(Killed::Unconfirmed {
                detail: stderr.trim().to_string(),
            });
        }
        // ABSENCE MUST NAME THE TARGET. `pmtui-codex`: tmux puts the user-selected socket PATHNAME
        // into its connection diagnostics, so matching a bare substring of arbitrary stderr lets a
        // pathname decide the classification — a socket called `.../can't find session/...` would
        // turn an unanswered address into a settled absence. Measured on 3.6a: a missing target with
        // another session present says `can't find session: <name>`, so the NAME is what makes the
        // diagnostic target-specific. Do not add more absence substrings to widen this; the
        // identity-aware listing settles the live-but-empty case, which the same tmux answers with
        // `no current target` instead.
        if stderr.contains("can't find session") && stderr.contains(session) {
            return Ok(Killed::AlreadyGone);
        }
        // AN ABSENCE WE CANNOT ATTRIBUTE IS NOT SETTLED. Still `Ok`, so `session_already_gone`'s
        // idempotence contract is untouched and a restart still succeeds — but unknown defaults to
        // unconfirmed, so nothing destructive acts on a wording we did not expect.
        if session_already_gone(&stderr) {
            return Ok(Killed::Unconfirmed {
                detail: stderr.trim().to_string(),
            });
        }
        // A DIAGNOSTIC THAT NAMES NOTHING IS A QUESTION, SO ASK THE LISTING instead of widening the
        // substring match, which would let tmux's own wording decide whether files get deleted.
        // Measured on 3.6a: a server up with ZERO sessions answers `no current target`, and the same
        // server answers `observe_server` with an identity and no rows. The claim is exactly the
        // `can't find session: <name>` arm's — a server answered and the target is not on it — and it
        // is NOT an identity claim; that comparison stays in broker policy.
        // → `docs/decisions.md`, "a live but empty server is not a failed kill".
        match self.observe_server(session)? {
            crate::tmux::ServerAnswer::Answered { present: false, .. } => Ok(Killed::AlreadyGone),
            // NO SERVER THERE AT ALL, which is the same claim one step stronger: a session cannot
            // sit on a server that is not running. Reached when the server died between the
            // pre-check that cleared it and this kill. Classed `Unasked` before, which left a row
            // whose terminal had genuinely ended stuck as unsettled.
            // → `docs/decisions.md`, "a dead server is an answer, not a silence".
            crate::tmux::ServerAnswer::NoServer => Ok(Killed::AlreadyGone),
            // Nothing answered the listing either, so nothing about this address settles a kill.
            crate::tmux::ServerAnswer::Unasked => Ok(Killed::Unconfirmed {
                detail: stderr.trim().to_string(),
            }),
            // The target IS on the server that answered and the kill still failed: a terminal we
            // could not stop, which is the only thing left for `bail!` to mean.
            crate::tmux::ServerAnswer::Answered { present: true, .. } => {
                bail!("tmux kill-session failed for {session}: {}", stderr.trim())
            }
        }
    }

    /// THE TEST AND THE KILL IN ONE CONNECTION, so the server this kills is the server this
    /// identified. `terminate` above cannot be it: its stderr carries no `#{pid}`, so a kill that
    /// lands on a replacement at the same address is `Confirmed` and still wrong.
    ///
    /// A client that printed the identity and THEN killed would not be a guard — the kill has to sit
    /// inside the condition. [`classify_bound_kill`] holds the measurements; this holds the
    /// invocation. The kill target is in session syntax (`=name`) and the identity is validated as
    /// two numbers, because both are interpolated into a string tmux itself parses.
    /// → `docs/decisions.md`, "a kill reaches the server the probe cleared".
    fn terminate_bound(&self, session: &str, expected: Option<&str>) -> Result<Killed> {
        let Some(expected) = expected else {
            return self.terminate(session);
        };
        let Some(condition) = only_on_server(expected).filter(|_| plain_name(session)) else {
            return Ok(Killed::Unconfirmed {
                detail: format!("cannot bind a kill of {session} to tmux server {expected}"),
            });
        };
        let out = self
            .base()
            .arg("if-shell")
            .arg("-F")
            .arg(condition)
            .arg(format!(
                "display-message -p {BOUND} ; kill-session -t '{}' ; display-message -p {KILLED}",
                exact(session)
            ))
            .arg(format!("display-message -p {MISMATCH}"))
            .output()
            .context("run tmux if-shell kill-session")?;
        Ok(classify_bound_kill(
            out.status.success(),
            &String::from_utf8_lossy(&out.stdout),
            &String::from_utf8_lossy(&out.stderr),
            expected,
            session,
        ))
    }

    /// Short single-line text is sent literally (`send-keys -l -- <text>`); multiline or large text
    /// (> ~800 bytes) is staged through a tmux paste-buffer (`load-buffer -` +
    /// `paste-buffer -p -r -d`) so bracketed-paste-aware agents receive one paste event and embedded
    /// newlines remain LF instead of becoming Enter-like CR bytes. The literal text and submitting
    /// `Enter` are separate calls with a short guard. Codex may suppress Enter while a paste burst
    /// settles or keep a large payload as `[Pasted Content …]`. For a paste into a Codex pane, the
    /// driver captures the composer after each Enter and retries only while the same draft remains
    /// visible. The bounded verification stops as soon as the composer clears or work starts, so an
    /// extra Enter can never spill into a newly rendered dialog. Each tmux call's exit status is
    /// checked; a dead session ⇒ `Err`.
    ///
    /// All three targeted invocations (`send-keys -l`, `paste-buffer`, `send-keys Enter`) address a
    /// PANE, so they take [`exact_pane`]'s `=name:` form — the bare `=name` anchor is rejected with
    /// `can't find pane`, which made every nudge fail.
    ///
    /// A pane found in COPY-MODE is taken out of it first ([`Driver::pane_in_mode`] + `-X cancel`),
    /// because copy-mode swallows the submitting Enter while `paste-buffer` still reports success —
    /// the silent-payload-loss bug that made a parked human answer disappear.
    fn send_keys(&self, session: &str, text: &str) -> Result<()> {
        let target = exact_pane(session);
        // A pane left in COPY-MODE eats the nudge while the paste path still returns `Ok` (see
        // `Driver::pane_in_mode` for the measurements), so leave the mode BEFORE either branch
        // runs. Cancelling unattended is safe: the drive path defers entirely while a human is
        // attached, so a mode with nobody attached is leftover scrollback state. Both directions
        // are best-effort — a probe error reads as "not in a mode", and the cancel's own status is
        // ignored because `-X cancel` on a pane not in a mode exits 1 harmlessly.
        if self.pane_in_mode(session).unwrap_or(false) {
            let _ = self
                .base()
                .arg("send-keys")
                .arg("-t")
                .arg(&target)
                .arg("-X")
                .arg("cancel")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        // Threshold below which literal `send-keys -l` is safe; above it (or with any newline) we route
        // through a paste-buffer so a long/multiline nudge isn't auto-submitted line-by-line.
        const LITERAL_MAX: usize = 800;
        const SUBMIT_GUARD: Duration = Duration::from_millis(100);
        const CODEX_PASTE_GUARD: Duration = Duration::from_millis(200);
        const CODEX_SUBMIT_RECHECK_GUARD: Duration = Duration::from_millis(300);
        const CODEX_SUBMIT_ATTEMPTS: usize = 3;
        let uses_paste_buffer = text.contains('\n') || text.len() > LITERAL_MAX;
        let codex = self.pane_current_command(session)?.as_deref() == Some("codex");
        let codex_paste = uses_paste_buffer && codex;
        if !uses_paste_buffer {
            // `-l` sends the text literally (no key-name interpretation); `--` guards a leading dash.
            let status = self
                .base()
                .arg("send-keys")
                .arg("-t")
                .arg(&target)
                .arg("-l")
                .arg("--")
                .arg(text)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .context("run tmux send-keys (literal)")?;
            if !status.success() {
                bail!("tmux send-keys (literal) failed for session {session}");
            }
        } else {
            // Route a long/multiline nudge through a NAMED paste buffer, not tmux's server-global
            // unnamed buffer stack. `load-buffer -` / `paste-buffer` with no `-b` both address that
            // one shared stack, so two sends racing on the same `--socket` server — pmd nudging
            // project A while pmtui `s`-sends project B — can interleave (A.load, B.load, A.paste,
            // B.paste) and SILENTLY CROSS-DELIVER: A's pane gets B's instructions. Nothing
            // serializes them (the per-project chat_lock and per-session driver.lock don't span
            // projects). A per-send buffer name — pid + a process-local counter, and pmd/pmtui are
            // different pids on the shared socket — keeps each send addressing only its own buffer.
            static SEND_SEQ: AtomicU64 = AtomicU64::new(0);
            let buf = format!(
                "pm-{}-{}",
                std::process::id(),
                SEND_SEQ.fetch_add(1, Ordering::Relaxed)
            );
            let mut child = self
                .base()
                .arg("load-buffer")
                .arg("-b")
                .arg(&buf)
                .arg("-")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .context("spawn tmux load-buffer")?;
            child
                .stdin
                .take()
                .context("tmux load-buffer stdin unavailable")?
                .write_all(text.as_bytes())
                .context("write text to tmux load-buffer")?;
            let status = child.wait().context("run tmux load-buffer")?;
            if !status.success() {
                bail!("tmux load-buffer failed for session {session}");
            }
            // `-b <buf>` pastes THIS send's buffer (not "the most recent"); `-d` deletes it after.
            let status = self
                .base()
                .arg("paste-buffer")
                // Ask tmux to wrap the payload when the pane enabled bracketed paste mode. Without
                // this, Codex receives a long multiline nudge as a stream of ordinary key input.
                .arg("-p")
                // Preserve LF bytes. tmux otherwise replaces every LF with CR, which can submit a
                // partial prompt while the rest of the paste is still arriving.
                .arg("-r")
                .arg("-b")
                .arg(&buf)
                .arg("-t")
                .arg(&target)
                .arg("-d")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .context("run tmux paste-buffer")?;
            if !status.success() {
                bail!("tmux paste-buffer failed for session {session}");
            }
        }
        // Codex suppresses Enter briefly while a paste burst settles. Waiting beyond that window
        // reduces retries, but the pane observation below remains the source of truth.
        std::thread::sleep(if codex_paste {
            CODEX_PASTE_GUARD
        } else {
            SUBMIT_GUARD
        });
        let send_enter = || {
            self.base()
                .arg("send-keys")
                .arg("-t")
                .arg(&target)
                .arg("Enter")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .context("run tmux send-keys (Enter)")
        };
        // THE PROOF IS CODEX'S ALONE, measured: codex's first Enter only confirms the paste, so a
        // second is needed; claude 2.1.316 submits on ONE Enter (checked three ways through a real
        // pane). Do not add a claude recheck arm without a capture of claude stranding text in its
        // box — see docs/decisions.md. `pane_refusal` still reads BOTH composers, because that is a
        // different question: a retry must not paste onto codex's stranded text.
        let attempts = if codex { CODEX_SUBMIT_ATTEMPTS } else { 1 };
        for _ in 0..attempts {
            let status = send_enter()?;
            if !status.success() {
                bail!("tmux send-keys (Enter) failed for session {session}");
            }
            // Claude's ONE Enter submits, so there is nothing left to prove and nothing to wait
            // for. The return is here rather than above the loop because the Enter still has to be
            // sent — hoisting it skips the submit entirely, which is a mistake this comment exists
            // to stop the next reader repeating.
            if !codex {
                return Ok(());
            }
            std::thread::sleep(CODEX_SUBMIT_RECHECK_GUARD);
            // Styled, so the dim placeholder can be told from a still-typed draft.
            let capture = self.capture_tail_styled(session, 80)?;
            if submit_proven(&capture, text, uses_paste_buffer) {
                return Ok(());
            }
        }
        // Only codex reaches here: every other engine returned inside the loop. Falling out means
        // the draft was still in the box after the last Enter.
        bail!("{SUBMIT_UNPROVEN} after {CODEX_SUBMIT_ATTEMPTS} Enter presses for session {session}")
    }

    fn select_dialog_option(&self, session: &str, current: usize, target: usize) -> Result<()> {
        let keys =
            dialog_keys::single_selection_keys(current, target).map_err(anyhow::Error::msg)?;
        self.send_dialog_key_names(session, &keys)
    }

    fn verify_dialog_interactive(
        &self,
        session: &str,
        expected: &super::PaneDialog,
    ) -> Result<super::PaneDialog> {
        let current = expected
            .selected_index
            .context("dialog has no selected option")?;
        let (probe, key, undo) =
            dialog_keys::probe_plan(current, expected.options.len()).map_err(anyhow::Error::msg)?;
        self.send_dialog_key_names(session, &[key])?;
        std::thread::sleep(Duration::from_millis(100));
        let capture = self.capture_tail(session, 40)?;
        let moved = super::classify_dialog(&capture);
        if !moved
            .as_ref()
            .is_some_and(|dialog| dialog_keys::probe_matches(expected, dialog, probe))
        {
            // Best-effort restoration. On a real menu this returns the highlight;
            // on quoted text it counteracts history navigation without submitting.
            let _ = self.send_dialog_key_names(session, &[undo]);
            bail!("pane did not react like the classified dialog in session {session}");
        }
        moved.context("validated above")
    }

    fn select_dialog_options(
        &self,
        session: &str,
        dialog: &super::PaneDialog,
        targets: &[usize],
    ) -> Result<()> {
        let keys = dialog_keys::selection_keys(dialog, targets).map_err(anyhow::Error::msg)?;
        self.send_dialog_key_names(session, &keys)
    }

    fn has_clients(&self, session: &str) -> Result<bool> {
        let out = self
            .base()
            .arg("list-clients")
            .arg("-t")
            .arg(exact(session))
            // The client's OWN pid, because a client is only evidence of a human while the
            // process that attached it is alive. See `orphan_client` for what strands one.
            .arg("-F")
            .arg("#{client_pid}")
            .output()
            .context("run tmux list-clients")?;
        // Dead session / no server ⇒ non-zero ⇒ no clients. A live but detached session
        // ⇒ success with EMPTY stdout ⇒ no clients. A client attached ⇒ one pid per line,
        // and an ORPHANED one is not a human.
        if !out.status.success() {
            return Ok(false);
        }
        Ok(orphan_client::any_live(
            &String::from_utf8_lossy(&out.stdout),
            orphan_client::ppid_via_ps,
        ))
    }

    fn session_created(&self, session: &str) -> Result<Option<Epoch>> {
        let out = self
            .base()
            .arg("display-message")
            .arg("-p")
            // display-message resolves its target like a pane, so it needs the
            // `=name:` form too (see `exact_pane`). With the bare `=name` anchor
            // tmux exits 0 and prints NOTHING — a silent `Ok(None)`, which told
            // `chat_lock::is_active` the session's age was unknown and so quietly
            // disabled the marker-independent orphan reap (a stale detached chat
            // session then deferred the poll forever).
            .arg("-t")
            .arg(exact_pane(session))
            .arg("#{session_created}")
            .output()
            .context("run tmux display-message")?;
        if !out.status.success() {
            return Ok(None);
        }
        Ok(String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<i64>()
            .ok())
    }

    /// `#{pane_dead}` is `1` for a pane whose process exited under `remain-on-exit`.
    ///
    /// ASSERTS ON OUTPUT, NEVER ON EXIT STATUS: `display-message -p` exits 0 printing NOTHING for a
    /// target it cannot resolve, so `status.success()` would read "no such pane" as a successful
    /// probe of an empty string. Only a literal `1` means dead; empty, junk or a non-zero exit are
    /// all UNKNOWN ⇒ `false` ⇒ never escalate on a guess. Takes the PANE target form (`=name:`) —
    /// the bare `=name` session anchor is the shape that silently printed nothing.
    fn pane_dead(&self, session: &str) -> Result<bool> {
        let out = self
            .base()
            .arg("display-message")
            .arg("-p")
            .arg("-t")
            .arg(exact_pane(session))
            .arg("#{pane_dead}")
            .output()
            .context("run tmux display-message #{pane_dead}")?;
        Ok(String::from_utf8_lossy(&out.stdout).trim() == "1")
    }

    /// `#{pane_in_mode}` is `1` for a pane sitting in a tmux mode (copy-mode).
    ///
    /// ASSERTS ON OUTPUT, NEVER ON EXIT STATUS, for the reason on [`TmuxDriver::pane_dead`].
    /// Measured on tmux 3.6a: the PANE form `=name:` prints `0`/`1`, while both the bare `=name`
    /// session form and a bogus `=nosuch:` print nothing and exit 0.
    fn pane_in_mode(&self, session: &str) -> Result<bool> {
        let out = self
            .base()
            .arg("display-message")
            .arg("-p")
            .arg("-t")
            .arg(exact_pane(session))
            .arg("#{pane_in_mode}")
            .output()
            .context("run tmux display-message #{pane_in_mode}")?;
        Ok(String::from_utf8_lossy(&out.stdout).trim() == "1")
    }
}
