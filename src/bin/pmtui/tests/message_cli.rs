//! `pmtui message`: one agent reaches another agent's pane.
//!
//! The pane itself is proven in `tests/integration/message_cli.rs` against real tmux. These
//! pin the parts that decide WHETHER to write and WHAT the recipient reads — the argument
//! grammar, the envelope, the hop bound, and every refusal that must not reach a pane.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use agent_manager::clock::{Clock, Epoch};
use agent_manager::registry::{Engine, Mode, ProjectEntry, Registry};
use agent_manager::state::{ProjectPaths, Tier};
use agent_manager::tmux;

use agent_manager::message::{HOP_MAX, HOP_WINDOW_S, Hops};

use super::FakePane;
use crate::message_cli::*;

pub(crate) const NOW: Epoch = 1_700_000_000;

pub(crate) struct At(pub(crate) Epoch);
impl Clock for At {
    fn now(&self) -> Epoch {
        self.0
    }
}

fn argv(line: &[&str]) -> Vec<String> {
    line.iter().map(|s| (*s).to_string()).collect()
}

fn cli(line: &[&str]) -> MessageCli {
    parse(&argv(line))
        .unwrap_or_else(|e| panic!("parse {line:?}: {}", e.message))
        .expect("not a help request")
}

// --- the argument grammar ------------------------------------------------

#[test]
fn a_send_needs_both_a_peer_and_something_to_say() {
    let parsed = cli(&["--to", "peer", "--message", "hello"]);
    assert_eq!(parsed.to.as_deref(), Some("peer"));
    assert_eq!(parsed.message.as_deref(), Some("hello"));
    assert!(!parsed.list && !parsed.json);

    for (line, why) in [
        (vec!["--message", "hello"], "--to is required"),
        (vec!["--to", "peer"], "--message is required"),
        (vec!["--to", "  "], "--to needs a session id"),
        (vec!["--to", "a", "--to", "b"], "given twice"),
        (vec!["--to"], "needs a value"),
        (vec!["--nope"], "unknown argument"),
        // `--list` is a question, not a send; mixing them hides which one was meant.
        (vec!["--list", "--to", "peer"], "takes no other argument"),
    ] {
        let error = parse(&argv(&line)).expect_err(&format!("{line:?} must not parse"));
        assert!(
            error.message.contains(why),
            "{line:?}: wanted {why:?}, got {:?}",
            error.message
        );
    }
}

#[test]
fn help_is_asked_for_not_errored_on_and_json_survives_a_usage_error() {
    assert!(parse(&argv(&["--help"])).expect("help parses").is_none());
    assert!(parse(&argv(&["-h"])).expect("help parses").is_none());
    // An agent that asked for JSON must get JSON even when its arguments were wrong, or it
    // cannot parse the reason it failed.
    let error = parse(&argv(&["--json", "--nope"])).expect_err("bad flag");
    assert!(error.json, "a usage error keeps --json: {error:?}");
    assert!(cli(&["--list", "--json"]).json);
    assert_eq!(
        cli(&["--list", "--registry", "/tmp/r.json"]).registry,
        Some(PathBuf::from("/tmp/r.json"))
    );
}

// --- what the caller reads ----------------------------------------------

#[test]
fn every_outcome_maps_to_its_documented_exit_code_and_renders_both_ways() {
    let out = |status| MessageOutput {
        status,
        to: "peer".into(),
        from: "me".into(),
        hop: 1,
        detail: "because".into(),
    };
    assert_eq!(exit_code(&out(Status::Delivered)), 0);
    // 3 is the "ask again under the same arguments" family, as it is for a spawn receipt.
    assert_eq!(exit_code(&out(Status::Refused)), 3);
    assert_eq!(exit_code(&out(Status::Failed)), 1);

    assert!(render_plain(&out(Status::Delivered)).starts_with("delivered → peer"));
    assert!(render_plain(&out(Status::Refused)).contains("try again"));
    assert!(render_plain(&out(Status::Failed)).starts_with("failed → peer"));

    let json: serde_json::Value =
        serde_json::from_str(&render_json(&out(Status::Refused))).expect("valid JSON");
    assert_eq!(json["status"], "refused");
    assert_eq!(json["exit_code"], 3);
    assert_eq!(json["ok"], false);
    assert_eq!(json["to"], "peer");
    assert_eq!(json["from"], "me");
    assert_eq!(json["hop"], 1);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&render_json(&out(Status::Delivered))).unwrap()["ok"],
        true
    );
}

#[test]
fn the_socket_comes_from_the_tmux_variable_every_pane_already_has() {
    assert_eq!(
        socket_from_tmux_env("/tmp/tmux-14017018/pmd,3242192,9").as_deref(),
        Some("pmd")
    );
    assert_eq!(
        socket_from_tmux_env("/tmp/tmux-0/am-check,1,0").as_deref(),
        Some("am-check")
    );
    // Not inside tmux, or a shape this cannot read: there is no pane to write to, and guessing
    // a socket would write to somebody else's server.
    assert_eq!(socket_from_tmux_env(""), None);
    assert_eq!(socket_from_tmux_env(",1,0"), None);
}

// --- the refusals that never reach a pane -------------------------------

/// Everything `run_message` reads, with a driver that records whether it was used at all.
pub(crate) struct Fx {
    pub(crate) dir: tempfile::TempDir,
    pub(crate) registry: PathBuf,
    state: PathBuf,
    driver_asked: RefCell<bool>,
}

impl Fx {
    pub(crate) fn new(rows: &[(&str, &str)]) -> Fx {
        Fx::named(
            &rows
                .iter()
                .map(|(id, root)| (*id, *root, None))
                .collect::<Vec<_>>(),
        )
    }

    fn named(rows: &[(&str, &str, Option<&str>)]) -> Fx {
        let dir = tempfile::tempdir().unwrap();
        let registry = dir.path().join("registry.json");
        let state = dir.path().join("state");
        std::fs::create_dir_all(&state).unwrap();
        let mut reg = Registry::default();
        for (id, root, name) in rows {
            reg.projects.push(ProjectEntry {
                instance_id: None,
                id: (*id).to_string(),
                display_name: name.map(str::to_string),
                root: dir.path().join(root),
                enabled: true,
                mode: Mode::AgentLoop,
                engine: Some(Engine::Claude),
                worker_model: None,
                initial_prompt: None,
                task_title: None,
                forked_from: None,
                spawned_by: None,
                launch: None,
                conversation_id: None,
                cadence_s: None,
            });
        }
        reg.save(&registry).unwrap();
        Fx {
            dir,
            registry,
            state,
            driver_asked: RefCell::new(false),
        }
    }

    fn cli(&self, to: &str, message: &str) -> MessageCli {
        MessageCli {
            reply: None,
            list: false,
            outbox: false,
            ack: None,
            to: Some(to.into()),
            message: Some(message.into()),
            registry: Some(self.registry.clone()),
            json: false,
        }
    }

    /// `env` answers as a managed pane would, minus whatever `absent` names.
    fn run(&self, cli: &MessageCli, from: &str, absent: &[&str], now: Epoch) -> MessageOutput {
        let state = self.state.clone();
        let env = move |key: &str| {
            if absent.contains(&key) {
                return None;
            }
            match key {
                "PMTUI_SESSION" => Some(from.to_string()),
                "PMTUI_STATE_DIR" => Some(state.to_string_lossy().into_owned()),
                "TMUX" => Some("/tmp/tmux-0/scratch,1,0".to_string()),
                _ => None,
            }
        };
        run_message(
            cli,
            &MessageDeps {
                env: &env,
                clock: &At(now),
                driver: &|_| {
                    *self.driver_asked.borrow_mut() = true;
                    Some(Box::new(FakePane::default()) as Box<dyn tmux::Driver>)
                },
                // A DEAD END on purpose: a test that fell through to the real default would
                // read the developer's own registry and could message a live session.
                default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
            },
        )
    }
}

/// Each of these is refused BEFORE a driver is built, so none of them can touch any pane.
#[test]
fn the_refusals_that_never_reach_a_pane() {
    let fx = Fx::new(&[("peer", "peer"), ("me", "mine")]);
    for (cli, from, absent, why) in [
        // SELF-SEND IS A LOOP: the message becomes this agent's own next turn, which nudges it
        // to act, which can send again.
        (fx.cli("me", "hi"), "me", &[][..], "that is this session"),
        (
            fx.cli("nobody", "hi"),
            "me",
            &[][..],
            "no session with that id",
        ),
        (fx.cli("peer", "   "), "me", &[][..], "nothing typed"),
        (
            fx.cli("peer", "hi"),
            "me",
            &["PMTUI_SESSION"][..],
            "PMTUI_SESSION is not set",
        ),
        (
            fx.cli("peer", "hi"),
            "me",
            &["PMTUI_STATE_DIR"][..],
            "PMTUI_STATE_DIR is not set",
        ),
        // Not inside tmux: there is no pane, and guessing a socket would write to another server.
        (fx.cli("peer", "hi"), "me", &["TMUX"][..], "not inside tmux"),
    ] {
        let out = fx.run(&cli, from, absent, NOW);
        assert_eq!(out.status, Status::Failed, "{why}: {out:?}");
        assert_eq!(exit_code(&out), 1, "{why}: retrying will not help");
        assert!(
            out.detail.contains(why),
            "wanted {why:?}, got {:?}",
            out.detail
        );
    }
    assert!(
        !*fx.driver_asked.borrow(),
        "a refused send must not even build a driver"
    );
}

/// `Registry::load` reads a MISSING registry as an empty one, which is right for the dashboard's
/// first run and misleading here: "no session with that id" would send an agent to a `--list`
/// that is also empty. The path has to be in the words.
#[test]
fn an_unreadable_registry_is_not_reported_as_a_missing_peer() {
    let fx = Fx::new(&[]);
    let out = fx.run(&fx.cli("peer", "hi"), "me", &[], NOW);
    assert_eq!(out.status, Status::Failed);
    assert!(
        out.detail.contains("no sessions in") && out.detail.contains("is --registry right?"),
        "{:?}",
        out.detail
    );
}

/// The ledger is consulted before the pane is touched, and a refused hop says how long to wait.
#[test]
fn the_hop_limit_refuses_without_touching_the_pane() {
    let fx = Fx::new(&[("peer", "peer")]);
    let exhausted = Hops {
        count: HOP_MAX,
        opened_at: NOW,
    };
    let path = fx.state.join("message-hops/peer.json");
    agent_manager::state::write_json_atomic(&path, &exhausted).unwrap();

    let out = fx.run(&fx.cli("peer", "hi"), "me", &[], NOW + 1);
    assert_eq!(out.status, Status::Failed);
    assert_eq!(out.hop, HOP_MAX);
    assert!(
        out.detail.contains("already in the last 10 minutes"),
        "{:?}",
        out.detail
    );
    assert!(
        !*fx.driver_asked.borrow(),
        "the bound must cost nothing at the pane"
    );

    // And after the window it works again — the bound is a rate limit, not a permanent block.
    let out = fx.run(&fx.cli("peer", "hi"), "me", &[], NOW + HOP_WINDOW_S);
    assert_ne!(out.hop, HOP_MAX, "a new window starts over: {out:?}");
    assert!(*fx.driver_asked.borrow(), "it got as far as the pane");
}

/// WHO WILL START IT decides the exit code, and the tier on disk is the only honest source.
///
/// An Autopilot row's agent is absent only until pmd's next sweep, so that is a 3 — ask again.
/// A Standard row's is absent until a human presses Enter, so no retry of THIS command helps,
/// and reporting it as transient would make an agent poll forever. The tier therefore cannot be
/// assumed: it is read from the same per-session `config.json` the dial writes.
#[test]
fn whether_a_missing_agent_is_retryable_comes_from_the_tier_on_disk() {
    for (tier, status, code, why) in [
        (Tier::Autopilot, Status::Refused, 3, "pmd starts it"),
        (Tier::Standard, Status::Failed, 1, "no agent running"),
    ] {
        let fx = Fx::new(&[("peer", "peer")]);
        let paths = ProjectPaths::for_session(fx.dir.path().join("peer"), "peer");
        agent_manager::state::write_json_atomic(
            &paths.config(),
            &serde_json::json!({ "autonomy": tier }),
        )
        .unwrap();

        // `FakePane::default()` knows no sessions, so the peer's pane is not alive.
        let out = fx.run(&fx.cli("peer", "hi"), "me", &[], NOW);
        assert_eq!(out.status, status, "{tier:?}: {out:?}");
        assert_eq!(exit_code(&out), code, "{tier:?}");
        assert!(out.detail.contains(why), "{tier:?}: {:?}", out.detail);
        assert_eq!(out.hop, 1, "{tier:?}: the attempt still counted");
    }
}

// --- listing -------------------------------------------------------------

#[test]
fn the_listing_marks_this_session_and_names_an_empty_registry() {
    let fx = Fx::new(&[("peer", "peer"), ("me", "mine")]);
    let listing = MessageCli {
        reply: None,
        list: true,
        outbox: false,
        ack: None,
        to: None,
        message: None,
        registry: Some(fx.registry.clone()),
        json: false,
    };
    let env = |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        "TMUX" => Some("/tmp/tmux-0/scratch,1,0".to_string()),
        _ => None,
    };
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| Some(Box::new(FakePane::default()) as Box<dyn tmux::Driver>),
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let (path, peers) = run_list(&listing, &deps).expect("the registry is readable");
    assert_eq!(path, fx.registry);
    assert_eq!(peers.len(), 2);
    let me = peers.iter().find(|p| p.summary.id == "me").unwrap();
    assert!(me.is_self, "the caller's own row is marked");
    assert!(
        !peers
            .iter()
            .find(|p| p.summary.id == "peer")
            .unwrap()
            .is_self
    );
    // No session is alive on a fresh FakePane, which a listing reports rather than failing on.
    assert!(peers.iter().all(|p| !p.summary.live && !p.summary.attached));

    let plain = render_list_plain(&path, &peers);
    assert!(
        plain.contains("this session") && plain.contains("no agent running"),
        "{plain}"
    );
    let json: serde_json::Value = serde_json::from_str(&render_list_json(&path, &peers)).unwrap();
    assert_eq!(json["sessions"][0]["id"], "peer");
    assert_eq!(json["registry"], path.to_string_lossy().as_ref());

    // An EMPTY listing names the file, for the same reason the send path does.
    let empty = render_list_plain(&PathBuf::from("/tmp/nope.json"), &[]);
    assert!(
        empty.contains("/tmp/nope.json") && empty.contains("is --registry right?"),
        "{empty}"
    );
}

/// A claude pane idle at its composer: what `pane_refusal` must accept.
const COMPOSER: &str = "did some work\n────────\n❯ \n────────\n";

impl Fx {
    /// Like [`Fx::run`], but with the driver this test wants — `None` stands for a tmux server
    /// that cannot be reached at all.
    fn run_with(
        &self,
        cli: &MessageCli,
        from: &str,
        driver: &dyn Fn(&str) -> Option<Box<dyn tmux::Driver>>,
        now: Epoch,
    ) -> MessageOutput {
        let state = self.state.clone();
        let env = move |key: &str| match key {
            "PMTUI_SESSION" => Some(from.to_string()),
            "PMTUI_STATE_DIR" => Some(state.to_string_lossy().into_owned()),
            "TMUX" => Some("/tmp/tmux-0/scratch,1,0".to_string()),
            _ => None,
        };
        run_message(
            cli,
            &MessageDeps {
                env: &env,
                clock: &At(now),
                driver,
                default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
            },
        )
    }

