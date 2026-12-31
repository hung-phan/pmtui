//! Collecting cross-host replies and typing them into the pane that asked.
//!
//! The far host writes a reply to its outbox; the poll thread brings it here. This is where it
//! becomes a turn in a human's session — and the ONLY place that decides a far machine's bytes may
//! be typed into a local pane, so every guard that matters is on this path.
//!
//! WHAT HOLDS:
//! - NOTHING UNINVITED IS DELIVERED. An outbox is ordinary agent-writable state on a machine this
//!   dashboard does not own, so the nonce in the invitation is the whole authentication.
//! - THE ACK COMES AFTER THE PANE, never before. The far side re-offers until acked, so a refused
//!   delivery is simply offered again — while acking first would lose the reply outright.
//! - A REFUSED GATE IS NOT A FAILURE. `send_decision` legitimately refuses for as long as a human
//!   is attached or a dialog is up, which is the common case rather than the rare one.

use std::collections::BTreeMap;

use agent_manager::message::{ReplyInvite, envelope};
use agent_manager::registry::Registry;
use agent_manager::state::ProjectPaths;
use agent_manager::tmux::session_name;

use crate::collect::{self, Collected};
use crate::send::{SendPlan, SendTarget};

impl crate::app::App {
    /// Every invitation this dashboard's own sessions are holding, by token.
    ///
    /// ACROSS ALL LOCAL SESSIONS, because an invitation lives under the state directory of the
    /// session that SENT the message and any of them may be waiting on an answer. Tokens carry a
    /// 64-bit nonce, so one map cannot confuse two sessions' invitations.
    fn open_invites(&self) -> (BTreeMap<String, ReplyInvite>, Vec<std::path::PathBuf>) {
        let mut all = BTreeMap::new();
        let mut dirs = Vec::new();
        for entry in Registry::load(&self.registry_path)
            .unwrap_or_default()
            .projects
            .iter()
            .filter(|e| !e.is_job())
        {
            let state = ProjectPaths::for_session(&entry.root, &entry.id).state_dir();
            all.extend(collect::load_invites(&state));
            dirs.push(state);
        }
        (all, dirs)
    }

    /// Collect, deliver and ack. Once per refresh.
    ///
    /// It returns early on the common path — no invitations means no cross-host conversation is in
    /// flight, which also switches the poll threads' extra round trip off.
    /// `now` is a PARAMETER so a test can place an invitation inside or outside its TTL without
    /// depending on the wall clock: the expiry arm is one of the two that must never deliver.
    pub(crate) fn deliver_remote_replies(&mut self, now: agent_manager::clock::Epoch) {
        let (invites, state_dirs) = self.open_invites();
        self.remote.set_collecting(!invites.is_empty());
        if invites.is_empty() {
            return;
        }
        // CLONED UP FRONT: delivering needs `&mut self`, and holding a borrow of `self.remote`
        // across the loop would forbid it. The list is a handful of configured hosts.
        let hosts: Vec<agent_manager::remote::RemoteHost> = self.remote.hosts().to_vec();
        for host in hosts {
            let offered = self.remote.replies(&host.ssh);
            if offered.is_empty() {
                continue;
            }
            // THE ssh TARGET, not the label: that is what an invitation records, it is what
            // `message --to <peer>@<host>` resolves, and it is the only unique one — two configured
            // entries may share a label. Comparing labels dropped genuine replies.
            let addr = host.ssh.clone();
            for decided in collect::plan(&invites, &self.delivered_replies, &addr, &offered, now) {
                match decided {
                    // Uninvited, expired, from the wrong host, or already in the pane: tell the far
                    // side to stop offering it, and type nothing.
                    //
                    // MOST DROPS ARE SILENT. Every re-offer of a reply already in the pane is a
                    // drop, and a far agent replanting one file per poll would otherwise hold this
                    // machine's status bar at 2 Hz. The over-long arm is the exception: it is the
                    // one drop that loses prose a human wrote, so it is worth the same exposure.
                    Collected::Drop { token, why } => {
                        self.remote.queue_ack(&host.ssh, &token);
                        if why == collect::DROP_TOO_LONG {
                            self.status = format!("a reply from {addr} was {why}");
                        }
                    }
                    Collected::Deliver(d) => self.deliver_one_reply(&host.ssh, &d),
                }
            }
        }
        // PRUNED LAST, and that order is the whole point. Pruning FIRST deleted an expired
        // invitation before `plan` could see it, so its reply was never recognised and never
        // acked — it sat on the far host until that outbox's own 16-entry cap aged it out. Now the
        // expired invitation produces a Drop (which acks), and only then goes.
        // The same directories the pass read, rather than a second `Registry::load`.
        for state in &state_dirs {
            collect::prune_invites(state, now);
        }
    }

