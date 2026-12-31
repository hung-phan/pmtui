//! What the dashboard does to a session on ANOTHER host, and what it still refuses.
//!
//! THE GATE IS ON THE ACTION, NOT THE KEY: every verb is reachable by keybinding, pointer and
//! keybar chip, and all three must land in the same handler. Guarding keys alone would leave
//! `Enter` able to LAUNCH A LOCAL SESSION under the remote row's id, since the launch path reads
//! a missing local tmux session as "start it".
//!
//! Nearly every verb is DELEGATED to the owning host's `pmtui session`, including `restart` and
//! `fork`: both act on that machine's pane, so that machine runs them. Only `v` still refuses —
//! it reads a local ledger that is empty for a remote row, an authoritative-looking empty list.

use agent_manager::view::ProjectView;

use super::naming::{lead_with_name, with_row_named};

use crate::*;

impl App {
    /// Refuse resume-adjacent verbs on a JOB row, local or far, before any overlay opens: a far
    /// job crosses as a job row, and its host would refuse only after the human had confirmed or
    /// typed. `true` when it refused. (`docs/SPEC.md`: resume, restart, Autopilot, message, fork.)
    pub(crate) fn refuse_if_job(&mut self) -> bool {
        let Some(id) = self.selected_view().filter(|v| v.job).map(|v| v.id.clone()) else {
            return false;
        };
        self.status = super::forking::job_refusal(&id);
        true
    }

    /// Refuse an action that belongs to the owning host. `true` when it refused.
    ///
    /// Call BEFORE the action reads the local registry: a remote row is not in it, so the next
    /// error would be the misleading "<id> is gone from the list". Nothing selected is not
    /// refused here — each verb has its own, better, nothing-selected message.
    pub(crate) fn refuse_if_remote(&mut self, what: &str) -> bool {
        let Some(message) = self.selected_view().and_then(|v| refusal(v, what)) else {
            return false;
        };
        self.status = message;
        true
    }
}

/// Why this action cannot run here, or `None` for a local row.
pub(crate) fn refusal(view: &ProjectView, what: &str) -> Option<String> {
    let host = view.host.as_deref()?;
    Some(format!(
        "{what} belongs to {host} — press Enter to open {} there, \
         or run pmtui on {host}",
        view.label()
    ))
}

/// Whether this row lives on another machine.
pub(crate) fn is_remote(view: &ProjectView) -> bool {
    view.host.is_some()
}

/// Drained by the run loop with the real terminal.
pub(crate) struct RemoteAttach {
    /// What to call the session in the status line afterwards.
    pub(crate) label: String,
    /// The ssh command, already built and quoted by `remote::host`.
    pub(crate) argv: Vec<String>,
}

impl App {
    /// `Enter` on a remote row: queue a real ssh attach.
    ///
    /// The tmux name is COMPUTED (`session_name` is pure and the listing carries both inputs), so
    /// nothing new is needed on the far side.
    pub(crate) fn attach_remote(&mut self) {
        let Some(view) = self.selected_view() else {
            return;
        };
        let (Some(host_label), id, label) =
            (view.host.clone(), view.id.clone(), view.label().to_string())
        else {
            return;
        };
        // The root is needed for the name hash and only the listing has it; the row carries just
        // the basename, so it comes from the snapshot rather than being reconstructed.
        let Some((host, root)) = self.remote_session_root(&host_label, &id) else {
            self.status = format!("{label}: {host_label} has not answered yet");
            return;
        };
        let session = agent_manager::tmux::session_name(&id, std::path::Path::new(&root));
        self.pending_remote_attach = Some(RemoteAttach {
            label,
            argv: host.attach_argv(&session),
        });
    }

    /// The configured host and the session's remote project root, from the last poll.
    /// Whether the LOCAL row at `id` still carries exactly this instance token.
    ///
    /// A fresh read, deliberately: the question is about the row as it stands now, and anything
    /// cached is the stale answer this guard exists to catch. An unreadable registry answers
    /// `false`, which refuses — the safe direction for a send about to type into a pane.
    /// → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
    pub(crate) fn row_still_carries(&self, id: &str, expected: &str) -> bool {
        Registry::load(&self.registry_path)
            .ok()
            .and_then(|reg| reg.projects.into_iter().find(|row| row.id == id))
            .and_then(|row| row.instance_id)
            .is_some_and(|current| current == expected)
    }

    /// Whether the row at this address carries an instance token RIGHT NOW, on either machine.
    ///
    /// Asked only to tell two refusals apart: a confirmation that captured nothing against a row
    /// that HAS a token is stale and wants reopening, while a row with no token at all is waiting
    /// on the migration and says so. Collapsing them would teach the first person to meet the
    /// harmless case to ignore the dangerous one.
    /// → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
    pub(crate) fn row_carries_an_instance(&self, key: &RowKey) -> bool {
        match key.0.as_deref() {
            Some(host) => self.remote_instance_id(host, &key.1).is_some(),
            None => Registry::load(&self.registry_path)
                .ok()
                .and_then(|reg| reg.projects.into_iter().find(|row| row.id == key.1))
                .is_some_and(|row| row.instance_id.is_some()),
        }
    }

    /// The row-instance token a far host publishes for one of its rows, from the snapshot the
    /// board already holds.
    ///
    /// `None` IS A REAL ANSWER and never a reason to proceed unguarded: a host that predates the
    /// field publishes none, and so does a row no migration has stamped. The guarded verb refuses
    /// in both cases rather than acting on a row it cannot identify.
    /// → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
    pub(crate) fn remote_instance_id(&self, host_label: &str, id: &str) -> Option<String> {
        let host = self.remote.host_by_label(host_label)?.clone();
        self.remote
            .snapshot(&host.ssh)
            .sessions
            .into_iter()
            .find(|s| s.id == id)?
            .instance_id
    }

    pub(crate) fn remote_session_root(
        &self,
        host_label: &str,
        id: &str,
    ) -> Option<(agent_manager::remote::RemoteHost, String)> {
        // ONE RESOLVER for the label (`RemoteFleet::host_by_label`): a collision answers None, so
        // `Enter` refuses to attach rather than ssh into whichever host was configured first.
        let host = self.remote.host_by_label(host_label)?.clone();
        let root = self
            .remote
            .snapshot(&host.ssh)
            .sessions
            .into_iter()
            .find(|s| s.id == id)?
            .root;
        Some((host, root))
    }
}

#[cfg(test)]
#[path = "../tests/remote_ops.rs"]
mod tests;

/// Every configured host's pmtui, brought to the latest release.
pub(crate) struct RemoteUpdate {
    /// Each host's display label paired with the ssh command that updates it.
    pub(crate) runs: Vec<(String, Vec<String>)>,
}

impl App {
    /// Queue one installer run per host. Queued because the installer needs the real tty, which
    /// only the run loop hands over. Sequential: interleaved output from four machines is
    /// unreadable, and these are other people's boxes.
    pub(crate) fn request_remote_updates(&mut self) {
        if self.remote.is_empty() {
            self.status = "no remote hosts configured — add one to pmtui.json".into();
            return;
        }
        let url = crate::app::updates::repair_source(self);
        let runs = self
            .remote
            .hosts()
            .iter()
            .map(|h| (h.display().to_string(), h.update_argv(&url)))
            .collect();
        self.pending_remote_update = Some(RemoteUpdate { runs });
    }
}

/// What a delegated verb actually DID — three outcomes, never two.
///
/// `true`/`false` was not enough. `Local` and `Refused` both mean "this keypress wrote nothing on
/// the far host", but only `Local` means "so do it here" — collapsing them is how `d` on a
/// vanished remote row purged the LOCAL namesake. Collapsing `Sent` and `Refused` instead is the
/// NEXT bug of the same shape: `remove_project`'s delegated branch clears the row's unsent
/// composer draft, which is correct after a real removal and destroys human-typed prose after a
/// refusal. See `docs/decisions.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Delegation {
    /// Not a remote row. The caller's own local path is the one that must run.
    Local,
    /// The verb reached the owning host AND it answered that the write applied. Nothing local may
    /// act on this row.
    Sent,
    /// HANDED TO THE OWNING HOST AND NOT YET ANSWERED. Nothing local may act on this row, and
    /// nothing may be reported as done: the answer arrives through `drain_sent_writes`.
    ///
    /// A fourth state and not a reuse of `Sent`, for the reason `Delivered::Dispatched` exists: a
    /// caller that reads "sent" as "it happened" would decorate a status, drop a row or chain a
    /// second write on a verb that has not run yet.
    Dispatched,
    /// A remote row, and nothing was attempted — no row under that key, the host is no longer
    /// configured, or it has not answered yet. The status line says which. The caller must not
    /// run its local path AND must not treat the row as acted on.
    Refused,
}

impl Delegation {
    /// Did this keypress belong to another machine? `true` for both remote outcomes, which is the
    /// question every caller except `remove_project` is asking.
    pub(crate) fn is_remote(self) -> bool {
        !matches!(self, Delegation::Local)
    }
}

/// What a `(host, id)` key resolves to on this dashboard.
enum Target {
    /// Not a remote row: do it here.
    Local,
    /// A remote row nothing can be sent to right now. The status says why.
    Refused,
    /// The host that owns the row, ITS OWN registry path, and the row's names.
    Remote {
        host: agent_manager::remote::RemoteHost,
        registry: String,
        id: String,
        label: String,
    },
}