    /// The tmux session name of a row, as the CLI must derive it.
    fn session_of(&self, id: &str) -> String {
        tmux::session_name(id, &self.dir.path().join(id))
    }
}

/// THE DELIVERY. What lands is the envelope, it lands on THAT peer's pane and nowhere else, and
/// the agent is told it will be read as a turn rather than answered.
#[test]
fn a_delivered_message_carries_the_envelope_to_that_peers_pane_only() {
    let fx = Fx::new(&[("peer", "peer"), ("other", "other")]);
    let session = fx.session_of("peer");
    let pane = FakePane::live(&session, COMPOSER);
    let handle = pane.clone();

    let out = fx.run_with(
        &fx.cli("peer", "rerun the GPU pair"),
        "me",
        &|_| Some(Box::new(handle.clone()) as Box<dyn tmux::Driver>),
        NOW,
    );

    assert_eq!(out.status, Status::Delivered, "{out:?}");
    assert_eq!(exit_code(&out), 0);
    assert_eq!(out.hop, 1);
    assert!(out.detail.contains("their next turn"), "{:?}", out.detail);
    let sends = pane.sends();
    assert_eq!(sends.len(), 1, "exactly one write: {sends:?}");
    assert_eq!(sends[0].0, session, "to the peer's own pane: {sends:?}");
    assert!(sends[0].1.contains("message from session me"), "{sends:?}");
    assert!(
        sends[0].1.contains("--to me"),
        "the reply address: {sends:?}"
    );
    assert!(sends[0].1.ends_with("rerun the GPU pair"), "{sends:?}");
}

/// A WRITE THAT FAILED IS NOT A DELIVERY. The error is reported as retryable rather than
/// swallowed, because `send_keys` failing mid-paste is exactly the transient case.
#[test]
fn a_pane_write_that_fails_is_reported_and_retryable() {
    let fx = Fx::new(&[("peer", "peer")]);
    let session = fx.session_of("peer");
    let pane = FakePane::live_send_fails(&session, COMPOSER);
    let handle = pane.clone();

    let out = fx.run_with(
        &fx.cli("peer", "hi"),
        "me",
        &|_| Some(Box::new(handle.clone()) as Box<dyn tmux::Driver>),
        NOW,
    );

    assert_eq!(out.status, Status::Refused, "{out:?}");
    assert_eq!(exit_code(&out), 3);
    assert!(!out.detail.is_empty(), "the failure is reported verbatim");
}

/// A SEND THAT STUCK IS THE ONE WRITE FAILURE THAT IS NOT RETRYABLE. `send_keys` pasted the bytes
/// and every Enter it is allowed left them in the composer, so only a person can clear them.
/// Answering 3 would tell the sender to "ask again under the SAME arguments" forever, which is the
/// loop the submit proof itself created when it started failing sends that used to be reported as
/// delivered. The classification keys on `tmux::SUBMIT_UNPROVEN`, the const the bail is built from,
/// so a reword cannot quietly turn this back into a 3.
#[test]
fn a_send_the_composer_never_took_is_final_not_retryable() {
    let fx = Fx::new(&[("peer", "peer")]);
    let session = fx.session_of("peer");
    let pane = FakePane::live_send_fails_with(
        &session,
        COMPOSER,
        &format!(
            "{} after 3 Enter presses for session {session}",
            tmux::SUBMIT_UNPROVEN
        ),
    );
    let handle = pane.clone();

    let out = fx.run_with(
        &fx.cli("peer", "hi"),
        "me",
        &|_| Some(Box::new(handle.clone()) as Box<dyn tmux::Driver>),
        NOW,
    );

    assert_eq!(out.status, Status::Failed, "{out:?}");
    assert_eq!(exit_code(&out), 1);
    assert!(
        out.detail.contains(tmux::SUBMIT_UNPROVEN),
        "the detail names what a human has to clear: {out:?}"
    );
}

/// A HUMAN IN THAT PANE OWNS IT. Their half-typed draft is invisible to us, so our text would be
/// glued onto theirs and submitted — and they will stop being attached, so it is a retry.
#[test]
fn a_human_attached_to_the_peer_refuses_the_send_without_writing() {
    let fx = Fx::new(&[("peer", "peer")]);
    let session = fx.session_of("peer");
    let pane = FakePane::live_attached(&session, COMPOSER);
    let handle = pane.clone();

    let out = fx.run_with(
        &fx.cli("peer", "hi"),
        "me",
        &|_| Some(Box::new(handle.clone()) as Box<dyn tmux::Driver>),
        NOW,
    );

    assert_eq!(out.status, Status::Refused, "{out:?}");
    assert_eq!(exit_code(&out), 3);
    assert!(out.detail.contains("attached"), "{:?}", out.detail);
    assert!(pane.sends().is_empty(), "nothing may be written there");
}

#[test]
fn a_tmux_server_that_cannot_be_reached_is_named() {
    let fx = Fx::new(&[("peer", "peer")]);
    let out = fx.run_with(&fx.cli("peer", "hi"), "me", &|_| None, NOW);
    assert_eq!(out.status, Status::Failed, "{out:?}");
    assert!(
        out.detail.contains("cannot reach the tmux server scratch"),
        "{:?}",
        out.detail
    );
}

/// An id is a FILENAME in the hop ledger. A dot is ordinary in a session id, and anything that is
/// not plainly a name is replaced rather than trusted — a `..` would escape the session's own dir.
#[test]
fn a_peer_id_that_is_not_plainly_a_name_still_gets_a_ledger_inside_the_session() {
    let fx = Fx::new(&[("peer.two", "peer.two")]);
    let session = fx.session_of("peer.two");
    let handle = FakePane::live(&session, COMPOSER);

    let out = fx.run_with(
        &fx.cli("peer.two", "hi"),
        "me",
        &|_| Some(Box::new(handle.clone()) as Box<dyn tmux::Driver>),
        NOW,
    );

    assert_eq!(out.status, Status::Delivered, "{out:?}");
    assert!(
        fx.state.join("message-hops/peer_two.json").exists(),
        "the ledger is a plain name inside this session: {:?}",
        std::fs::read_dir(fx.state.join("message-hops")).map(|d| d
            .filter_map(|e| e.ok())
            .map(|e| e.file_name())
            .collect::<Vec<_>>())
    );
}

/// A REGISTRY THAT EXISTS BUT CANNOT BE PARSED is a different answer from one with no sessions,
/// and both must name the file instead of blaming the id.
#[test]
fn an_unparseable_registry_says_so_and_names_the_path() {
    let fx = Fx::new(&[("peer", "peer")]);
    std::fs::write(&fx.registry, b"{ not json").unwrap();
    let out = fx.run(&fx.cli("peer", "hi"), "me", &[], NOW);
    assert_eq!(out.status, Status::Failed, "{out:?}");
    assert!(
        out.detail.contains("cannot read the registry at")
            && out.detail.contains(fx.registry.to_str().unwrap()),
        "{:?}",
        out.detail
    );
}

/// The ledger must be writable before anything is sent, or a send would not be counted and the
/// bound would not hold. A ledger that cannot be written is reported, not ignored.
#[test]
fn a_hop_ledger_that_cannot_be_written_stops_the_send() {
    let fx = Fx::new(&[("peer", "peer")]);
    // A FILE where the ledger directory must go, so creating it cannot succeed.
    std::fs::write(fx.state.join("message-hops"), b"not a directory").unwrap();
    let out = fx.run(&fx.cli("peer", "hi"), "me", &[], NOW);
    assert_eq!(out.status, Status::Failed, "{out:?}");
    assert!(
        out.detail.contains("cannot record the hop"),
        "{:?}",
        out.detail
    );
}

/// The listing's whole job is saying which peers a message could reach, so each state it
/// distinguishes has to be visible in the line.
#[test]
fn the_listing_separates_reachable_from_attached() {
    let fx = Fx::new(&[("peer", "peer"), ("busy", "busy")]);
    let listing = MessageCli {
        reply: None,
        list: true,
        outbox: false,
        ack: None,
        to: None,
        message: None,
        registry: Some(fx.registry.clone()),
        json: false,
    };
    let reachable = fx.session_of("peer");
    let env = |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        "TMUX" => Some("/tmp/tmux-0/scratch,1,0".to_string()),
        _ => None,
    };

    // One pane alive and free.
    let free = FakePane::live(&reachable, COMPOSER);
    let (path, peers) = run_list(
        &listing,
        &MessageDeps {
            env: &env,
            clock: &At(NOW),
            driver: &|_| Some(Box::new(free.clone()) as Box<dyn tmux::Driver>),
            default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
        },
    )
    .expect("readable");
    let peer = peers.iter().find(|p| p.summary.id == "peer").unwrap();
    assert!(peer.summary.live && !peer.summary.attached, "{peer:?}");
    assert!(render_list_plain(&path, &peers).contains("reachable"));

    // The same pane with a human in it.
    let taken = FakePane::live_attached(&reachable, COMPOSER);
    let (path, peers) = run_list(
        &listing,
        &MessageDeps {
            env: &env,
            clock: &At(NOW),
            driver: &|_| Some(Box::new(taken.clone()) as Box<dyn tmux::Driver>),
            default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
        },
    )
    .expect("readable");
    let peer = peers.iter().find(|p| p.summary.id == "peer").unwrap();
    assert!(peer.summary.live && peer.summary.attached, "{peer:?}");
    assert!(
        render_list_plain(&path, &peers).contains("a human is attached"),
        "the line must say why it is not reachable"
    );
}

/// THE WHOLE COMMAND LINE, through `main`'s own dispatch — the arms that pick a renderer and an
/// exit code, which no `run_message` test reaches.
fn dispatch_message(
    line: &[&str],
    fx: &Fx,
    driver_live: Option<&FakePane>,
) -> (i32, String, String) {
    let state = fx.state.clone();
    let env = move |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        "PMTUI_STATE_DIR" => Some(state.to_string_lossy().into_owned()),
        "TMUX" => Some("/tmp/tmux-0/scratch,1,0".to_string()),
        _ => None,
    };
    let pane = driver_live.cloned();
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| pane.clone().map(|p| Box::new(p) as Box<dyn tmux::Driver>),
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let mut waiter = crate::spawn_cli::ThreadWaiter::new();
    let mut spawn = crate::spawn_cli::SpawnDeps {
        env: &|_| None,
        clock: &At(NOW),
        waiter: &mut waiter,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = crate::dispatch(
        crate::parse_action(&argv(line)),
        &mut |_| panic!("a message command must never open the dashboard"),
        &mut |_| panic!("a message command must never start a broker"),
        &mut spawn,
        &deps,
        &mut out,
        &mut err,
    )
    .unwrap();
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn the_command_line_renders_a_send_both_ways_and_exits_as_documented() {
    let fx = Fx::new(&[("peer", "peer")]);
    let reg = fx.registry.to_str().unwrap().to_string();
    let pane = FakePane::live(&fx.session_of("peer"), COMPOSER);

    let (code, out, err) = dispatch_message(
        &[
            "message",
            "--to",
            "peer",
            "--message",
            "hi",
            "--registry",
            &reg,
        ],
        &fx,
        Some(&pane),
    );
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.starts_with("delivered → peer"), "{out:?}");
    assert!(err.is_empty(), "{err:?}");

    // --json on the SAME command is a document, and the message text is never echoed back.
    let (code, out, _) = dispatch_message(
        &[
            "message",
            "--to",
            "peer",
            "--message",
            "hi",
            "--json",
            "--registry",
            &reg,
        ],
        &fx,
        Some(&pane),
    );
    let json: serde_json::Value = serde_json::from_str(&out).expect("one JSON document");
    assert_eq!((code, json["exit_code"].as_i64()), (0, Some(0)));
    assert_eq!(json["hop"], 2, "the second send of this window");
    assert!(!out.contains("\"hi\""), "the message is not echoed: {out}");
}

#[test]
fn the_command_line_renders_a_listing_both_ways_and_reports_an_unreadable_one() {
    let fx = Fx::new(&[("peer", "peer")]);
    let reg = fx.registry.to_str().unwrap().to_string();

    let (code, out, _) = dispatch_message(&["message", "--list", "--registry", &reg], &fx, None);
    assert_eq!(code, 0, "a listing is not an outcome: {out}");
    assert!(out.contains("peer"), "{out}");

    let (code, out, _) = dispatch_message(
        &["message", "--list", "--json", "--registry", &reg],
        &fx,
        None,
    );
    let json: serde_json::Value = serde_json::from_str(&out).expect("one JSON document");
    assert_eq!(
        (code, json["sessions"][0]["id"].as_str()),
        (0, Some("peer"))
    );

    // A registry that cannot be PARSED fails the listing and says so on stderr.
    std::fs::write(&fx.registry, b"{ not json").unwrap();
    let (code, out, err) = dispatch_message(&["message", "--list", "--registry", &reg], &fx, None);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("message --list:"), "{err:?}");
    assert!(err.contains("cannot read the registry at"), "{err:?}");

    // UNDER --json the same failure prints its DOCUMENT, on stdout, with the exit code inside it.
    // `docs/SPEC.md` tells an agent to read the document rather than the code; before this it
    // parsed an empty string. Same four keys a send's envelope carries, so one reader handles both.
    let (code, out, err) = dispatch_message(
        &["message", "--list", "--json", "--registry", &reg],
        &fx,
        None,
    );
    assert_eq!((code, err.as_str()), (1, ""));
    let json: serde_json::Value = serde_json::from_str(&out).expect("one JSON document");
    assert_eq!(json["status"], "failed");
    assert_eq!(json["exit_code"], 1);
    assert_eq!(json["ok"], false);
    assert!(
        json["detail"]
            .as_str()
            .is_some_and(|d| d.contains("cannot read the registry at")),
        "the document carries the reason: {out}"
    );
}

#[test]
fn asking_for_help_prints_the_message_help_and_exits_zero() {
    let fx = Fx::new(&[]);
    for line in [vec!["message", "--help"], vec!["message", "-h"]] {
        let (code, out, err) = dispatch_message(&line, &fx, None);
        assert_eq!(code, 0, "{line:?}");
        assert!(
            out.is_empty(),
            "help goes to stderr like the others: {out:?}"
        );
        assert!(err.starts_with("pmtui message —"), "{line:?}: {err:?}");
        assert!(err.contains("Exit codes:"), "{line:?}");
    }
}

