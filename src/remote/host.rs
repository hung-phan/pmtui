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
        let mut words: Vec<&str> = vec![&self.bin, "session", "--id", id, "--registry", registry];
        words.extend_from_slice(verb);
        words.push("--json");
        self.batch(&words)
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
        vec![
            self.ssh_bin.clone(),
            "-t".to_string(),
            self.ssh.clone(),
            "--".to_string(),
            script,
        ]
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
            "attach-session",
            "-t",
            &exact_pane(session),
        ]);
        // The `;` is OURS, not data, which is why it is outside the quoting: each command's own
        // words are already quoted exactly once. `|| true` on the resize so a session that will
        // not take the option still attaches — a wrong size beats no attach.
        vec![
            self.ssh_bin.clone(),
            "-t".to_string(),
            self.ssh.clone(),
            "--".to_string(),
            format!("{size} || true ; {attach}"),
        ]
    }

    /// An unattended invocation: never blocks on a prompt, gives up rather than hangs.
    fn batch(&self, words: &[&str]) -> Vec<String> {
        vec![
            self.ssh_bin.clone(),
            "-o".to_string(),
            "BatchMode=yes".to_string(),
            "-o".to_string(),
            format!("ConnectTimeout={CONNECT_TIMEOUT_S}"),
            self.ssh.clone(),
            "--".to_string(),
            remote_command(words),
        ]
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
