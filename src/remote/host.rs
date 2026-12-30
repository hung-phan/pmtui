//! One remote dashboard, addressed over ssh — and every command line used to reach it.
//!
//! NOT an ssh-prefixed `TmuxDriver`: its methods each append their own `Command::arg`s, and ssh
//! joins words for the remote shell to re-split. With `send-keys -l -- <agent prose>` that is
//! remote code execution, not a quoting bug. `Command::arg` offers no hook to quote through, so
//! every remote command line is built here as explicit words, quoted exactly once.
//!
//! Cheap because `session_name` is pure and `message --list --json` reports both its inputs: a
//! remote session's tmux name is computed here, with nothing new on the far side.
//!
//! Lifecycle WRITES are delegated to the far host's own `pmtui session`, never done over ssh —
//! that host's `pmd` is the sole writer of its `state.json`.

use crate::tmux::shq;

/// The remote tmux socket a stock `pmd` owns, i.e. what `--socket` defaults to over there.
pub const DEFAULT_SOCKET: &str = "pmd";

/// The remote `pmtui` binary, resolved on the far side's `PATH`.
pub const DEFAULT_BIN: &str = "pmtui";

/// Short: an unreachable host is a reported state, never a hang.
pub const CONNECT_TIMEOUT_S: u32 = 8;

/// How long a connection waits before ssh probes the far end.
///
/// EVERY form carries these, through [`multiplex`], because the option is the MASTER's alone — a
/// multiplexed slave has no transport to probe. It used to sit on `serve_argv` only, where it was
/// dead configuration: the poll lists before it tends the channel, so `serve` is essentially never
/// the connection that becomes the master.
///
/// A silent connection is indistinguishable from a quiet host, and on a NAT a dropped mapping
/// leaves BOTH ends waiting for the other for ever — so the probe is what converts that into an
/// error. Three misses at 30s fails a genuinely dead link inside two minutes while never troubling
/// a host that is merely idle. It does NOT bound a far command that is alive and silent: sshd
/// answers the probes.
pub const SERVER_ALIVE_INTERVAL_S: u32 = 30;
/// Missed probes before ssh gives up. See [`SERVER_ALIVE_INTERVAL_S`].
pub const SERVER_ALIVE_COUNT_MAX: u32 = 3;

/// A remote dashboard's fleet, as the local dashboard addresses it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RemoteHost {
    /// A hostname, `user@host`, or a `Host` alias from `~/.ssh/config` — which is where
    /// `ControlPersist` belongs, so no multiplexing option is hard-coded here.
    pub ssh: String,
    /// What it is called on screen; defaults to the ssh target, so a long FQDN can read as
    /// `devbox` in a 52-column sidebar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The remote tmux socket its `pmd` owns.
    #[serde(default = "default_socket")]
    pub socket: String,
    /// The remote `pmtui` binary.
    #[serde(default = "default_bin")]
    pub bin: String,
    /// The ssh program itself. A field for the reason `TmuxDriver::tmux` is one: a test points it
    /// at a stub and every command line here becomes reachable without a network or a host.
    ///
    /// `default` AND `skip_serializing_if` together — a non-`Option` with only the latter prints a
    /// document it cannot read back, which is the `next_action` bug this repo already paid for.
    #[serde(default = "default_ssh", skip_serializing_if = "is_default_ssh")]
    pub ssh_bin: String,
}

fn default_ssh() -> String {
    "ssh".to_string()
}

/// How long a shared ssh connection outlives the command that opened it, in seconds. Longer than
/// the poll interval by a wide margin, so a steady fleet pays ONE handshake per host per session.
const CONTROL_PERSIST_S: u32 = 300;

/// The longest EXPANDED `ControlPath` worth writing. A UNIX socket address holds about 104 bytes
/// on macOS and 108 on Linux; over that, ssh logs an error and continues on a direct connection,
/// so the cost is the multiplexing rather than the command. Measured against the expansion and
/// not the template: `%C` becomes a 40-character digest, so checking `dir/%C` admitted paths
/// about 37 bytes too long.
///
/// 100 leaves margin under the tighter of the two platforms: macOS's `sun_path` is 104 bytes
/// INCLUDING the terminator, so 103 characters is the hard ceiling there.
const CONTROL_PATH_MAX: usize = 100;

/// Characters ssh expands `%C` into — a hex digest. Counted instead of the token, because the
/// token is 2 characters and the socket it opens is 40.
const CONTROL_HASH_LEN: usize = 40;

