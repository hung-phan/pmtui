//! Suspend the TUI, hand the real terminal to a child process, and restore it.
//! Unified project-terminal attach/launch and `$EDITOR` handoffs share this
//! load-bearing terminal-mode sequence.

use crate::*;
use std::os::unix::process::ExitStatusExt;

/// Hand the real terminal to a foreground child: leave raw mode, DROP the two modes pmtui turns on
/// at startup (mouse capture, bracketed paste), leave the alternate screen. The exact counterpart to
/// [`restore_tui`] — the two MUST stay symmetric and both must mirror `main`'s startup, because a
/// child like tmux or `claude` reprograms those modes and pmtui would otherwise come back running in
/// the CHILD's leftovers. Best-effort on both toggles, like startup.
#[cfg(not(test))]
fn suspend_tui() -> Result<()> {
    disable_raw_mode()?;
    let _ = std::io::stdout().execute(DisableMouseCapture);
    let _ = std::io::stdout().execute(DisableBracketedPaste);
    std::io::stdout().execute(LeaveAlternateScreen)?;
    Ok(())
}

/// Restore the TUI after the child returns: re-enter the alternate screen, RE-ASSERT pmtui's mouse
/// capture AND bracketed paste (the load-bearing half — see [`suspend_tui`]), re-enable raw mode,
/// repaint.
#[cfg(not(test))]
fn restore_tui(terminal: &mut ratatui::DefaultTerminal) -> Result<()> {
    enable_raw_mode()?;
    std::io::stdout().execute(EnterAlternateScreen)?;
    let _ = std::io::stdout().execute(EnableMouseCapture);
    let _ = std::io::stdout().execute(EnableBracketedPaste);
    // THE MODES WE DO NOT OWN, reset before the first frame. The toggles above are pmtui's own;
    // these are ones a child can leave behind and pmtui never sets, so nothing else would ever
    // put them back. A remote attach made this visible: after Ctrl+Q the dashboard came back
    // dropping characters at intervals ("test" read as " est") and showing cells from the frame
    // before — see `docs/decisions.md`.
    let _ = std::io::stdout().write_all(RESET_INHERITED_MODES.as_bytes());
    let _ = std::io::stdout().flush();
    terminal.clear()?;
    // A CLEAR IS NOT ENOUGH ON ITS OWN. ratatui writes only the cells it believes CHANGED, so
    // anything the child scribbled after our clear is never repaired: it stays until something
    // else happens to write that cell. `terminal.clear()` resets that belief, and the caller
    // repaints again on the next tick for the bytes that were still in flight.
    Ok(())
}

/// Terminal state a CHILD can leave on and pmtui never turns on, so pmtui's own re-assertions
/// cannot undo it. In order: both character sets back to ASCII (`ESC ( B`, `ESC ) B` — a child
/// that drew a box with DEC Special Graphics leaves `q` rendering as `─`, which is exactly the
/// "weird characters" shape), the scroll region back to the whole screen, and the cursor shown.
#[cfg(not(test))]
const RESET_INHERITED_MODES: &str = "\u{1b}(B\u{1b})B\u{1b}[r\u{1b}[?25h";

pub(crate) trait TerminalHandoff {
    fn suspend(&mut self) -> Result<()>;
    fn restore(&mut self) -> Result<()>;
}

#[cfg(not(test))]
pub(crate) struct RealTerminalHandoff<'a> {
    pub(crate) terminal: &'a mut ratatui::DefaultTerminal,
}

#[cfg(not(test))]
impl TerminalHandoff for RealTerminalHandoff<'_> {
    fn suspend(&mut self) -> Result<()> {
        suspend_tui()
    }

    fn restore(&mut self) -> Result<()> {
        restore_tui(self.terminal)
    }
}

type ChildStatus = Result<std::process::ExitStatus>;
type ChildCallback<'a> = Box<dyn FnOnce() -> ChildStatus + 'a>;
type EditorCallback<'a> = Box<dyn FnOnce(&Path) -> ChildStatus + 'a>;
type EditorParser = fn(&str) -> String;

fn with_terminal_handoff(
    handoff: &mut dyn TerminalHandoff,
    child: ChildCallback<'_>,
) -> Result<ChildStatus> {
    handoff.suspend()?;
    let result = child();
    handoff.restore()?;
    TOOK_THE_TERMINAL.store(true, std::sync::atomic::Ordering::Relaxed);
    Ok(result)
}