/// WHETHER THE GOAL IS CONFIRMED WRITTEN. `Ok(())` is the only answer that may arm the dial.
///
/// `Err` carries the whole sentence the human reads, because every one of these ends the operation:
/// a refusal, a link that never started, and a link that died after dispatch are three different
/// things and only the middle one means nothing was written.
fn goal_outcome(
    run: &Result<agent_manager::remote::fleet::Answer, agent_manager::remote::fleet::Unreached>,
    id: &str,
    label: &str,
    host_label: &str,
) -> Result<(), crate::app::schedule::WriteDone> {
    use crate::app::schedule::WriteDone;
    match run {
        // NEVER RAN: the goal was not written, and the dial is not armed.
        Err(e) if !e.after_spawn => Err(WriteDone::Answered {
            detail: format!("{label}: could not reach {host_label} ({e}) — goal not saved"),
            applied: false,
        }),
        // RAN AND THE ANSWER WAS LOST. The goal may be written; autopilot is NOT armed on a maybe.
        Err(e) => Err(WriteDone::Unknown {
            detail: format!(
                "{label}: could not read {host_label}'s answer ({e}) — the goal may or may not be \
                 saved, and autopilot was NOT turned on; read the row"
            ),
        }),
        Ok(out) if out.ssh_itself_failed() => Err(WriteDone::Unknown {
            detail: format!(
                "{label}: could not reach {host_label} — the goal may or may not be saved, and \
                 autopilot was NOT turned on; read the row"
            ),
        }),
        Ok(out) if out.code == Some(0) => Ok(()),
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            Err(WriteDone::Answered {
                detail: match parse_remote_result(&stdout) {
                    Some(detail) => {
                        with_row_named(&detail, id, &format!("{label} on {host_label}"))
                    }
                    None => format!("{label}: {host_label} {}", out.no_document_reason()),
                },
                applied: false,
            })
        }
    }
}

/// THE WHOLE SENTENCE for the dial, which always says what became of the GOAL as well.
///
/// A refused or unknown dial does not erase a saved goal, and the inline version lost exactly that:
/// `if tier == Sent { report }` with no else reported only the dial's refusal.
fn tier_outcome(
    run: &Result<agent_manager::remote::fleet::Answer, agent_manager::remote::fleet::Unreached>,
    skewed: bool,
    goal_half: &str,
    id: &str,
    label: &str,
    host_label: &str,
) -> crate::app::schedule::WriteDone {
    use crate::app::schedule::WriteDone;
    match run {
        Err(e) if !e.after_spawn => WriteDone::Answered {
            // NOT "autopilot is NOT on". `session_ops` writes the dial BEFORE the resume that can
            // fail, so a non-zero exit can still have moved it — `pmtui-codex` held the registry
            // lock and got exit 3 `changed:false` with `config.json` already saying autopilot and
            // the row still `enabled:false`. The exit code cannot support the stronger claim.
            // → `docs/review-backlog.md`, the partial tier write.
            detail: format!(
                "{label}: goal {goal_half} on {host_label}, but the autopilot change did not \
                 complete — could not reach it again ({e}); read the row"
            ),
            applied: false,
        },
        Err(e) => WriteDone::Unknown {
            detail: format!(
                "{label}: goal {goal_half} on {host_label}; the autopilot change may or may not \
                 have landed ({e}) — read the row"
            ),
        },
        Ok(out) if out.ssh_itself_failed() => WriteDone::Unknown {
            detail: format!(
                "{label}: goal {goal_half} on {host_label}; the autopilot change may or may not \
                 have landed — read the row"
            ),
        },
        Ok(out) if out.code == Some(0) => WriteDone::Answered {
            detail: {
                let mut said = format!("{label}: autopilot on, goal {goal_half} ({host_label})");
                // THE FAR HOST'S OWN WARNING SURVIVES. `session_cli` appends "— but pmd could not
                // be started (…)" to the detail of a SUCCESSFUL tier write, so a composed receipt
                // that ignores the detail silently drops the one fact that matters: the dial is set
                // and nothing is driving the row. Found by `pmtui-codex` tracing the CLI.
                if let Some(detail) = parse_remote_result(&String::from_utf8_lossy(&out.stdout))
                    && let Some(warning) = detail.split_once(" — but ").map(|(_, w)| w)
                {
                    said.push_str(&format!(" — but {warning}"));
                }
                if skewed {
                    format!("{said} — {host_label} could not start its pmd (needs a pmtui update)")
                } else {
                    said
                }
            },
            applied: true,
        },
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let why = match parse_remote_result(&stdout) {
                Some(detail) => with_row_named(&detail, id, label),
                None => format!("{label}: {host_label} {}", out.no_document_reason()),
            };
            WriteDone::Answered {
                detail: format!(
                    "{label}: goal {goal_half} on {host_label}, but the autopilot change did not \
                     complete: {why}"
                ),
                applied: false,
            }
        }
    }
}

/// Run one delegated `session` verb, retrying WITHOUT `--start-pmd` when the far pmtui answers that
/// flag as a usage error. Answers the run and whether the retry happened.
///
/// AN OLDER FAR PMTUI DOES NOT KNOW `--start-pmd`. Without the flag the verb is exactly what it did
/// before, so it is sent once more without it — told by the CONTRACT (exit 2, `usage_error`, and the
/// flag was sent), never by the wording, because a new build's usage error also exits 2. Never on an
/// unknown transport outcome: a retry there could repeat a verb that already applied.
///
/// ONE DEFINITION, because this is a compatibility rule, and two copies of one of those is how six
/// wordings of "no document" came to disagree. → `docs/decisions.md`.
fn run_verb_with_start_pmd_fallback(
    host: &agent_manager::remote::RemoteHost,
    registry: &str,
    id: &str,
    verb: &[&str],
) -> (
    Result<agent_manager::remote::fleet::Answer, agent_manager::remote::fleet::Unreached>,
    bool,
) {
    let run =
        agent_manager::remote::fleet::run_delegated_write(&host.session_argv(id, registry, verb));
    if verb.contains(&"--start-pmd")
        && let Ok(out) = &run
        && out.code == Some(2)
        && is_usage_error(&String::from_utf8_lossy(&out.stdout))
    {
        let plain: Vec<&str> = verb
            .iter()
            .copied()
            .filter(|w| *w != "--start-pmd")
            .collect();
        let again = agent_manager::remote::fleet::run_delegated_write(
            &host.session_argv(id, registry, &plain),
        );
        return (again, true);
    }
    (run, false)
}

impl App {
    /// Resolve `(host, id)` to the machine that owns it. ONE implementation, because every rule
    /// below has already cost a bug: the key is `(host, id)` and never the id alone, a remote key
    /// with no row is still not ours to do, and the registry path must be the FAR host's.
    fn remote_target(&mut self, key: &RowKey) -> Target {
        let (host_key, id) = key;
        let Some(view) = self
            .projects
            .iter()
            .find(|view| &view.host == host_key && &view.id == id)
        else {
            // A REMOTE KEY WITH NO ROW IS STILL NOT OURS TO DO. `Local` here means "handle this
            // locally" to `remove_project` and `restart_agent`, and a confirmation separates the
            // key's capture from the keypress that acts on it — so a far session closed on its own
            // host, or one `--list` poll that omits it, sent `d` down the LOCAL path with the
            // REMOTE id, where `session_ops::remove` found the namesake in this registry and purged
            // it. Reproduced on the first draft of that fix. See `docs/decisions.md`.
            if let Some(host) = host_key {
                self.status = format!("{id} is gone from {host}'s list");
                return Target::Refused;
            }
            return Target::Local;
        };
        let Some(host_label) = view.host.clone() else {
            return Target::Local;
        };
        let (id, label) = (view.id.clone(), view.label().to_string());

        // ONE LABEL, ONE MACHINE, OR NOTHING IS SENT. `display()` is the match key and nothing
        // stops two configured hosts carrying the same label, so a `find` sent every verb on the
        // SECOND host's rows to the FIRST — including `d`, which is `--remove --yes` over there.
        // `docs/DESIGN.md` states the hazard ("two targets can share a short name, and a collision
        // routes a delegated verb to the wrong machine") and nothing enforced it. Refusing is the
        // only safe answer: the dashboard cannot know which machine the human meant, and picking
        // is how a session on the wrong host gets closed. Found by a repo-wide review.
        let Some(host) = self.remote.host_by_label(&host_label).cloned() else {
            // TOLD APART in the status, because the two need different actions from the human.
            self.status = match self.remote.hosts_labelled(&host_label) {
                0 => format!("{label}: {host_label} is no longer configured"),
                n => format!(
                    "{label}: {n} hosts are labelled {host_label:?} — give each a distinct label \
                     in pmtui.json before acting on its sessions"
                ),
            };
            return Target::Refused;
        };
        // The far host's own registry path: without it, a verb would be applied to the wrong fleet.
        let snapshot = self.remote.snapshot(&host.ssh);
        let Some(registry) = snapshot.registry else {
            self.status = format!("{label}: {host_label} has not answered yet");
            return Target::Refused;
        };
        Target::Remote {
            host,
            registry,
            id,
            label,
        }
    }

    /// Dispatch one lifecycle verb to the host that owns the SELECTED row, off the render thread.
    /// See [`Delegation`] for what the three answers oblige the caller to do.
    ///
    /// THERE IS NO INLINE TWIN OF THIS ANY MORE. `dispatch_if_remote` ran the ssh inside the
    /// keypress on the reasoning that a round trip is ~300 ms and a brief pause is honest feedback.
    /// A round trip is ~300 ms when the host answers: measured on a real far host whose link was
    /// wrapped, `Esc` took effect 40.2 s after `Enter`. Its last three callers converted together
    /// and clippy then called it dead, which is how a rule outlives its reason.
    ///
    /// For a verb whose caller asks only `is_remote()`. A caller that branches on SUCCESS cannot use
    /// this: a dispatched verb has not happened yet, so `Dispatched` must mean "not my business any
    /// more", never "done".
    ///
    /// THE SELECTION IS RESOLVED NOW, not when the answer lands. `refresh` moves it, so the row this
    /// reads is the row the keypress was aimed at — the same capture rule `delegate_for_id`'s doc
    /// states, and the reason that function takes a key at all.
    /// → `docs/decisions.md`, "a delegated verb that only reports leaves the render thread".
    pub(crate) fn dispatch_if_remote(&mut self, verb: &[&str]) -> Delegation {
        let Some(key) = self
            .selected_view()
            .map(|view| (view.host.clone(), view.id.clone()))
        else {
            return Delegation::Local;
        };
        self.dispatch_for_id(&key, verb)
    }