/// WITHOUT `--registry` the dashboard's own path is used. Asserted through a fixture whose default
/// is a path that CANNOT exist, which is the point: a test that fell through to the real default
/// would read the developer's own registry and could message a live session.
#[test]
fn omitting_the_registry_falls_back_to_the_dashboards_path() {
    let fx = Fx::new(&[("peer", "peer")]);
    let no_registry = MessageCli {
        reply: None,
        list: false,
        outbox: false,
        ack: None,
        to: Some("peer".into()),
        message: Some("hi".into()),
        registry: None,
        json: false,
    };
    let out = fx.run(&no_registry, "me", &[], NOW);
    assert_eq!(out.status, Status::Failed, "{out:?}");
    assert!(
        out.detail.contains("/nonexistent/pmtui-test/registry.json"),
        "the fallback path must be the one it reports: {:?}",
        out.detail
    );

    // And the listing takes the same fallback.
    let listing = MessageCli {
        reply: None,
        list: true,
        outbox: false,
        ack: None,
        to: None,
        message: None,
        registry: None,
        json: false,
    };
    let env = |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        "TMUX" => Some("/tmp/tmux-0/scratch,1,0".to_string()),
        _ => None,
    };
    let (path, peers) = run_list(
        &listing,
        &MessageDeps {
            env: &env,
            clock: &At(NOW),
            driver: &|_| None,
            default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
        },
    )
    .expect("a missing registry reads as an empty one");
    assert_eq!(path, PathBuf::from("/nonexistent/pmtui-test/registry.json"));
    assert!(peers.is_empty());
}

/// TWO SESSIONS CAN SHARE A FOLDER AND A NAME; only the id addresses one.
///
/// `normalize_display_name` enforces no uniqueness, and two sessions legitimately live in one
/// project folder (the user's own registry has a pair). So the listing must show both rows, name
/// them without pretending the name is an address, and a send must reach the pane of the id it was
/// given — the pane name is keyed on `(id, root)`, so the sibling's pane is a different one.
#[test]
fn same_folder_same_name_sessions_are_still_addressed_by_id() {
    let fx = Fx::named(&[
        ("proj", "shared", Some("The Build")),
        ("proj-2", "shared", Some("The Build")),
        ("plain", "plain", None),
    ]);
    // Both rows point at ONE folder, as two sessions in one project do.
    let first = tmux::session_name("proj", &fx.dir.path().join("shared"));
    let second = tmux::session_name("proj-2", &fx.dir.path().join("shared"));
    assert_ne!(
        first, second,
        "a shared folder must not collapse two sessions onto one pane"
    );

    let listing = MessageCli {
        reply: None,
        list: true,
        outbox: false,
        ack: None,
        to: None,
        message: None,
        registry: Some(fx.registry.clone()),
        json: false,
    };
    let env = |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        "TMUX" => Some("/tmp/tmux-0/scratch,1,0".to_string()),
        _ => None,
    };
    let live = FakePane::live(&second, COMPOSER);
    let handle = live.clone();
    let (path, peers) = run_list(
        &listing,
        &MessageDeps {
            env: &env,
            clock: &At(NOW),
            driver: &|_| Some(Box::new(handle.clone()) as Box<dyn tmux::Driver>),
            default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
        },
    )
    .expect("readable");

    assert_eq!(peers.len(), 3, "both same-folder sessions are listed");
    assert_eq!(peers[0].summary.name.as_deref(), Some("The Build"));
    assert_eq!(peers[1].summary.name.as_deref(), Some("The Build"));
    assert_eq!(
        peers[2].summary.name, None,
        "an unnamed session shows no name"
    );
    // Only the one whose pane is up is reachable, which is the point of listing them apart.
    assert!(!peers[0].summary.live && peers[1].summary.live, "{peers:?}");

    let plain = render_list_plain(&path, &peers);
    assert!(
        plain.contains("proj (The Build)") && plain.contains("proj-2 (The Build)"),
        "each line leads with its own id: {plain}"
    );
    assert!(
        plain.lines().any(|l| l.starts_with("plain  ")),
        "an unnamed session is just its id: {plain}"
    );
    let json: serde_json::Value = serde_json::from_str(&render_list_json(&path, &peers)).unwrap();
    assert_eq!(json["sessions"][1]["id"], "proj-2");
    assert_eq!(json["sessions"][1]["name"], "The Build");
    assert!(
        json["sessions"][2].get("name").is_none(),
        "no name is absent, not null"
    );

    // AND THE SEND GOES BY ID: addressed to `proj-2`, it lands on `proj-2`'s pane only.
    let out = fx.run_with(
        &fx.cli("proj-2", "hi"),
        "me",
        &|_| Some(Box::new(live.clone()) as Box<dyn tmux::Driver>),
        NOW,
    );
    assert_eq!(out.status, Status::Delivered, "{out:?}");
    let sends = live.sends();
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].0, second, "the sibling's pane is never written");

    // A NAME IS NOT AN ADDRESS: sending to the shared display name reaches nobody.
    let out = fx.run_with(
        &fx.cli("The Build", "hi"),
        "me",
        &|_| Some(Box::new(live.clone()) as Box<dyn tmux::Driver>),
        NOW,
    );
    assert_eq!(out.status, Status::Failed, "{out:?}");
    assert!(
        out.detail.contains("no session with that id"),
        "{:?}",
        out.detail
    );
    assert_eq!(live.sends().len(), 1, "and still nothing new was written");
}

/// A NAME IS NOT AN ADDRESS, but it is what a human says: the user's `start-up` session is called
/// `gpubox`. So a name never delivers — it resolves to the id to use instead, and when the name is
/// ambiguous it refuses with every candidate rather than picking one.
#[test]
fn a_display_name_resolves_to_an_id_and_never_delivers_on_its_own() {
    let fx = Fx::named(&[
        ("start-up", "start-up", Some("gpubox")),
        ("proj", "shared", Some("The Build")),
        ("proj-2", "shared", Some("The Build")),
    ]);
    let live = FakePane::live(&fx.session_of("start-up"), COMPOSER);
    let handle = live.clone();
    let send = |to: &str| {
        fx.run_with(
            &fx.cli(to, "hi"),
            "me",
            &|_| Some(Box::new(handle.clone()) as Box<dyn tmux::Driver>),
            NOW,
        )
    };

    // ONE session has this name: say which id to use.
    let out = send("gpubox");
    assert_eq!(out.status, Status::Failed, "{out:?}");
    assert!(
        out.detail.contains("start-up is the one named gpubox"),
        "{:?}",
        out.detail
    );

    // SEVERAL share it: refuse with all of them, because guessing could reach the wrong agent.
    let out = send("The Build");
    assert_eq!(out.status, Status::Failed, "{out:?}");
    assert!(
        out.detail.contains("2 sessions are named The Build")
            && out.detail.contains("proj")
            && out.detail.contains("proj-2"),
        "{:?}",
        out.detail
    );

    // A word that is neither an id nor a name keeps the plain answer.
    assert!(
        send("nothing-at-all")
            .detail
            .contains("no session with that id — see --list")
    );

    // NOTHING was written on any of those paths.
    assert!(
        live.sends().is_empty(),
        "a name must not deliver: {:?}",
        live.sends()
    );

    // And the id still works.
    let out = send("start-up");
    assert_eq!(out.status, Status::Delivered, "{out:?}");
    assert_eq!(live.sends().len(), 1);
}

/// Mark `id` in this fixture's registry as a spawned JOB.
fn make_job(registry: &std::path::Path, id: &str) {
    use agent_manager::registry::{LaunchKind, LaunchRecord, LaunchState};
    let mut reg = Registry::load(registry).unwrap();
    let row = reg
        .projects
        .iter_mut()
        .find(|entry| entry.id == id)
        .expect("the fixture row");
    row.launch = Some(LaunchRecord {
        server: None,
        request_id: "req-1".into(),
        args_hash: "hash".into(),
        state: LaunchState::Started,
        outcome: None,
        kind: LaunchKind::Job,
        branch: None,
        base_commit: None,
        land_target: None,
        socket: None,
    });
    reg.save(registry).unwrap();
}

/// A JOB IS NOT A PEER: it is out of the address book, and addressing one fails in the family that
/// does not invite a retry.
///
/// Both halves were missing, and `docs/SPEC.md` already required the second ("the dashboard MUST
/// refuse resume, restart, Autopilot, message and fork on a job row"). What decided it instead was
/// the pane, by a glyph: the composer probe is `is_bare_prompt || is_codex_composer || claude_box`,
/// asked engine-blind, so a running job that echoes a bare `>`/`❯` or prints any `›`-led line that
/// is not a numbered option read as sendable — and `› Ready` is this repo's own stub fixture.
/// Measured on a real pane: a well-behaved `claude -p` leaves only its result, so the probe found
/// nothing and the send was refused as `Refused`, which is the RETRYABLE family — so an agent
/// polling a job spent its whole hop budget learning nothing.
#[test]
fn a_job_is_not_a_peer_so_it_is_unlisted_and_addressing_one_does_not_invite_a_retry() {
    let fx = Fx::new(&[("peer", "peer"), ("kid", "kid"), ("me", "mine")]);
    make_job(&fx.registry, "kid");

    let listing = MessageCli {
        reply: None,
        list: true,
        outbox: false,
        ack: None,
        to: None,
        message: None,
        registry: Some(fx.registry.clone()),
        json: false,
    };
    let env = |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        "TMUX" => Some("/tmp/tmux-0/scratch,1,0".to_string()),
        _ => None,
    };
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| Some(Box::new(FakePane::default()) as Box<dyn tmux::Driver>),
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let (_, peers) = run_list(&listing, &deps).expect("the registry is readable");
    let ids: Vec<&str> = peers.iter().map(|p| p.summary.id.as_str()).collect();
    assert_eq!(
        ids,
        ["peer", "me"],
        "a job must not appear in the address book"
    );

    // Addressing it by id fails, and NOT in the retryable family: a job reports and exits, so
    // asking again under the same arguments is a loop with no exit.
    let out = fx.run(&fx.cli("kid", "are you done?"), "me", &[], NOW);
    assert_eq!(out.status, Status::Failed, "{out:?}");
    assert_eq!(exit_code(&out), 1, "a job send must not read as retryable");
    assert!(
        out.detail.contains("job") && out.detail.contains("spawn --status"),
        "the refusal must name what it is and where to ask instead: {:?}",
        out.detail
    );

    // It cost no hop: the guard runs before the ledger, so a refused job send spends no budget.
    let hops = fx.state.join("message-hops").join("kid.json");
    assert!(!hops.exists(), "a refused job send must not spend a hop");
}

/// THE REGISTRY HAS THREE ANSWERS, IN ONE ORDER, and the middle one is new. A managed session can
/// now be TOLD its own fleet through `PMTUI_REGISTRY`, which is the one thing it could never infer:
/// a registry maps an id to a project root, and a tmux session name merely hashes that root. Before
/// this, the command fell through to the default path — measured, a child in a scratch dashboard
/// listed the developer's real sessions, because the default was the only answer it had.
///
/// `--registry` still wins, because a human naming a file outranks an environment.
#[test]
fn the_session_list_comes_from_this_session_unless_a_human_names_another() {
    let fx = Fx::new(&[("peer", "peer"), ("me", "mine")]);
    let other = fx.dir.path().join("another-dashboard.json");
    Registry {
        projects: vec![ProjectEntry {
            instance_id: None,
            id: "elsewhere".into(),
            display_name: None,
            root: fx.dir.path().join("elsewhere"),
            enabled: true,
            mode: Mode::AgentLoop,
            engine: Some(Engine::Claude),
            worker_model: None,
            initial_prompt: None,
            task_title: None,
            forked_from: None,
            spawned_by: None,
            launch: None,
            conversation_id: None,
            cadence_s: None,
        }],
    }
    .save(&other)
    .expect("a second dashboard's list");

    let listing = |cli: &MessageCli, env_registry: Option<&Path>| {
        let env_registry = env_registry.map(|path| path.to_string_lossy().into_owned());
        let state = fx.state.clone();
        let env = move |key: &str| match key {
            "PMTUI_SESSION" => Some("me".to_string()),
            "PMTUI_STATE_DIR" => Some(state.to_string_lossy().into_owned()),
            "TMUX" => Some("/tmp/tmux-0/scratch,1,0".to_string()),
            "PMTUI_REGISTRY" => env_registry.clone(),
            _ => None,
        };
        run_list(
            cli,
            &MessageDeps {
                env: &env,
                clock: &At(10),
                driver: &|_| Some(Box::new(FakePane::default()) as Box<dyn tmux::Driver>),
                // A DEAD END on purpose: reaching this in a test would read the developer's own
                // registry, which is exactly the bug this feature closes.
                default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
            },
        )
    };
    let bare = MessageCli {
        reply: None,
        list: true,
        outbox: false,
        ack: None,
        to: None,
        message: None,
        registry: None,
        json: false,
    };

    // The environment's list, with no flag.
    let (path, peers) = listing(&bare, Some(&fx.registry)).expect("the session's own fleet");
    assert_eq!(path, fx.registry);
    assert!(
        peers.iter().any(|peer| peer.summary.id == "peer"),
        "{peers:?}"
    );

    // Another dashboard's list is a different fleet, and reading it is the environment's doing.
    let (path, peers) = listing(&bare, Some(&other)).expect("the other fleet");
    assert_eq!(path, other);
    assert_eq!(
        peers
            .iter()
            .map(|peer| peer.summary.id.as_str())
            .collect::<Vec<_>>(),
        ["elsewhere"],
        "the environment decides which fleet, when no flag does"
    );

    // A HUMAN'S FLAG OUTRANKS THE ENVIRONMENT.
    let flagged = MessageCli {
        registry: Some(fx.registry.clone()),
        ..bare.clone()
    };
    let (path, _) = listing(&flagged, Some(&other)).expect("the flag wins");
    assert_eq!(path, fx.registry);

    // A RELATIVE PATH IS IGNORED rather than resolved against whatever directory the agent
    // happens to be in, so the default is used and the answer NAMES the file it read. (A missing
    // registry loads as an empty one, which is why this is an `Ok` with no peers.)
    let (path, peers) = listing(&bare, Some(Path::new("relative/registry.json")))
        .expect("a missing registry reads as empty");
    assert_eq!(path, PathBuf::from("/nonexistent/pmtui-test/registry.json"));
    assert!(peers.is_empty(), "{peers:?}");

    // And with no variable at all, the default is still the answer.
    let (path, _) = listing(&bare, None).expect("the default");
    assert_eq!(path, PathBuf::from("/nonexistent/pmtui-test/registry.json"));
}

// ---- `--reply`: answering a cross-host message -----------------------------------------

/// A reply token built through the constructor, not written as a literal — a `token: "<hex>"` line
/// trips the repo's secret scanner, correctly.
fn a_token(id: &str) -> String {
    agent_manager::message::ReplyToken::mint(id, "a".repeat(agent_manager::message::NONCE_HEX_LEN))
        .as_str()
}

fn reply_cli(token: &str, text: &str) -> MessageCli {
    MessageCli {
        reply: Some(token.to_string()),
        list: false,
        outbox: false,
        ack: None,
        to: None,
        message: Some(text.to_string()),
        registry: None,
        json: false,
    }
}