/// A child has had the terminal since this was last asked.
///
/// SET HERE, not by the callers: there are a dozen handoff sites and a flag any of them could
/// forget is a flag that will be forgotten. Process-global because the terminal is — one pmtui,
/// one screen — and `App` holds no terminal of its own.
static TOOK_THE_TERMINAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a child has had the terminal since the last call, clearing the answer.
///
/// The run loop asks on the frame AFTER a handoff and clears again if so: `restore_tui` already
/// cleared, but a child's last bytes can still be in the tty's queue and land on the fresh frame,
/// and ratatui then rewrites only the cells it believes changed — so that scribble would stay.
pub(crate) fn took_the_terminal() -> bool {
    TOOK_THE_TERMINAL.swap(false, std::sync::atomic::Ordering::Relaxed)
}

fn attach_with_terminal_handoff(
    handoff: &mut dyn TerminalHandoff,
    driver: &dyn Driver,
    session: &str,
) -> Result<()> {
    with_terminal_handoff(
        handoff,
        Box::new(|| {
            driver.attach_interactive(session)?;
            Ok(std::process::ExitStatus::from_raw(0))
        }),
    )??;
    Ok(())
}

/// A request to attach to, or relaunch, a project's unified terminal.
pub(crate) struct ChatReq {
    pub(crate) session_paths: ProjectPaths,
    /// The session's project root — the REPL's cwd. MUST be the registry entry's
    /// `root` (the path the user entered on create), NOT `session_paths` (the
    /// per-session state dir under `.project-state/sessions/<seg>/`). This mirrors
    /// the daemon's `spawn_step(&session, &work_dir, …)` `work_dir`, so an
    /// interactively-chatted agent operates on the same files the poll worker does.
    pub(crate) root: PathBuf,
    pub(crate) argv: Vec<String>,
    pub(crate) label: String,
    /// The private tmux server socket (`tmux -L <socket>`) to launch the REPL on —
    /// the SAME server the daemon/`attach`/`watch` use, so Ctrl+q → `detach-client`.
    pub(crate) socket: String,
    /// The unified `pm-…` terminal. Ctrl+q detaches without ending its process.
    pub(crate) session: String,
    /// Who the terminal belongs to, applied to it if this request launches it
    /// ([`App::managed_env`]).
    pub(crate) env: tmux::ManagedEnv,
}

/// A request to create a fresh Claude conversation in the unified terminal.
/// The won project lease is carried by value through launch so pmtui and pmd
/// cannot create the same conversation concurrently.
pub(crate) struct CreateChatReq {
    pub(crate) session_paths: ProjectPaths,
    /// The session's project root — the REPL's cwd (see [`ChatReq::root`]). The
    /// registry entry's `root`, NOT the per-session state dir.
    pub(crate) root: PathBuf,
    pub(crate) argv: Vec<String>,
    pub(crate) label: String,
    pub(crate) lease: ProjectLease,
    /// The private tmux server socket (`tmux -L <socket>`) to launch the REPL on —
    /// the SAME server the daemon/`attach`/`watch` use, so Ctrl+q → `detach-client`.
    pub(crate) socket: String,
    /// The unified `pm-…` terminal.
    pub(crate) session: String,
    /// Who the terminal belongs to ([`App::managed_env`]).
    pub(crate) env: tmux::ManagedEnv,
}

/// Build the argv for a **real interactive** engine REPL resuming a session's conversation by id —
/// the on-demand chat launch. The poll worker's resume shape WITHOUT the headless flags, so the
/// human gets a live REPL on the SAME conversation the poll drives.
///
/// `env -u CLAUDECODE` drops the inherited Claude Code marker (pmtui may itself run inside one);
/// without it the child refuses to start a nested session.
pub(crate) fn build_chat(
    engine: Engine,
    conversation_id: &str,
    model: Option<&str>,
    turn_signal: &Path,
) -> Vec<String> {
    agent_manager::worker::build_standard_command(
        engine,
        &agent_manager::worker::Resume::Continue(conversation_id.to_string()),
        agent_manager::worker::turn_hook_enabled().then_some(turn_signal),
        model,
    )
}