/// The directory ssh keeps its control sockets in. ssh does not create it, so `RemoteFleet` does.
///
/// `$XDG_RUNTIME_DIR` first (tmpfs, per-user, cleared on logout — what it is for), then
/// `~/.cache`, then the temp dir. Mirrors `lease`'s own root choice.
pub fn control_dir() -> std::path::PathBuf {
    control_dir_from(
        std::env::var_os("XDG_RUNTIME_DIR").as_deref(),
        std::env::var_os("HOME").as_deref(),
        &std::env::temp_dir(),
    )
}

pub(crate) fn control_dir_from(
    runtime: Option<&std::ffi::OsStr>,
    home: Option<&std::ffi::OsStr>,
    temp: &std::path::Path,
) -> std::path::PathBuf {
    if let Some(dir) = runtime.filter(|s| !s.is_empty()) {
        return std::path::PathBuf::from(dir).join("agent-manager/ssh");
    }
    if let Some(home) = home.filter(|s| !s.is_empty()) {
        return std::path::PathBuf::from(home).join(".cache/agent-manager/ssh");
    }
    temp.join("agent-manager-ssh")
}

/// The `-o ControlPath=…` template, or `None` when the path would be too long for a UNIX socket.
///
/// `%C` is ssh's own hash of the destination, so one socket per (user, host, port) and no name
/// built from a target a human typed.
pub(crate) fn control_path(dir: &std::path::Path) -> Option<String> {
    let path = dir.join("%C");
    let path = path.to_str()?;
    // What ssh will actually bind: the template with `%C` (2 chars) replaced by its digest.
    let expanded = path.len() - "%C".len() + CONTROL_HASH_LEN;
    (expanded <= CONTROL_PATH_MAX).then(|| path.to_string())
}

/// SHARE ONE CONNECTION PER HOST. Measured against a real dev desktop: a cold `ssh … true` took
/// 1.86s and the same call over a held-open master took 0.10s — and every poll, every preview
/// fetch and every delegated keypress pays that. `auto` means "use the master if there is one,
/// become it otherwise", so no separate master process has to be managed.
///
/// Omitted entirely when [`control_path`] refuses: without a usable socket path there is nothing
/// to share, and ssh would log an error for every call.
pub(crate) fn multiplex(dir: &std::path::Path) -> Vec<String> {
    match control_path(dir) {
        None => Vec::new(),
        Some(path) => vec![
            "-o".to_string(),
            "ControlMaster=auto".to_string(),
            "-o".to_string(),
            format!("ControlPath={path}"),
            "-o".to_string(),
            format!("ControlPersist={CONTROL_PERSIST_S}"),
            // THE KEEPALIVE LIVES WITH THE MASTER OPTIONS BECAUSE IT IS THE MASTER'S ALONE: a
            // multiplexed SLAVE has no ssh transport of its own, so the option does nothing on
            // one. Whichever form connects first becomes the master and governs every later
            // call, which is why it cannot sit on any subset of the forms.
            // → `docs/decisions.md`, "the keepalive is the master's, so it goes where the master
            // options go".
            "-o".to_string(),
            format!("ServerAliveInterval={SERVER_ALIVE_INTERVAL_S}"),
            "-o".to_string(),
            format!("ServerAliveCountMax={SERVER_ALIVE_COUNT_MAX}"),
        ],
    }
}

fn is_default_ssh(v: &str) -> bool {
    v == "ssh"
}

fn default_socket() -> String {
    DEFAULT_SOCKET.to_string()
}

fn default_bin() -> String {
    DEFAULT_BIN.to_string()
}

impl RemoteHost {
    /// A host reached by ssh target alone, with stock defaults for everything else.
    pub fn new(ssh: impl Into<String>) -> Self {
        Self {
            ssh: ssh.into(),
            label: None,
            socket: default_socket(),
            bin: default_bin(),
            ssh_bin: default_ssh(),
        }
    }