    /// Type one reply into its own session's pane, then queue the ack.
    fn deliver_one_reply(&mut self, ssh: &str, d: &crate::collect::Delivery) {
        let (label, to, peer, text, token) = (
            d.host.as_str(),
            d.to.as_str(),
            d.peer.as_str(),
            d.text.as_str(),
            d.token.as_str(),
        );
        let reg = Registry::load(&self.registry_path).unwrap_or_default();
        // AN ID-ONLY LOOKUP, and safe because it reads `registry.json` rather than the view list: a
        // registry holds only THIS machine's rows, so there is no namesake to confuse — and the
        // invitation's `from` was written by this machine when it sent the message. A `ProjectEntry`
        // has no host field to test, which is the same reason `view.host.is_none()` is spelt out at
        // the view-level sites. → `docs/decisions.md`, "a row is named by `(host, id)`".
        let Some(entry) = reg.projects.iter().find(|p| p.id == to && !p.is_job()) else {
            // The session that asked is gone. Ack it, or the far host offers it for ever.
            self.remote.queue_ack(ssh, token);
            return;
        };
        let target = SendTarget {
            instance: None,
            id: entry.id.clone(),
            host: None,
            root: entry.root.clone(),
            session: session_name(&entry.id, &entry.root),
            agent_loop: entry.mode == agent_manager::registry::Mode::AgentLoop,
            driven: entry.enabled
                && agent_manager::daemon::pmd_drives_row(
                    entry.mode,
                    agent_manager::state::read_json::<agent_manager::state::Config>(
                        &ProjectPaths::for_session(&entry.root, &entry.id).config(),
                    )
                    .map(|c| c.autonomy)
                    .ok(),
                ),
            in_chat: false,
            engine: entry.engine,
        };
        // AN ENVELOPE, like any other agent-to-agent message: the recipient cannot otherwise tell
        // this from its own human typing.
        //
        // AND IT CARRIES A ROUTE HOME. `Reply::None` renders "this machine is not in your hosts
        // list", which is FALSE here — the host is configured; that is how the conversation
        // started. There is no onward TOKEN (this is the answer), but answering the answer is an
        // ordinary cross-host message to the same address, so the envelope prints exactly that.
        let whom = format!("{peer}@{label}");
        let framed = envelope(&whom, agent_manager::message::Reply::ToPeer(&whom), 0, text);
        let mut target = target;
        self.resolve_send_pane(&mut target);
        match self.plan_send(&target, &framed) {
            // NOT AN ERROR, and nothing is acked: a human is attached, a dialog is up, or there is
            // an unsent draft. The far side keeps offering it and the next pass tries again.
            SendPlan::Refuse(why) => {
                self.status = format!("a reply from {peer}@{label} is waiting: {why}");
            }
            SendPlan::Send(_) => match self.deliver(&target, &framed) {
                // ALWAYS LOCAL — the target above is built with `host: None`, so there is no far
                // host to dispatch to. Matched EXPLICITLY rather than with `_`, because the ack
                // below says DELIVERED: acking a send that had only been dispatched would tell the
                // far side to stop offering a reply that nothing has received.
                Ok(crate::app::sending::Delivered::Locally) => {
                    // RECORDED BEFORE THE ACK, because the ack can fail: the far side would then
                    // offer it again, and this is what stops a second delivery into the pane.
                    self.delivered_replies.insert(d.key.clone());
                    self.remote.queue_ack(ssh, token);
                    self.status = format!("reply from {peer}@{label} delivered to {to}");
                }
                // Unreachable for a local target, and unacked if it ever happens.
                Ok(other) => {
                    self.status =
                        format!("a reply from {peer}@{label} did not land on {to}: {other:?}");
                }
                // Left unacked on purpose, so it is offered again rather than lost.
                Err(e) => self.status = format!("a reply from {peer}@{label} could not land: {e}"),
            },
        }
    }
}

#[cfg(test)]
#[path = "../tests/replies.rs"]
mod tests;