/// Build the argv for a **real interactive** REPL that CREATES a conversation with a caller-chosen
/// id — the CREATE sibling of [`build_chat`]. pmtui mints the id and seeds it into the registry, so
/// the human gets a live conversation at once and the daemon adopts that same id.
///
/// CLAUDE ONLY: codex exposes no caller-chosen id for an interactive session, so `request_attach`
/// never routes it here and this arm PANICS to keep that invariant explicit.
pub(crate) fn build_chat_create(
    engine: Engine,
    conversation_id: &str,
    model: Option<&str>,
    turn_signal: &Path,
) -> Vec<String> {
    match engine {
        Engine::Claude => agent_manager::worker::build_standard_command(
            engine,
            &agent_manager::worker::Resume::Fresh {
                session_id: Some(conversation_id.to_string()),
            },
            agent_manager::worker::turn_hook_enabled().then_some(turn_signal),
            model,
        ),
        Engine::Codex => {
            unreachable!(
                "codex conversations are never created by pmtui in v1 (no caller-chosen id)"
            )
        }
    }
}

/// Build the argv for a FRESH interactive codex chat — the hand-started (Enter) create for codex,
/// which has no caller-chosen id (so no `--session-id`/`resume`). Interactive, human-answered
/// approvals (NO unattended `--ask-for-approval never`/`--sandbox` — a human is present, mirroring
/// `build_chat`'s codex-resume posture). Directory trust remains an explicit
/// first-run prompt that the human answers in this terminal.
pub(crate) fn build_codex_fresh_chat(model: Option<&str>, turn_signal: &Path) -> Vec<String> {
    agent_manager::worker::build_standard_command(
        Engine::Codex,
        &agent_manager::worker::Resume::Fresh { session_id: None },
        agent_manager::worker::turn_hook_enabled().then_some(turn_signal),
        model,
    )
}

/// Attach to an already-running unified project terminal. Ctrl+q detaches and
/// leaves the process alive; any tmux attach exit returns to the dashboard.
pub(crate) fn attach_loop_with_handoff(
    handoff: &mut dyn TerminalHandoff,
    driver: &dyn Driver,
    paths: &ProjectPaths,
    socket: &str,
    session: &str,
) -> Result<()> {
    let _input_lease =
        lease::acquire_with_retry(&paths.input_lock(), 40, Duration::from_millis(25))?
            .context("agent input is busy — try Enter again")?;
    chat_lock::mark(
        paths,
        std::process::id(),
        session,
        socket,
        SystemClock.now(),
    )?;
    // Ensure a bare Ctrl+q detaches on THIS server (pmd's `spawn_step` never binds it),
    // so a single keystroke pops back to the dashboard and LEAVES the agent running.
    driver.ensure_detach_key();
    // Undo any preview-fit `resize_window` (which set `window-size manual`) so this attach
    // resizes the pane to the human's real terminal, not the last preview size.
    let _ = driver.set_window_size_auto(session);
    // Hand the real terminal to tmux; restore the TUI on detach/exit — the SAME
    // suspend/restore sequence `attach`/`chat` use.
    let result = attach_with_terminal_handoff(handoff, driver, session);
    chat_lock::clear(paths);
    result
}

/// Attach to the unified terminal, launching it only when absent. Attach intent
/// is marked before launch and cleared on every return; tmux client detection
/// gates pmd while the human is attached. Ledger and lease checks protect the
/// remaining create/resume races.
pub(crate) fn chat_with_handoff(
    handoff: &mut dyn TerminalHandoff,
    driver: &dyn Driver,
    req: &ChatReq,
    on_started: impl FnOnce(),
) -> Result<()> {
    // Write the marker so the daemon defers its wakes while we're attached.
    chat_lock::mark(
        &req.session_paths,
        std::process::id(),
        &req.session,
        &req.socket,
        SystemClock.now(),
    )?;
    // Clear attach intent on every exit path, including early errors and panics.
    struct ChatGuard<'a> {
        paths: &'a ProjectPaths,
    }
    impl Drop for ChatGuard<'_> {
        fn drop(&mut self) {
            chat_lock::clear(self.paths);
        }
    }
    let _guard = ChatGuard {
        paths: &req.session_paths,
    };

    // A launch can race a just-started wake. Refuse when the unified terminal is
    // still absent and the durable run record says another process is starting.
    if !driver.is_alive(&req.session).unwrap_or(false)
        && let Ok(Some(ledger)) = job::load(&req.session_paths)
        && matches!(ledger.run, job::JobRun::Running { .. })
    {
        anyhow::bail!("a wake just started — try again in a moment");
    }
    // Idempotent by unified session name: an existing process is attached, not relaunched.
    driver.launch_interactive(&req.session, &req.root, &req.argv, &req.env)?;
    on_started();

    // Undo any preview-fit `resize_window` (which set `window-size manual`) so this attach
    // resizes the pane to the human's real terminal, not the last preview size.
    let _ = driver.set_window_size_auto(&req.session);
    // Hand the real terminal to tmux; restore the TUI on detach/exit — the SAME
    // suspend/restore sequence `attach`/`watch`/`edit_brief` use.
    // Any attach exit is a clean "left the chat": Ctrl+q detaches (exit 0); a
    // `/exit`/Ctrl+D inside claude tears the pane down so `tmux attach` exits
    // non-zero — both mean "return to the dashboard" (cf. `watch`). Ignore it.
    attach_with_terminal_handoff(handoff, driver, &req.session)?;
    Ok(())
}