/// ANSWERING TOUCHES NO SESSION LIST AND NO PANE. The reply's recipient is on another machine, so
/// `--reply` writes to this host's outbox and must not read the registry or ask for a driver —
/// which is also what lets it work on a host whose registry is unreadable.
#[test]
fn reply_writes_the_outbox_without_a_registry_or_a_pane() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let token = a_token("pmtui");
    let asked = std::cell::RefCell::new(false);
    let env = |k: &str| match k {
        "PMTUI_SESSION" => Some("bot".to_string()),
        "PMTUI_STATE_DIR" => Some(state.display().to_string()),
        _ => None,
    };
    let out = run_message(
        &reply_cli(&token, "the suite is green"),
        &MessageDeps {
            env: &env,
            clock: &At(1_700_000_000),
            driver: &|_| {
                *asked.borrow_mut() = true;
                None
            },
            default_registry: &|| std::path::PathBuf::from("/nonexistent/registry.json"),
        },
    );
    assert_eq!(out.status, Status::Delivered, "{}", out.detail);
    assert!(!*asked.borrow(), "answering must not ask for a pane driver");

    let written = state.join("outbox").join(format!("{token}.json"));
    let got: agent_manager::message::OutboxReply =
        serde_json::from_str(&std::fs::read_to_string(&written).unwrap()).unwrap();
    assert_eq!(got.token, token);
    assert_eq!(got.from, "bot", "the ANSWERING session, for the envelope");
    assert_eq!(got.text, "the suite is green");
}

/// REFUSED AT WRITE TIME, so the agent is told now rather than finding out later that nothing
/// arrived. A token it made up is the important one: that entry would match no invitation.
#[test]
fn reply_refuses_a_made_up_token_and_an_oversized_body() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let env = |k: &str| match k {
        "PMTUI_SESSION" => Some("bot".to_string()),
        "PMTUI_STATE_DIR" => Some(state.display().to_string()),
        _ => None,
    };
    let deps = MessageDeps {
        env: &env,
        clock: &At(1_700_000_000),
        driver: &|_| None,
        default_registry: &|| std::path::PathBuf::from("/nonexistent/registry.json"),
    };

    let made_up = run_message(&reply_cli("i-made-this-up", "hello"), &deps);
    assert_eq!(made_up.status, Status::Failed);
    assert!(
        made_up.detail.contains("not a reply token"),
        "{}",
        made_up.detail
    );
    assert_eq!(exit_code(&made_up), 1, "a bad token never becomes good");

    let huge = "x".repeat(agent_manager::message::OUTBOX_TEXT_MAX + 1);
    let big = run_message(&reply_cli(&a_token("pmtui"), &huge), &deps);
    assert_eq!(big.status, Status::Failed);
    assert!(big.detail.contains("at most"), "{}", big.detail);

    // Neither wrote anything: a refusal must leave no entry for a collector to find.
    assert!(
        !state.join("outbox").exists()
            || std::fs::read_dir(state.join("outbox")).unwrap().count() == 0,
        "a refused reply must not leave an entry"
    );
}

/// THE OUTBOX IS BOUNDED, oldest out first — a peer that keeps answering must not fill somebody
/// else's disk. The cap is how many may WAIT, so after the write the count equals it exactly.
#[test]
fn the_outbox_keeps_only_its_cap_and_drops_the_oldest() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let outbox = state.join("outbox");
    std::fs::create_dir_all(&outbox).unwrap();
    let cap = agent_manager::message::OUTBOX_MAX_ENTRIES;
    // One more than the cap already waiting, with distinct ages so "oldest" is well defined.
    for i in 0..=cap {
        let f = outbox.join(format!("old-{i:03}.json"));
        // `File::set_modified` is std, so the ages are exact without adding a dev-dependency or
        // sleeping between writes (which would be slow and still flaky).
        let handle = std::fs::File::create(&f).unwrap();
        let t = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1000 + i as u64);
        handle.set_modified(t).unwrap();
    }
    let env = |k: &str| match k {
        "PMTUI_SESSION" => Some("bot".to_string()),
        "PMTUI_STATE_DIR" => Some(state.display().to_string()),
        _ => None,
    };
    let token = a_token("pmtui");
    let out = run_message(
        &reply_cli(&token, "the newest"),
        &MessageDeps {
            env: &env,
            clock: &At(1_700_000_000),
            driver: &|_| None,
            default_registry: &|| std::path::PathBuf::from("/nonexistent/registry.json"),
        },
    );
    assert_eq!(out.status, Status::Delivered, "{}", out.detail);

    let names: Vec<String> = std::fs::read_dir(&outbox)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(names.len(), cap, "exactly the cap may wait: {names:?}");
    assert!(
        names.contains(&format!("{token}.json")),
        "the new reply is kept: {names:?}"
    );
    assert!(
        !names.contains(&"old-000.json".to_string()),
        "the OLDEST was dropped: {names:?}"
    );
}

// ---- `--outbox` and `--ack`: the collector's two halves --------------------------------

fn outbox_cli(registry: &Path) -> MessageCli {
    MessageCli {
        list: false,
        outbox: true,
        reply: None,
        ack: None,
        to: None,
        message: None,
        registry: Some(registry.to_path_buf()),
        json: false,
    }
}

fn ack_cli(registry: &Path, token: &str) -> MessageCli {
    MessageCli {
        list: false,
        outbox: false,
        reply: None,
        ack: Some(token.to_string()),
        to: None,
        message: None,
        registry: Some(registry.to_path_buf()),
        json: false,
    }
}

/// THE ROUND TRIP, through the real writer: `--reply` writes, `--outbox` finds it, `--ack` drops it.
///
/// `--outbox` SCANS every session, and that is the point of the form rather than an optimisation:
/// the token names the SENDER's session while the file sits under whichever LOCAL session answered,
/// and a dashboard reaching in over ssh has a `PMTUI_STATE_DIR` for neither. So the listing has to
/// find a reply nobody told it about.
#[test]
fn a_written_reply_is_listed_then_dropped_by_its_ack() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let root = fx.dir.path().join("w/helper");
    let state = ProjectPaths::for_session(&root, "helper").state_dir();
    let token = a_token("pmtui");
    let env = |k: &str| match k {
        "PMTUI_SESSION" => Some("helper".to_string()),
        "PMTUI_STATE_DIR" => Some(state.display().to_string()),
        _ => None,
    };
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
    };
    assert_eq!(
        run_message(&reply_cli(&token, "the suite is green"), &deps).status,
        Status::Delivered
    );

    let (listed_from, replies) =
        run_outbox(&outbox_cli(&fx.registry), &deps).expect("outbox reads");
    assert_eq!(listed_from, fx.registry);
    assert_eq!(replies.len(), 1, "{replies:?}");
    assert_eq!(replies[0].token, token);
    assert_eq!(
        replies[0].from, "helper",
        "the ANSWERING session, so the sender can name who replied"
    );
    assert_eq!(replies[0].text, "the suite is green");

    // The ack drops it, and acking AGAIN is still done: the sender acks after the text is in its
    // pane, and a retried ack must not fail.
    let ack = ack_cli(&fx.registry, &token);
    assert!(run_ack(&ack, &deps).unwrap().contains("dropped"));
    let (_, after) = run_outbox(&outbox_cli(&fx.registry), &deps).unwrap();
    assert!(after.is_empty(), "the ack removed it: {after:?}");
    assert!(
        run_ack(&ack, &deps).unwrap().contains("nothing waiting"),
        "acking twice is acking once"
    );
}

/// AN ACK JOINS ITS ARGUMENT ONTO A PATH, so the token is validated FIRST. This is a trust
/// boundary, not tidiness: `ReplyToken::parse` admits no separator and demands a fixed-width hex
/// nonce, so no argument can name a file outside the outbox.
#[test]
fn ack_refuses_anything_that_is_not_a_reply_token() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let env = |_: &str| None;
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
    };
    // THE FIRST FOUR ARE THE ONES THAT MATTER, and the first draft of this test had NONE of them:
    // every input it tried was refused by the NONCE check, so it passed with the id entirely
    // unconstrained and taught me the guard was sound. Each of these carries a VALID 16-hex nonce,
    // so only the id check can refuse it — and an absolute id is the worst, because `Path::join`
    // discards the directory it is joined to rather than merely climbing out of it.
    let hex = "a".repeat(agent_manager::message::NONCE_HEX_LEN);
    let escapes = [
        format!("/tmp/escaped.{hex}"),
        format!("../../../../etc/passwd.{hex}"),
        format!("..\\..\\windows.{hex}"),
        format!("pmtui/../../secrets.{hex}"),
        format!("a\0b.{hex}"),
        format!("..{}{hex}", '.'),
        format!("{}.{hex}", "x".repeat(agent_manager::message::ID_MAX + 1)),
    ];
    for bad in escapes.iter().map(String::as_str).chain([
        "../../../../etc/passwd",
        "pmtui",
        "pmtui.notevenhex",
        "",
    ]) {
        let why = run_ack(&ack_cli(&fx.registry, bad), &deps)
            .expect_err(&format!("{bad:?} must be refused"));
        assert!(why.contains("not a reply token"), "{bad:?}: {why}");
    }
}

/// AND THE SAME ID IS REFUSED ON THE WRITE PATH, which is the half an attacker reaches first: the
/// token comes from whoever sent the message, and `write_atomic` does `create_dir_all`, so an
/// absolute or climbing id was an arbitrary directory create plus an arbitrary file write.
#[test]
fn reply_refuses_a_token_whose_id_is_not_one_path_component() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let hex = "a".repeat(agent_manager::message::NONCE_HEX_LEN);
    let env = |k: &str| match k {
        "PMTUI_SESSION" => Some("bot".to_string()),
        "PMTUI_STATE_DIR" => Some(state.display().to_string()),
        _ => None,
    };
    let escape = dir.path().join("pwned");
    for token in [
        format!("{}.{hex}", escape.display()),
        format!("../../pwned.{hex}"),
    ] {
        let out = run_message(
            &reply_cli(&token, "payload"),
            &MessageDeps {
                env: &env,
                clock: &At(NOW),
                driver: &|_| None,
                default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
            },
        );
        assert_eq!(out.status, Status::Failed, "{token:?}: {}", out.detail);
        assert!(
            out.detail.contains("not a reply token"),
            "{token:?}: {}",
            out.detail
        );
    }
    assert!(
        !escape.with_extension("json").exists()
            && !dir.path().join("pwned").with_extension("json").exists(),
        "nothing may be written outside the outbox"
    );
}

/// A FILE WHOSE NAME DISAGREES WITH ITS BODY IS STILL DROPPED. The ack used to rebuild the filename
/// from the token, so such a file — writable directly, no CLI needed — was listed under its inner
/// token and then undeletable: the sender acked, got exit 0, and had the reply typed into its pane
/// again on every poll for ever.
#[test]
fn ack_drops_a_reply_whose_filename_disagrees_with_its_token() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let state = ProjectPaths::for_session(fx.dir.path().join("w/helper"), "helper").state_dir();
    let token = a_token("pmtui");
    let dir = state.join("outbox");
    std::fs::create_dir_all(&dir).unwrap();
    let reply = agent_manager::message::OutboxReply {
        token: token.clone(),
        from: "helper".into(),
        text: "answered".into(),
        at: NOW,
    };
    // The NAME is unrelated to the token inside.
    std::fs::write(
        dir.join("something-else.json"),
        serde_json::to_string(&reply).unwrap(),
    )
    .unwrap();

    let env = |_: &str| None;
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
    };
    let (_, listed) = run_outbox(&outbox_cli(&fx.registry), &deps).unwrap();
    assert_eq!(listed.len(), 1, "it is collected under its inner token");

    assert!(
        run_ack(&ack_cli(&fx.registry, &token), &deps)
            .unwrap()
            .contains("dropped"),
        "and the ack must find it by that token, not by its name"
    );
    let (_, after) = run_outbox(&outbox_cli(&fx.registry), &deps).unwrap();
    assert!(after.is_empty(), "or it is redelivered for ever: {after:?}");
}

/// AN OVERSIZED PLANT IS SKIPPED, not read. `OUTBOX_TEXT_MAX` bounds what `--reply` WRITES, which
/// bounds nothing a collector READS — the directory is ordinary agent-writable state. `read_json`
/// is `read_to_string`, so the file would be held whole in memory and shipped over ssh.
#[test]
fn an_oversized_outbox_file_is_skipped_rather_than_read() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let state = ProjectPaths::for_session(fx.dir.path().join("w/helper"), "helper").state_dir();
    let dir = state.join("outbox");
    std::fs::create_dir_all(&dir).unwrap();
    let reply = agent_manager::message::OutboxReply {
        token: a_token("pmtui"),
        from: "helper".into(),
        text: "x".repeat(agent_manager::message::OUTBOX_FILE_MAX + 1),
        at: NOW,
    };
    std::fs::write(
        dir.join("huge.json"),
        serde_json::to_string(&reply).unwrap(),
    )
    .unwrap();

    let env = |_: &str| None;
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
    };
    let (_, listed) = run_outbox(&outbox_cli(&fx.registry), &deps).unwrap();
    assert!(
        listed.is_empty(),
        "over the file cap, so not read: {listed:?}"
    );
}

/// AN EMPTY OUTBOX IS AN ANSWER, not a failure — a listing is not an outcome, so it exits 0 and
/// names the registry it read. A session whose state directory was never created is simply skipped
/// rather than failing the scan for every other session.
#[test]
fn an_outbox_with_nothing_waiting_still_reads() {
    let fx = Fx::new(&[("helper", "w/helper"), ("other", "w/other")]);
    let env = |_: &str| None;
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
    };
    let (path, replies) = run_outbox(&outbox_cli(&fx.registry), &deps).expect("still reads");
    assert_eq!(path, fx.registry);
    assert!(replies.is_empty(), "{replies:?}");
    assert!(render_outbox_plain(&path, &replies).contains("no replies waiting"));
}

/// THE FORMS ARE EXCLUSIVE, and each refusal says which argument to drop rather than listing all
/// five forms at the caller.
#[test]
fn outbox_and_ack_take_no_other_argument() {
    for (line, want) in [
        (
            vec!["--outbox", "--to", "peer"],
            "--outbox takes no other argument",
        ),
        (
            vec!["--outbox", "--message", "hi"],
            "--outbox takes no other argument",
        ),
        (
            vec!["--ack", "tok", "--message", "hi"],
            "--ack drops a collected reply",
        ),
        (vec!["--list", "--outbox"], "--list takes no other argument"),
    ] {
        let err = parse(&argv(&line)).expect_err(&format!("{line:?} must be refused"));
        assert!(err.message.contains(want), "{line:?}: {}", err.message);
    }
}