    /// What to call it on screen.
    pub fn display(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.ssh)
    }

    /// Every session this host's dashboard can see. `--json` so a nonzero exit still prints a
    /// document to read.
    pub fn list_argv(&self) -> Vec<String> {
        self.batch(&[&self.bin, "message", "--list", "--json"])
    }

    /// This host's child JOB rows, which the listing leaves out on purpose (see
    /// `fleet::fetch_jobs`).
    ///
    /// ADD NO FLAG HERE until every host understands it: an un-upgraded host answers an unknown
    /// flag with `usage_error`, which the reader takes as "no jobs", so the children would vanish
    /// silently while the local parse test stays green. `list_argv` carries no `--socket` for the
    /// same reason.
    pub fn jobs_argv(&self) -> Vec<String> {
        self.batch(&[&self.bin, "session", "--jobs", "--json"])
    }

    /// The scheduled tasks this host holds, and the registry it read them from.
    ///
    /// NO `--registry`, for `list_argv`'s reason: the far side resolves its own and names it in the
    /// document. NO `--socket` either, because this reads only `entries` and `registry` — the
    /// document's `pmd_ready` is the one field that depends on it.
    /// → `docs/decisions.md`, "a scheduled task's host is its registry, not a field on the task".
    pub fn schedules_argv(&self) -> Vec<String> {
        self.batch(&[&self.bin, "schedule", "--list", "--json"])
    }

    /// The replies waiting on this host for a dashboard to collect.
    ///
    /// THE FALLBACK, and the only leg that works with no channel up: one round trip per poll,
    /// against a push that arrives the moment a far agent answers (`fleet::serve_channel`). It is
    /// also what collects a reply written while no dashboard was running at all, which is why the
    /// outbox stays the durable queue rather than becoming the channel's buffer — and what keeps
    /// delivering when a channel ends, which it does on any frame the client cannot trust.
    pub fn outbox_argv(&self) -> Vec<String> {
        self.batch(&[&self.bin, "message", "--outbox", "--json"])
    }

    /// Drop one collected reply on this host, once its text is in a local pane.
    ///
    /// SENT ONLY AFTER DELIVERY. Acking first turns a failed delivery into a LOST reply, which is
    /// the one failure this design must not have — the far side re-offers until it is acked, so a
    /// delivery that could not happen is simply offered again.
    pub fn ack_argv(&self, token: &str) -> Vec<String> {
        self.batch(&[&self.bin, "message", "--ack", token, "--json"])
    }

    /// Hold a DUPLEX channel open to this host: the far `serve` writes a line per waiting reply and
    /// reads an ack line back, over the one ssh connection every other form shares.
    ///
    /// THE LONG-LIVED FORM, and the only one. Every other argv here is a round trip that ends;
    /// this one is a process the dashboard supervises for as long as the host is configured. It is
    /// stdio rather than a socket because the side that can open the connection does all the work
    /// — measured on this pair, the devbox cannot route to the laptop on ANY port, so a dashboard
    /// that listened would be unreachable and a listening socket would only move the socket.
    ///
    /// IT NEEDED THE KEEPALIVE FIRST and could not have it alone: the option is the MASTER's, and
    /// this form is essentially never the connection that becomes the master, so carrying it here
    /// was dead configuration. `multiplex` carries it for every form now. This one sits idle for as
    /// long as nobody replies, so a dropped NAT mapping or a slept laptop otherwise leaves a
    /// HALF-OPEN channel: the far `serve` never sees EOF so it never exits, and the dashboard never
    /// sees a frame, with neither end able to tell that from a quiet host.
    ///
    /// `AGENT_MANAGER_NO_UPDATE=1` because the far `pmtui` is a WRAPPER that may run `install.sh`
    /// in the background before `exec`ing the real binary. A one-shot form can afford that; a
    /// connection meant to stay up for hours should not race an update of the very binary serving
    /// it. (The wrapper `exec`s, so stdio passes through intact — checked on the real host.)
    ///
    /// It carries NO `--registry`: like `list_argv`, the far side resolves its own. The consequence
    /// is SILENCE rather than an error — over ssh `PMTUI_REGISTRY` is unset, so a host whose
    /// dashboard uses a non-default registry announces nothing and says nothing about why.
    /// → `docs/decisions.md`, "the cross-host reply channel is stdio over the held-open ssh".
    pub fn serve_argv(&self) -> Vec<String> {
        self.batch(&[
            "env",
            "AGENT_MANAGER_NO_UPDATE=1",
            &self.bin,
            "serve",
            "--stdio",
        ])
    }

    /// The tmux sessions this host's own server can see — the only honest answer to "does that
    /// pane exist", and for EVERY row rather than only the selected one. The listing cannot answer
    /// it: its `live` flag is computed from `$TMUX` on the far side, which an ssh command never
    /// has, so it arrives `false` for every remote row including a working one.
    ///
    /// A SEPARATE INVOCATION, not appended to the listing. Both answers in one remote shell was the
    /// first design and cost three defects at once, each found by review: a compound line needs a
    /// POSIX shell and `shq`'s escaping is itself csh-incompatible, so a host whose login shell is
    /// tcsh lost EVERY row; the status of `a; b && { c; }` is the group's, so a host with no
    /// `pmtui` exited 0 and its `command not found` was thrown away; and a marker sharing stdout
    /// put a protocol separator beside agent-authored session names. A second invocation over the
    /// SAME held ssh master costs about 0.10s against a 2s poll — the handshake is the expensive
    /// part and `multiplex` already paid it. See `docs/decisions.md`.
    pub fn panes_argv(&self) -> Vec<String> {
        self.batch(&[
            "tmux",
            "-L",
            &self.socket,
            "list-sessions",
            "-F",
            "#{session_name}",
        ])
    }

    /// Deliver one agent-to-agent message. The remote `pmtui` does the delivery, so the pane
    /// gate, the hop ledger and `input.lock` are that host's.
    pub fn send_argv(&self, to: &str, message: &str) -> Vec<String> {
        self.batch(&[
            &self.bin,
            "message",
            "--to",
            to,
            "--message",
            message,
            "--json",
        ])
    }

    /// The last `lines` rows of a remote session's pane, for the preview.
    pub fn capture_argv(&self, session: &str, lines: u16) -> Vec<String> {
        self.batch(&[
            "tmux",
            "-L",
            &self.socket,
            "capture-pane",
            "-p",
            // `-e`, exactly as `capture_tail_styled` does it: keep the cell grid's colours and
            // attributes as SGR escapes. Without it the remote preview rendered the agent's
            // transcript in one flat colour while a local row showed the agent's own.
            "-e",
            "-t",
            &exact_pane(session),
            "-S",
            &format!("-{lines}"),
        ])
    }

    /// Whether a remote session exists at all, for telling "gone" from "unreachable".
    pub fn has_session_argv(&self, session: &str) -> Vec<String> {
        self.batch(&[
            "tmux",
            "-L",
            &self.socket,
            "has-session",
            "-t",
            &format!("={session}"),
        ])
    }

    /// Perform one lifecycle action on a session THIS HOST owns, through its own `pmtui session`.
    ///
    /// The owning host does the write, under its own registry write lease — which is the whole
    /// reason this is a delegated command and not an ssh file write. `--registry` is passed
    /// explicitly from the path that host's own `message --list` reported, so a session under a
    /// non-default registry is still resolved in the right fleet.
    pub fn session_argv(&self, id: &str, registry: &str, verb: &[&str]) -> Vec<String> {
        // `--socket` TOO. Without it the far CLI falls back to the default and a host configured
        // on another socket had `--message` probe the wrong tmux server — refusing forever, or
        // typing into a same-named session on the default one — and `--remove` terminate a pane
        // on the wrong server while purging the real session's state. `capture_argv` and
        // `attach_argv` already honoured `self.socket`; this was the one form that did not.
        let mut words: Vec<&str> = vec![
            &self.bin,
            "session",
            "--id",
            id,
            "--registry",
            registry,
            "--socket",
            &self.socket,
        ];
        words.extend_from_slice(verb);
        words.push("--json");
        self.batch(&words)
    }

    /// Create a NEW session on this host from one `CreateSpec` JSON. No `--id`: the far core
    /// assigns it and answers with it as the document's `id`. `--socket` for the reason
    /// [`RemoteHost::session_argv`] carries it: a Standard create starts its agent there.
    /// `start_pmd` asks that host to start its pmd if none runs (`--start-pmd`): the dashboard's
    /// choice for an Autopilot row, which nothing drives until a pmd does.
    pub fn create_argv(&self, registry: &str, spec_json: &str, start_pmd: bool) -> Vec<String> {
        let mut words = vec![
            self.bin.as_str(),
            "session",
            "--create",
            spec_json,
            "--registry",
            registry,
            "--socket",
            &self.socket,
            "--json",
        ];
        if start_pmd {
            words.push("--start-pmd");
        }
        self.batch(&words)
    }

    /// Complete a directory path on this host, for the create form's Directory row. A READ: it
    /// names no session and no registry, so it carries neither.
    pub fn complete_dir_argv(&self, text: &str) -> Vec<String> {
        self.batch(&[&self.bin, "session", "--complete-dir", text, "--json"])
    }

    /// Update this host's pmtui by running the PUBLISHED installer there.
    ///
    /// The host resolves its own latest release: a version chosen here would be a second answer
    /// to "what is newest?" that can disagree with the one that installs. `-y` is safe only
    /// because this form gets the real terminal and a human is watching.
    pub fn update_argv(&self, installer_url: &str) -> Vec<String> {
        let script = format!(
            "curl -fsSL {} | bash -s -- --update --if-newer -y",
            shq(installer_url)
        );
        let mut argv = vec![self.ssh_bin.clone()];
        argv.extend(multiplex(&control_dir()));
        argv.extend(["-t".to_string(), self.ssh.clone(), "--".to_string(), script]);
        argv
    }

    /// A foreground, tty-bearing attach, with the dashboard's screen suspended around it.
    ///
    /// NOT `BatchMode`: a human is here to answer a passphrase. Every other form runs on a poll
    /// with nobody watching, where a prompt would hang the dashboard.
    /// SIZE FIRST, THEN ATTACH — the same order every local attach path keeps, for the same
    /// reason: that host's own pmtui fits this window to its preview with `resize-window`, which
    /// flips tmux to `window-size manual` and LEAVES it there. Attaching without undoing that
    /// shows the far window at the size the far dashboard chose, not the size of the terminal in
    /// front of the human — measured at 100x150 against a 160x45 client, which put the composer
    /// about a hundred rows below the screen. `window-size latest` hands the size to this client.
    pub fn attach_argv(&self, session: &str) -> Vec<String> {
        // `set-option` rejects the `=name:` anchor for its target (it is a SESSION option), so the
        // plain name goes here — the same split `TmuxDriver::set_window_size_auto` makes.
        let size = remote_command(&[
            "tmux",
            "-L",
            &self.socket,
            "set-option",
            "-t",
            session,
            "window-size",
            "latest",
        ]);
        let attach = remote_command(&[
            "tmux",
            "-L",
            &self.socket,
            // UTF-8 BY DECLARATION, because the locale cannot be relied on: `ssh host -- cmd`
            // runs a NON-LOGIN shell, and a host that exports `LANG` from its login profile hands
            // tmux an ASCII locale. tmux then leaves `CLIENT_UTF8` unset and `tty_check_codeset`
            // writes ONE UNDERSCORE PER COLUMN of every non-ACS glyph — a width-2 glyph arrives
            // as `__`. Measured on a devbox whose `locale charmap` is ANSI_X3.4-1968 and whose
            // sshd has no `AcceptEnv`, so the client's `SendEnv LANG` is a no-op. A tmux GLOBAL
            // flag: it MUST precede the subcommand. See `docs/decisions.md`.
            "-u",
            "attach-session",
            "-t",
            &exact_pane(session),
        ]);
        // The `;` is OURS, not data, which is why it is outside the quoting: each command's own
        // words are already quoted exactly once. `|| true` on the resize so a session that will
        // not take the option still attaches — a wrong size beats no attach.
        let mut argv = vec![self.ssh_bin.clone()];
        // The SAME shared connection the polls use: an attach then costs no handshake, and if it
        // is the first call it leaves a master behind for them.
        argv.extend(multiplex(&control_dir()));
        argv.extend([
            "-t".to_string(),
            self.ssh.clone(),
            "--".to_string(),
            format!("{size} || true ; {attach}"),
        ]);
        argv
    }

    /// An unattended invocation: never blocks on a prompt, gives up rather than hangs.
    fn batch(&self, words: &[&str]) -> Vec<String> {
        let line = remote_command(words);
        let mut argv = vec![self.ssh_bin.clone()];
        argv.extend(multiplex(&control_dir()));
        argv.extend([
            "-o".to_string(),
            "BatchMode=yes".to_string(),
            "-o".to_string(),
            format!("ConnectTimeout={CONNECT_TIMEOUT_S}"),
            self.ssh.clone(),
            "--".to_string(),
            line,
        ]);
        argv
    }
}

/// The remote end of an ssh invocation: ONE argument, quoted word by word.
///
/// ssh hands its concatenated argv to the remote login shell, so separate words would let a
/// space, quote or `;` re-split into extra remote words. Quoting once here is the whole defence.
pub fn remote_command(words: &[&str]) -> String {
    words.iter().map(|w| shq(w)).collect::<Vec<_>>().join(" ")
}

/// tmux's exact-pane anchor. Duplicated from the driver, which keeps its own private.
fn exact_pane(session: &str) -> String {
    format!("={session}:")
}