/// Create a fresh Claude conversation in the unified terminal. The project lease
/// remains held through launch and attach, preventing pmd from creating or adopting
/// the same conversation concurrently.
pub(crate) fn create_chat_with_handoff(
    handoff: &mut dyn TerminalHandoff,
    driver: &dyn Driver,
    req: CreateChatReq,
    on_started: impl FnOnce(),
) -> Result<()> {
    // Write the marker so the daemon defers its wakes while we're attached.
    chat_lock::mark(
        &req.session_paths,
        std::process::id(),
        &req.session,
        &req.socket,
        SystemClock.now(),
    )?;
    // Clear attach intent before the lease is released on every exit path.
    struct CreateGuard {
        paths: ProjectPaths,
        _lease: ProjectLease,
    }
    impl Drop for CreateGuard {
        fn drop(&mut self) {
            chat_lock::clear(&self.paths);
        }
    }
    let _guard = CreateGuard {
        paths: req.session_paths,
        _lease: req.lease,
    };
    let argv = req.argv;
    let root = req.root;
    let session = req.session;

    // Idempotent by unified session name: an existing process is attached, not relaunched.
    driver.launch_interactive(&session, &root, &argv, &req.env)?;
    on_started();

    // Undo any preview-fit `resize_window` (which set `window-size manual`) so this attach
    // resizes the pane to the human's real terminal, not the last preview size.
    let _ = driver.set_window_size_auto(&session);
    attach_with_terminal_handoff(handoff, driver, &session)?;
    Ok(())
}