    /// The INLINE twin of [`App::dispatch_if_remote`], for a row named by ID rather than by the
    /// selection. Still inline because its remaining callers BRANCH ON SUCCESS: `--remove`
    /// decides whether the row's draft goes by the answer, and a dispatched verb has no answer
    /// yet — so converting it means moving that decision into the drain, not just the call.
    ///
    /// A CONFIRMATION CAPTURES ITS ROW. `r` and `d` open an overlay and act when the human
    /// answers it, and a poll between those two moments can drop that row from the listing and
    /// leave the selection clamped onto a DIFFERENT one — which would delegate the verb to the
    /// wrong session, on the wrong host. The confirmed ROW is the authority.
    ///
    /// AND THAT ROW IS `(host, id)`, NEVER THE ID ALONE. This used to take `&str` and find the
    /// first row of that name; `row_order` sorts `None` before `Some(_)`, so on a collision it
    /// found the LOCAL row every time, read `host: None`, and answered "not remote" — silently,
    /// with no status. Every delegated verb then ran its LOCAL path against the local namesake:
    /// `d` purged that session's state and dropped it from this registry while the remote session
    /// it was aimed at went untouched. Live where one id exists on two machines. See
    /// `docs/decisions.md`.
    pub(crate) fn delegate_for_id(&mut self, key: &RowKey, verb: &[&str]) -> Delegation {
        let (host, registry, id, label) = match self.remote_target(key) {
            Target::Local => return Delegation::Local,
            Target::Refused => return Delegation::Refused,
            Target::Remote {
                host,
                registry,
                id,
                label,
            } => (host, registry, id, label),
        };
        let host_label = host.display().to_string();
        self.send_session_verb(&host, &registry, &id, &label, &host_label, verb)
    }

    /// IS A WRITE TO THIS SESSION ALREADY OUT? One gate for the whole far session, asked by the
    /// dispatching path AND by the inline one.
    ///
    /// AN INLINE VERB CAN OVERTAKE A DISPATCHED ONE, and that is not a theoretical ordering worry:
    /// `pmtui-codex` held a dispatched `--directive`, pressed `f`, and recorded the wire order as
    /// `--fork` then `--directive` — so `fork_core` read the OLD directive and gave it to the child,
    /// which keeps it permanently. Before any verb dispatched, the keypress order was the wire order
    /// and nothing could overtake anything.
    ///
    /// So the resource is THE SESSION, not one verb family within it. A gate per verb would reopen
    /// exactly this, which is why a converted verb must keep `kind: "session"` rather than take one
    /// of its own; `kind` tells the DRAIN which tail to run and nothing more.
    /// → `docs/decisions.md`, "an inline verb must not overtake a dispatched one".
    fn session_write_in_flight(&self, ssh: &str, registry: &str, id: &str) -> bool {
        let key = crate::app::schedule::WriteKey {
            ssh: ssh.to_string(),
            registry: registry.to_string(),
            kind: "session",
            id: id.to_string(),
        };
        self.sending_writes
            .lock()
            .is_ok_and(|map| map.contains_key(&key))
    }