/// THE DISPATCH ARMS, which the direct `run_outbox`/`run_ack` tests above never reach. Both forms
/// have four paths (ok/err x json/plain) and main.rs is measured by the same 95% per-file coverage
/// gate as everything else, so an untested arm is a CI failure rather than a style note. This also
/// pins the exit codes and the JSON keys an agent branches on, which no other test does.
#[test]
fn the_outbox_and_ack_command_lines_exit_as_documented() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let reg = fx.registry.to_str().unwrap().to_string();
    let state = ProjectPaths::for_session(fx.dir.path().join("w/helper"), "helper").state_dir();
    let token = a_token("pmtui");
    let dir = state.join("outbox");
    std::fs::create_dir_all(&dir).unwrap();
    let reply = agent_manager::message::OutboxReply {
        token: token.clone(),
        from: "helper".into(),
        text: "the suite is green".into(),
        at: NOW,
    };
    std::fs::write(
        dir.join(format!("{token}.json")),
        serde_json::to_string(&reply).unwrap(),
    )
    .unwrap();

    // A LISTING IS NOT AN OUTCOME: 0, and the token is on the line because an ack needs it.
    let (code, out, _) = dispatch_message(&["message", "--outbox", "--registry", &reg], &fx, None);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains(&token) && out.contains("the suite is green"),
        "{out}"
    );

    let (code, out, _) = dispatch_message(
        &["message", "--outbox", "--json", "--registry", &reg],
        &fx,
        None,
    );
    assert_eq!(code, 0);
    let doc: serde_json::Value = serde_json::from_str(&out).expect("one JSON document");
    assert_eq!(doc["replies"][0]["token"], serde_json::json!(token));
    assert_eq!(doc["replies"][0]["from"], serde_json::json!("helper"));

    // THE ACK IS AN OUTCOME, and its document carries the keys a send's does.
    let (code, out, _) = dispatch_message(
        &["message", "--ack", &token, "--json", "--registry", &reg],
        &fx,
        None,
    );
    assert_eq!(code, 0, "{out}");
    let doc: serde_json::Value = serde_json::from_str(&out).expect("one JSON document");
    assert_eq!(doc["ok"], serde_json::json!(true));
    assert_eq!(doc["exit_code"], serde_json::json!(0));
    assert!(
        doc["detail"]
            .as_str()
            .is_some_and(|d| d.contains("dropped")),
        "{doc}"
    );

    // Acking again is still 0 — plain this time, which is the other arm.
    let (code, out, _) =
        dispatch_message(&["message", "--ack", &token, "--registry", &reg], &fx, None);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("nothing waiting"), "{out}");
}

/// AND BOTH FAILURE ARMS. A JSON command must print its document on a NONZERO exit, so that an
/// agent reads the document rather than trusting the code alone (`docs/SPEC.md`); the plain arm
/// sends its reason to stderr instead.
#[test]
fn a_refused_ack_prints_its_document_on_both_arms() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let reg = fx.registry.to_str().unwrap().to_string();

    let (code, out, err) = dispatch_message(
        &["message", "--ack", "not-a-token", "--registry", &reg],
        &fx,
        None,
    );
    assert_eq!(code, 1, "out={out} err={err}");
    assert!(err.contains("not a reply token"), "{err}");
    assert!(out.is_empty(), "the reason belongs on stderr: {out}");

    let (code, out, _) = dispatch_message(
        &[
            "message",
            "--ack",
            "not-a-token",
            "--json",
            "--registry",
            &reg,
        ],
        &fx,
        None,
    );
    assert_eq!(code, 1);
    let doc: serde_json::Value = serde_json::from_str(&out).expect("a document on a nonzero exit");
    assert_eq!(doc["ok"], serde_json::json!(false));
    assert_eq!(doc["exit_code"], serde_json::json!(1));
}

// ---- the cross-host SEND leg -----------------------------------------------------------

/// A far listing, as that host's own `message --list --json` prints it.
const FAR_LISTING: &str = r#"{
  "registry": "/home/them/.config/pmd/registry.json",
  "sessions": [
    {"id":"helper","root":"/w/helper","engine":"claude","job":false,"enabled":true,
     "mode":"agent_loop","state":"fresh","needs_you":false,"next_action":"you drive it",
     "working_confirmed":false,"attached":false,"live":false,"self":false}
  ]
}"#;

/// An executable stub standing in for `ssh`, printing `stdout` and exiting `code`.
///
/// `RemoteHost::ssh_bin` is a serde field for exactly this: it makes every command line in
/// `src/remote/host.rs` reachable with no network and no second machine.
fn stub_ssh(path: &Path, stdout: &str, code: i32) {
    std::fs::write(
        path,
        format!("#!/bin/sh\ncat <<'STUBEOF'\n{stdout}\nSTUBEOF\nexit {code}\n"),
    )
    .unwrap();
    #[cfg(unix)]
    {
        crate::tests::make_executable(path);
    }
}

/// Write a `pmtui.json` beside `registry` naming one host, whose ssh is `stub`.
fn with_host(registry: &Path, label: &str, stub: &Path) {
    let settings = serde_json::json!({
        "hosts": [{
            "ssh": "far.invalid",
            "label": label,
            "socket": "pmd",
            "bin": "pmtui",
            "ssh_bin": stub.display().to_string(),
        }]
    });
    std::fs::write(
        registry.parent().unwrap().join("pmtui.json"),
        serde_json::to_string(&settings).unwrap(),
    )
    .unwrap();
}

fn cross_host_cli(registry: &Path, to: &str, text: &str) -> MessageCli {
    MessageCli {
        list: false,
        outbox: false,
        reply: None,
        ack: None,
        to: Some(to.to_string()),
        message: Some(text.to_string()),
        registry: Some(registry.to_path_buf()),
        json: false,
    }
}

/// A SEND TO `id@host` RECORDS THE INVITATION BEFORE IT SENDS, and the invitation is what makes a
/// reply real: without a matching one the collector drops whatever a far outbox offers. The record
/// goes first deliberately — a reply arriving before it existed would be dropped as uninvited,
/// while a record whose send then failed simply expires.
#[test]
fn a_cross_host_send_records_an_invitation_naming_the_peer_and_host() {
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("sender-state");
    let stub = fx.dir.path().join("ssh-stub");
    stub_ssh(&stub, FAR_LISTING, 0);
    with_host(&fx.registry, "devbox", &stub);

    let env = |k: &str| match k {
        "PMTUI_SESSION" => Some("me".to_string()),
        "PMTUI_STATE_DIR" => Some(state.display().to_string()),
        _ => None,
    };
    let out = run_message(
        &cross_host_cli(&fx.registry, "helper@devbox", "how is the suite?"),
        &MessageDeps {
            env: &env,
            clock: &At(NOW),
            driver: &|_| None,
            default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
        },
    );

    // The stub answers every argv with the listing, so the DELIVERY leg cannot succeed here; what
    // this pins is that the invitation was written, and written before that attempt.
    let dir = state.join("reply-invites");
    let invites: Vec<_> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("no invitations recorded ({e}); send said: {}", out.detail))
        .flatten()
        .collect();
    assert_eq!(invites.len(), 1, "exactly one invitation per send");
    let invite: agent_manager::message::ReplyInvite =
        serde_json::from_str(&std::fs::read_to_string(invites[0].path()).unwrap()).unwrap();
    // THE ssh TARGET, THOUGH THE AGENT TYPED THE LABEL (`helper@devbox`, host `far.invalid`).
    // A host resolves on either spelling, and the collector only knows this machine's config — so
    // recording what was typed left it comparing a label against an ssh target, dropping and
    // ACKING AWAY a genuine reply. An ssh target is also the unique one: labels can collide.
    assert_eq!(
        invite.host, "far.invalid",
        "the host a reply will be waiting on, as the collector names it"
    );
    assert_eq!(invite.peer, "helper", "who was messaged");
    assert_eq!(invite.from, "me", "the LOCAL pane a reply is typed into");
    assert_eq!(invite.at, NOW);

    // The token names the sender's session, so the collector can route a reply to the right pane.
    let name = invites[0].file_name().to_string_lossy().into_owned();
    let token = name.trim_end_matches(".json");
    let parsed = agent_manager::message::ReplyToken::parse(token)
        .unwrap_or_else(|| panic!("the minted token must parse: {token:?}"));
    assert_eq!(parsed.id, "me");
    assert_eq!(parsed.nonce.len(), agent_manager::message::NONCE_HEX_LEN);
}

/// A NAME THAT MEANS TWO MACHINES DELIVERS TO NEITHER. `display()` is not unique and nothing stops
/// two entries in `hosts` sharing a label, so a `find` delivered an agent's message to whichever
/// was configured first. The ssh TARGET is unique, so a reply addressed by one is unaffected.
/// Found by a repo-wide review, which found the same key guessed in five places.
#[test]
fn a_send_to_a_duplicated_host_label_refuses_and_says_which_name_collides() {
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("sender-state");
    let env = |k: &str| match k {
        "PMTUI_SESSION" => Some("me".to_string()),
        "PMTUI_STATE_DIR" => Some(state.display().to_string()),
        _ => None,
    };
    std::fs::write(
        crate::settings::settings_path(&fx.registry),
        r#"{"hosts":[{"ssh":"one.invalid","label":"devbox"},{"ssh":"two.invalid","label":"devbox"}]}"#,
    )
    .unwrap();

    let out = run_message(
        &cross_host_cli(&fx.registry, "alpha@devbox", "hi"),
        &MessageDeps {
            env: &env,
            clock: &At(NOW),
            driver: &|_| None,
            default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
        },
    );
    assert_eq!(out.status, Status::Failed, "{}", out.detail);
    assert!(
        out.detail.contains("answer to devbox") && out.detail.contains("distinct"),
        "the refusal names the colliding label and the fix: {}",
        out.detail
    );
}

/// AN UNCONFIGURED HOST IS REFUSED, and the refusal NAMES THE FILE to edit: `hosts` is hand-edited,
/// so "no such host" without a path is a dead end.
#[test]
fn a_send_to_an_unconfigured_host_names_the_file_to_edit() {
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("sender-state");
    let env = |k: &str| match k {
        "PMTUI_SESSION" => Some("me".to_string()),
        "PMTUI_STATE_DIR" => Some(state.display().to_string()),
        _ => None,
    };
    let out = run_message(
        &cross_host_cli(&fx.registry, "helper@nowhere", "hi"),
        &MessageDeps {
            env: &env,
            clock: &At(NOW),
            driver: &|_| None,
            default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
        },
    );
    assert_eq!(out.status, Status::Failed, "{}", out.detail);
    assert!(out.detail.contains("no host nowhere"), "{}", out.detail);
    assert!(
        out.detail.contains("pmtui.json"),
        "the refusal must name the file: {}",
        out.detail
    );
    assert!(
        !state.join("reply-invites").exists(),
        "and nothing is recorded for a host that does not exist"
    );
}

/// A HOST THAT CANNOT BE ASKED IS A FAILURE THAT NAMES IT, not a silent nothing. The far registry
/// is asked for rather than assumed, because a host on a non-default registry would otherwise have
/// the message applied to the wrong fleet.
#[test]
fn a_send_fails_when_the_far_host_cannot_be_listed() {
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("sender-state");
    let stub = fx.dir.path().join("ssh-stub");
    // Exit 255 is ssh's own "could not connect".
    stub_ssh(
        &stub,
        "ssh: connect to host far.invalid port 22: No route to host",
        255,
    );
    with_host(&fx.registry, "devbox", &stub);

    let env = |k: &str| match k {
        "PMTUI_SESSION" => Some("me".to_string()),
        "PMTUI_STATE_DIR" => Some(state.display().to_string()),
        _ => None,
    };
    let out = run_message(
        &cross_host_cli(&fx.registry, "helper@devbox", "hi"),
        &MessageDeps {
            env: &env,
            clock: &At(NOW),
            driver: &|_| None,
            default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
        },
    );
    assert_eq!(out.status, Status::Failed, "{}", out.detail);
    assert!(
        out.detail.contains("devbox"),
        "it names the host: {}",
        out.detail
    );
    assert!(
        !state.join("reply-invites").exists(),
        "an invitation for a send that never left is noise"
    );
}

/// A SESSION ID THAT IS NOT ONE PATH COMPONENT CANNOT BE PART OF A TOKEN. `PMTUI_SESSION` is the
/// token's id half and `mint` does not validate, so an agent setting it to `../../x` in its own
/// pane would have the invitation write escape `reply-invites/`. Not a privilege boundary — that
/// agent can already write where it likes — but the same shape as the `--ack` traversal.
#[test]
fn a_sender_id_that_escapes_its_directory_is_refused() {
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("sender-state");
    let stub = fx.dir.path().join("ssh-stub");
    stub_ssh(&stub, FAR_LISTING, 0);
    with_host(&fx.registry, "devbox", &stub);

    let escape = fx.dir.path().join("pwned");
    for id in ["../../pwned", &escape.display().to_string()] {
        let env = |k: &str| match k {
            "PMTUI_SESSION" => Some(id.to_string()),
            "PMTUI_STATE_DIR" => Some(state.display().to_string()),
            _ => None,
        };
        let out = run_message(
            &cross_host_cli(&fx.registry, "helper@devbox", "hi"),
            &MessageDeps {
                env: &env,
                clock: &At(NOW),
                driver: &|_| None,
                default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
            },
        );
        assert_eq!(out.status, Status::Failed, "{id:?}: {}", out.detail);
        assert!(
            out.detail.contains("cannot be part of a reply token"),
            "{id:?}: {}",
            out.detail
        );
    }
    assert!(
        !escape.with_extension("json").exists(),
        "nothing may be written outside the invitation directory"
    );
}

/// `--outbox`'s FAILURE ARMS, which no other test reaches. A JSON command must print its document
/// on a nonzero exit so an agent reads the document rather than trusting the code alone
/// (`docs/SPEC.md`); the plain arm puts its reason on stderr instead.
#[test]
fn a_failed_outbox_listing_still_prints_its_document() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    // A DIRECTORY where a registry should be: unreadable in a way `Registry::load` reports, unlike
    // a missing file, which it deliberately reads as an empty registry.
    let bad = fx.dir.path().join("not-a-file");
    std::fs::create_dir_all(&bad).unwrap();
    let bad = bad.to_str().unwrap().to_string();

    let (code, out, err) =
        dispatch_message(&["message", "--outbox", "--registry", &bad], &fx, None);
    assert_eq!(code, 1, "out={out} err={err}");
    assert!(err.contains("message --outbox"), "{err}");
    assert!(out.is_empty(), "the reason belongs on stderr: {out}");

    let (code, out, _) = dispatch_message(
        &["message", "--outbox", "--json", "--registry", &bad],
        &fx,
        None,
    );
    assert_eq!(code, 1);
    let doc: serde_json::Value = serde_json::from_str(&out).expect("a document on a nonzero exit");
    assert_eq!(doc["ok"], serde_json::json!(false));
    assert_eq!(doc["exit_code"], serde_json::json!(1));
}