pub(crate) fn drain_terminal_requests(
    app: &mut App,
    handoff: &mut dyn TerminalHandoff,
    editor: &str,
) {
    if let Some(req) = app.pending_chat.take() {
        let label = req.label.clone();
        let result = chat_with_handoff(handoff, &*app.agent_tmux, &req, || {
            app.initial_message_retries.remove(&label);
        })
        .map(|()| app.agent_tmux.is_alive(&req.session).unwrap_or(false));
        finish_pending_chat(app, &req.label, result);
    }
    if let Some(req) = app.pending_create_chat.take() {
        let (label, session) = (req.label.clone(), req.session.clone());
        let result = create_chat_with_handoff(handoff, &*app.agent_tmux, req, || {
            app.initial_message_retries.remove(&label);
        })
        .map(|()| app.agent_tmux.is_alive(&session).unwrap_or(false));
        finish_pending_create_chat(app, &label, result);
    }
    if let Some((id, session)) = app.pending_attach_loop.take() {
        let (label, paths) = pending_attach_context(app, &id);
        // ON THE SERVER THE ROW IS ON, which for a scheduled job is the one pmtui owns for jobs and
        // not the agent server. The probe in `request_attach` asked the same question of the same
        // server; attaching anywhere else would find nothing there.
        let own_server = Registry::load(&app.registry_path)
            .ok()
            .and_then(|reg| reg.projects.into_iter().find(|row| row.id == id))
            .and_then(|row| app.scheduled_job_server(&row));
        let driver = own_server.as_deref().unwrap_or(&*app.agent_tmux);
        let socket = driver.socket().unwrap_or(&app.socket).to_string();
        let result =
            paths.map(|paths| attach_loop_with_handoff(handoff, driver, &paths, &socket, &session));
        finish_pending_attach(app, &label, result);
    }
    // A REMOTE ATTACH IS JUST SSH, handed the real terminal exactly as a local attach is: the
    // human lands in that host's own pane, detaches with the same keys, and comes back here. No
    // local tmux is involved, so there is no `input.lock` to take and no pane to classify —
    // which is also why this cannot reuse `attach_loop_with_handoff`.
    if let Some(attach) = app.pending_remote_attach.take() {
        let label = attach.label.clone();
        let argv = attach.argv.clone();
        let status = with_terminal_handoff(
            handoff,
            Box::new(move || {
                Ok(std::process::Command::new(&argv[0])
                    .args(&argv[1..])
                    .status()?)
            }),
        );
        // An ssh that EXITS NONZERO is reported rather than swallowed: unreachable, a refused
        // key, or no such session over there all land here, and a silent return to the dashboard
        // would read as a key that does nothing.
        app.status = match status {
            Ok(Ok(s)) if s.success() => format!("detached from {label} (still running)"),
            Ok(Ok(s)) => format!("{label}: ssh exited {}", s.code().unwrap_or(-1)),
            Ok(Err(e)) | Err(e) => format!("{label}: {e}"),
        };
    }
    // EVERY HOST'S INSTALLER, IN TURN, on the real terminal. Sequential and visible for the same
    // reason the local installer is: a human replacing their own tools should watch it happen —
    // and here it is several other machines, so a readable log of which host did what is worth
    // more than finishing sooner. `Ctrl+C` stops the run between hosts.
    if let Some(update) = app.pending_remote_update.take() {
        let runs = update.runs;
        let total = runs.len();
        let outcome = with_terminal_handoff(
            handoff,
            Box::new(move || {
                let mut failed: Vec<String> = Vec::new();
                for (n, (label, argv)) in runs.iter().enumerate() {
                    println!("\n=== [{}/{total}] updating {label} ===", n + 1);
                    match std::process::Command::new(&argv[0])
                        .args(&argv[1..])
                        .status()
                    {
                        Ok(s) if s.success() => println!("=== {label}: ok ==="),
                        Ok(s) => {
                            println!("=== {label}: exited {} ===", s.code().unwrap_or(-1));
                            failed.push(label.clone());
                        }
                        Err(e) => {
                            println!("=== {label}: {e} ===");
                            failed.push(label.clone());
                        }
                    }
                }
                // A NON-EMPTY FAILURE LIST IS THE RESULT, not an error: the hosts that did update
                // still did, and naming the ones that did not is the whole point of the row.
                Ok(std::process::ExitStatus::from_raw(
                    i32::try_from(failed.len()).unwrap_or(1) << 8,
                ))
            }),
        );
        app.status = match outcome {
            Ok(Ok(s)) if s.success() => format!("updated {total} host(s)"),
            Ok(Ok(s)) => format!(
                "{} of {total} host(s) failed to update — see the output above",
                s.code().unwrap_or(-1)
            ),
            Ok(Err(e)) | Err(e) => format!("host updates failed: {e}"),
        };
        app.forget_agent_pane_fit();
    }
    if let Some(run) = app.pending_install.take() {
        let script = app.installer_path.clone();
        let args = crate::app::updates::update_args();
        let repair = crate::app::updates::repair_source(app);
        // The installer gets the REAL TERMINAL, like `$EDITOR` and attach: it downloads, verifies a
        // checksum, smoke-tests the binaries and may ask something, and a human who just asked to
        // replace their own tools should watch that happen rather than stare at a frozen dashboard.
        // A repair's download is handed over for the same reason, plus one more — a dashboard that
        // fetched and ran a script without showing it would be asking for trust it has not earned.
        let status = with_terminal_handoff(
            handoff,
            Box::new(move || {
                let script = match run {
                    crate::update::InstallerRun::Update => script,
                    // A too-old installer cannot repair itself, so the published script is fetched
                    // and run INSTEAD of the one on disk — which that script then replaces.
                    crate::update::InstallerRun::Repair => {
                        crate::app::updates::fetch_installer(&repair)?
                    }
                };
                std::process::Command::new("bash")
                    .arg(&script)
                    .args(args)
                    .status()
                    .map_err(anyhow::Error::from)
            }),
        );
        // A NEW BINARY IS NOT A NEW PROCESS. The replacement is on disk, but this pmtui is still
        // the image that was loaded — and `pmd` is still the old one too. So a success does not
        // report and stop; it queues the refresh that finishes the job.
        match status {
            Ok(Ok(code)) if code.success() => {
                app.pending_relaunch = true;
                app.status = "installed — restarting pmtui".into();
            }
            Ok(Ok(code)) => app.status = format!("installer exited {code}"),
            Ok(Err(e)) | Err(e) => app.status = format!("could not run the installer: {e:#}"),
        }
    }
    if std::mem::take(&mut app.pending_relaunch) {
        // SUSPEND FIRST, and never restore on the success path: there is no process left to restore
        // for. The new pmtui builds its own screen from the cooked terminal this leaves behind.
        let suspended = handoff.suspend();
        // NOTHING IS DONE TO pmd HERE. Every pmd watches its own executable and replaces itself, so
        // the daemons this dashboard never started are covered too — and one mechanism cannot race
        // another for the same singleton lock.
        let failure = agent_manager::selfexec::relaunch(&app.relaunch_exe);
        // Still here, so the exec failed. The update DID land, and saying otherwise would send
        // someone looking for a problem with the install.
        let _ = handoff.restore();
        app.status = format!(
            "the new version is installed, but this pmtui could not restart itself \
             ({failure}) — quit and reopen it"
        );
        if let Err(e) = suspended {
            app.status = format!("{} (terminal: {e:#})", app.status);
        }
    }
    if let Some(req) = app.pending_brief_edit.take() {
        let edited = edit_brief(handoff, &req.goal, editor);
        finish_pending_brief_edit(app, req, edited);
    }
    if let Some(req) = app.pending_directive_edit.take() {
        let edited = edit_directive(handoff, &req.current, editor);
        finish_pending_directive_edit(app, req, edited);
    }
    if let Some(req) = app.pending_send.take() {
        let edited = edit_send_message(handoff, &req.seed, editor);
        finish_pending_send(app, req, edited);
    }
}