    /// DISPATCH one `pmtui session` verb to its owning host, off the render thread.
    ///
    /// Same registry, gate and drain as the Scheduler's writes, under `kind: "session"` — see
    /// [`App::sending_writes`]. The worker builds the WHOLE sentence, because a session status names
    /// the row and the host, and only the render thread can resolve those.
    ///
    /// REFUSED, NOT QUEUED, for a second verb on the same row while one is out: the far lease orders
    /// ARRIVALS and not keypresses, so two writes from one read can commit the first intent and
    /// refuse the second as stale — and an absolute verb is worse, since an old enable arriving after
    /// a new disable turns the row back on.
    /// → `docs/decisions.md`, "a delegated write runs off the render thread, under a key".
    ///
    /// `clear_draft` names the row whose draft an APPLIED answer retires, which only `--remove`
    /// asks for. Every other verb passes `None`: its change does not make a draft meaningless.
    #[allow(clippy::too_many_arguments)]
    fn dispatch_session_verb(
        &mut self,
        host: &agent_manager::remote::RemoteHost,
        registry: &str,
        id: &str,
        label: &str,
        host_label: &str,
        verb: &[&str],
        clear_draft: Option<crate::app::RowKey>,
    ) -> Delegation {
        let key = crate::app::schedule::WriteKey {
            ssh: host.ssh.clone(),
            registry: registry.to_string(),
            kind: "session",
            id: id.to_string(),
        };
        let slot = std::sync::Arc::clone(&self.sending_writes);
        {
            let Ok(mut map) = slot.lock() else {
                self.status =
                    format!("{label}: the sending list could not be read, so nothing was sent");
                return Delegation::Refused;
            };
            if map.contains_key(&key) {
                self.status = format!(
                    "already sending a change to {label} on {host_label}. This one was not sent"
                );
                return Delegation::Refused;
            }
            debug_assert_eq!(key.kind, "session", "one gate per session, never per verb");
            self.next_send_tag = self.next_send_tag.wrapping_add(1);
            map.insert(
                key.clone(),
                crate::app::schedule::WriteSlot {
                    tag: self.next_send_tag,
                    select_on_success: None,
                    clear_draft_on_success: clear_draft,
                    pending_detail: None,
                    done: None,
                },
            );
        }
        let host = host.clone();
        let verb: Vec<String> = verb.iter().map(|w| (*w).to_string()).collect();
        let (registry, id, label, host_label) = (
            registry.to_string(),
            id.to_string(),
            label.to_string(),
            host_label.to_string(),
        );
        self.status = format!("sending to {label} on {host_label}\u{2026}");
        (self.spawn_write)(Box::new(move || {
            // THE EXIT CODE DECIDES, exactly as the inline version decided: 3 is "the far lease was
            // contended, NOTHING was written", 1 is "retrying will not help", 2 is an older pmtui,
            // 255 is ssh itself. None of them did the verb.
            // THROUGH THE SHARED FALLBACK, because a dispatched verb can carry `--start-pmd` too:
            // `--restart --start-pmd` does. Calling `run_delegated_write` directly here dropped the
            // compatibility retry for every verb that moved off the render thread, which converting
            // `--restart` is what exposed.
            let (run, skewed) = run_verb_with_start_pmd_fallback(
                &host,
                &registry,
                &id,
                &verb.iter().map(String::as_str).collect::<Vec<_>>(),
            );
            let done = match run {
                // NEVER RAN, so nothing was written. Only this arm may say the verb failed.
                Err(e) if !e.after_spawn => crate::app::schedule::WriteDone::Answered {
                    detail: format!("{label}: could not reach {host_label} ({e})"),
                    applied: false,
                },
                // RAN, AND THE ANSWER WAS LOST: the far write's fate is not known here.
                Err(e) => crate::app::schedule::WriteDone::Unknown {
                    detail: format!(
                        "{label}: could not read {host_label}'s answer ({e}) — the change may or may \
                         not have been made; read the row before pressing it again"
                    ),
                },
                Ok(out) if out.ssh_itself_failed() => crate::app::schedule::WriteDone::Unknown {
                    detail: format!(
                        "{label}: could not reach {host_label} — the change may or may not have been \
                         made; read the row before pressing it again"
                    ),
                },
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let detail = match parse_remote_result(&stdout) {
                        // THE HOST IS IN IT TOO. Two hosts can each hold an `alpha` labelled the
                        // same way, and `record_status` drops a repeat of the newest line — so two
                        // identical details collapsed into one. The same miss `pmtui-codex` found
                        // on `--message`'s success arm, repeated here.
                        Some(detail) => {
                            with_row_named(&detail, &id, &format!("{label} on {host_label}"))
                        }
                        // No `command: "session"` means that pmtui predates this surface. Told apart
                        // by the CONTRACT, never the wording: a new build's usage error also exits 2.
                        None => format!("{label}: {host_label} {}", out.no_document_reason()),
                    };
                    crate::app::schedule::WriteDone::Answered {
                        // THE SKEW SUFFIX TRAVELS WITH THE RECEIPT, as it does on the inline path:
                        // the verb applied, and the far pmd that was meant to drive the row is not
                        // running because that host is too old to be asked.
                        detail: if skewed && out.code == Some(0) {
                            format!(
                                "{detail} — {host_label} could not start its pmd (needs a pmtui \
                                 update)"
                            )
                        } else {
                            detail
                        },
                        applied: out.code == Some(0),
                    }
                }
            };
            if let Ok(mut map) = slot.lock()
                && let Some(entry) = map.get_mut(&key)
            {
                entry.done = Some(done);
            }
        }));
        Delegation::Dispatched
    }

    /// DISPATCH the goal, and the dial it may arm, as ONE operation under ONE session slot.
    ///
    /// TWO STAGES IN ONE WORKER, not two dispatches chained through the drain. The second write is
    /// allowed ONLY by the first one's confirmed success, and that ordering cannot be expressed by
    /// two slots: between them a poll can move the row, the gate would refuse the second as a
    /// duplicate, and a dropped chain would leave AUTOPILOT ARMED OVER AN UNWRITTEN GOAL — nudging
    /// the old direction under a status that said otherwise, which is the defect `--goal` was added
    /// to fix. Shape specified by `pmtui-codex`.
    ///
    /// THE DESTINATION IS CAPTURED ONCE, here, and the worker builds every argv from that — so a
    /// refresh between the stages cannot aim the second one somewhere else.
    ///
    /// AN EMPTY GOAL WRITES NOTHING and the old goal stands: `--goal` refuses empty text on purpose,
    /// because over ssh an empty argument is far more likely a shell that expanded to nothing than a
    /// human meaning "leave it alone". On the autopilot path the dial still needs sending, so that
    /// is the one case where stage two runs alone.
    ///
    /// AND THE GOAL IS REPORTED SAVED EVEN WHEN THE DIAL IS NOT SET. The inline version had
    /// `if tier == Sent { report }` with no else, so a refused dial reported only its own refusal and
    /// the human never learned the goal WAS written. Found while reading it for this change.
    /// → `docs/decisions.md`, "a goal and the dial it arms are one operation".
    #[allow(clippy::too_many_arguments)]
    fn dispatch_goal_then_tier(
        &mut self,
        host: &agent_manager::remote::RemoteHost,
        registry: &str,
        id: &str,
        label: &str,
        host_label: &str,
        typed: &str,
        then_autopilot: bool,
    ) -> Delegation {
        let key = crate::app::schedule::WriteKey {
            ssh: host.ssh.clone(),
            registry: registry.to_string(),
            kind: "session",
            id: id.to_string(),
        };
        let slot = std::sync::Arc::clone(&self.sending_writes);
        {
            let Ok(mut map) = slot.lock() else {
                self.status =
                    format!("{label}: the sending list could not be read, so nothing was sent");
                return Delegation::Refused;
            };
            if map.contains_key(&key) {
                self.status = format!(
                    "already sending a change to {label} on {host_label}. This one was not sent"
                );
                return Delegation::Refused;
            }
            self.next_send_tag = self.next_send_tag.wrapping_add(1);
            map.insert(
                key.clone(),
                crate::app::schedule::WriteSlot {
                    tag: self.next_send_tag,
                    select_on_success: None,
                    // A GOAL AND A TIER CHANGE LEAVE A DRAFT MEANINGFUL: the session stays.
                    clear_draft_on_success: None,
                    pending_detail: None,
                    done: None,
                },
            );
        }
        let host = host.clone();
        let (registry, id, label, host_label, typed) = (
            registry.to_string(),
            id.to_string(),
            label.to_string(),
            host_label.to_string(),
            typed.to_string(),
        );
        self.status = format!("sending to {label} on {host_label}\u{2026}");
        (self.spawn_write)(Box::new(move || {
            use crate::app::schedule::WriteDone;
            let goal_half = if typed.is_empty() { "kept" } else { "saved" };

            // STAGE ONE. An empty goal writes nothing, so there is nothing that can fail.
            if !typed.is_empty() {
                let (run, _) = run_verb_with_start_pmd_fallback(
                    &host,
                    &registry,
                    &id,
                    &["--goal", typed.as_str()],
                );
                // THE DIAL IS NOT ARMED unless the goal is CONFIRMED written. Not on a refusal, and
                // not on an unknown outcome either: "it may have been written" is not confirmation,
                // and arming over a goal that was not written is the whole hazard.
                if let Err(done) = goal_outcome(&run, &id, &label, &host_label) {
                    if let Ok(mut map) = slot.lock()
                        && let Some(entry) = map.get_mut(&key)
                    {
                        entry.done = Some(done);
                    }
                    return;
                }
            }

            // STAGE TWO, only now.
            let done = if !then_autopilot {
                WriteDone::Answered {
                    detail: if typed.is_empty() {
                        format!("{label} goal unchanged on {host_label} — nothing sent")
                    } else {
                        format!("{label}: goal saved on {host_label}")
                    },
                    applied: !typed.is_empty(),
                }
            } else {
                let (run, skewed) = run_verb_with_start_pmd_fallback(
                    &host,
                    &registry,
                    &id,
                    &["--tier", "autopilot", "--start-pmd"],
                );
                tier_outcome(&run, skewed, goal_half, &id, &label, &host_label)
            };
            if let Ok(mut map) = slot.lock()
                && let Some(entry) = map.get_mut(&key)
            {
                entry.done = Some(done);
            }
        }));
        Delegation::Dispatched
    }

    /// [`App::dispatch_goal_then_tier`] for a row named by `(host, id)`.
    pub(crate) fn dispatch_goal_for_id(
        &mut self,
        key: &RowKey,
        typed: &str,
        then_autopilot: bool,
    ) -> Delegation {
        let (host, registry, id, label) = match self.remote_target(key) {
            Target::Local => return Delegation::Local,
            Target::Refused => return Delegation::Refused,
            Target::Remote {
                host,
                registry,
                id,
                label,
            } => (host, registry, id, label),
        };
        let host_label = host.display().to_string();
        self.dispatch_goal_then_tier(
            &host,
            &registry,
            &id,
            &label,
            &host_label,
            typed,
            then_autopilot,
        )
    }

    /// Dispatch a removal, naming the row whose draft an APPLIED answer retires.
    ///
    /// SEPARATE FROM [`Self::dispatch_for_id`] because only this verb makes a draft meaningless, and
    /// a shared parameter would have every other call site asserting something about drafts that it
    /// has no business asserting. The decision moved to the DRAIN with the write: the caller sees
    /// `Dispatched` before the far host has answered, so it cannot be the one to drop the prose.
    pub(crate) fn dispatch_removal(&mut self, key: &RowKey, verb: &[&str]) -> Delegation {
        let (host, registry, id, label) = match self.remote_target(key) {
            Target::Local => return Delegation::Local,
            Target::Refused => return Delegation::Refused,
            Target::Remote {
                host,
                registry,
                id,
                label,
            } => (host, registry, id, label),
        };
        let host_label = host.display().to_string();
        self.dispatch_session_verb(
            &host,
            &registry,
            &id,
            &label,
            &host_label,
            verb,
            Some(key.clone()),
        )
    }

    /// [`App::delegate_for_id`] for a verb whose answer ONLY REPORTS, dispatched off the render
    /// thread.
    ///
    /// The caller learns `Dispatched` and must treat the row as another machine's — but NOT as
    /// acted on. One verb still uses `delegate_for_id`: `--answer`/`--stop` READS THE FAR REPLY
    /// BACK, so converting it means moving that read into the drain, not just the call.
    /// → `docs/review-backlog.md`.
    pub(crate) fn dispatch_for_id(&mut self, key: &RowKey, verb: &[&str]) -> Delegation {
        let (host, registry, id, label) = match self.remote_target(key) {
            Target::Local => return Delegation::Local,
            Target::Refused => return Delegation::Refused,
            Target::Remote {
                host,
                registry,
                id,
                label,
            } => (host, registry, id, label),
        };
        let host_label = host.display().to_string();
        self.dispatch_session_verb(&host, &registry, &id, &label, &host_label, verb, None)
    }

    /// Run one `pmtui session` verb on `host` and turn its exit code into a [`Delegation`].
    #[allow(clippy::too_many_arguments)]
    fn send_session_verb(
        &mut self,
        host: &agent_manager::remote::RemoteHost,
        registry: &str,
        id: &str,
        label: &str,
        host_label: &str,
        verb: &[&str],
    ) -> Delegation {
        // THE SAME GATE THE DISPATCHING PATH TAKES. An inline verb that ran while a dispatched one
        // was still out would reach the far host FIRST, and `f` overtaking `--directive` hands the
        // child the instruction the human had just replaced.
        if self.session_write_in_flight(&host.ssh, registry, id) {
            self.status = format!(
                "already sending a change to {label} on {host_label}. This one was not sent"
            );
            return Delegation::Refused;
        }
        let (run, skewed) = run_verb_with_start_pmd_fallback(host, registry, id, verb);
        let run = run.map_err(|e| e.why);
        // THE EXIT CODE DECIDES, not the fact that ssh returned — the same rule `deliver_remote`
        // states below, and this was the one remote caller that did not follow it. Exit 3 is "the
        // far registry lease was contended, NOTHING was written", 1 is "will not work by
        // retrying", 2 is an older pmtui's `unknown argument "session"`, 255 is ssh itself: none
        // of them did the verb, and `remove_project` read `Sent` as "removed" and discarded the
        // row's unsent draft. See `docs/decisions.md`.
        let (status, outcome) = match run {
            Err(e) => (
                format!("{label}: could not reach {host_label} ({e})"),
                Delegation::Refused,
            ),
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let done = out.code == Some(0);
                let status = match parse_remote_result(&stdout) {
                    Some(detail) => lead_with_name(&detail, id, label),
                    // No `command: "session"` ⇒ that pmtui predates this surface. Told apart by
                    // the CONTRACT, never the wording: a new build's usage error also exits 2.
                    None => format!("{label}: {host_label} {}", out.no_document_reason()),
                };
                (
                    status,
                    if done {
                        Delegation::Sent
                    } else {
                        Delegation::Refused
                    },
                )
            }
        };
        self.status = if skewed && outcome == Delegation::Sent {
            format!("{status} — {host_label} could not start its pmd (needs a pmtui update)")
        } else {
            status
        };
        // The row is LEFT ALONE until the next poll. Dropping the reading to force a re-read was
        // reverted: it made every row from that host vanish for seconds, which reads as a session
        // that ended.
        outcome
    }
}

impl App {
    /// Fetch one remote row's DECISION AUDIT, so `v` can draw it. `None` means nothing to show,
    /// and the status says why.
    ///
    /// INLINE, like every other delegated keypress, and NOT on the poll: the audit is only wanted
    /// while a human is looking at it, and putting it on the 2s poll would spend an ssh round trip
    /// per host per poll on a document nobody is reading. The connection is already held open
    /// (`host::multiplex`), so this is one short round trip.
    ///
    /// READ-ONLY, WHICH IS WHY THE EXIT CODE IS NOT READ HERE. `send_session_verb` states the
    /// opposite rule loudly, and it must: for a WRITE, only exit 0 means the far side acted. A
    /// read has no such half-state — the document either carries an audit or it does not, and
    /// `Output.audit` is set on the exit-0 path alone, so a conforming answer implies it.
    /// `--audit` writes nothing and takes no lease, so an unreadable answer costs the keypress.
    pub(crate) fn fetch_remote_audit(
        &mut self,
        key: &RowKey,
    ) -> Option<agent_manager::view::SessionAudit> {
        let Target::Remote {
            host,
            registry,
            id,
            label,
        } = self.remote_target(key)
        else {
            return None;
        };
        let host_label = host.display().to_string();
        let argv = host.session_argv(&id, &registry, &["--audit"]);
        let run = agent_manager::remote::fleet::run_delegated_read(&argv);
        match run {
            Err(e) => {
                self.status = format!("{label}: could not reach {host_label} ({e})");
                None
            }
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                match parse_remote_audit(&stdout) {
                    Some(audit) => Some(audit),
                    // NO `audit` FIELD IS A BUILD WITHOUT THE VERB. Told apart by the CONTRACT,
                    // never the wording: an older pmtui answers `unknown argument "--audit"` with
                    // exit 2, and a new build's own usage error does too.
                    //
                    // AND "OR COULD NOT BE REACHED" IS NOT OPTIONAL. ssh exits 255 with empty
                    // stdout for a host that is down, unresolvable or refusing a key, which lands
                    // in this arm too — reporting that as "needs a pmtui update" sends a human to
                    // Settings for a network fault. `send_session_verb` says both; this leg was
                    // copied without that half. Found by review.
                    None => {
                        self.status = match parse_remote_result(&stdout) {
                            Some(detail) => lead_with_name(&detail, &id, &label),
                            None => {
                                format!("{label}: {host_label} {}", out.no_document_reason())
                            }
                        };
                        None
                    }
                }
            }
        }
    }
}