/// A stub `ssh` that answers the LISTING and the DELIVERY differently.
///
/// `send_across_hosts` makes two round trips — `message --list --json` to learn the far registry,
/// then `session --message` to deliver — and a stub that answered both the same way left every arm
/// after the listing unreachable. It branches on the remote command line, which arrives as ssh's
/// last argument.
fn stub_ssh_two_legs(path: &Path, delivery_stdout: &str, delivery_code: i32) {
    std::fs::write(
        path,
        format!(
            "#!/bin/sh\nfor a in \"$@\"; do last=\"$a\"; done\n\
             case \"$last\" in\n\
             *--list*) cat <<'LISTEOF'\n{FAR_LISTING}\nLISTEOF\n  exit 0 ;;\n\
             *) cat <<'DELEOF'\n{delivery_stdout}\nDELEOF\n  exit {delivery_code} ;;\n\
             esac\n"
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        crate::tests::make_executable(path);
    }
}

fn cross_host_send(fx: &Fx, state: &Path, stub: &Path) -> MessageOutput {
    let env = {
        let state = state.display().to_string();
        move |k: &str| match k {
            "PMTUI_SESSION" => Some("me".to_string()),
            "PMTUI_STATE_DIR" => Some(state.clone()),
            _ => None,
        }
    };
    with_host(&fx.registry, "devbox", stub);
    run_message(
        &cross_host_cli(&fx.registry, "helper@devbox", "how is the suite?"),
        &MessageDeps {
            env: &env,
            clock: &At(NOW),
            driver: &|_| None,
            default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
        },
    )
}

/// THE DELIVERY LEG'S THREE FAMILIES, decided by the far host's EXIT CODE rather than by ssh having
/// returned: the far `pmtui session` uses the same families as this surface, so 3 there is 3 here.
#[test]
fn a_cross_host_send_takes_its_family_from_the_far_exit_code() {
    // 0 — delivered. The far side's own detail is preferred over a generic line.
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("s0");
    let stub = fx.dir.path().join("ssh0");
    stub_ssh_two_legs(
        &stub,
        r#"{"command":"session","detail":"typed into helper"}"#,
        0,
    );
    let out = cross_host_send(&fx, &state, &stub);
    assert_eq!(out.status, Status::Delivered, "{}", out.detail);
    assert_eq!(out.detail, "typed into helper");
    assert_eq!(out.hop, 1, "the first hop to this peer");

    // 3 — the far pane cannot take it right now. Ask again under the same arguments.
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("s3");
    let stub = fx.dir.path().join("ssh3");
    stub_ssh_two_legs(
        &stub,
        r#"{"command":"session","detail":"a human is attached"}"#,
        3,
    );
    let out = cross_host_send(&fx, &state, &stub);
    assert_eq!(out.status, Status::Refused, "{}", out.detail);
    assert_eq!(out.detail, "a human is attached");

    // A nonzero exit with NO readable document is the version-skew case, and it says so rather
    // than inventing a reason.
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("s2");
    let stub = fx.dir.path().join("ssh2");
    stub_ssh_two_legs(&stub, "unknown argument \"session\"", 2);
    let out = cross_host_send(&fx, &state, &stub);
    assert_eq!(out.status, Status::Failed, "{}", out.detail);
    assert!(
        out.detail.contains("needs a pmtui update") || out.detail.contains("could not be reached"),
        "{}",
        out.detail
    );
}

/// THE HOP BOUND APPLIES ACROSS HOSTS TOO, and it is spent in the SENDER's own state so no agent
/// can reset it by omitting a flag. Six sends to one peer, then refusal.
#[test]
fn a_cross_host_send_spends_the_same_hop_budget() {
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("hops");
    let stub = fx.dir.path().join("ssh-ok");
    stub_ssh_two_legs(&stub, r#"{"command":"session","detail":"ok"}"#, 0);

    for n in 1..=HOP_MAX {
        let out = cross_host_send(&fx, &state, &stub);
        assert_eq!(out.status, Status::Delivered, "hop {n}: {}", out.detail);
        assert_eq!(out.hop, n);
    }
    let out = cross_host_send(&fx, &state, &stub);
    assert_eq!(out.status, Status::Failed, "{}", out.detail);
    assert!(
        out.detail.contains("already in the last"),
        "the bound names its window: {}",
        out.detail
    );
}

/// THE WRITE-FAILURE ARMS, which no other test reaches and which matter because they run AFTER the
/// hop has been counted: a send that cannot record its own bookkeeping must say so rather than
/// deliver prose it will not remember sending.
///
/// A READ-ONLY PARENT is how a write is made to fail here, not a missing one: `write_atomic` does
/// `create_dir_all`, so an absent directory succeeds.
#[cfg(unix)]
#[test]
fn a_cross_host_send_reports_bookkeeping_it_could_not_write() {
    use std::os::unix::fs::PermissionsExt;
    let fx = Fx::new(&[("me", "w/me")]);
    let stub = fx.dir.path().join("ssh-ok");
    stub_ssh_two_legs(&stub, r#"{"command":"session","detail":"ok"}"#, 0);

    // The HOP ledger first: its parent is the state dir itself.
    let locked = fx.dir.path().join("locked-state");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();
    let out = cross_host_send(&fx, &locked, &stub);
    // Restore before asserting, so a panic cannot leave an unreadable temp dir behind.
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(out.status, Status::Failed, "{}", out.detail);
    assert!(
        out.detail.contains("cannot record the hop"),
        "{}",
        out.detail
    );

    // Then the INVITATION: let the hop through, and refuse only `reply-invites/`.
    let state = fx.dir.path().join("invite-locked");
    let invites = state.join("reply-invites");
    std::fs::create_dir_all(&invites).unwrap();
    std::fs::set_permissions(&invites, std::fs::Permissions::from_mode(0o500)).unwrap();
    let out = cross_host_send(&fx, &state, &stub);
    std::fs::set_permissions(&invites, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(out.status, Status::Failed, "{}", out.detail);
    assert!(
        out.detail.contains("cannot record the reply invitation"),
        "{}",
        out.detail
    );
}

/// AN SSH THAT CANNOT EVEN BE RUN names the host, rather than reporting the far side's silence as
/// a refusal. This is the arm where `Command::new` itself fails.
#[test]
fn a_cross_host_send_reports_an_ssh_it_could_not_run() {
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("noexec");
    // The LISTING must succeed so the send reaches the delivery leg, then the binary disappears.
    let stub = fx.dir.path().join("ssh-vanishing");
    std::fs::write(
        &stub,
        format!(
            "#!/bin/sh\nfor a in \"$@\"; do last=\"$a\"; done\n\
             case \"$last\" in\n*--list*) cat <<'L'\n{FAR_LISTING}\nL\n exit 0 ;;\n\
             *) rm -f \"$0\"; exit 0 ;;\nesac\n"
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        crate::tests::make_executable(&stub);
    }
    // First send deletes the stub on its delivery leg; the SECOND cannot run it at all.
    let _ = cross_host_send(&fx, &state, &stub);
    let out = cross_host_send(&fx, &state, &stub);
    assert_eq!(out.status, Status::Failed, "{}", out.detail);
    assert!(
        out.detail.contains("devbox"),
        "the refusal names the host: {}",
        out.detail
    );
}

/// A FAR HOST THAT ANSWERS SOMETHING ELSE is refused, and that is why `parse_document` demands
/// BOTH keys: with either defaulted, any json object would parse as "that host has zero sessions".
/// There is deliberately NO arm for a listing that parses but names no registry — the parser makes
/// that unreachable, and an unreachable arm is a region no test can cover.
#[test]
fn a_far_host_answering_some_other_document_is_refused() {
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("noreg");
    let stub = fx.dir.path().join("ssh-noreg");
    stub_ssh(&stub, r#"{"sessions":[]}"#, 0);
    let out = cross_host_send(&fx, &state, &stub);
    assert_eq!(out.status, Status::Failed, "{}", out.detail);
    assert!(
        out.detail.contains("devbox"),
        "it names the host: {}",
        out.detail
    );
    assert!(
        !state.join("reply-invites").exists(),
        "nothing is recorded for a send that never left"
    );
}

/// THE CROSS-HOST SEND RESOLVES ITS REGISTRY THE SAME THREE WAYS the rest of this surface does:
/// `--registry`, then an ABSOLUTE `PMTUI_REGISTRY`, then the default. A relative value in the
/// environment is IGNORED rather than resolved against an unknown working directory — otherwise a
/// session resolves peers in the wrong fleet depending on who launched it last.
#[test]
fn a_cross_host_send_resolves_its_registry_by_the_documented_precedence() {
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("prec");
    let stub = fx.dir.path().join("ssh-ok");
    stub_ssh_two_legs(&stub, r#"{"command":"session","detail":"ok"}"#, 0);
    with_host(&fx.registry, "devbox", &stub);

    // From the ENVIRONMENT, with no `--registry` at all: the host list is found beside it, so a
    // send that resolves the wrong registry cannot find the host and says so.
    let reg = fx.registry.display().to_string();
    let st = state.display().to_string();
    let env = move |k: &str| match k {
        "PMTUI_SESSION" => Some("me".to_string()),
        "PMTUI_STATE_DIR" => Some(st.clone()),
        "PMTUI_REGISTRY" => Some(reg.clone()),
        _ => None,
    };
    let no_flag = MessageCli {
        registry: None,
        ..cross_host_cli(&fx.registry, "helper@devbox", "hi")
    };
    let out = run_message(
        &no_flag,
        &MessageDeps {
            env: &env,
            clock: &At(NOW),
            driver: &|_| None,
            default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
        },
    );
    assert_eq!(out.status, Status::Delivered, "{}", out.detail);

    // A RELATIVE value is ignored, so this falls through to the default, which names no host.
    let st = state.display().to_string();
    let relative = move |k: &str| match k {
        "PMTUI_SESSION" => Some("me".to_string()),
        "PMTUI_STATE_DIR" => Some(st.clone()),
        "PMTUI_REGISTRY" => Some("relative/registry.json".to_string()),
        _ => None,
    };
    let out = run_message(
        &no_flag,
        &MessageDeps {
            env: &relative,
            clock: &At(NOW),
            driver: &|_| None,
            default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
        },
    );
    assert_eq!(out.status, Status::Failed, "{}", out.detail);
    assert!(out.detail.contains("no host devbox"), "{}", out.detail);
}

/// A FAR REFUSAL WITH NO READABLE DOCUMENT still reads as ask-again, with a line of our own. An
/// older far build can exit 3 without printing the document this one expects.
#[test]
fn a_bare_far_refusal_gets_a_detail_of_our_own() {
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("bare3");
    let stub = fx.dir.path().join("ssh-bare3");
    stub_ssh_two_legs(&stub, "", 3);
    let out = cross_host_send(&fx, &state, &stub);
    assert_eq!(out.status, Status::Refused, "{}", out.detail);
    assert!(
        out.detail.contains("cannot take it right now"),
        "{}",
        out.detail
    );
}

/// `--reply` NEEDS SOMETHING TO SAY, like `--to` does.
#[test]
fn reply_without_a_message_is_a_usage_error() {
    let err = parse(&argv(&["--reply", "pmtui.aaaaaaaaaaaaaaaa"]))
        .expect_err("a reply with no text is a usage error");
    assert!(
        err.message.contains("--message is required"),
        "{}",
        err.message
    );
}

/// `--reply` AND `--to` TOGETHER name two different recipients, so it is a usage error rather than
/// a precedence rule nobody would remember — and a well-formed `--reply` parses to the reply form.
#[test]
fn reply_parses_on_its_own_and_refuses_a_to() {
    let tok = a_token("pmtui");
    let parsed = parse(&argv(&["--reply", &tok, "--message", "answered"]))
        .unwrap()
        .unwrap();
    assert_eq!(parsed.reply.as_deref(), Some(tok.as_str()));
    assert_eq!(parsed.message.as_deref(), Some("answered"));
    assert!(parsed.to.is_none() && !parsed.list && !parsed.outbox && parsed.ack.is_none());

    let err = parse(&argv(&["--reply", &tok, "--to", "peer", "--message", "x"]))
        .expect_err("two recipients is a usage error");
    assert!(err.message.contains("Give one"), "{}", err.message);
}

/// EVERY COPY OF A TOKEN GOES, and a non-matching entry beside it is left alone. Two sessions can
/// hold one token; dropping only the first left the other to be redelivered for ever.
#[test]
fn an_ack_drops_every_copy_and_leaves_other_tokens_alone() {
    let fx = Fx::new(&[("one", "w/one"), ("two", "w/two")]);
    let mine = a_token("pmtui");
    let other = agent_manager::message::ReplyToken::mint(
        "pmtui",
        "b".repeat(agent_manager::message::NONCE_HEX_LEN),
    )
    .as_str();
    for (id, root) in [("one", "w/one"), ("two", "w/two")] {
        let dir = ProjectPaths::for_session(fx.dir.path().join(root), id)
            .state_dir()
            .join("outbox");
        std::fs::create_dir_all(&dir).unwrap();
        for t in [&mine, &other] {
            std::fs::write(
                dir.join(format!("{t}.json")),
                serde_json::to_string(&agent_manager::message::OutboxReply {
                    token: t.clone(),
                    from: id.into(),
                    text: "answered".into(),
                    at: NOW,
                })
                .unwrap(),
            )
            .unwrap();
        }
    }
    let env = |_: &str| None;
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
    };
    let said = run_ack(&ack_cli(&fx.registry, &mine), &deps).unwrap();
    assert!(said.contains("dropped 2 copies"), "{said}");

    // The other token is untouched, and acking a token nobody holds is still done.
    let (_, left) = run_outbox(&outbox_cli(&fx.registry), &deps).unwrap();
    assert_eq!(
        left.len(),
        2,
        "both copies of the OTHER token remain: {left:?}"
    );
    assert!(left.iter().all(|r| r.token == other));
}

/// A NONZERO EXIT THAT DOES CARRY A DOCUMENT uses the far side's own words, rather than the
/// version-skew line reserved for a nonzero exit that says nothing readable.
#[test]
fn a_far_failure_with_a_document_reports_the_far_words() {
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("far1");
    let stub = fx.dir.path().join("ssh-far1");
    stub_ssh_two_legs(
        &stub,
        r#"{"command":"session","detail":"no such session helper"}"#,
        1,
    );
    let out = cross_host_send(&fx, &state, &stub);
    assert_eq!(out.status, Status::Failed, "{}", out.detail);
    assert_eq!(out.detail, "no such session helper");
}

/// AGENT-AUTHORED TEXT IS STRIPPED OF CONTROL BYTES before it reaches a terminal. This text was
/// written by another machine's agent into a file this host does not own, and `--outbox` prints it
/// straight to stdout — so ESC, and the OSC and CSI sequences it opens, would be EXECUTED.
#[test]
fn the_plain_outbox_listing_strips_control_bytes() {
    let fx = Fx::new(&[("helper", "w/helper")]);
    let dir = ProjectPaths::for_session(fx.dir.path().join("w/helper"), "helper")
        .state_dir()
        .join("outbox");
    std::fs::create_dir_all(&dir).unwrap();
    let tok = a_token("pmtui");
    std::fs::write(
        dir.join(format!("{tok}.json")),
        serde_json::to_string(&agent_manager::message::OutboxReply {
            token: tok.clone(),
            from: "he\u{1b}]0;pwned\u{7}lper".into(),
            text: "line one\nline two\u{1b}[2Jcleared".into(),
            at: NOW,
        })
        .unwrap(),
    )
    .unwrap();

    let env = |_: &str| None;
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
    };
    let (path, replies) = run_outbox(&outbox_cli(&fx.registry), &deps).unwrap();
    let rendered = render_outbox_plain(&path, &replies);
    assert!(
        !rendered.contains('\u{1b}') && !rendered.contains('\u{7}'),
        "no escape or bell may reach the terminal: {rendered:?}"
    );
    assert_eq!(
        rendered.lines().count(),
        1,
        "and the body's newline cannot forge a second entry: {rendered:?}"
    );
}

/// A HOST IS FOUND BY LABEL **OR** BY SSH TARGET, and the second is not a convenience: an envelope
/// carries the ssh target, because the sender cannot know what the recipient's own `pmtui.json`
/// calls a machine — so a reply has to be able to address it that way.
#[test]
fn a_host_is_addressable_by_its_ssh_target_as_well_as_its_label() {
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("byssh");
    let stub = fx.dir.path().join("ssh-ok");
    stub_ssh_two_legs(&stub, r#"{"command":"session","detail":"ok"}"#, 0);
    with_host(&fx.registry, "devbox", &stub);

    let st = state.display().to_string();
    let env = move |k: &str| match k {
        "PMTUI_SESSION" => Some("me".to_string()),
        "PMTUI_STATE_DIR" => Some(st.clone()),
        _ => None,
    };
    // `far.invalid` is the ssh target; the label is `devbox`.
    let out = run_message(
        &cross_host_cli(&fx.registry, "helper@far.invalid", "hi"),
        &MessageDeps {
            env: &env,
            clock: &At(NOW),
            driver: &|_| None,
            default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
        },
    );
    assert_eq!(out.status, Status::Delivered, "{}", out.detail);
    // And the invitation records the label as the human knows it, so a collected reply names the
    // machine the way the dashboard does.
    let dir = state.join("reply-invites");
    let one = std::fs::read_dir(&dir).unwrap().flatten().next().unwrap();
    let invite: agent_manager::message::ReplyInvite =
        serde_json::from_str(&std::fs::read_to_string(one.path()).unwrap()).unwrap();
    assert_eq!(
        invite.host, "far.invalid",
        "the address as the sender used it"
    );
}

/// A REPLY THAT CANNOT BE WRITTEN SAYS SO, rather than reporting delivered and leaving the far
/// agent to discover later that nothing arrived.
#[cfg(unix)]
#[test]
fn a_reply_that_cannot_be_written_is_reported() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let outbox = state.join("outbox");
    std::fs::create_dir_all(&outbox).unwrap();
    std::fs::set_permissions(&outbox, std::fs::Permissions::from_mode(0o500)).unwrap();

    let st = state.display().to_string();
    let env = move |k: &str| match k {
        "PMTUI_SESSION" => Some("helper".to_string()),
        "PMTUI_STATE_DIR" => Some(st.clone()),
        _ => None,
    };
    let out = run_message(
        &reply_cli(&a_token("pmtui"), "answered"),
        &MessageDeps {
            env: &env,
            clock: &At(NOW),
            driver: &|_| None,
            default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
        },
    );
    std::fs::set_permissions(&outbox, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(out.status, Status::Failed, "{}", out.detail);
    assert!(
        out.detail.contains("cannot write the reply"),
        "{}",
        out.detail
    );
}

// ---------------------------------------------------------------------------
// `working` from the pane the listing can see. A remote dashboard has no pane of its own, so if
// the listing cannot answer this, nothing can: a far row never goes green while its agent runs.
// ---------------------------------------------------------------------------

/// A PANE THAT IS WORKING IS REPORTED AS WORKING. A Standard row has no turn-end signal FILE at
/// all — pmd never drove it — so the file read leaves `working` null for ever, and a dashboard on
/// another host has no pane to look at. Measured over real ssh before this: a session visibly
/// mid-turn crossed the wire as `working: null` and its row could not go green.
#[test]
fn a_listing_reports_a_busy_pane_as_working() {
    let fx = Fx::new(&[("me", "w/me")]);
    let session = agent_manager::tmux::session_name("me", &fx.dir.path().join("w/me"));
    // No prompt row anywhere, which is what a mid-turn pane looks like.
    let pane = FakePane::live(&session, "thinking hard\nno prompt here\n");
    let listing = MessageCli {
        list: true,
        outbox: false,
        ack: None,
        to: None,
        message: None,
        reply: None,
        registry: Some(fx.registry.clone()),
        json: false,
    };
    // NO `$TMUX`, which is what every poll over ssh looks like: the fallback to the default socket
    // is the whole reason this can answer at all.
    let env = |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        _ => None,
    };
    let driver = |_: &str| Some(Box::new(pane.clone()) as Box<dyn tmux::Driver>);
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &driver,
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let (_, peers) = run_list(&listing, &deps).expect("the registry is readable");
    let me = peers.iter().find(|p| p.summary.id == "me").unwrap();
    assert_eq!(
        me.summary.working,
        Some(true),
        "a busy pane is working, however the row got there"
    );
    assert!(
        !me.summary.working_confirmed,
        "but NOT confirmed: one capture has no cross-tick stability gate behind it"
    );
}

/// AN IDLE-LOOKING PANE STAYS NOT KNOWN, and that asymmetry is the rule. The dashboard needs TWO
/// byte-stable captures before it trusts idle, because claude leaves its bare prompt visible
/// through a silent tool call. Reading one quiet frame as `false` here would be the mirror of the
/// bug that stamped a green glyph on a pane dead for an hour.
#[test]
fn a_listing_leaves_an_idle_looking_pane_not_known() {
    let fx = Fx::new(&[("me", "w/me")]);
    let session = agent_manager::tmux::session_name("me", &fx.dir.path().join("w/me"));
    let pane = FakePane::live(
        &session,
        "did some work\n\u{2500}\u{2500}\u{2500}\u{2500}\n\u{276f} \n\u{2500}\u{2500}\u{2500}\u{2500}\n",
    );
    let listing = MessageCli {
        list: true,
        outbox: false,
        ack: None,
        to: None,
        message: None,
        reply: None,
        registry: Some(fx.registry.clone()),
        json: false,
    };
    let env = |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        _ => None,
    };
    let driver = |_: &str| Some(Box::new(pane.clone()) as Box<dyn tmux::Driver>);
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &driver,
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let (_, peers) = run_list(&listing, &deps).expect("the registry is readable");
    let me = peers.iter().find(|p| p.summary.id == "me").unwrap();
    assert_eq!(
        me.summary.working, None,
        "null means NOT KNOWN; a caller that reads it as idle is wrong, and so would we be"
    );
    assert!(
        me.summary.live,
        "it is alive, which is a different question"
    );
}

/// A LISTING WITH NO DRIVER AT ALL still lists. The ids are what the caller needs, and a listing
/// is not an outcome — so a machine with no tmux reports `live: false` rather than failing.
///
/// IT PINS NOTHING ABOUT THE PANE READ, and is not claimed to: with no driver both the socket
/// fallback and the classification are unreachable, so it passes with either reverted. It is here
/// for the `driver.is_none()` arm WITH a row present — the older no-driver test uses an empty
/// registry, so its per-row closure never runs.
#[test]
fn a_listing_without_a_driver_still_answers() {
    let fx = Fx::new(&[("me", "w/me")]);
    let listing = MessageCli {
        list: true,
        outbox: false,
        ack: None,
        to: None,
        message: None,
        reply: None,
        registry: Some(fx.registry.clone()),
        json: false,
    };
    let env = |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        _ => None,
    };
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| None,
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let (_, peers) = run_list(&listing, &deps).expect("the registry is readable");
    let me = peers.iter().find(|p| p.summary.id == "me").unwrap();
    assert!(!me.summary.live);
    assert_eq!(me.summary.working, None);
}

/// A CORPSE IS NOT WORKING, and this is the one state a capture cannot tell on its own: under
/// `remain-on-exit` the pane still LISTS and still shows the last frame of an exited process, so
/// a capture of it reads Busy. Without the `pane_dead` conjunct the far side reported a dead agent
/// as working FOR EVER — nothing ages `working` out — and the row drew the loud glyph on a process
/// that had exited. That is the precise defect `display::status_category` carries a warning about.
#[test]
fn a_listing_never_reports_a_corpse_as_working() {
    let fx = Fx::new(&[("me", "w/me")]);
    let session = agent_manager::tmux::session_name("me", &fx.dir.path().join("w/me"));
    // A busy-LOOKING last frame: no prompt row, which is what a crash tail looks like.
    let pane = FakePane::corpse(&session, "thinking hard\nno prompt here\n");
    let listing = MessageCli {
        list: true,
        outbox: false,
        ack: None,
        reply: None,
        to: None,
        message: None,
        registry: Some(fx.registry.clone()),
        json: false,
    };
    let env = |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        _ => None,
    };
    let driver = |_: &str| Some(Box::new(pane.clone()) as Box<dyn tmux::Driver>);
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &driver,
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let (_, peers) = run_list(&listing, &deps).expect("the registry is readable");
    let me = peers.iter().find(|p| p.summary.id == "me").unwrap();
    assert!(
        !me.summary.live,
        "a pane whose process exited is not live, however much `has-session` says otherwise"
    );
    assert_eq!(
        me.summary.working,
        Some(false),
        "and it is positively NOT working, which one read does settle"
    );
}

/// A FROZEN MARKER DOES NOT OUTRANK A WORKING AGENT, the same correction the dashboard applies to
/// its own undriven rows. Without it the reported bug SURVIVES in another shape: a far Standard
/// session genuinely mid-turn, but still holding a stale `needs-you.json`, crosses as `needs you`
/// — `status_category` tests `needs_attention()` BEFORE the Standard arm — so it never goes green
/// and is counted on its header as needing a human it does not need.
#[test]
fn a_listing_does_not_let_a_frozen_marker_outrank_a_working_pane() {
    let fx = Fx::new(&[("me", "w/me")]);
    let root = fx.dir.path().join("w/me");
    let session = agent_manager::tmux::session_name("me", &root);
    let paths = agent_manager::state::ProjectPaths::for_session(&root, "me");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    // STANDARD, written to `config.json`: a frozen marker only lifts a row to `needs you` on a
    // row pmd never drives, which is exactly the row nothing will ever advance.
    agent_manager::state::write_text_atomic(&paths.config(), r#"{"autonomy":"standard"}"#).unwrap();
    // A blocked marker nobody has cleared, on a row pmd never drives: nothing will ever advance it.
    agent_manager::state::write_text_atomic(
        &paths.needs_you(),
        r#"{"seq":1,"state":"blocked","status":"asked","next_step":"wait","stops":[{"kind":"ambiguity","effect":{"scope":"local","reversibility":"reversible","authority":"ordinary"},"risk_class":"low","question":"which?","options":["a","b"]}]}"#,
    )
    .unwrap();
    let pane = FakePane::live(&session, "thinking hard\nno prompt here\n");
    let listing = MessageCli {
        list: true,
        outbox: false,
        ack: None,
        reply: None,
        to: None,
        message: None,
        registry: Some(fx.registry.clone()),
        json: false,
    };
    let env = |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        _ => None,
    };
    let driver = |_: &str| Some(Box::new(pane.clone()) as Box<dyn tmux::Driver>);
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &driver,
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let (_, peers) = run_list(&listing, &deps).expect("the registry is readable");
    let me = peers.iter().find(|p| p.summary.id == "me").unwrap();
    assert_eq!(me.summary.working, Some(true), "the pane is busy");
    assert_ne!(
        me.summary.state, "needs you",
        "a working pane outranks a marker nothing will advance: {:?}",
        me.summary.state
    );
}

/// A CLAUDE PANE THAT IS STREAMING READS AS WORKING, and this is the case the first fix missed —
/// the one the bug was reported against. Claude keeps its composer box on screen for the whole
/// turn, so `classify_pane_styled` calls a streaming pane IDLE; "only Busy counts" therefore left
/// a working session reporting `null` and its row on the idle glyph. What separates streaming from
/// idle is MOVEMENT above the prompt row, which takes two captures.
#[test]
fn a_listing_reports_a_streaming_claude_pane_as_working() {
    let fx = Fx::new(&[("me", "w/me")]);
    let session = agent_manager::tmux::session_name("me", &fx.dir.path().join("w/me"));
    // A BARE PROMPT, not a box: `is_box_rule` wants eight rule characters and these have four, so
    // `is_prompt_row` matches on the prompt itself. Either shape arms the recheck — what matters
    // here is that the pane classifies IDLE while its transcript grows, which is claude mid-turn.
    let frame = |body: &str| {
        format!(
            "{body}\n\u{2500}\u{2500}\u{2500}\u{2500}\n\u{276f} \n\u{2500}\u{2500}\u{2500}\u{2500}\n  ctx 48%\n"
        )
    };
    let pane = FakePane::live_frames(
        &session,
        &[
            &frame("reading the file"),
            &frame("reading the file\nnow editing it"),
        ],
    );
    let listing = MessageCli {
        list: true,
        outbox: false,
        ack: None,
        reply: None,
        to: None,
        message: None,
        registry: Some(fx.registry.clone()),
        json: false,
    };
    let env = |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        _ => None,
    };
    let driver = |_: &str| Some(Box::new(pane.clone()) as Box<dyn tmux::Driver>);
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &driver,
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let (_, peers) = run_list(&listing, &deps).expect("the registry is readable");
    let me = peers.iter().find(|p| p.summary.id == "me").unwrap();
    assert_eq!(
        me.summary.working,
        Some(true),
        "a pane whose transcript moved between captures is working"
    );
}

/// AND A PANE THAT DOES NOT MOVE STAYS NOT KNOWN. Only the footer's own clock changes here, which
/// `idle_fingerprint` excludes by hashing above the prompt row only — so a ticking context counter
/// cannot fake work. `None` and not `false`: one short window is weaker evidence than the
/// dashboard's cross-tick gate, and claude can sit silent through a tool call.
///
/// IT GUARDS THE EXCLUSION, NOT THE FEATURE: with the recheck reverted an Idle pane yields `None`
/// anyway, so this stays green. What it does catch is `idle_fingerprint` growing to hash the whole
/// capture, which would turn the ticking footer into work. The streaming test above is the one
/// that goes red on a revert.
#[test]
fn a_listing_does_not_read_a_ticking_footer_as_work() {
    let fx = Fx::new(&[("me", "w/me")]);
    let session = agent_manager::tmux::session_name("me", &fx.dir.path().join("w/me"));
    let frame = |footer: &str| {
        format!(
            "did some work\n\u{2500}\u{2500}\u{2500}\u{2500}\n\u{276f} \n\u{2500}\u{2500}\u{2500}\u{2500}\n  {footer}\n"
        )
    };
    let pane = FakePane::live_frames(
        &session,
        &[&frame("ctx 48% | 18h 26m"), &frame("ctx 49% | 18h 25m")],
    );
    let listing = MessageCli {
        list: true,
        outbox: false,
        ack: None,
        reply: None,
        to: None,
        message: None,
        registry: Some(fx.registry.clone()),
        json: false,
    };
    let env = |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        _ => None,
    };
    let driver = |_: &str| Some(Box::new(pane.clone()) as Box<dyn tmux::Driver>);
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &driver,
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let (_, peers) = run_list(&listing, &deps).expect("the registry is readable");
    let me = peers.iter().find(|p| p.summary.id == "me").unwrap();
    assert_eq!(
        me.summary.working, None,
        "a moving footer is not work, and a still pane is NOT KNOWN rather than idle"
    );
}