pub(crate) fn editor_temp(kind: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("pmtui-{kind}-{}-{nonce}.md", std::process::id()))
}

#[cfg(not(test))]
pub(crate) fn editor_command() -> String {
    editor_command_from(std::env::var("VISUAL").ok(), std::env::var("EDITOR").ok())
}

/// AN EMPTY VARIABLE IS NOT A CHOICE OF EDITOR. A shell that exports `VISUAL=` hands us
/// `Some("")`, which used to beat `$EDITOR` AND the `vi` fallback, so EVERY handoff in the product
/// — brief, goal, directive, send and the scheduled task — died with `could not launch editor ""`.
/// Hit live under real tmux by the agent that added the scheduled task's own handoff.
/// → `docs/decisions.md`, "the scheduled task is composed in $EDITOR, by the create form's own key".
pub(crate) fn editor_command_from(visual: Option<String>, editor: Option<String>) -> String {
    // Trimmed, not just tested: the name goes straight to `Command::new`, which would look for a
    // program literally called `" vim "`.
    let named = |var: Option<String>| var.map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    named(visual)
        .or_else(|| named(editor))
        .unwrap_or_else(|| "vi".to_string())
}

/// THE WHOLE ARGV ONE EDITOR HAND-OFF RUNS, `tmp` included — the only place the variable is read as
/// anything but a program name.
///
/// `EDITOR="code --wait"` and `EDITOR="subl -w"` are ordinary settings and every hand-off was dead
/// for them: the whole variable went to `Command::new`, so the program was literally
/// `code --wait`. Split with POSIX quoting rather than on whitespace, so a quoted path keeps its
/// spaces.
///
/// NO SHELL, AND NO METACHARACTER HEURISTIC. `sh -c` was the obvious alternative and it does not
/// even work: `pmtui-codex` ran `sh -c '"$EDITOR" "$1"'` with `EDITOR="true --wait"` and got exit
/// 127, because a quoted expansion is ONE argv word and shell syntax inside it is not reparsed.
/// Unquoting it would make a value with `;` a command, which is a far wider contract than
/// supporting editor arguments and is not what git's `GIT_EDITOR` promises either. So the parse
/// prevents text being read as shell syntax; it cannot protect against whoever sets the environment
/// choosing which executable runs, and is not meant to.
/// → `docs/decisions.md`, "an editor setting may carry arguments, and is parsed without a shell".
///
/// `tmp` is appended as ONE literal word after the parse, so a temp path containing a space is
/// never re-split.
pub(crate) fn editor_argv_for(editor: &str, tmp: &Path) -> Result<Vec<String>> {
    let mut argv = shell_words::split(editor).map_err(|_| {
        anyhow::anyhow!(
            "the editor setting {editor:?} has an unbalanced quote, so nothing was opened"
        )
    })?;
    // A BARE PATH WITH SPACES AND NO QUOTES IS ONE PROGRAM, because that is what it was before this
    // existed and a setting that works must keep working. Checked only when the split produced
    // several words, so the ordinary case stats nothing.
    if argv.len() > 1 && Path::new(editor).is_file() {
        argv = vec![editor.to_string()];
    }
    if argv.first().is_none_or(String::is_empty) {
        anyhow::bail!("the editor setting {editor:?} names no program, so nothing was opened");
    }
    argv.push(tmp.to_string_lossy().into_owned());
    Ok(argv)
}