impl App {
    /// Read one remote row's GOAL and DIRECTIVE, so `g` and `i` open on what is there. Inline and
    /// read-only, as [`App::fetch_remote_audit`] is and for its reasons. `None` means nothing was
    /// read, and the status says why; the caller still opens the field, empty.
    pub(crate) fn fetch_remote_steering(
        &mut self,
        key: &RowKey,
    ) -> Option<crate::session_ops::Steering> {
        let Target::Remote {
            host,
            registry,
            id,
            label,
        } = self.remote_target(key)
        else {
            return None;
        };
        let host_label = host.display().to_string();
        let argv = host.session_argv(&id, &registry, &["--steering"]);
        let (stdout, code) = match agent_manager::remote::fleet::run_delegated_read(&argv) {
            Err(e) => {
                self.status = format!("{label}: could not read it on {host_label} ({e})");
                return None;
            }
            // THE CODE TRAVELS WITH THE TEXT, because the arm below needs it to say WHICH failure
            // this was rather than naming both.
            Ok(out) => (String::from_utf8_lossy(&out.stdout).into_owned(), out.code),
        };
        if let Some(steering) = parse_remote_steering(&stdout) {
            return Some(steering);
        }
        // No `steering` field is a build without the verb, or a host that did not answer — the
        // same two readings, told apart the same way, as `fetch_remote_audit`.
        self.status = match parse_remote_result(&stdout) {
            Some(detail) => lead_with_name(&detail, &id, &label),
            None => format!(
                "{label}: {host_label} could not show it ({})",
                agent_manager::remote::fleet::no_document_reason(code)
            ),
        };
        None
    }
}

/// The most bytes a far host's steering answer may weigh. Both files are human prose; this is
/// far above any real one and refuses a flood before `serde_json` walks it.
const MAX_STEERING_BYTES: usize = 256 * 1024;

/// The `steering` document from `pmtui session --steering --json`, with control bytes other than
/// a newline or a tab removed, and bidi and zero-width characters too: the text is another
/// machine's, and it is drawn into a field on this terminal. `None` when the output is not one.
pub(crate) fn parse_remote_steering(stdout: &str) -> Option<crate::session_ops::Steering> {
    #[derive(serde::Deserialize)]
    struct Doc {
        command: String,
        steering: Option<crate::session_ops::Steering>,
    }
    if stdout.len() > MAX_STEERING_BYTES {
        return None;
    }
    let doc: Doc = serde_json::from_str(stdout.trim()).ok()?;
    let steering = (doc.command == "session")
        .then_some(doc.steering)
        .flatten()?;
    let clean = |text: String| -> String {
        // TABS STAY: a goal can be a tab-indented list, and the field seeds the save. A dropped
        // tab would make an unedited Enter look like an edit.
        text.chars()
            .filter(|c| {
                (*c == '\n' || *c == '\t' || !c.is_control())
                    && !agent_manager::state::is_invisible_or_directional(*c)
            })
            .collect()
    };
    Some(crate::session_ops::Steering {
        goal: clean(steering.goal),
        directive: clean(steering.directive),
    })
}

/// Is this a `session` document whose state is `usage_error`?
fn is_usage_error(stdout: &str) -> bool {
    #[derive(serde::Deserialize)]
    struct Doc {
        command: String,
        state: String,
    }
    serde_json::from_str::<Doc>(stdout.trim())
        .is_ok_and(|d| d.command == "session" && d.state == "usage_error")
}

/// The most bytes a far host's audit answer may weigh. A `SessionAudit` at every bound is ~100 KB
/// of pretty-printed JSON; this leaves room for that and refuses a flood.
const MAX_AUDIT_BYTES: usize = 512 * 1024;

/// Drop the OLDEST entries over `max`, keeping the newest — the end the overlay shows.
fn keep_newest<T>(list: &mut Vec<T>, max: usize) {
    if list.len() > max {
        list.drain(0..list.len() - max);
    }
}

/// The `audit` document from `pmtui session --audit --json`. `None` when the output is not one,
/// which is how a remote without the verb is recognised.
pub(crate) fn parse_remote_audit(stdout: &str) -> Option<agent_manager::view::SessionAudit> {
    #[derive(serde::Deserialize)]
    struct Doc {
        command: String,
        audit: Option<Box<agent_manager::view::SessionAudit>>,
    }
    // THE READER BOUNDS WHAT IT READS, BYTES FIRST: `Command::output` reads the far side's stdout
    // to EOF and `serde_json` walks all of it on the UI thread, both BEFORE any list bound could
    // apply. `AUDIT_MAX` is the writer's rule and the writer is a `pmtui` on another machine
    // resolved off its own PATH, so a stale, broken or hostile one can answer anything. Same rule
    // the outbox collector states: a write-time bound is not a control.
    //
    // shortcut: the far-authored `question`, `options` and `model` reach `Line::raw` unsanitized,
    // as the local ledger's own text already does. Sanitize on ingest here when text from another
    // machine is drawn anywhere a control byte could matter.
    if stdout.len() > MAX_AUDIT_BYTES {
        return None;
    }
    let doc: Doc = serde_json::from_str(stdout.trim()).ok()?;
    let mut audit = *(doc.command == "session").then_some(doc.audit).flatten()?;
    // AND IT KEEPS THE NEWEST END, like the writer's bound: these lists are oldest-first and the
    // overlay tail-follows, so `truncate` — which keeps the HEAD — left the OLDEST rows under a
    // title reading "older not shown", hiding exactly the decisions `v` was pressed for. The
    // TOTALS are left as they came, so the overlay still reports what the far side says it has.
    // `truncate` was the first cut of this guard; found by the second review.
    let max = agent_manager::view::AUDIT_MAX;
    keep_newest(&mut audit.decider_runs, max);
    keep_newest(&mut audit.autopilot_events, max);
    keep_newest(&mut audit.advice_queue, max);
    keep_newest(&mut audit.turn_trace, max);
    Some(audit)
}

/// The `detail` line from a `pmtui session --json` document. `None` when the output is not one,
/// which is how an older remote is recognised.
pub(crate) fn parse_remote_result(stdout: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Doc {
        command: String,
        detail: String,
    }
    let doc: Doc = serde_json::from_str(stdout.trim()).ok()?;
    (doc.command == "session").then_some(doc.detail)
}

impl App {
    /// `Settings → Remote hosts` → Enter: open the host LIST.
    pub(crate) fn begin_hosts(&mut self) {
        self.mode = UiMode::Hosts { cursor: 0 };
    }

    /// `↑`/`↓` in the host list. Clamped, and a no-op on an empty list.
    pub(crate) fn hosts_move(&mut self, delta: isize) {
        let len = self.settings.hosts.len();
        if let UiMode::Hosts { cursor } = &mut self.mode
            && len > 0
        {
            let next = (*cursor as isize + delta).clamp(0, len as isize - 1);
            *cursor = next as usize;
        }
    }

    /// The host the list's cursor is on.
    fn hosts_cursor(&self) -> Option<usize> {
        match self.mode {
            UiMode::Hosts { cursor } if cursor < self.settings.hosts.len() => Some(cursor),
            _ => None,
        }
    }

    /// `a` in the host list: a one-line field for a new ssh target.
    pub(crate) fn begin_add_host(&mut self) {
        self.mode = UiMode::EditingHost {
            input: crate::input::Field::new(),
            edit: crate::mode::HostEdit::New,
        };
    }

    /// `e` in the host list: the same field, SEEDED with the target it replaces — a typo is
    /// fixed by editing it, not by retyping a hostname.
    pub(crate) fn begin_edit_host_target(&mut self) {
        let Some(n) = self.hosts_cursor() else {
            self.status = "e changes a host's ssh target (no host is selected)".into();
            return;
        };
        let mut input = crate::input::Field::new();
        input.insert_str(&self.settings.hosts[n].ssh);
        self.mode = UiMode::EditingHost {
            input,
            edit: crate::mode::HostEdit::Target(n),
        };
    }

    /// `r` in the host list: the label, which is what its SECTION HEADER shows. An EMPTY label clears it,
    /// and the host falls back to its target — the same rule a session's name follows.
    pub(crate) fn begin_edit_host_label(&mut self) {
        let Some(n) = self.hosts_cursor() else {
            self.status = "r labels a host (no host is selected)".into();
            return;
        };
        let mut input = crate::input::Field::new();
        if let Some(label) = self.settings.hosts[n].label.clone() {
            input.insert_str(&label);
        }
        self.mode = UiMode::EditingHost {
            input,
            edit: crate::mode::HostEdit::Label(n),
        };
    }

    /// `d` in the host list: drop the host. NOT CONFIRMED, deliberately — nothing of the human's
    /// is destroyed (a host entry is one line of `pmtui.json`, and the sessions are that
    /// machine's), so a prompt would cost more than the mistake. Its rows leave on the next frame.
    pub(crate) fn remove_host(&mut self) {
        let Some(n) = self.hosts_cursor() else {
            self.status = "d removes a host (no host is selected)".into();
            return;
        };
        let gone = self.settings.hosts[n].clone();
        self.settings.hosts.remove(n);
        if let Err(e) = crate::settings::save(&self.settings_path, &self.settings) {
            self.settings.hosts.insert(n, gone);
            self.status = format!("could not save: {e:#}");
            return;
        }
        // The POLL THREAD for that host outlives this: it owns one host and nothing stops it.
        // Dropping it from the fleet is what takes its rows off the list, and the thread then
        // writes to a snapshot nothing reads. A thread per removed host until exit is the price
        // of `RemoteFleet::add` not respawning the fleet; `hosts` is hand-sized, so it is cheap.
        self.remote.forget(&gone.ssh);
        self.hosts_move(-1);
        self.status = format!("removed {}", gone.display());
    }