/// AN EMPTY CAPTURE IS NO ANSWER ON THE FIRST READ EITHER, which is the same rule the recheck
/// carries and the one the first cut of this path left out of its `Busy` arm.
///
/// `capture_tail_styled` maps a NONZERO TMUX EXIT to `Ok("")` and `classify_with` answers `Busy`
/// for a capture with no content at all — deliberately, so a pane it cannot read is not called
/// idle. Read as evidence of WORK, those two correct rules compose into a false green: a pane that
/// went away between `has-session` and the capture, or one that has not drawn its first frame,
/// crosses to every peer and every remote dashboard as a working agent. Found by review, in the
/// same family as the corpse above.
#[test]
fn a_listing_does_not_read_a_blank_pane_as_work() {
    let fx = Fx::new(&[("me", "w/me")]);
    let session = agent_manager::tmux::session_name("me", &fx.dir.path().join("w/me"));
    // Alive, not a corpse, and nothing on screen: whitespace only, exactly as an unreadable
    // capture arrives.
    let pane = FakePane::live_quiet(&session);
    let listing = MessageCli {
        list: true,
        outbox: false,
        ack: None,
        reply: None,
        to: None,
        message: None,
        registry: Some(fx.registry.clone()),
        json: false,
    };
    let env = |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        _ => None,
    };
    let driver = |_: &str| Some(Box::new(pane.clone()) as Box<dyn tmux::Driver>);
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &driver,
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let (_, peers) = run_list(&listing, &deps).expect("the registry is readable");
    let me = peers.iter().find(|p| p.summary.id == "me").unwrap();
    assert!(me.summary.live, "`has-session` says it is there");
    assert_eq!(
        me.summary.working, None,
        "a capture with nothing in it says nothing about work"
    );
}