/// THE ONE PLACE AN EDITOR IS SPAWNED. Three hand-offs built their own `Command` and each would
/// have needed the parse above; one launcher is what stops the next one being written without it.
///
/// Takes an argv [`editor_argv_for`] already built, because each caller parses BEFORE handing the
/// terminal over: a setting that cannot launch then refuses without a pointless suspend/restore,
/// and its refusal is not wrapped in "could not launch editor" by the spawn arm, which would send a
/// reader looking for a missing program instead of an unbalanced quote. Seen on a real dashboard.
fn spawn_argv(argv: &[String]) -> Result<std::process::ExitStatus> {
    let (program, rest) = argv
        .split_first()
        .expect("editor_argv_for refuses an empty program");
    Ok(std::process::Command::new(program).args(rest).status()?)
}

struct EditorTemp<'a>(&'a Path);

impl Drop for EditorTemp<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0);
    }
}

fn edit_buffer_with_handoff(
    handoff: &mut dyn TerminalHandoff,
    tmp: &Path,
    editor: &str,
    kind: &str,
    seed: &str,
    run_editor: EditorCallback<'_>,
    parse: EditorParser,
) -> Result<Option<String>> {
    let _temp = EditorTemp(tmp);
    std::fs::write(tmp, seed).context(format!("write {kind} temp {}", tmp.display()))?;

    let status = with_terminal_handoff(handoff, Box::new(|| run_editor(tmp)))?;
    match status {
        Ok(st) if st.success() => {
            let raw = std::fs::read_to_string(tmp)
                .with_context(|| format!("read {kind} temp {}", tmp.display()))?;
            let text = parse(&raw);
            if text.is_empty() {
                Ok(None)
            } else {
                Ok(Some(text))
            }
        }
        Ok(st) => Err(anyhow::anyhow!("editor {editor:?} exited with status {st}")),
        Err(e) => Err(e.context(format!("could not launch editor {editor:?}"))),
    }
}

/// Compose a MESSAGE in `$EDITOR` for `s`. Same terminal suspend/restore ownership as
/// [`edit_brief`], and a different parser on purpose.
///
/// The buffer is taken VERBATIM apart from control-byte sanitising. It deliberately does
/// NOT reuse `brief_from_editor_buffer`: briefs are plain text, while a message must remove
/// control bytes that could change terminal mode or submit early. A message starting with
/// `# heading`, `#!/bin/sh`, or `# TODO` remains content. The seed carries no guidance header,
/// and an empty save simply sends nothing.
///
/// The temp filename is `pmtui-send-…`, not `pmtui-brief-…`, so a concurrent goal edit
/// cannot collide with it.
pub(crate) fn edit_send_message(
    handoff: &mut dyn TerminalHandoff,
    seed: &str,
    editor: &str,
) -> Result<Option<String>> {
    let tmp = editor_temp("send");
    let argv = editor_argv_for(editor, &tmp)?;
    edit_send_message_with_handoff(
        handoff,
        seed,
        &tmp,
        editor,
        Box::new(move |_| spawn_argv(&argv)),
    )
}