    /// Save whichever host field was open, and go back to the list.
    ///
    /// SAVE FIRST, THEN POLL. The write is the part that can fail, and a host that polls but was
    /// not persisted would vanish on restart with no explanation — so every arm here restores
    /// what it changed when the save refuses.
    pub(crate) fn submit_host_edit(&mut self) {
        let UiMode::EditingHost { input, edit } = &self.mode else {
            return;
        };
        let (typed, edit) = (input.as_str().trim().to_string(), *edit);
        // Back to the LIST, not the dashboard: the human came from it and usually has another
        // host to fix.
        let cursor = match edit {
            crate::mode::HostEdit::New => self.settings.hosts.len(),
            crate::mode::HostEdit::Target(n) | crate::mode::HostEdit::Label(n) => n,
        };
        self.mode = UiMode::Hosts { cursor };
        match edit {
            crate::mode::HostEdit::New => self.add_host(&typed),
            crate::mode::HostEdit::Target(n) => self.retarget_host(n, &typed),
            crate::mode::HostEdit::Label(n) => self.relabel_host(n, &typed),
        }
    }

    fn add_host(&mut self, target: &str) {
        if target.is_empty() {
            self.mode = UiMode::Hosts {
                cursor: self.settings.hosts.len().saturating_sub(1),
            };
            self.status = "nothing added (an empty target)".into();
            return;
        }
        if self.settings.hosts.iter().any(|h| h.ssh == target) {
            self.status = format!("{target} is already a host");
            return;
        }
        let host = agent_manager::remote::RemoteHost::new(target);
        self.settings.hosts.push(host.clone());
        if let Err(e) = crate::settings::save(&self.settings_path, &self.settings) {
            self.settings.hosts.pop();
            self.status = format!("could not save {target}: {e:#}");
            return;
        }
        self.remote.add(host);
        self.status = format!("added {target} — its sessions appear within a few seconds");
    }

    /// A NEW TARGET IS A NEW HOST to the fleet: the old poll thread is keyed by its ssh string,
    /// so the change is a forget plus an add rather than a field write.
    fn retarget_host(&mut self, n: usize, target: &str) {
        let Some(old) = self.settings.hosts.get(n).cloned() else {
            return;
        };
        if target.is_empty() {
            self.status = "a host needs a target — nothing changed".into();
            return;
        }
        if target == old.ssh {
            self.status = format!("{target} unchanged");
            return;
        }
        if self.settings.hosts.iter().any(|h| h.ssh == target) {
            self.status = format!("{target} is already a host");
            return;
        }
        let mut host = old.clone();
        host.ssh = target.to_string();
        self.settings.hosts[n] = host.clone();
        if let Err(e) = crate::settings::save(&self.settings_path, &self.settings) {
            self.settings.hosts[n] = old;
            self.status = format!("could not save {target}: {e:#}");
            return;
        }
        self.remote.forget(&old.ssh);
        self.remote.add(host);
        self.status = format!("{} is now {target}", old.display());
    }

    /// An EMPTY label clears it, and the host falls back to its target.
    fn relabel_host(&mut self, n: usize, label: &str) {
        let Some(old) = self.settings.hosts.get(n).cloned() else {
            return;
        };
        let mut host = old.clone();
        host.label = (!label.is_empty()).then(|| label.to_string());
        if host.label == old.label {
            self.status = format!("{} unchanged", old.display());
            return;
        }
        self.settings.hosts[n] = host.clone();
        if let Err(e) = crate::settings::save(&self.settings_path, &self.settings) {
            self.settings.hosts[n] = old;
            self.status = format!("could not save: {e:#}");
            return;
        }
        // The label is what the ROWS show, so the fleet's own copy has to change too — a frame
        // reads the host out of the fleet, not out of the preferences.
        self.remote.relabel(&host.ssh, host.label.clone());
        self.status = match &host.label {
            Some(label) => format!("{} is now shown as {label}", host.ssh),
            None => format!("{} shows its target again", host.ssh),
        };
    }
}

impl App {
    /// Hand a message to the host that owns the pane. `Ok(None)` for a local target, which the
    /// caller then writes itself.
    ///
    /// The far pane's gate is the authority, and its exit code is carried through so a refusal
    /// never reads as a success.
    pub(crate) fn deliver_remote(
        &mut self,
        t: &crate::send::SendTarget,
        text: &str,
    ) -> anyhow::Result<Option<crate::app::sending::Delivered>> {
        // THE TARGET SAYS WHICH MACHINE, not a lookup by id. Two rows can share an id — the same
        // project checked out on a laptop and a devbox — and finding one by id alone delivered to
        // whichever the list happened to hold first. `Ok(None)` is a LOCAL target, which the
        // caller then types itself.
        let Some(host_label) = t.host.clone() else {
            return Ok(None);
        };
        // THE SAME RESOLVER, and this is the site that matters most: `s` carries prose a human
        // typed, and `plan_send` routes a remote target here BEFORE every local gate, so this
        // never passes through `remote_target`. A `find` typed that prose into whichever host was
        // configured first and then reported it delivered.
        //
        // `--answer` DOES NOT ride this path, whatever this comment used to say: `submit_answer`
        // delegates `--answer`/`--stop` through `delegate_for_id` (`app/prompts.rs`). Found by
        // `pmtui-codex` tracing the callers, after the stale claim sent me looking for a shared
        // constraint that is not there.
        let Some(host) = self.remote.host_by_label(&host_label).cloned() else {
            anyhow::bail!(match self.remote.hosts_labelled(&host_label) {
                0 => format!("{host_label} is no longer configured"),
                n => format!(
                    "{n} hosts are labelled {host_label:?} — give each a distinct label in \
                     pmtui.json before sending to its sessions"
                ),
            });
        };
        let Some(registry) = self.remote.snapshot(&host.ssh).registry else {
            anyhow::bail!("{host_label} has not answered yet");
        };
        let label = self.shown_name(Some(&host_label), &t.id);
        // Resolved HERE, on the render thread: the answer runs where `self.projects` is not.
        let row = self.sentence_name(Some(&host_label), &t.id);
        // THE COMPOSER'S OWN TOKEN TRAVELS WITH THE TEXT, so the far host compares it against the
        // row it is about to type into rather than against the one that answered when the field
        // opened. → `docs/decisions.md`, "a guarded verb compares a row instance, not a row
        // address".
        let mut verb: Vec<&str> = vec!["--message", text];
        if let Some(token) = t.instance.as_deref() {
            verb.extend_from_slice(&["--expect-instance", token]);
        }
        let argv = host.session_argv(&t.id, &registry, &verb);
        let key = crate::app::sending::SendKey {
            ssh: host.ssh.clone(),
            registry: registry.clone(),
            id: t.id.clone(),
        };
        self.next_send_tag = self.next_send_tag.wrapping_add(1);
        let tag = self.next_send_tag;
        let slot = std::sync::Arc::clone(&self.sending_messages);
        {
            let Ok(mut map) = slot.lock() else {
                anyhow::bail!("the sending list could not be read, so nothing was sent");
            };
            // REFUSED, NOT QUEUED. Two sends to one session are both wanted and in order, so FIFO
            // looks right — but if the FIRST fails, delivering the second is a choice this side
            // cannot make for a human who has not seen that failure. And even after a success the
            // conversation, the pane or the intent may have moved. `pmtui-codex` named both.
            // → `docs/decisions.md`, "a remote send is dispatched, and only its own answer spends
            // it".
            if map.contains_key(&key) {
                // SAYS WHAT HAPPENED TO THIS MESSAGE, and nothing about the far pane: nothing has
                // gone wrong over there, and "check the far pane" is the sentence an UNKNOWN fate
                // earns. Worded by `pmtui-codex`, which pointed out the first version sent a human
                // looking at a terminal for a message this side had simply not sent.
                anyhow::bail!(
                    "already sending to {label} on {host_label}. This message was not sent; your \
                     draft is kept"
                );
            }
            map.insert(
                key.clone(),
                crate::app::sending::SendSlot {
                    tag,
                    text: text.to_string(),
                    key: (Some(host_label.clone()), t.id.clone()),
                    done: None,
                },
            );
        }
        let id = t.id.clone();
        (self.spawn_write)(Box::new(move || {
            // EVERY FAILURE KEEPS A WORD THE CHROME READS, AND NAMES THE ROW. `status_is_failure`
            // matches "failed" or "could not", and a bare refusal carries neither — it would be
            // drawn GREEN. The row is named because two sessions losing the same link produced the
            // same host-only sentence, and `record_status` drops a repeat of the newest line, so
            // one of the two answers vanished from the log as well as the screen.
            //
            // AND A LOST LINK IS NOT A FAILED SEND. Only a command that never STARTED sent nothing.
            // Everything past `spawn` — an oversize answer, an IO error, a failed `wait`, a 255 from
            // ssh — leaves the far `session --message` possibly already typed, so those say the fate
            // is unknown and point at the far pane instead of inviting a second copy of the prose.
            // THE ROW, NAMED AND IDENTIFIED, in every one of these. Two rows sharing a display
            // name, or a far refusal that names no row at all ("attached there — type it in that
            // pane"), produced one identical sentence for both — and `record_status` drops a repeat
            // of the newest line, so one answer left no record anywhere. Found by `pmtui-codex`.
            let unknown = |why: &str| {
                Err(format!(
                    "could not reach {host_label} for {row} ({why}) — the message may or may not \
                     have arrived; check the far pane before sending it again"
                ))
            };
            let answered = match agent_manager::remote::fleet::run_delegated_write(&argv) {
                // NEVER RAN: nothing was sent, and only this arm may say so.
                Err(e) if !e.after_spawn => Err(format!(
                    "send failed: could not reach {host_label} for {row} ({e})"
                )),
                Err(e) => unknown(&e.why),
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    // Exit code first: saying "sent" for a refused send is the one outcome that
                    // must never happen here.
                    match (out.code, parse_remote_result(&stdout)) {
                        // THE HOST IS IN THE SUCCESS TOO. Two hosts can each hold an `alpha`
                        // labelled the same way, so the row alone left both successes identical and
                        // `record_status` coalesced them. Found by `pmtui-codex`.
                        (Some(0), detail) => Ok(detail.map_or_else(
                            || format!("delivered to {row} on {host_label}"),
                            |d| with_row_named(&d, &id, &format!("{row} on {host_label}")),
                        )),
                        // AHEAD OF THE FAR SIDE'S OWN WORDS. 255 and `None` are the LINK failing,
                        // so the exit code is not the far command's and a document that parsed
                        // cannot be trusted to be the whole answer.
                        _ if out.ssh_itself_failed() => unknown(out.no_document_reason()),
                        (_, Some(detail)) => Err(format!(
                            "send failed: {}",
                            with_row_named(&detail, &id, &format!("{row} on {host_label}"))
                        )),
                        (_, None) => Err(format!(
                            "send failed: {row} on {host_label} {}",
                            out.no_document_reason()
                        )),
                    }
                }
            };
            if let Ok(mut map) = slot.lock()
                && let Some(entry) = map.get_mut(&key)
            {
                entry.done = Some(answered);
            }
        }));
        Ok(Some(crate::app::sending::Delivered::Dispatched(tag)))
    }
}