/// NOR DOES A DIALOG OR A PERSON'S UNSENT DRAFT. Both are `Busy` to the SEND GATE, correctly --
/// typing into either destroys something -- and the listing used that verdict to mean work. So a
/// row sitting on a permission question, or one whose human typed and walked away, reported a
/// working agent and had its real `needs you` posture overwritten by the frozen-ledger correction.
/// The predicate is `tmux::pane_is_executing`, which answers the listing's question instead.
///
/// WHAT THIS CANNOT SHOW: both now arm the 400 ms fingerprint recheck instead, and `FakePane`
/// returns identical captures, so the recheck is a no-op here. On a real pane it is weaker than
/// this test suggests — a dialog has no prompt row, so `idle_fingerprint` falls back to hashing the
/// WHOLE capture including the footer, and a human typing a draft onto a second line shifts the
/// bottom-anchored transcript. Either reports `working: true`. Both are strictly better than the
/// unconditional `Some(true)` this replaced, which is why they are a caveat and not a defect.
#[test]
fn a_listing_reads_neither_a_dialog_nor_a_draft_as_work() {
    let dialog = concat!(
        " Do you want to create hello.txt?\n",
        " \u{276f} 1. Yes\n",
        "   2. No\n",
        "\n",
        " Esc to cancel \u{b7} Tab to amend\n",
    );
    // A person's draft in claude's box. The box BORDERS are what locate it, so the draft needs
    // that shape; an unstyled capture then reads as a draft rather than as the dim hint, which is
    // the safe direction for the send gate and the one under test here.
    let draft = concat!(
        "\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\n",
        "\u{276f} half typed\n",
        "\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\n",
        "  \u{23f5}\u{23f5} auto mode on\n",
    );
    for (what, tail) in [("a dialog", dialog), ("an unsent draft", draft)] {
        let fx = Fx::new(&[("me", "w/me")]);
        let session = agent_manager::tmux::session_name("me", &fx.dir.path().join("w/me"));
        let pane = FakePane::live(&session, tail);
        let listing = MessageCli {
            list: true,
            outbox: false,
            ack: None,
            reply: None,
            to: None,
            message: None,
            registry: Some(fx.registry.clone()),
            json: false,
        };
        let env = |key: &str| match key {
            "PMTUI_SESSION" => Some("me".to_string()),
            _ => None,
        };
        let driver = |_: &str| Some(Box::new(pane.clone()) as Box<dyn tmux::Driver>);
        let deps = MessageDeps {
            env: &env,
            clock: &At(NOW),
            driver: &driver,
            default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
        };
        let (_, peers) = run_list(&listing, &deps).expect("the registry is readable");
        let me = peers.iter().find(|p| p.summary.id == "me").unwrap();
        assert!(me.summary.live, "{what}: the pane is there");
        assert_eq!(me.summary.working, None, "{what} is not the agent working");
    }
}

/// A SWALLOWED FLAG MUST NOT BECOME THE PAYLOAD. `pmtui message --message --json` once stored the
/// literal `"--json"` as the message and typed it into another agent's pane as its next turn, because this parser took whatever word followed
/// the flag. `session_cli` has had this guard for a while; its siblings did not, which is the
/// "one surface knows a rule its sibling does not" pattern a repo-wide review named.
///
/// TESTED AGAINST THE FLAG LIST, NOT A LEADING DASH: `--message` carries human prose, so refusing
/// anything starting with `-` would reject a legitimate message.
#[test]
fn a_flag_where_a_value_belongs_is_a_missing_value() {
    for (args, bad) in [
        (vec!["--to", "bot", "--message", "--json"], "--json"),
        (vec!["--to", "--message", "hello"], "--message"),
        (vec!["--reply", "--ack"], "--ack"),
    ] {
        let argv: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
        let err = parse(&argv).expect_err("a swallowed flag is a usage error");
        let text = format!("{err:?}");
        assert!(
            text.contains("needs a value") && text.contains(bad),
            "{args:?} must name the swallowed flag {bad}: {text}"
        );
    }
    // AND PROSE THAT STARTS WITH A DASH IS STILL A VALUE, which a dash test would have refused.
    let argv: Vec<String> = ["--to", "bot", "--message", "--force a rebuild, please"]
        .iter()
        .map(|a| (*a).to_string())
        .collect();
    parse(&argv).expect("a message may start with a dash");
}

/// A VALUE FLAG MISSING FROM `KNOWN_FLAGS` IS A FLAG THE GUARD CANNOT SEE: `--message --json` would
/// store the literal `"--json"` as the value. The two tables are hand-maintained and only this
/// holds them together — the boolean flags have no such check, because they are the `match` arms
/// above and nothing enumerates them twice.
#[test]
fn every_value_flag_is_known() {
    for flag in crate::message_cli::VALUE_FLAGS {
        assert!(
            crate::message_cli::KNOWN_FLAGS.contains(flag),
            "{flag} takes a value but is missing from KNOWN_FLAGS, so the missing-value guard \
             would accept it as another flag's value"
        );
    }
}

/// A far listing where the one session has a NAME as well as an id — which is what a real
/// `message --list --json` prints, and what `FAR_LISTING` omits.
const FAR_LISTING_NAMED: &str = r#"{
  "registry": "/home/them/.config/pmd/registry.json",
  "sessions": [
    {"id":"agent-manager","name":"pmtui-claude","root":"/w/am","engine":"claude","job":false,
     "enabled":true,"mode":"agent_loop","state":"fresh","needs_you":false,
     "next_action":"you drive it","working_confirmed":false,"attached":false,"live":true,
     "self":false}
  ]
}"#;

/// A NAME ACROSS HOSTS IS REFUSED WITH THE ID, AND COSTS NO HOP — both halves measured from a
/// second machine against `36b7112`.
///
/// `--to pmtui-claude@<host>` exited 1 with "pmtui-claude is gone from the list", so the sender was
/// told a LIVE peer was dead, while `--to agent-manager@<host>` delivered at once. The same probe
/// showed the refusal ADVANCING the sender's hop count, which the local arm avoids on purpose:
/// a job is "refused HERE — before the hop ledger, so it costs no budget".
/// → `docs/decisions.md`, "a name across hosts is refused with the id, like a name at home".
#[test]
fn a_cross_host_name_is_refused_with_the_id_and_spends_no_hop() {
    let fx = Fx::new(&[("me", "w/me")]);
    let state = fx.dir.path().join("sender-state");
    let stub = fx.dir.path().join("ssh-stub");
    stub_ssh(&stub, FAR_LISTING_NAMED, 0);
    with_host(&fx.registry, "devbox", &stub);

    let env = |k: &str| match k {
        "PMTUI_SESSION" => Some("me".to_string()),
        "PMTUI_STATE_DIR" => Some(state.display().to_string()),
        _ => None,
    };
    let out = run_message(
        &cross_host_cli(&fx.registry, "pmtui-claude@devbox", "how is the suite?"),
        &MessageDeps {
            env: &env,
            clock: &At(NOW),
            driver: &|_| None,
            default_registry: &|| PathBuf::from("/nonexistent/registry.json"),
        },
    );

    assert_eq!(
        out.status,
        Status::Failed,
        "a name is not an address: {}",
        out.detail
    );
    assert!(
        out.detail.contains("agent-manager@devbox"),
        "and the refusal NAMES THE ID TO USE, qualified by host: {}",
        out.detail
    );
    assert!(
        !out.detail.contains("gone from the list"),
        "never the answer that says a live peer is dead: {}",
        out.detail
    );
    // NO HOP SPENT, and no invitation left behind — both are writes the refusal now sits above.
    //
    // THE REAL PATH, SEEDED AND COMPARED BY BYTES. The first version of this asserted a directory
    // named `hops`; `hop_path` writes `message-hops/<peer>.json`, so it passed vacuously — moving
    // the refusal BELOW the hop write still satisfied it. `pmtui-codex` caught that by making
    // exactly that move. It asserts ABSENCE at the real path — an earlier version of this comment
    // claimed it seeds the file and compares bytes, which it does not; `pmtui-codex` caught the
    // mismatch between the comment and the assertion.
    assert!(
        !state.join("reply-invites").exists(),
        "a refused address records no invitation"
    );
    let hops = state.join("message-hops").join("pmtui-claude_devbox.json");
    assert!(
        !hops.exists(),
        "a refused address writes no hop ledger at all: {}",
        hops.display()
    );
}

/// THE HUMAN LINE SAYS `idle` AND THE DOCUMENT SAYS `fresh`, from one listing. Two surfaces, two
/// audiences: a person reads the line, and another build reads the field. They must not drift
/// apart, which is why both come from the same `Posture` through `display::posture_word`.
#[test]
fn the_listing_reads_idle_to_a_person_and_fresh_to_a_build() {
    let fx = Fx::new(&[("peer", "peer")]);
    let listing = MessageCli {
        reply: None,
        list: true,
        outbox: false,
        ack: None,
        to: None,
        message: None,
        registry: Some(fx.registry.clone()),
        json: false,
    };
    let env = |_: &str| None;
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &|_| Some(Box::new(FakePane::default()) as Box<dyn tmux::Driver>),
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let (path, peers) = run_list(&listing, &deps).expect("the registry is readable");
    assert_eq!(
        peers[0].summary.state, "fresh",
        "the posture this build computed"
    );

    let plain = render_list_plain(&path, &peers);
    assert!(plain.contains("idle"), "what a person reads: {plain}");
    assert!(
        !plain.contains("fresh"),
        "the wire word does not reach the line: {plain}"
    );

    let json: serde_json::Value = serde_json::from_str(&render_list_json(&path, &peers)).unwrap();
    assert_eq!(
        json["sessions"][0]["state"], "fresh",
        "and the document keeps the spelling every shipped build parses"
    );
}

/// A WORKING SESSION MUST NOT CROSS AS `fresh`, which is how the reported bug survived into the
/// listing after the dashboard's own correction was widened.
///
/// The human, from their Mac: *"when i run pmtui remotely it shows correct. when i view from mac,
/// it display idle"*. Measured on this repository's own session, which was mid-turn: the host
/// exported `state: "fresh"` beside `working: true`, so the receiving dashboard drew its glyph from
/// one field and its word from the other — a filled `\u{25cf}` next to the word `idle`.
#[test]
fn a_working_pane_is_not_exported_as_fresh() {
    let fx = Fx::new(&[("me", "w/me")]);
    let root = fx.dir.path().join("w/me");
    let session = agent_manager::tmux::session_name("me", &root);
    let paths = agent_manager::state::ProjectPaths::for_session(&root, "me");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    agent_manager::state::write_text_atomic(&paths.config(), r#"{"autonomy":"standard"}"#).unwrap();
    // NO MARKER AND NO LEDGER, so the posture is `Fresh` — the state this gate used to ignore.
    let pane = FakePane::live(&session, "thinking hard\nno prompt here\n");
    let listing = MessageCli {
        list: true,
        outbox: false,
        ack: None,
        reply: None,
        to: None,
        message: None,
        registry: Some(fx.registry.clone()),
        json: false,
    };
    let env = |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        _ => None,
    };
    let driver = |_: &str| Some(Box::new(pane.clone()) as Box<dyn tmux::Driver>);
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &driver,
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let (_, peers) = run_list(&listing, &deps).expect("the registry is readable");
    let me = peers.iter().find(|p| p.summary.id == "me").unwrap();
    assert_eq!(
        me.summary.working,
        Some(true),
        "precondition: the pane is busy"
    );
    assert_eq!(
        me.summary.state, "working",
        "the two fields must not contradict each other"
    );
}

/// AND `None` STILL DOES NOT COUNT AS WORK HERE, which is the line between this surface and the
/// dashboard's. `None` in a listing means one short recheck found NO movement; on the dashboard it
/// means a multi-frame gate has not confirmed idle yet. `pmtui-codex` measured what sharing that
/// reading costs: a quiet Standard pane with an open Publish stop crossed as
/// `state=working, needs_you=false`, and the receiving board moved it out of NeedsYou.
#[test]
fn an_unmoved_pane_is_not_exported_as_working() {
    let fx = Fx::new(&[("me", "w/me")]);
    let root = fx.dir.path().join("w/me");
    let session = agent_manager::tmux::session_name("me", &root);
    let paths = agent_manager::state::ProjectPaths::for_session(&root, "me");
    std::fs::create_dir_all(paths.state_dir()).unwrap();
    agent_manager::state::write_text_atomic(&paths.config(), r#"{"autonomy":"standard"}"#).unwrap();
    // A SETTLED PROMPT: live, and the recheck finds the same bytes, so `working` stays unknown.
    let pane = FakePane::live(&session, "> \n");
    let listing = MessageCli {
        list: true,
        outbox: false,
        ack: None,
        reply: None,
        to: None,
        message: None,
        registry: Some(fx.registry.clone()),
        json: false,
    };
    let env = |key: &str| match key {
        "PMTUI_SESSION" => Some("me".to_string()),
        _ => None,
    };
    let driver = |_: &str| Some(Box::new(pane.clone()) as Box<dyn tmux::Driver>);
    let deps = MessageDeps {
        env: &env,
        clock: &At(NOW),
        driver: &driver,
        default_registry: &|| PathBuf::from("/nonexistent/pmtui-test/registry.json"),
    };
    let (_, peers) = run_list(&listing, &deps).expect("the registry is readable");
    let me = peers.iter().find(|p| p.summary.id == "me").unwrap();
    assert_ne!(
        me.summary.working,
        Some(true),
        "precondition: nothing confirmed work"
    );
    assert_ne!(
        me.summary.state, "working",
        "an unmoved pane is not evidence of a turn"
    );
}