pub(crate) fn edit_send_message_with_handoff(
    handoff: &mut dyn TerminalHandoff,
    seed: &str,
    tmp: &Path,
    editor: &str,
    run_editor: EditorCallback<'_>,
) -> Result<Option<String>> {
    let mut body = seed.trim_end().to_string();
    if !body.is_empty() {
        body.push('\n');
    }
    edit_buffer_with_handoff(
        handoff,
        tmp,
        editor,
        "send",
        &body,
        run_editor,
        tmux::sanitize_send_text,
    )
}

/// Compose a session DIRECTIVE in the user's external editor, then return the cleaned
/// directive text — the directive twin of [`edit_brief`], with the same suspend→run→restore
/// ownership of the tty (a divergence corrupts the terminal). Seeds a unique temp file with
/// [`directive_editor_seed`] (the current directive as PLAIN text — no `#`-comment guidance),
/// launches `$VISUAL`/`$EDITOR` (fallback `vi`), and parses the saved buffer through
/// [`directive_from_editor_buffer`] (keep-everything). Returns `Ok(Some(text))` for a non-empty
/// save, `Ok(None)` when the buffer was empty (KEEP the current directive — rescinding
/// is the field's `^X`, never an emptied editor), and `Err` on a spawn failure or non-zero
/// exit. The temp file (`pmtui-directive-…`, its own name so a concurrent goal/send edit can't
/// collide) is removed after every editor outcome. Tests inject only the physical terminal-mode
/// boundary while still running real editor subprocesses.
pub(crate) fn edit_directive(
    handoff: &mut dyn TerminalHandoff,
    current_directive: &str,
    editor: &str,
) -> Result<Option<String>> {
    let tmp = editor_temp("directive");
    let argv = editor_argv_for(editor, &tmp)?;
    edit_directive_with_handoff(
        handoff,
        current_directive,
        &tmp,
        editor,
        Box::new(move |_| spawn_argv(&argv)),
    )
}

pub(crate) fn edit_directive_with_handoff(
    handoff: &mut dyn TerminalHandoff,
    current_directive: &str,
    tmp: &Path,
    editor: &str,
    run_editor: EditorCallback<'_>,
) -> Result<Option<String>> {
    edit_buffer_with_handoff(
        handoff,
        tmp,
        editor,
        "directive",
        &directive_editor_seed(current_directive),
        run_editor,
        directive_from_editor_buffer,
    )
}

/// Compose a session brief in the user's external editor, then return the cleaned
/// goal text. Serves BOTH brief-edit targets — the create form's Goal field (Ctrl+E)
/// and a live session's `brief.md` (`g`) — because the fiddly part (owning and
/// restoring the tty) is identical; the caller decides what to do with the result.
/// This mirrors [`attach`]'s exact suspend→run→
/// restore of the terminal: leave raw mode + the alternate screen so the editor
/// owns the tty, run the child, then re-enter raw mode + the alternate screen and
/// clear — a divergence from that sequence would corrupt the terminal.
///
/// Seeds a unique temp file (pid + nanos) with the current goal as PLAIN text (no
/// `#`-comment guidance), launches `$VISUAL`/`$EDITOR` (fallback `vi`), and parses
/// the saved buffer back through [`brief_from_editor_buffer`] (keep-everything).
/// Returns `Ok(Some(goal))` for a non-empty save, `Ok(None)` when the buffer was
/// empty (keep the previous goal), and `Err` on a spawn failure or a
/// non-zero editor exit. The temp file is removed after every editor outcome. Tests inject only
/// the physical terminal-mode boundary while still running real editor subprocesses.
pub(crate) fn edit_brief(
    handoff: &mut dyn TerminalHandoff,
    current_goal: &str,
    editor: &str,
) -> Result<Option<String>> {
    let tmp = editor_temp("brief");
    let argv = editor_argv_for(editor, &tmp)?;
    edit_brief_with_handoff(
        handoff,
        current_goal,
        &tmp,
        editor,
        Box::new(move |_| spawn_argv(&argv)),
    )
}

pub(crate) fn edit_brief_with_handoff(
    handoff: &mut dyn TerminalHandoff,
    current_goal: &str,
    tmp: &Path,
    editor: &str,
    run_editor: EditorCallback<'_>,
) -> Result<Option<String>> {
    edit_buffer_with_handoff(
        handoff,
        tmp,
        editor,
        "brief",
        &brief_editor_seed(current_goal),
        run_editor,
        brief_from_editor_buffer,
    )
}