/// What a confirmation is about to act on: the row's id and the tmux session name its handler
/// needs.
pub(crate) enum ConfirmTarget {
    /// A row in THIS machine's registry.
    Local {
        id: String,
        session: String,
        /// THE ROW INSTANCE AS IT STOOD WHEN THE CONFIRMATION OPENED, so `y` acts on the row the
        /// human was looking at and not on whatever now answers to that id. `None` for a row no
        /// migration has stamped yet. → `docs/decisions.md`, "a guarded verb compares a row
        /// instance, not a row address".
        instance: Option<String>,
    },
    /// A row another host owns. The name is computed from the listing's own root rather than read
    /// from a registry this machine does not have. `host` must travel with the id to the ACTION:
    /// re-deriving it there found the local namesake.
    Remote {
        host: String,
        id: String,
        session: String,
        /// As `Local::instance`, read from the far listing — so a far host that does not publish
        /// one yet leaves it `None` rather than inventing one here.
        instance: Option<String>,
    },
    /// Selected a moment ago, not in the list now.
    Gone(String),
}

impl App {
    /// Resolve the selected row for a confirmation, FOR EITHER MACHINE.
    ///
    /// A REMOTE ROW IS NOT IN THIS REGISTRY. The shared "find it in `registry.json`" step answers
    /// "gone from the list" for one, which stops the prompt before the delegating action below it
    /// can run — the bug shape the remote invariants name, and the reason `d` could not close a
    /// remote session at all. The far session name is computed (`session_name` is pure) and is
    /// unused on the delegated path anyway, so a host that has not answered yet still confirms.
    pub(crate) fn confirm_target(&self) -> Option<ConfirmTarget> {
        let view = self.selected_view()?;
        let id = view.id.clone();
        if let Some(host) = view.host.clone() {
            let session = self
                .remote_session_root(&host, &id)
                .map(|(_, root)| {
                    agent_manager::tmux::session_name(&id, std::path::Path::new(&root))
                })
                .unwrap_or_else(|| id.clone());
            let instance = self.remote_instance_id(&host, &id);
            return Some(ConfirmTarget::Remote {
                host,
                id,
                session,
                instance,
            });
        }
        let reg = Registry::load(&self.registry_path).unwrap_or_default();
        Some(match reg.projects.iter().find(|p| p.id == id) {
            Some(e) => ConfirmTarget::Local {
                session: agent_manager::tmux::session_name(&e.id, &e.root),
                instance: e.instance_id.clone(),
                id,
            },
            None => ConfirmTarget::Gone(id),
        })
    }
}

/// A far `--create` document's new id and outcome line. `None` when it is not a `session`
/// document, which means that host's pmtui predates the surface.
pub(crate) fn parse_remote_create(stdout: &str) -> Option<RemoteCreate> {
    #[derive(serde::Deserialize)]
    struct Doc {
        command: String,
        id: String,
        state: String,
        detail: String,
    }
    let doc: Doc = serde_json::from_str(stdout.trim()).ok()?;
    (doc.command == "session").then_some(RemoteCreate {
        id: doc.id,
        usage_error: doc.state == "usage_error",
        detail: doc.detail,
    })
}

/// A far `--create` document, as far as the dashboard reads it.
pub(crate) struct RemoteCreate {
    pub(crate) id: String,
    /// The far pmtui could not read the request. This build only sends a spec it wrote itself,
    /// so that is VERSION SKEW (no `--create`, or a spec field it lacks) — told by the document's
    /// `state`, never by its wording.
    pub(crate) usage_error: bool,
    pub(crate) detail: String,
}

/// The [`WriteKey::id`] every far create shares, so one registry holds ONE create in flight.
///
/// A constant rather than anything about the session: the far side mints the id, so at dispatch
/// time there is nothing else to name it by.
pub(crate) const CREATE_SLOT: &str = "create";

impl App {
    /// Settle one dispatched create, acting on the form ONLY while it is still that submission's.
    ///
    /// A late answer must not reach a form the human opened afterwards, so every navigation here is
    /// gated on the open form still carrying this submission's tag. If it does not — dismissed with
    /// `Esc`, or replaced by a second form — the answer is REPORTED and nothing else: no close, no
    /// `select_when_listed`, no destination change. That is why `id` arms the selection inside the
    /// gate rather than beside it.
    /// → `docs/decisions.md`, "a far create holds its form read-only, under a submission tag".
    pub(crate) fn finish_remote_create(
        &mut self,
        tag: u64,
        label: &str,
        detail: String,
        id: Option<String>,
        form_returns: bool,
    ) {
        self.status = detail;
        // ONE READ OF THE MODE decides all three endings, so there is no second borrow that could
        // disagree with the first — and no arm for "it was ours a moment ago", which cannot happen.
        let ours = match &mut self.mode {
            UiMode::Creating(form) if form.submitted == Some(tag) => {
                if form_returns {
                    // UNLOCK IN PLACE. The far side provably wrote nothing, so the human gets their
                    // own text back exactly as the inline path handed it over — not a fresh form.
                    form.submitted = None;
                    None
                } else {
                    Some(form.clone())
                }
            }
            // The form this answer belongs to is gone, or was never this one. Saying so is the
            // whole of the job: no close, no selection, no destination change.
            _ => None,
        };
        let Some(form) = ours else {
            self.record_status();
            return;
        };
        self.mode = UiMode::Normal;
        if let Some(id) = id {
            self.select_when_listed = Some((Some(label.to_string()), id));
        }
        self.finish_create_destination(true, form);
        self.refresh();
    }

    /// `n` aimed at ANOTHER host: that host's own pmtui creates the row (`session --create`),
    /// because one pmtui owns a registry. The form stays open on any refusal, as a local one does,
    /// so a far path is one edit from fixed.
    pub(crate) fn submit_remote_create(
        &mut self,
        form: crate::create_form::CreateForm,
        dir: String,
    ) {
        let Some(label) = form.host.clone() else {
            return;
        };
        let keep = |app: &mut App, form, status: String| {
            app.mode = UiMode::Creating(form);
            app.status = status;
        };
        let Some(host) = self.remote.host_by_label(&label).cloned() else {
            // Told apart as every delegated verb tells them apart: they need different fixes.
            let why = match self.remote.hosts_labelled(&label) {
                0 => format!("{label} is no longer configured"),
                n => format!(
                    "{n} hosts are labelled {label:?} — give each a distinct label in pmtui.json"
                ),
            };
            return keep(self, form, why);
        };
        let Some(registry) = self.remote.snapshot(&host.ssh).registry else {
            return keep(
                self,
                form,
                format!("{label} has not answered yet — try again"),
            );
        };
        let spec = form.spec(std::path::Path::new(&dir));
        // A struct of strings, numbers and enums: serialising it cannot fail.
        let json = serde_json::to_string(&spec).expect("a CreateSpec always serialises");
        // AN AUTOPILOT ROW ASKS THAT HOST TO START ITS PMD: nothing drives the row until one runs,
        // and this keypress is the human's. → `docs/decisions.md`, "a dashboard may ask a far host
        // to start its pmd".
        let start_pmd = spec.tier == Tier::Autopilot;
        // A WRITE, so the answer-loss distinction matters: `run_delegated` maps `Unreached` to its
        // message and DISCARDS `after_spawn`, which reported a lost answer as "could not reach" and
        // invited a human to create a SECOND session over one that had already been made. A create
        // is the least idempotent verb there is — `create_core` reserves a fresh id per call.
        // → `docs/decisions.md`, "a create that may have happened is not a create that failed".
        // ONE CREATE IN FLIGHT PER (SSH TARGET, REGISTRY). The id is FIXED, not the host label:
        // a label is presentation and two configured hosts can share one, which would split a
        // single far registry's gate in two. A create cannot be made idempotent — the far side
        // mints the id — so the gate refusing the second press is the whole of the protection.
        // → `docs/decisions.md`, "a far create holds its form read-only, under a submission tag".
        let key = crate::app::schedule::WriteKey {
            ssh: host.ssh.clone(),
            registry: registry.clone(),
            kind: "create",
            id: CREATE_SLOT.to_string(),
        };
        let writes = std::sync::Arc::clone(&self.sending_writes);
        // ONE LOCK, ONE REFUSAL. An occupied slot and a list that cannot be read at all call for the
        // same thing from the human — the create was not sent, press Enter again — and writing them
        // as two sentences meant two near-identical arms, one of which no test can reach: a poisoned
        // mutex needs a thread that panicked while holding it.
        let tag = match writes.lock() {
            Ok(mut map) if !map.contains_key(&key) => {
                self.next_send_tag = self.next_send_tag.wrapping_add(1);
                map.insert(
                    key.clone(),
                    crate::app::schedule::WriteSlot {
                        tag: self.next_send_tag,
                        select_on_success: None,
                        clear_draft_on_success: None,
                        // WHAT IS BEING MADE, for the quit-time report: the generic line reads
                        // `"{key.id} on {key.ssh}"`, and this key's id is a constant.
                        pending_detail: Some(format!("a session in {dir} on {label}")),
                        done: None,
                    },
                );
                self.next_send_tag
            }
            _ => {
                return keep(
                    self,
                    form,
                    format!("already creating a session on {label}. This one was not sent"),
                );
            }
        };
        // READ-ONLY UNDER ITS TAG from here: the create has crossed and cannot be recalled.
        if let UiMode::Creating(open) = &mut self.mode {
            open.submitted = Some(tag);
        }
        self.status = format!("creating a session on {label}\u{2026}");
        let shown_name = (!spec.name.trim().is_empty()).then(|| spec.name.trim().to_string());
        let label_owned = label.clone();
        (self.spawn_write)(Box::new(move || {
            let mut run = agent_manager::remote::fleet::run_delegated_write(
                &host.create_argv(&registry, &json, start_pmd),
            );
            // An older far pmtui refuses `--start-pmd` as a usage error; send the create once more
            // without it, as `send_session_verb` does. INSIDE THIS ONE WORKER, so the pair is one
            // dispatched unit and the gate covers both halves.
            if start_pmd
                && let Ok(out) = &run
                && out.code == Some(2)
                && is_usage_error(&String::from_utf8_lossy(&out.stdout))
            {
                run = agent_manager::remote::fleet::run_delegated_write(
                    &host.create_argv(&registry, &json, false),
                );
            }
            let label = label_owned;
            let done = match run {
                // SSH'S OWN 255 LEAVES THE FATE UNKNOWN, not undone
                // (`Answer::ssh_itself_failed`), so the words must not promise nothing happened.
                // The form still comes BACK, because 255 is usually a host that is simply down and
                // losing a filled-in form to that is the common cost; only a proven post-spawn loss
                // takes it away.
                Ok(out) if out.ssh_itself_failed() => crate::app::schedule::WriteDone::Created {
                    detail: format!(
                        "{label} {} — it may or may not have created the session; read its list \
                         before trying again",
                        out.no_document_reason()
                    ),
                    id: None,
                    form_returns: true,
                },
                // NOTHING RAN, so the form is safe to hand back for one more try.
                Err(e) if !e.after_spawn => crate::app::schedule::WriteDone::Created {
                    detail: format!("could not reach {label} ({e})"),
                    id: None,
                    form_returns: true,
                },
                // IT RAN AND THE ANSWER WAS LOST, so it may already have made a session and the
                // form must NOT come back: a second try makes a second one.
                Err(e) => crate::app::schedule::WriteDone::Created {
                    detail: format!(
                        "{label} may or may not have created the session ({e}) — read its list \
                         before creating another"
                    ),
                    id: None,
                    form_returns: false,
                },
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    match parse_remote_create(&stdout) {
                        // EXIT 0 IS A SUCCESS WITHOUT A NAME, not a failure. The exit code is the
                        // contract, so a far build that created the session and printed no document
                        // still created it; giving the form back here invited a duplicate. Nothing
                        // is selected, because no id was read.
                        None if out.code == Some(0) => crate::app::schedule::WriteDone::Created {
                            detail: format!(
                                "{label} created the session, but did not say which — read \
                                     its list"
                            ),
                            id: None,
                            form_returns: false,
                        },
                        None => crate::app::schedule::WriteDone::Created {
                            detail: format!("{label} {}", out.no_document_reason()),
                            id: None,
                            form_returns: true,
                        },
                        Some(RemoteCreate {
                            usage_error: true,
                            detail,
                            ..
                        }) => crate::app::schedule::WriteDone::Created {
                            detail: format!(
                                "{label} needs a pmtui update to create sessions (Settings → \
                                 Host updates): {detail}"
                            ),
                            id: None,
                            form_returns: true,
                        },
                        Some(RemoteCreate { detail, .. }) if out.code != Some(0) => {
                            crate::app::schedule::WriteDone::Created {
                                detail: format!("{label}: {detail}"),
                                id: None,
                                form_returns: true,
                            }
                        }
                        Some(RemoteCreate { id, detail, .. }) => {
                            // NAMED AS THE SCREEN WILL DRAW IT once the next poll lists it.
                            let shown = shown_name.unwrap_or_else(|| id.clone());
                            crate::app::schedule::WriteDone::Created {
                                detail: format!(
                                    "{label}: {}",
                                    detail.replacen(
                                        &format!("created {id}"),
                                        &format!("created {shown}"),
                                        1
                                    )
                                ),
                                id: Some(id),
                                form_returns: false,
                            }
                        }
                    }
                }
            };
            if let Ok(mut map) = writes.lock()
                && let Some(slot) = map.get_mut(&key)
                && slot.tag == tag
            {
                slot.done = Some(done);
            }
        }));
    }
}

/// One far directory completion in flight: the host label and text it was asked for, when, and
/// where the answer arrives. `None` on the channel is "no usable answer".
pub(crate) struct FarDirCompletion {
    pub(crate) host: String,
    pub(crate) text: String,
    pub(crate) asked: std::time::Instant,
    pub(crate) answer: std::sync::mpsc::Receiver<Option<crate::path_complete::DirCompletion>>,
}

/// How long one far ask may hold the ONLY slot. Its ssh stops being waited on at
/// `fleet::READ_DEADLINE`, but typing waits on this slot, so it lets go sooner.
pub(crate) const FAR_ASK_MAX: std::time::Duration = std::time::Duration::from_secs(10);

impl App {
    /// The open form whose folder row a FAR host completes, whichever surface holds it.
    ///
    /// BOTH SURFACES, because `CreateForm::refresh_dir_completion` suppresses local completion the
    /// moment a host is named and leaves the answer to this ask — so a surface this misses offers
    /// NO completion at all on a far folder, not merely a slower one. Measured: the `3` Scheduler
    /// form aimed at a far host completed nothing, because it lives beside the mode rather than in
    /// it. The two modes are exclusive, so there is no contest between them; an ask outstanding
    /// across a switch still has to match host AND text to apply.
    fn far_completing_form(&mut self) -> Option<&mut crate::create_form::CreateForm> {
        if matches!(self.mode, UiMode::Schedule) {
            return self.schedule.form.as_mut().map(|open| &mut open.form);
        }
        match &mut self.mode {
            UiMode::Creating(form) => Some(form),
            _ => None,
        }
    }

    /// Collect a far directory completion, then ask for the next one the open form wants.
    ///
    /// ON A THREAD, because it is one ssh round trip and the frame must not wait for it. A failed
    /// or older far build answers with nothing, which settles that text: the form stops asking
    /// until the text changes, so an unreachable host is not asked every frame. An ask older than
    /// [`FAR_ASK_MAX`] settles its text the same way and frees the slot.
    /// Its ssh is a read under `fleet::READ_DEADLINE`, which stops waiting on it too.
    pub(crate) fn tend_far_dir_completion(&mut self) {
        if let Some(ask) = &self.far_dir_completion {
            let answer = match ask.answer.try_recv() {
                Ok(answer) => answer,
                Err(std::sync::mpsc::TryRecvError::Empty) if ask.asked.elapsed() < FAR_ASK_MAX => {
                    return;
                }
                // Timed out, or the thread is gone: either way, no answer for this text.
                Err(_) => None,
            };
            let (host, text) = (ask.host.clone(), ask.text.clone());
            let completion = answer.unwrap_or_default();
            if let Some(form) = self.far_completing_form() {
                form.apply_far_completion(&host, &text, completion);
            }
            self.far_dir_completion = None;
        }
        let Some((label, text)) = self
            .far_completing_form()
            .and_then(|form| form.far_completion_wanted())
            .map(|(label, text)| (label.to_string(), text.to_string()))
        else {
            return;
        };
        // A shared or removed label is refused when the form submits; here it just offers nothing.
        let Some(host) = self.remote.host_by_label(&label) else {
            return;
        };
        let argv = host.complete_dir_argv(&text);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let answer = agent_manager::remote::fleet::run_delegated_read(&argv)
                .ok()
                .and_then(|out| parse_far_completion(&String::from_utf8_lossy(&out.stdout)));
            let _ = tx.send(answer);
        });
        self.far_dir_completion = Some(FarDirCompletion {
            host: label,
            text,
            asked: std::time::Instant::now(),
            answer: rx,
        });
    }
}

/// The `completion` from `pmtui session --complete-dir --json`, bounded HERE: the answer is
/// another machine's, and a write-time bound is not a control. A name that could not be one
/// directory entry, or that would draw differently from what it holds, is dropped rather than
/// drawn; a base that is not absolute, or that would draw falsely, refuses the whole answer.
pub(crate) fn parse_far_completion(stdout: &str) -> Option<crate::path_complete::DirCompletion> {
    let doc: serde_json::Value = serde_json::from_str(stdout).ok()?;
    if doc.get("command")?.as_str()? != "session" {
        return None;
    }
    let mut c: crate::path_complete::DirCompletion =
        serde_json::from_value(doc.get("completion")?.clone()).ok()?;
    let clean = |s: &str| {
        !s.is_empty()
            && s.len() <= 255
            && s != "."
            && s != ".."
            && !s.contains('/')
            && s.chars().all(draws_as_itself)
    };
    if !c.base.is_absolute() || !c.base.to_string_lossy().chars().all(draws_as_itself) {
        return None;
    }
    c.options.retain(|name| clean(name));
    c.options.truncate(crate::path_complete::MAX_OPTIONS);
    // A tail may end in the one separator a unique match earns, and nowhere else.
    if let Some(t) = &c.tail
        && !clean(t.strip_suffix('/').unwrap_or(t))
    {
        c.tail = None;
    }
    Some(c)
}

/// False for a character that draws as something else or as nothing: a control, or a bidi or
/// zero-width format character, which could show one path while the field holds another.
fn draws_as_itself(c: char) -> bool {
    !c.is_control()
        && !matches!(
            c,
            '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}'
        )
}
