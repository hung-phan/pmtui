//! What the local dashboard knows about every remote host, and the thread that keeps it fresh.
//!
//! SSH NEVER RUNS ON THE RENDER PATH: one handshake outlasts a frame, and an unreachable host
//! would block for [`CONNECT_TIMEOUT_S`]. Each host gets one poll thread; the UI reads only the
//! last answer left behind.
//!
//! An unreachable host is a STATE, not an error — the normal condition of a shut laptop. A
//! snapshot keeps its previous sessions beside the failure, because a row that vanished on a
//! dropped connection would read as a session that ended.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::remote::host::{CONNECT_TIMEOUT_S, RemoteHost};
use crate::scheduler::ScheduleEntry;
use crate::view::SessionSummary;

/// How often each host is asked for its session list.
///
/// Was 5s, when every poll paid a whole ssh handshake. With the connection shared
/// (`host::multiplex`) a listing costs ~0.1s measured, so the interval is now about how fresh a
/// row should be rather than about what a handshake costs.
pub const POLL_INTERVAL: Duration = Duration::from_secs(2);

/// Two polls plus the timeout, so one slow poll does not flicker a host to stale.
pub const STALE_AFTER: Duration =
    Duration::from_secs(2 * POLL_INTERVAL.as_secs() + CONNECT_TIMEOUT_S as u64);

/// The last thing a host said, and when.
#[derive(Debug, Clone, Default)]
pub struct HostSnapshot {
    /// From the last SUCCESSFUL listing, kept across a failure: a shut laptop has not ended its
    /// sessions.
    pub sessions: Vec<SessionSummary>,
    /// Why the last attempt failed, when it did. `None` means the last attempt succeeded.
    pub error: Option<String>,
    /// When the last SUCCESSFUL listing landed. `None` until one ever has.
    pub fetched: Option<Instant>,
    /// So a first frame says "connecting" rather than "no sessions", which would be a claim.
    pub probed: bool,
    /// As the host itself reported it. A delegated verb must name it: otherwise a host on a
    /// non-default registry has the action applied to the wrong fleet.
    pub registry: Option<String>,
    /// The tmux sessions the far server listed in the SAME round trip as the listing, or `None`
    /// when it could not be asked.
    ///
    /// `None` IS NOT "NONE OF THEM". A host whose tmux did not answer must read as unknown, not as
    /// a fleet of dead panes — telling a running session it was offline is the failure this module
    /// has already shipped twice. Kept across a failed poll for the same reason `sessions` is.
    pub panes: Option<BTreeSet<String>>,
}

impl HostSnapshot {
    /// Whether the newest reading is too old to present as current.
    pub fn is_stale(&self, now: Instant) -> bool {
        match self.fetched {
            None => self.probed,
            Some(at) => now.duration_since(at) > STALE_AFTER,
        }
    }

    /// The one-line condition for the UI: `None` when all is well.
    pub fn trouble(&self, now: Instant) -> Option<&str> {
        if !self.probed {
            return Some("connecting");
        }
        if let Some(e) = &self.error {
            return Some(e);
        }
        if self.is_stale(now) {
            return Some("stale");
        }
        None
    }
}

/// One remote pane's last capture, for the preview.
#[derive(Debug, Clone, Default)]
pub(super) struct PreviewSlot {
    pub(super) text: Option<String>,
    pub(super) at: Option<Instant>,
    /// Without this, a cache miss spawns a thread every frame and the ssh connections pile up
    /// faster than they finish.
    pub(super) inflight: bool,
    /// THE FAR TMUX ANSWERED, AND SAID THERE IS NO SUCH PANE — told from an unreachable host by
    /// the exit code, never by the empty capture both produce. See [`Capture`].
    ///
    /// Meaningless on its own: read it only with `answered_at`, which says whether it is an answer
    /// at all and how old it is.
    pub(super) gone: bool,
    /// WHEN THE FAR TMUX LAST SAID SOMETHING about this pane — text, or a refusal. `None` until it
    /// has. Distinct from `at`, which is the retry clock and advances on a FAILED capture too: an
    /// unreachable host must not look like a fresh answer, or it outranks a pane set that did
    /// answer. See the match in [`RemoteFleet::preview`].
    pub(super) answered_at: Option<Instant>,
    /// The last capture ran past [`SSH_ANSWER_MAX`]: the host answered, the pane is too big to
    /// read, and saying "loading" or keeping the older text would hide that.
    pub(super) too_large: bool,
}

/// One far JOB's transcript, fetched once and then kept.
///
/// UNLIKE A PANE CAPTURE THIS HAS NO TTL ON A SUCCESS. The preview asks for it only when the far
/// pane is GONE, and a job that has ended never writes to its log again — so a second fetch could
/// only return the same bytes, at the price of another ssh round trip every `PREVIEW_TTL` for as
/// long as the row stays selected. `at` is therefore a RETRY clock for the answers that are not
/// final (a host that could not be reached, or a job whose log is not written yet), and
/// [`RemoteFleet::job_log`] stops asking once it holds text.
#[derive(Debug, Clone, Default)]
pub(super) struct JobLogSlot {
    pub(super) text: Option<String>,
    /// The host ANSWERED, whatever it said. Distinguishes "no transcript there" from "nobody has
    /// asked yet", which the preview must word differently.
    pub(super) answered: bool,
    /// Without this a cache miss spawns a thread every frame, as it would for a pane.
    pub(super) inflight: bool,
    pub(super) at: Option<Instant>,
}

/// What a far job's transcript fetch has to say, for the preview that words each case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobLog {
    /// Nobody has asked yet, or the ask is in flight. NOT "there is none".
    Loading,
    /// The host answered with this job's transcript.
    Text(String),
    /// The host answered and this job has no transcript: it reported nothing, or the far build is
    /// too old to have the verb. Both are "nothing to show", and neither is a failure to report.
    Nothing,
}

/// How long before a far job transcript that could NOT be read is asked for again. Longer than
/// `PREVIEW_TTL` because this spawns a process on the far host rather than capturing a pane, and
/// the thing it reads does not change.
const JOB_LOG_RETRY: Duration = Duration::from_secs(5);

/// The most bytes a far host's job transcript may weigh, before `serde_json` walks it. A rendered
/// transcript tail is bounded by the far side's own line count; this refuses a flood.
pub(super) const MAX_JOB_LOG_BYTES: usize = 1024 * 1024;

/// How long a remote pane's capture is reused before the next draw re-fetches it.
///
/// Was 4s, which made a remote transcript ten times staler than a local one (400ms) and felt
/// laggy to watch. A capture over the SHARED connection measured ~0.1s, so this is now the local
/// TTL plus a margin for the round trip rather than a budget for a handshake. Still well above
/// the frame rate, so the extra animation frames reuse the cache as they do locally.
pub const PREVIEW_TTL: Duration = Duration::from_millis(700);

/// How many rows of a remote pane to capture.
const PREVIEW_LINES: u16 = 200;

/// Every configured remote host's latest snapshot, shared with the poll threads.
#[derive(Debug, Clone, Default)]
pub struct RemoteFleet {
    hosts: Vec<RemoteHost>,
    snapshots: Arc<Mutex<BTreeMap<String, HostSnapshot>>>,
    previews: Arc<Mutex<BTreeMap<String, PreviewSlot>>>,
    /// Each far job's transcript, keyed `(ssh, id)`. Filled ONLY by a focused preview whose far
    /// pane is gone, so a fleet nobody is looking at pays nothing for this existing.
    job_logs: Arc<Mutex<BTreeMap<String, JobLogSlot>>>,
    /// Replies each host is offering, from its last successful `--outbox`. UNAUTHENTICATED until
    /// `collect::plan` matches them against this dashboard's own invitations.
    replies: Arc<Mutex<BTreeMap<String, Vec<crate::message::OutboxReply>>>>,
    /// Whether to ask for outboxes AT ALL.
    ///
    /// OFF UNTIL THIS DASHBOARD HOLDS AN INVITATION, which is almost always. A fleet with no
    /// cross-host conversation in flight would otherwise pay a third ssh round trip per host per
    /// poll, for ever, to be told nothing — and the dashboard can answer "do I hold one?" from
    /// local files for free.
    collect: Arc<std::sync::atomic::AtomicBool>,
    /// `(ssh, token)` the dashboard has delivered and wants dropped on the far host. Drained by
    /// the poll thread, because an ack is an ssh write and must not sit on the render path.
    acks: Arc<Mutex<Vec<(String, String)>>>,
}

/// The reply-channel state one poll thread needs, so `poll` keeps two arguments instead of five.
pub(crate) struct ReplyMail {
    pub(crate) replies: Arc<Mutex<BTreeMap<String, Vec<crate::message::OutboxReply>>>>,
    pub(crate) collect: Arc<std::sync::atomic::AtomicBool>,
    pub(crate) acks: Arc<Mutex<Vec<(String, String)>>>,
}

impl RemoteFleet {
    /// One poll thread per host. No hosts configured ⇒ no threads, so a local-only dashboard
    /// pays nothing for this existing.
    pub fn spawn(hosts: Vec<RemoteHost>) -> Self {
        let fleet = Self {
            hosts: hosts.clone(),
            snapshots: Arc::new(Mutex::new(BTreeMap::new())),
            previews: Arc::new(Mutex::new(BTreeMap::new())),
            job_logs: Arc::new(Mutex::new(BTreeMap::new())),
            replies: Arc::new(Mutex::new(BTreeMap::new())),
            collect: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            acks: Arc::new(Mutex::new(Vec::new())),
        };
        Self::ensure_control_dir();
        for host in hosts {
            Self::poll(
                Arc::clone(&fleet.snapshots),
                Arc::clone(&fleet.previews),
                ReplyMail {
                    replies: Arc::clone(&fleet.replies),
                    collect: Arc::clone(&fleet.collect),
                    acks: Arc::clone(&fleet.acks),
                },
                host,
            );
        }
        fleet
    }

    /// The fleet with NO POLL THREAD, for a test that seeds what it wants read. Not quite the same
    /// fleet: `spawn` also makes the ssh control directory, which nothing here needs because the
    /// only ssh a test runs goes through a stub or an unresolvable name.
    ///
    /// A spawned fleet races every such test: the thread runs real ssh and then assigns
    /// `HostSnapshot::panes` with a stamp NEWER than any seed the test wrote, and `pane_gone`
    /// takes the newer answer — so "nothing is known about this pane yet" held only while the
    /// thread had not answered, and a loaded CI runner let it answer first. It also means a unit test shells out to `ssh` against
    /// whatever its host names, which on a developer's own machine can be a real box.
    ///
    /// Not `#[cfg(test)]`: the tests that need it live in the `pmtui` BINARY, which is a separate
    /// crate from this library. `debug_assertions` keeps it out of a release build, the same gate
    /// `seed_for_test` uses.
    #[cfg(any(test, debug_assertions))]
    pub fn idle_for_test(hosts: Vec<RemoteHost>) -> Self {
        Self {
            hosts,
            ..Default::default()
        }
    }

    /// ssh will not create its own `ControlPath` directory, and a missing one costs the
    /// multiplexing silently. Made here because this is where the first ssh of the process is
    /// about to run; a failure is ignored, since the only consequence is a slower connection.
    fn ensure_control_dir() {
        let _ = std::fs::create_dir_all(crate::remote::host::control_dir());
    }

    /// Fold one capture outcome into its slot.
    ///
    /// TWO CLOCKS, AND CONFUSING THEM RE-OPENS THE BUG THIS FUNCTION EXISTS FOR. `at` is the RETRY
    /// clock and moves on EVERY attempt, a failed one included, or an unreachable host would be
    /// re-asked on every frame. `answered_at` is when the far tmux last SAID something, so a
    /// failure must not touch it — nor `gone`, nor `text`.
    ///
    /// `slot.gone = matches!(outcome, NoPane)` ran unconditionally before, which made an ssh
    /// outage ERASE an established refusal and then pose as a fresh "present" on the strength of
    /// old text, for as long as the outage lasted — redrawing a dead pane's transcript, which is
    /// the very bug the preview's `gone` arm had just fixed.
    ///
    /// SEPARATE FROM THE THREAD so this discipline is testable without a real ssh: an outage is
    /// the case that matters and the one a unit test could not otherwise reach.
    pub(super) fn apply_capture(slot: &mut PreviewSlot, outcome: &Capture, asked: Instant) {
        match outcome {
            // A failed capture keeps the previous text: a pane that could not be read has not
            // gone blank, and blanking it reads as an agent that stopped.
            Capture::Text(text) => {
                slot.text = Some(text.clone());
                slot.gone = false;
                slot.too_large = false;
                slot.answered_at = Some(asked);
            }
            Capture::NoPane => {
                slot.gone = true;
                slot.too_large = false;
                slot.answered_at = Some(asked);
            }
            // SAYS NOTHING ABOUT WHETHER THE PANE EXISTS, so `gone` and both clocks are untouched.
            Capture::TooLarge => slot.too_large = true,
            Capture::Unreachable => {}
        }
        slot.at = Some(Instant::now());
    }

    /// Detached, so the dashboard can exit while a poll waits out an unreachable host.
    fn poll(
        snapshots: Arc<Mutex<BTreeMap<String, HostSnapshot>>>,
        previews: Arc<Mutex<BTreeMap<String, PreviewSlot>>>,
        mail: ReplyMail,
        host: RemoteHost,
    ) {
        // Whether a push channel is already running for this host. One at a time, cleared by the
        // channel thread itself when it ends.
        let channel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        // The channel's ssh child, so THIS thread can end it. The channel thread cannot: it blocks
        // reading from a far side that says nothing while no reply is waiting.
        let running: Arc<Mutex<Option<std::process::Child>>> = Arc::new(Mutex::new(None));
        std::thread::spawn(move || {
            loop {
                // AS OLD AS THE MOMENT WE ASKED, not the moment the answer landed. `pane_gone`
                // weighs this against a capture's stamp, and the round trip is ~0.1s warm but up
                // to `CONNECT_TIMEOUT_S` cold — so a completion stamp would let a set taken
                // BEFORE a pane existed outrank a capture that had already seen the agent.
                let asked = Instant::now();
                // THE POLL ADDS THE JOBS, not `fetch_document`: `message --to x@host` reads that
                // too, and a job must never look addressable.
                let outcome = fetch_document(&host).map(|mut answer| {
                    // A JOBS READ THAT COULD NOT BE ASKED KEEPS THE LAST JOB ROWS: silence is not
                    // absence, the rule `apply_listing` keeps for the whole listing.
                    let jobs = fetch_jobs(&host).unwrap_or_else(|| {
                        snapshots
                            .lock()
                            .ok()
                            .and_then(|map| map.get(&host.ssh).map(known_jobs))
                            .unwrap_or_default()
                    });
                    add_jobs(&mut answer.sessions, jobs);
                    answer
                });
                // Only an ANSWER lists the sessions; a failed poll keeps them, and their previews.
                let listed = outcome.as_ref().ok().map(|a| a.sessions.clone());
                if let Ok(mut map) = snapshots.lock() {
                    apply_listing(map.entry(host.ssh.clone()).or_default(), outcome, asked);
                }
                if let (Some(listed), Ok(mut map)) = (listed, previews.lock()) {
                    evict_previews(&mut map, &host.ssh, &listed);
                }
                // THE REPLY LEGS, after the listing and on the SAME held-open connection.
                drain_reply_mail(&host, &mail);
                // AND THE PUSH CHANNEL, which is what makes a reply arrive in well under a poll.
                // It BLOCKS for as long as the far side keeps it open, so it is started on its own
                // thread and only while this dashboard holds an invitation. One at a time per
                // host: `channel` is the guard, and it is cleared when the thread ends, so a far
                // side that drops the connection is reconnected on the next poll — while one that
                // REFUSED keeps the guard set for the rest of the invitation, so a host whose
                // pmtui has no `serve` costs one ssh exec and not one per interval. The poll keeps
                // running underneath — the channel only makes it sooner.
                if tend_serve_channel(
                    mail.collect.load(std::sync::atomic::Ordering::Relaxed),
                    &channel,
                    &running,
                ) {
                    start_serve_channel(&host, &mail, &channel, &running);
                }
                std::thread::sleep(POLL_INTERVAL);
            }
        });
    }

    /// Start polling one more host. Each thread owns a single host, so adding a host is adding a
    /// thread; respawning the fleet would leak every existing one.
    pub fn add(&mut self, host: RemoteHost) {
        Self::ensure_control_dir();
        Self::poll(
            Arc::clone(&self.snapshots),
            Arc::clone(&self.previews),
            ReplyMail {
                replies: Arc::clone(&self.replies),
                collect: Arc::clone(&self.collect),
                acks: Arc::clone(&self.acks),
            },
            host.clone(),
        );
        self.hosts.push(host);
    }

    /// Stop showing a host's sessions.
    ///
    /// ITS POLL THREAD IS NOT STOPPED. A thread owns one host for the process's life, and the
    /// alternative — a stop flag per host — would be a second piece of state that can disagree
    /// with this list. Dropping the host is what takes its rows off the screen; the orphaned
    /// thread then writes a snapshot nothing reads, and `hosts` is hand-sized, so that is the
    /// cheaper trade. Its snapshot goes too, or re-adding the host would show stale rows as
    /// current.
    pub fn forget(&mut self, ssh: &str) {
        self.hosts.retain(|h| h.ssh != ssh);
        if let Ok(mut map) = self.snapshots.lock() {
            map.remove(ssh);
        }
        if let Ok(mut map) = self.previews.lock() {
            evict_previews(&mut map, ssh, &[]);
        }
    }

    /// Change what a host is CALLED on screen. The fleet's own copy is the one a frame reads, so
    /// the preferences alone are not enough.
    pub fn relabel(&mut self, ssh: &str, label: Option<String>) {
        if let Some(host) = self.hosts.iter_mut().find(|h| h.ssh == ssh) {
            host.label = label;
        }
    }

    /// The configured hosts, in the order the human listed them.
    pub fn hosts(&self) -> &[RemoteHost] {
        &self.hosts
    }

    /// The one host carrying `label`, or `None` when none does — OR WHEN MORE THAN ONE DOES.
    ///
    /// `RemoteHost::display` is the key every row, verb, attach and preview is matched on, and
    /// nothing stops two configured hosts sharing it. Resolving with `find` sent everything aimed
    /// at the second host's rows to the FIRST: a delegated `d` is `--remove --yes` over there, `s`
    /// types a human's prose into the wrong machine's pane, `Enter` attaches to the wrong
    /// terminal, and the preview draws one host's transcript under the other's title. A collision
    /// has no correct reading, so this answers NOTHING and each caller says so in its own words.
    ///
    /// ONE RESOLVER, because the first cut of this guard fixed one of the five callers while its
    /// decision entry claimed the verb was safe — which is worse than the bug, since the next
    /// reader trusts the entry. Found by review. → `docs/decisions.md`.
    pub fn host_by_label(&self, label: &str) -> Option<&RemoteHost> {
        let mut matching = self.hosts.iter().filter(|h| h.display() == label);
        let first = matching.next()?;
        matching.next().is_none().then_some(first)
    }

    /// How many configured hosts carry `label`. For the caller that tells "no such host" from
    /// "two hosts with one name" in its status line.
    pub fn hosts_labelled(&self, label: &str) -> usize {
        self.hosts.iter().filter(|h| h.display() == label).count()
    }

    /// Whether any host is configured at all.
    pub fn is_empty(&self) -> bool {
        self.hosts.is_empty()
    }

    /// The last capture of a remote pane, fetching one in the BACKGROUND when stale.
    ///
    /// NEVER BLOCKS: the first look returns `None` (the caller says "loading") and the capture
    /// appears a moment later.
    pub fn preview(&self, host: &RemoteHost, session: &str) -> Option<String> {
        let key = format!("{}\0{session}", host.ssh);
        let mut map = self.previews.lock().ok()?;
        let slot = map.entry(key.clone()).or_default();
        let stale = slot
            .at
            .is_none_or(|at| Instant::now().duration_since(at) > PREVIEW_TTL);
        if stale && !slot.inflight {
            slot.inflight = true;
            let (host, session) = (host.clone(), session.to_string());
            let previews = Arc::clone(&self.previews);
            std::thread::spawn(move || {
                // Stamped BEFORE the round trip, for the reason `poll` stamps `fetched` early.
                let asked = Instant::now();
                let outcome = capture(&host, &session);
                if let Ok(mut map) = previews.lock() {
                    let slot = map.entry(key).or_default();
                    slot.inflight = false;
                    RemoteFleet::apply_capture(slot, &outcome, asked);
                }
            });
        }
        slot.text.clone()
    }

    /// One far JOB's transcript, fetching it in the BACKGROUND on the first ask.
    ///
    /// NEVER BLOCKS, exactly as [`RemoteFleet::preview`] does not: the first look answers
    /// [`JobLog::Loading`] and the text appears a moment later.
    ///
    /// CALLED ONLY FROM A FOCUSED PREVIEW WHOSE FAR PANE IS GONE. That is what makes this cheap
    /// enough to do at all — one ssh round trip per finished job a human actually looks at, rather
    /// than a transcript per row per poll. A running far job needs none of it, because its pane is
    /// still there and the capture already shows the same bytes.
    ///
    /// ONCE IT HOLDS TEXT IT STOPS ASKING: a job that has ended never writes to its log again. See
    /// [`JobLogSlot`].
    pub fn job_log(&self, host: &RemoteHost, id: &str, registry: &str) -> JobLog {
        let key = format!("{}\0{id}", host.ssh);
        let Ok(mut map) = self.job_logs.lock() else {
            return JobLog::Loading;
        };
        let slot = map.entry(key.clone()).or_default();
        // A NON-EMPTY ANSWER IS FINAL. Only a failure or a not-yet-written log is retried, and
        // then on its own slower clock.
        let settled = slot.text.is_some();
        let stale = slot
            .at
            .is_none_or(|at| Instant::now().duration_since(at) > JOB_LOG_RETRY);
        if !settled && stale && !slot.inflight {
            slot.inflight = true;
            let (host, id, registry) = (host.clone(), id.to_string(), registry.to_string());
            let logs = Arc::clone(&self.job_logs);
            std::thread::spawn(move || {
                // Stamped BEFORE the round trip, for the reason `preview` stamps `at` early: a
                // 30-second `READ_DEADLINE` must not let the retry clock fire mid-flight.
                let asked = Instant::now();
                let text = fetch_job_log(&host, &id, &registry);
                if let Ok(mut map) = logs.lock() {
                    let slot = map.entry(key).or_default();
                    slot.inflight = false;
                    slot.at = Some(asked);
                    // ANSWERED EVEN WHEN THERE IS NOTHING, so the preview can stop saying
                    // "loading" about a job that simply reported nothing.
                    if let Some(text) = text {
                        slot.answered = true;
                        slot.text = (!text.is_empty()).then_some(text);
                    }
                }
            });
        }
        match (&slot.text, slot.answered) {
            (Some(text), _) => JobLog::Text(text.clone()),
            (None, true) => JobLog::Nothing,
            (None, false) => JobLog::Loading,
        }
    }

    /// Did this pane's last capture run past the size bound? → `docs/decisions.md`, "a pane too
    /// large to read says so".
    pub fn preview_too_large(&self, host: &RemoteHost, session: &str) -> bool {
        let key = format!("{}\0{session}", host.ssh);
        self.previews
            .lock()
            .is_ok_and(|map| map.get(&key).is_some_and(|slot| slot.too_large))
    }

    /// Has the far tmux told us this pane does not exist?
    ///
    /// Read ONLY to choose what an empty preview says, and deliberately not from the listing's own
    /// `live` flag: that needs the far side's socket (`message_cli::run_list`, which falls back to
    /// `DEFAULT_SOCKET` and so cannot answer for a host on another one), and
    /// an ssh command never has, so it arrives `false` for every row — including a running one.
    /// Measured against a real host: a session whose pane was visibly rendering its transcript was
    /// reported `live: false`. The capture this preview already runs is the only answer that
    /// crosses with the truth in it.
    pub fn pane_gone(&self, host: &RemoteHost, session: &str) -> bool {
        // TWO SOURCES ANSWER THIS, AND THE NEWER ONE WINS — neither outranks the other by kind,
        // because both are positive evidence and both go stale. A fixed order is wrong in one
        // direction or the other: the pane set says "gone" about a live pane whenever it is KEPT
        // across a failed poll (see `HostSnapshot::panes` — and the far `pmtui` can fail `--list`
        // while the far `tmux` still captures, since they are different programs) or whenever a
        // pane STARTED since it was taken, which is every resume, restart and fork; while this
        // row's capture is the stale one just after a poll contradicts it. The assignment site
        // says the caution belongs in the reader, and this is the reader `App::refresh` is not.
        // → `docs/decisions.md`, "an absent pane outranks the capture that was kept for a failed
        // read".
        let key = format!("{}\0{session}", host.ssh);
        // `answered_at`, NEVER `at`: `at` is the retry clock and advances on an UNREACHABLE
        // capture too, which concludes nothing about the pane. Reading `at` here let an ssh
        // outage present stale text as a fresh "present" and outrank a pane set that did answer —
        // which redrew a dead pane's transcript for the whole outage.
        let capture = self.previews.lock().ok().and_then(|map| {
            map.get(&key)
                .and_then(|slot| slot.answered_at.map(|at| (at, slot.gone)))
        });
        let poll = self.snapshots.lock().ok().and_then(|map| {
            map.get(&host.ssh).and_then(|slot| {
                // `None` is not known, and not known is PRESENT.
                let panes = slot.panes.as_ref()?;
                Some((slot.fetched?, !panes.contains(session)))
            })
        });
        match (capture, poll) {
            (Some((c_at, c_gone)), Some((p_at, p_gone))) => {
                if c_at >= p_at {
                    c_gone
                } else {
                    p_gone
                }
            }
            (Some((_, gone)), None) | (None, Some((_, gone))) => gone,
            // Nothing has answered yet, so the row is not known — and not known is PRESENT. This
            // is what keeps a newly selected row on "loading" rather than declaring it dead.
            (None, None) => false,
        }
    }

    /// The tmux sessions this host last listed, or `None` when it could not be asked — which is
    /// why a row reads nothing rather than "offline" in that case.
    pub fn panes(&self, host: &str) -> Option<BTreeSet<String>> {
        self.snapshots
            .lock()
            .ok()
            .and_then(|map| map.get(host).and_then(|slot| slot.panes.clone()))
    }

    /// Does this host's own tmux say the session's pane is THERE? `None` when it could not be
    /// asked.
    pub fn pane_live(&self, host: &str, session: &str) -> Option<bool> {
        self.panes(host).map(|panes| panes.contains(session))
    }

    /// Seed a host's known pane set, as if one poll had asked its tmux.
    #[cfg(any(test, debug_assertions))]
    pub fn seed_panes_for_test(&self, ssh: &str, panes: &[&str]) {
        if let Ok(mut map) = self.snapshots.lock() {
            let slot = map.entry(ssh.to_string()).or_default();
            slot.panes = Some(panes.iter().map(|s| (*s).to_string()).collect());
            // A real poll stamps this, and `pane_gone` weighs the set by its age, so a set with
            // no stamp would be an answer no reader counts.
            slot.fetched = Some(Instant::now());
        }
    }

    /// Seed a host's snapshot as if a poll had answered, for tests that must get past the
    /// "has not answered yet" guard without a reachable host.
    #[cfg(any(test, debug_assertions))]
    pub fn seed_for_test(&self, ssh: &str, registry: &str, sessions: Vec<SessionSummary>) {
        if let Ok(mut map) = self.snapshots.lock() {
            let slot = map.entry(ssh.to_string()).or_default();
            slot.probed = true;
            slot.registry = Some(registry.to_string());
            slot.sessions = sessions;
            slot.fetched = Some(Instant::now());
        }
    }

    /// Seed one pane as DECLARED GONE by the far tmux, as if a capture had come back refused.
    #[cfg(any(test, debug_assertions))]
    pub fn seed_pane_gone_for_test(&self, ssh: &str, session: &str) {
        if let Ok(mut map) = self.previews.lock() {
            let slot = map.entry(format!("{ssh}\0{session}")).or_default();
            slot.gone = true;
            slot.at = Some(Instant::now());
            slot.answered_at = Some(Instant::now());
        }
    }

    /// Seed one pane's last capture as too large to read.
    #[cfg(any(test, debug_assertions))]
    pub fn seed_preview_too_large_for_test(&self, ssh: &str, session: &str) {
        if let Ok(mut map) = self.previews.lock() {
            let slot = map.entry(format!("{ssh}\0{session}")).or_default();
            Self::apply_capture(slot, &Capture::TooLarge, Instant::now());
        }
    }

    /// Seed one pane's last capture, as if the background fetch had landed. The fetch is a
    /// thread, so a renderer's first look at a real host always says "loading"; this is how a
    /// test reaches the frame AFTER that.
    #[cfg(any(test, debug_assertions))]
    pub fn seed_preview_for_test(&self, ssh: &str, session: &str, text: &str) {
        if let Ok(mut map) = self.previews.lock() {
            let slot = map.entry(format!("{ssh}\0{session}")).or_default();
            slot.text = Some(text.to_string());
            slot.at = Some(Instant::now());
            // Text IS an answer, so the answer clock moves with it.
            slot.answered_at = Some(Instant::now());
        }
    }

    /// Seed one far job's transcript, as if the background fetch had landed. The real fetch is a
    /// thread, so a renderer's first look at a real host always says "loading"; this is how a test
    /// reaches the frame AFTER that.
    ///
    /// `text` EMPTY seeds the answered-with-nothing case, which is a different sentence on the
    /// panel from "loading" and is otherwise unreachable without a far host.
    #[cfg(any(test, debug_assertions))]
    pub fn seed_job_log_for_test(&self, ssh: &str, id: &str, text: &str) {
        if let Ok(mut map) = self.job_logs.lock() {
            let slot = map.entry(format!("{ssh}\0{id}")).or_default();
            slot.answered = true;
            slot.text = (!text.is_empty()).then(|| text.to_string());
            slot.at = Some(Instant::now());
        }
    }

    /// Has this far job's transcript been asked for? For the test that must prove the ask happens
    /// ONLY for a focused row whose far pane is gone — a count a rendered frame cannot show.
    #[cfg(any(test, debug_assertions))]
    pub fn job_log_asked_for_test(&self, ssh: &str, id: &str) -> bool {
        self.job_logs
            .lock()
            .is_ok_and(|map| map.contains_key(&format!("{ssh}\0{id}")))
    }

    /// Backdate a host's last successful fetch so its snapshot reads STALE.
    ///
    /// For the outage case, which is otherwise unreachable in a test: a failed poll KEEPS the
    /// previous sessions, so what a reader sees during an outage is fresh-looking rows with an old
    /// `fetched` stamp. Seeding alone cannot produce that, because `seed_for_test` stamps `now`.
    #[cfg(any(test, debug_assertions))]
    pub fn mark_stale_for_test(&self, ssh: &str) {
        if let Ok(mut map) = self.snapshots.lock() {
            let slot = map.entry(ssh.to_string()).or_default();
            slot.probed = true;
            // One second past the bound, so the test does not sit on the boundary.
            slot.fetched = Instant::now().checked_sub(STALE_AFTER + Duration::from_secs(1));
        }
    }

    /// Whether a preview fetch has ANSWERED for this pane yet.
    ///
    /// FOR ORDERING A TEST AGAINST THE FETCH THREAD, which is the only way to seed a preview
    /// deterministically: the first draw STARTS a background capture, and whichever of it and
    /// `seed_preview_for_test` writes last wins. A test that seeds first passes only while the
    /// fetch is still in flight — on a fast machine it is not, and the stub's own answer is drawn
    /// instead. Wait for this, THEN seed, and nothing can overwrite: the slot is fresh, so no
    /// second fetch starts within `PREVIEW_TTL`.
    #[cfg(any(test, debug_assertions))]
    pub fn preview_answered_for_test(&self, ssh: &str, session: &str) -> bool {
        self.previews.lock().is_ok_and(|map| {
            map.get(&format!("{ssh}\0{session}"))
                .is_some_and(|s| s.at.is_some())
        })
    }

    /// Ask the poll threads to collect outboxes, or stop.
    ///
    /// CALLED EVERY REFRESH with "do I hold an open invitation?", so it must be cheap and
    /// idempotent — the dashboard answers that from local files, and a fleet with no cross-host
    /// conversation in flight never pays for the extra round trip.
    pub fn set_collecting(&self, on: bool) {
        self.collect.store(on, std::sync::atomic::Ordering::Relaxed);
    }

    /// What `host` was last offering. Replaced whole on every successful collection.
    pub fn replies(&self, ssh: &str) -> Vec<crate::message::OutboxReply> {
        self.replies
            .lock()
            .ok()
            .and_then(|map| map.get(ssh).cloned())
            .unwrap_or_default()
    }

    /// Queue an ack for the poll thread. Called ONLY once the text is in a pane.
    pub fn queue_ack(&self, ssh: &str, token: &str) {
        if let Ok(mut q) = self.acks.lock() {
            // One entry per token: a delivery pass that runs twice before the poll drains the
            // queue would otherwise ack the same reply twice, which is harmless but noisy.
            if !q.iter().any(|(h, t)| h == ssh && t == token) {
                q.push((ssh.to_string(), token.to_string()));
            }
        }
    }

    /// Seed what a host is offering, as if one collection had landed.
    #[cfg(any(test, debug_assertions))]
    pub fn seed_replies_for_test(&self, ssh: &str, replies: Vec<crate::message::OutboxReply>) {
        if let Ok(mut map) = self.replies.lock() {
            map.insert(ssh.to_string(), replies);
        }
    }

    /// The acks waiting to go out, for a test that must prove delivery acked exactly once.
    #[cfg(any(test, debug_assertions))]
    pub fn queued_acks_for_test(&self) -> Vec<(String, String)> {
        self.acks.lock().map(|q| q.clone()).unwrap_or_default()
    }

    /// Whether the poll threads are collecting outboxes.
    #[cfg(any(test, debug_assertions))]
    pub fn is_collecting_for_test(&self) -> bool {
        self.collect.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The latest snapshot for one host.
    pub fn snapshot(&self, ssh: &str) -> HostSnapshot {
        self.snapshots
            .lock()
            .ok()
            .and_then(|m| m.get(ssh).cloned())
            .unwrap_or_default()
    }
}

/// Ask one host for its session list.
///
/// stdout is parsed BEFORE the exit code is judged: a failed listing still prints its document,
/// and discarding it would turn a partial answer into no answer.
pub fn fetch(host: &RemoteHost) -> Result<Vec<SessionSummary>, String> {
    fetch_document(host).map(|answer| answer.sessions)
}

/// [`fetch`], keeping the registry path the far host reported and the panes its tmux listed.
/// The replies waiting on `host`, as its own `message --outbox --json` prints them.
///
/// UNAUTHENTICATED, every one of them. An outbox is ordinary agent-writable state on a machine
/// this dashboard does not own, so any agent there can plant a file naming any token. The caller
/// MUST match each reply against its own `ReplyInvite` records before anything is typed into a
/// pane — see `src/bin/pmtui/collect.rs`, which is the only thing that makes the nonce worth
/// having.
///
/// An empty or unreadable answer is `Ok(none)` rather than an error: a host with nothing waiting
/// and a host that cannot say are the same thing to a collector, and neither is worth a row's
/// worth of noise.
/// How many replies one host may offer in one poll. A host runs several sessions and each may have
/// `OUTBOX_MAX_ENTRIES` waiting, so this is generous for honest traffic and still bounds a planted
/// directory.
pub const OUTBOX_COLLECT_MAX: usize = 64;

/// The largest `--outbox` document this will parse at all, so a planted directory cannot be read
/// into memory in full before the count cap applies. [`OUTBOX_COLLECT_MAX`] files at the far side's
/// own per-file limit, with room for the document around them.
pub const OUTBOX_ANSWER_MAX: usize = OUTBOX_COLLECT_MAX * (crate::message::OUTBOX_FILE_MAX + 1024);

/// How many acks one poll sends. Each is a blocking ssh round trip on the poll thread.
pub const ACKS_PER_POLL: usize = 16;

/// The longest line the push channel will read.
///
/// One frame carries one `OutboxReply`, so the far side's own per-file bound plus room for the
/// JSON around it is the honest size. Generous for anything legitimate and bounded against
/// anything else: this is a pipe from another machine, read onto this process's heap.
pub const MAX_SERVE_LINE: usize = crate::message::OUTBOX_FILE_MAX + 4 * 1024;

/// The largest answer any other ssh command may write before it is read as no answer at all.
///
/// Generous for a real listing, a real pane set and a styled [`PREVIEW_LINES`] capture; bounded
/// against anything else, because the size of every one of those is the FAR SIDE'S CHOICE unless
/// this side is the one that stops reading. The outbox keeps its own, tighter
/// [`OUTBOX_ANSWER_MAX`], which is derived from what a legitimate outbox can hold.
pub const SSH_ANSWER_MAX: usize = 4 * 1024 * 1024;

/// How much of ssh's own stderr is kept for [`short_error`]. It is a banner and a reason, so this
/// is far more than enough.
const STDERR_MAX: usize = 64 * 1024;

/// How long the stdout path waits for the stderr tail once the child itself is gone.
///
/// A `join` here has NO BOUND: `kill` reaches the direct child only, so a surviving descendant
/// holds the write end and EOF never comes — measured at 20.2s against a stub that backgrounds a
/// process. The reason is worth a short wait and nothing more; without it the row falls back to
/// "unreachable", which is the same thing it said before any of this existed.
const STDERR_WAIT: Duration = Duration::from_millis(500);

/// Whether a command's stderr is worth a pipe and a thread to read it.
///
/// Only the LISTING shows its reason to a human (`short_error`, on the host row). Everything else
/// gets `Stdio::null()`, and that is not an optimisation: a captured pipe needs a reader thread,
/// that thread can only end at EOF, and EOF is not ours to guarantee. Null has no reader, so it
/// has none of that.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stderr {
    Discard,
    Keep,
}

/// Read `err` to EOF on its own thread, keeping only the LAST [`STDERR_MAX`] bytes.
///
/// THE TAIL, NOT THE HEAD. `short_error` shows the last non-empty line, because ssh's first lines
/// are a banner rather than the reason. A `take(STDERR_MAX)` kept the HEAD, so past the bound the
/// host row showed a partial line from the middle of the stream and ssh's actual reason — always
/// last — was exactly the part thrown away: a loud stub put `noisy-banner-lin` on the row. This is
/// the end-keeping rule the audit reader already follows (`keep_newest`, never `truncate`).
///
/// AND IT READS TO EOF rather than stopping at the bound, so the writer is never SIGPIPE'd
/// mid-answer. Stopping at the bound killed a chatty-but-working far side and lost the document it
/// was in the middle of printing.
///
/// shortcut: a descendant that holds the write end for ever leaves this thread alive with a
/// bounded buffer, one per poll of that host. Upgrade to a deadline if a wedged host is ever
/// observed accumulating them.
fn spawn_stderr_tail(mut err: std::process::ChildStderr) -> std::sync::mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut buf: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 8 * 1024];
        while let Ok(read) = err.read(&mut chunk) {
            if read == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..read]);
            if buf.len() > STDERR_MAX {
                buf.drain(..buf.len() - STDERR_MAX);
            }
        }
        let _ = tx.send(buf);
    });
    rx
}

/// What one ssh command answered, with its stdout BOUNDED.
pub struct Answer {
    /// `None` when a signal killed our side, exactly as [`std::process::ExitStatus::code`] reports
    /// it — [`classify_capture`] reads that difference.
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

/// [`Answer::no_document_reason`] for a caller holding a bare exit code — `std::process::Output`
/// in `message_cli`, or a read whose `Answer` is already consumed.
///
/// 255 is ssh's own failure and `None` is a signal killing our side; every other code came back
/// from the far shell, so it IS an answer and the missing document means an older build.
pub fn no_document_reason(code: Option<i32>) -> &'static str {
    if matches!(code, Some(255) | None) {
        "could not be reached"
    } else {
        "needs a pmtui update (Settings \u{2192} Host updates)"
    }
}

impl Answer {
    pub fn success(&self) -> bool {
        self.code == Some(0)
    }

    /// WHETHER SSH ITSELF FAILED, rather than the far command having answered. 255 is ssh's own
    /// failure code and `None` is a signal killing our side; every other code came back from the far
    /// shell, so it IS an answer.
    ///
    /// The reading `classify_capture` and the schedules listing already do, named once because a
    /// caller that only checks `success()` cannot tell a dead link from a far refusal — and for a
    /// WRITE those need different words, since a dropped link leaves the far write's fate unknown
    /// rather than undone.
    pub fn ssh_itself_failed(&self) -> bool {
        matches!(self.code, Some(255) | None)
    }

    /// WHY A DELEGATED ANSWER CARRIED NO DOCUMENT, as a clause each caller frames in its own
    /// sentence.
    ///
    /// Two readings land in that arm: a pmtui too old to know the verb, which cannot print the
    /// discriminator, and ssh not answering at all, which exits 255 with empty stdout. Before
    /// [`Answer::ssh_itself_failed`] named that reading, saying BOTH was the honest compromise and
    /// six sites said it — `app/remote_ops.rs` records the reasoning, that "reporting that as
    /// 'needs a pmtui update' sends a human to Settings for a network fault".
    ///
    /// It is answerable now, so one definition answers it. A caller that frames its own version of
    /// this sentence is how the two drift apart again.
    /// → `docs/decisions.md`, "a dropped ssh is not an old build, and a write it cut may well have
    /// landed".
    pub fn no_document_reason(&self) -> &'static str {
        no_document_reason(self.code)
    }
}

/// Run one DELEGATED ssh command for the dashboard, reading at most [`SSH_ANSWER_MAX`] bytes.
///
/// Same bound as the poll's, for a worse-placed instance of the same defect: these run on the
/// KEYPRESS rather than on a poll thread, so an unbounded read lets the far side choose how much
/// of the UI thread's heap to take — and the dashboard, not one host's rows, is what stops.
/// The far directory completion is the one caller that runs it on a thread of its own.
///
/// Stderr is discarded because no caller reports the far side's text, only the spawn error;
/// `Err` therefore also carries "answer too large".
pub fn run_delegated(argv: &[String]) -> Result<Answer, String> {
    run_within(argv, SSH_ANSWER_MAX, Stderr::Discard, None).map_err(|e| e.why)
}

/// WHY A DELEGATED COMMAND HAD NO ANSWER, and WHETHER IT EVER RAN.
///
/// Only [`Unreached::after_spawn`] separates "nothing was sent" from "the fate is unknown", and a
/// WRITE needs that separation: `session --message` TYPES A TURN into a live agent, so telling a
/// human a send failed when the far command already ran invites a second copy of their prose.
/// Everything past `spawn` — an oversize answer, an IO error on the read, a failed `wait` — happens
/// with the far command ALREADY RUNNING.
/// → `docs/decisions.md`, "a remote send is dispatched, and only its own answer spends it".
#[derive(Debug, Clone)]
pub struct Unreached {
    pub why: String,
    pub after_spawn: bool,
}

impl std::fmt::Display for Unreached {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.why)
    }
}

/// [`run_delegated`] for a WRITE, which must tell a command that never STARTED from one that ran
/// and whose answer was then lost.
pub fn run_delegated_write(argv: &[String]) -> Result<Answer, Unreached> {
    run_within(argv, SSH_ANSWER_MAX, Stderr::Discard, None)
}

/// The command never ran, so nothing it would have done happened.
fn never_started(why: String) -> Unreached {
    Unreached {
        why,
        after_spawn: false,
    }
}

/// The command RAN and its answer was lost, so what it would have done may have happened.
fn after_spawn(why: String) -> Unreached {
    Unreached {
        why,
        after_spawn: true,
    }
}

/// [`run_delegated`] for a delegated READ (`--audit`, `--complete-dir`), which gets
/// [`READ_DEADLINE`] like every poll does. A write never does: a timeout does not undo the far
/// write, and "could not reach" for a write that happened invites a duplicate.
pub fn run_delegated_read(argv: &[String]) -> Result<Answer, String> {
    run_bounded(argv, SSH_ANSWER_MAX, Stderr::Discard)
}

/// How long one READ over ssh may take. `ConnectTimeout` covers setup and the keepalives cover a
/// half-open channel, but a far command that is connected and silent (a `read_dir` on a hung
/// mount) answers neither. Past this the caller stops waiting and gets `Err`, which every caller
/// already reads as "could not be asked": an unreachable host changes no answer
/// (`Capture::Unreachable`), a listing `Err` keeps the host's rows (here and in `message_cli`),
/// and a failed outbox read clears only the replies collected from it, which the far outbox still
/// holds.
pub const READ_DEADLINE: Duration = Duration::from_secs(30);

/// The reads that are past their deadline and STILL RUNNING, by key: the argv, except that a
/// host's acks share one ([`ack_outbox`]). Such a read is not asked again until its ssh ends.
/// Killing the local ssh does not end the far command, and sshd keeps a session that still has a
/// live child, so asking again every poll would pile up one stuck far session per retry until that
/// host's `MaxSessions` locks out every form, attach included. Its ssh is left running and reaped
/// by its own thread, so its pid is never reused under us. A capture is keyed per session and a
/// completion per text, so each of those can still leave one stuck far process per key.
///
/// shortcut: process-wide, because the forms are free functions over a cloned `RemoteHost`; move
/// it onto the fleet if a second owner ever needs its own.
static OVERDUE: std::sync::Mutex<BTreeSet<Vec<String>>> = std::sync::Mutex::new(BTreeSet::new());

fn overdue() -> std::sync::MutexGuard<'static, BTreeSet<Vec<String>>> {
    // A panic while holding it cannot leave the set half-edited: each use is one insert or remove.
    OVERDUE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A READ: [`run_within`] under [`READ_DEADLINE`].
fn run_bounded(argv: &[String], max: usize, want: Stderr) -> Result<Answer, String> {
    run_within(argv, max, want, Some(READ_DEADLINE)).map_err(|e| e.why)
}

/// Run `argv` and read AT MOST `max` bytes of its stdout.
///
/// `Command::output()` reads until EOF, so the answer's size was the far side's to choose: the
/// per-answer checks that used to follow it ran only once the whole thing was already on this
/// heap, which is no bound at all. This stops reading at the bound instead, and a far side that
/// writes past it is killed rather than waited on.
///
/// OVER THE BOUND IS NOT A SHORT ANSWER. Every caller here reads a short answer as a FACT — a
/// pane set with a name missing says that session's pane is gone, which blanks a live preview — so
/// the bound returns `Err` and each caller maps it onto the "could not be asked" it already has.
///
/// STDIN IS NULL, which `output()` did for us and `spawn()` does not: an ssh that inherited the
/// dashboard's stdin would read the human's keystrokes.
///
/// AND A READ IS BOUNDED IN TIME by `deadline`. The read runs on a thread so this one can stop
/// waiting. A read past it is NOT killed (see [`OVERDUE`]): the same argv is refused until it
/// ends.
pub(crate) fn run_within(
    argv: &[String],
    max: usize,
    want: Stderr,
    deadline: Option<Duration>,
) -> Result<Answer, Unreached> {
    run_keyed(argv, argv, max, want, deadline)
}

/// [`run_within`] with its own [`OVERDUE`] key.
pub(crate) fn run_keyed(
    argv: &[String],
    key: &[String],
    max: usize,
    want: Stderr,
    deadline: Option<Duration>,
) -> Result<Answer, Unreached> {
    if deadline.is_some() && overdue().contains(key) {
        return Err(never_started(
            "still waiting on the last answer".to_string(),
        ));
    }
    let mut child = Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(match want {
            Stderr::Keep => std::process::Stdio::piped(),
            Stderr::Discard => std::process::Stdio::null(),
        })
        .spawn()
        .map_err(|e| never_started(e.to_string()))?;
    // A CAPTURED STDERR IS READ BY A THREAD, because a pipe nobody reads fills and then blocks the
    // child mid-stdout — and this thread would be waiting on a stdout that can no longer come.
    // `output()` reads both at once for the same reason.
    let errors = child.stderr.take().map(spawn_stderr_tail);
    let out = child.stdout.take().expect("stdout is piped above");
    let stdout = match read_stdout(out, max, deadline) {
        Ok(bytes) if bytes.len() <= max => bytes,
        Err(Unread::Late(deadline)) => {
            overdue().insert(key.to_vec());
            let owned = key.to_vec();
            let waiter = std::thread::Builder::new().spawn(move || {
                let _ = child.wait();
                overdue().remove(&owned);
            });
            // No thread, no one to clear the key: refusing that read for good is worse than
            // risking one more stuck far session.
            if waiter.is_err() {
                overdue().remove(key);
            }
            return Err(after_spawn(format!("no answer within {deadline:?}")));
        }
        over => {
            // KILLED, not waited on: it holds a pipe we stopped reading, and leaving it runs a
            // blocked ssh per poll for the dashboard's life.
            let _ = child.kill();
            let _ = child.wait();
            // AND ITS STDERR IS DROPPED UNREAD. The bound is the reason, and waiting on that
            // thread is the unbounded wait above.
            drop(errors);
            return Err(after_spawn(match over {
                Err(Unread::Io(e)) => e,
                _ => ANSWER_TOO_LARGE.to_string(),
            }));
        }
    };
    let code = child.wait().map_err(|e| after_spawn(e.to_string()))?.code();
    let stderr = errors
        .and_then(|rx| rx.recv_timeout(STDERR_WAIT).ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    Ok(Answer {
        code,
        stdout,
        stderr,
    })
}

/// [`run_keyed`]'s error for an answer past its bound, which [`capture`] tells apart.
const ANSWER_TOO_LARGE: &str = "answer too large";

/// Why stdout was not read: an I/O error, or no answer within the deadline.
enum Unread {
    Io(String),
    Late(Duration),
}

/// At most `max + 1` bytes of `out` — one over, so the caller can tell "exactly the bound" from
/// "past it" — within `deadline` when there is one.
fn read_stdout(
    out: std::process::ChildStdout,
    max: usize,
    deadline: Option<Duration>,
) -> Result<Vec<u8>, Unread> {
    let read = move |out: std::process::ChildStdout| {
        let mut bytes = Vec::new();
        out.take(max as u64 + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
            .map_err(|e| Unread::Io(e.to_string()))
    };
    let Some(deadline) = deadline else {
        return read(out);
    };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(read(out));
    });
    // A reader that died without sending is late too: nothing more is coming from it.
    rx.recv_timeout(deadline)
        .unwrap_or(Err(Unread::Late(deadline)))
}

pub fn fetch_outbox(host: &RemoteHost) -> Vec<crate::message::OutboxReply> {
    #[derive(serde::Deserialize)]
    struct Doc {
        replies: Vec<crate::message::OutboxReply>,
    }
    let argv = host.outbox_argv();
    // THE COLLECTOR BOUNDS WHAT IT READS, because a write-time bound is not a control: the far
    // side caps a session's outbox at `OUTBOX_MAX_ENTRIES`, but a planted file never goes through
    // the CLI. Without this, N planted files became N megabytes parsed per poll AND N sequential
    // ssh acks on this thread. The bound is on the READ (`run_bounded`) and not on the answer: it
    // used to be a length test AFTER `output()` had the whole document on this heap, which bounded
    // the parse and nothing else. → `docs/decisions.md`, "an outbox is attacker-writable".
    let Ok(out) = run_bounded(&argv, OUTBOX_ANSWER_MAX, Stderr::Discard) else {
        return Vec::new();
    };
    // ONLY A ZERO EXIT IS AN ANSWER, the same rule the pane query follows: a nonzero exit prints
    // its document too, and that document is a FAILURE report whose `replies` key is absent.
    if !out.success() {
        return Vec::new();
    }
    let mut replies = serde_json::from_str::<Doc>(String::from_utf8_lossy(&out.stdout).trim())
        .map(|d| d.replies)
        .unwrap_or_default();
    // AND IT DROPS WHAT NO ACK CAN EVER CLEAR — THE TOKEN ARM ALONE. A reply whose token is not a
    // token matches no invitation, so `collect::plan` queues an ack the far `--ack` refuses on
    // `ReplyToken::parse`: the file survives its own deletion and every poll lists it again.
    // NOT `refusal()`, which also covers empty and over-long text: those have a parseable token,
    // so `collect::plan` acts on them and the ack DOES delete them — over-long reported as
    // `DROP_TOO_LONG`, empty dropped silently. Filtering them here strands the far file instead,
    // and silences the one drop a human sees.
    // `--outbox` still LISTS every parseable file, which `docs/INTERFACES.md` pins.
    // → `docs/decisions.md`, "an outbox is attacker-writable".
    replies.retain(|r| crate::message::ReplyToken::parse(&r.token).is_some());
    replies.truncate(OUTBOX_COLLECT_MAX);
    replies
}

/// Fold one listing outcome into its host's snapshot.
///
/// SPLIT OUT OF THE POLL THREAD, like `apply_capture` and `drain_reply_mail`: a thread that sleeps
/// between iterations is not a unit test's shape, and this is the part with rules.
///
/// `panes` IS ASSIGNED UNCONDITIONALLY on success, which is the opposite of what the first cut did.
/// Keeping the last set LOOKS like the cautious choice and is the only thing in this design that
/// can say "gone" about a LIVE pane: the rows are replaced every poll, so a kept set gets paired
/// with NEWER sessions, and one that appeared since is absent from it. `unwrap_or(true)` in
/// `App::refresh` already turns a hiccup into "present" — that is where the caution belongs.
///
/// ON FAILURE THE PREVIOUS SESSIONS ARE LEFT IN PLACE and only `error` is set, so an unreachable
/// host keeps its rows (see the module doc) and `is_stale` starts answering from the OLD `fetched`.
pub(crate) fn apply_listing(
    slot: &mut HostSnapshot,
    outcome: Result<HostAnswer, String>,
    asked: Instant,
) {
    slot.probed = true;
    match outcome {
        Ok(answer) => {
            slot.sessions = answer.sessions;
            slot.registry = answer.registry;
            slot.panes = answer.panes;
            slot.error = None;
            slot.fetched = Some(asked);
        }
        Err(e) => slot.error = Some(e),
    }
}

/// Drop `ssh`'s preview slots for every session its listing no longer names, so the map holds
/// only rows that can still be selected rather than every row ever selected.
pub(super) fn evict_previews(
    map: &mut BTreeMap<String, PreviewSlot>,
    ssh: &str,
    listed: &[SessionSummary],
) {
    let prefix = format!("{ssh}\0");
    let keep: std::collections::BTreeSet<String> = listed
        .iter()
        .map(|s| {
            let session = crate::tmux::session_name(&s.id, std::path::Path::new(&s.root));
            format!("{prefix}{session}")
        })
        .collect();
    map.retain(|key, _| !key.starts_with(&prefix) || keep.contains(key));
}

/// Hold `serve --stdio` open on `host` and merge in every reply it pushes.
///
/// WHY A CHANNEL WHEN THE OUTBOX CAN BE POLLED. The poll costs a round trip per host per interval
/// and delivers a reply no sooner than the NEXT one, so a peer's answer waits up to
/// `POLL_INTERVAL` to be seen. A connection that is already open costs nothing to listen to and
/// carries the reply the moment the far agent writes it — and the wire carries the WHOLE record,
/// so there is no second round trip to fetch it.
///
/// IT MERGES; THE POLL REPLACES, and that asymmetry is deliberate. The far outbox is the durable
/// queue and only an ack removes anything from it, so a poll that replaces this host's vec while a
/// pushed reply is in it cannot LOSE the reply — the next listing names it again. A duplicate is
/// harmless for the same reason the far side re-offers: `collect::plan` keys the delivered-set on
/// `(host, token, at, body)`, so the second copy is dropped rather than typed twice.
///
/// THE POLL REMAINS THE FALLBACK. This returns on any failure — an ssh that will not start, a
/// protocol it does not know, a closed pipe — and the caller simply tries again later. Nothing
/// here is required for a reply to arrive; it only arrives sooner.
///
/// RETURNS WHETHER THIS HOST IS WORTH ASKING AGAIN while the same invitation is open. A pmtui
/// that predates `serve` answers its own usage error in milliseconds, so "reconnect on the next
/// poll" would be an ssh exec every `POLL_INTERVAL` for the invitation's whole hour — about 1800
/// of them, invisibly, since stderr is discarded. The discriminator is the one `pane_gone`
/// already uses: a greeting means it speaks this protocol; otherwise 255 or a signal is ssh
/// failing to get there (ask again) and any other code is the far side REFUSING (do not).
/// → `docs/decisions.md`, "a host that cannot serve is asked once per invitation".
#[must_use]
pub(crate) fn serve_channel(
    host: &RemoteHost,
    mail: &ReplyMail,
    running: &Mutex<Option<std::process::Child>>,
) -> bool {
    let argv = host.serve_argv();
    // STDIN IS PIPED AND HELD OPEN, and that one word is the difference between a channel and a
    // duplicate poll. With `Stdio::null()` ssh sees EOF immediately and closes the remote
    // command's stdin; the far `serve` then takes its `hung_up` path, writes `Ready`, runs ONE
    // scan and exits. The first cut did exactly that — so the "push" was a second copy of the
    // outbox fetch the poll had just run, costing an ssh exec per host per interval to buy
    // nothing, and `serve_argv`'s own keepalive options were dead. The write end stays open
    // because `child` keeps it: do NOT take `child.stdin`.
    let Ok(mut child) = Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
    else {
        // A LOCAL failure, which says nothing about the far side.
        return true;
    };
    let Some(out) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return true;
    };
    // THE POLL THREAD MUST BE ABLE TO END THIS, because the client cannot: a far side with an
    // empty outbox writes NOTHING after its greeting, so this thread blocks in `read_line` and
    // would never notice `collect` going false — a thread, an ssh session and a remote `serve`
    // leaked per host until the dashboard exits. Handing the child over is what makes
    // "only while an invitation is open" true rather than aspirational.
    let mine = child.id();
    if let Ok(mut slot) = running.lock() {
        // ONLY INTO AN EMPTY SLOT. `end_serve_channel` does not WAIT for this thread, so an
        // orphan can still be between its last line and its tail while the next poll starts a
        // channel; overwriting a live handle would drop a `Child` nobody killed or reaped.
        if slot.is_some() {
            let _ = child.kill();
            let _ = child.wait();
            return true;
        }
        *slot = Some(child);
    } else {
        return true;
    }
    let greeted = consume_serve_lines(&mut std::io::BufReader::new(out), host, mail);
    // AND THIS THREAD REAPS ONLY ITS OWN CHILD, by pid. The slot may already hold the NEXT
    // channel's child by now (same reason as above), and taking that one would kill a connection
    // that just came up — the poll would recover it, but only after another interval.
    let mut again = true;
    if let Ok(mut slot) = running.lock()
        && slot.as_ref().is_some_and(|c| c.id() == mine)
        && let Some(mut child) = slot.take()
    {
        // KILL FIRST, THEN READ THE STATUS `wait` GIVES BACK, which is what makes the verdict
        // race-free. EOF on stdout is not the same event as the process becoming reapable, so
        // `try_wait` here answered `None` under load and reported a REFUSING host as retryable —
        // caught by the full suite, where the two latch tests failed while passing alone. SIGKILL
        // to a child that already exited does not disturb the status its zombie carries, so an
        // exit of its own still reads as its own code; one we interrupted reads as a SIGNAL, and
        // a signal is exactly "we learned nothing".
        let _ = child.kill();
        let status = child.wait();
        if !greeted {
            again = !matches!(status, Ok(st) if st.code().is_some_and(|c| c != 255));
        }
    }
    again
}

/// Put a host's push channel on its own thread.
///
/// SPLIT OUT OF THE POLL THREAD, like every other decision in here, and for a reason beyond
/// testability: the handles have to be cloned for the thread to own them, and doing that inline
/// put two dozen untested regions inside a thread body no test enters.
///
/// THE GUARD IS CLEARED BY THE THREAD ITSELF when `serve_channel` returns, so a far side that
/// drops the connection is reconnected on the next poll — UNLESS it refused, in which case the
/// guard is LEFT SET and this host is not asked again until the invitation closes and
/// `tend_serve_channel` clears it. That is the whole latch: no per-host state, and one probe per
/// collection window instead of one per interval.
pub(crate) fn start_serve_channel(
    host: &RemoteHost,
    mail: &ReplyMail,
    channel: &Arc<std::sync::atomic::AtomicBool>,
    running: &Arc<Mutex<Option<std::process::Child>>>,
) {
    let host = host.clone();
    let mail = ReplyMail {
        replies: Arc::clone(&mail.replies),
        collect: Arc::clone(&mail.collect),
        acks: Arc::clone(&mail.acks),
    };
    let channel = Arc::clone(channel);
    let running = Arc::clone(running);
    std::thread::spawn(move || {
        if serve_channel(&host, &mail, &running) {
            channel.store(false, std::sync::atomic::Ordering::SeqCst);
        }
    });
}

/// Whether this interval should START a channel, ending any running one when it should not.
///
/// SPLIT OUT OF THE POLL THREAD for the same reason `drain_reply_mail` is: the decision is the
/// part worth testing, and a thread that sleeps between iterations is not a unit test's shape.
///
/// NOT COLLECTING ENDS IT FROM HERE, because the channel cannot end itself: it blocks in
/// `read_line` on a far side that says nothing while no reply waits. That same arm is what clears
/// a REFUSING host's latched guard ([`start_serve_channel`]), so the next invitation probes it
/// once more rather than never.
pub(crate) fn tend_serve_channel(
    collecting: bool,
    channel: &std::sync::atomic::AtomicBool,
    running: &Mutex<Option<std::process::Child>>,
) -> bool {
    if !collecting {
        end_serve_channel(running);
        channel.store(false, std::sync::atomic::Ordering::SeqCst);
        return false;
    }
    // ONE AT A TIME per host: the guard is cleared by the channel thread when it ends, so a far
    // side that drops the connection is reconnected on the next poll rather than hammered.
    !channel.swap(true, std::sync::atomic::Ordering::SeqCst)
}

/// Kill a host's push channel, if one is up.
///
/// CALLED BY THE POLL THREAD when the dashboard stops collecting. The channel thread is blocked in
/// `read_line` on a far side that has nothing to say, so it cannot end itself; killing the ssh
/// child closes the pipe and lets it return.
pub(crate) fn end_serve_channel(running: &Mutex<Option<std::process::Child>>) {
    if let Ok(mut slot) = running.lock()
        && let Some(mut child) = slot.take()
    {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// The channel's RULES, split from the process so every arm is testable without ssh — the same
/// reason `apply_capture` and `drain_reply_mail` are their own functions.
///
/// Returns whether the greeting ever arrived, which is the only thing that tells a far side
/// speaking this protocol from one that cannot — see [`serve_channel`]'s own return value.
pub(crate) fn consume_serve_lines(
    lines: &mut dyn std::io::BufRead,
    host: &RemoteHost,
    mail: &ReplyMail,
) -> bool {
    let mut ready = false;
    let mut buf = String::new();
    loop {
        buf.clear();
        // BOUNDED PER LINE, because `read_line` is not: whatever can write on this pipe could
        // send one enormous line, or never send a newline at all, and grow this buffer on the
        // dashboard's own heap. The poll leg refuses an over-long ANSWER for the same reason — a
        // write-time bound on the far side is not a control here. A line that fills the cap
        // without a newline is a far side we do not understand, so it ends the channel like any
        // other frame we cannot read.
        let read = {
            let mut capped = std::io::Read::take(&mut *lines, MAX_SERVE_LINE as u64 + 1);
            std::io::BufRead::read_line(&mut capped, &mut buf)
        };
        match read {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        if !buf.ends_with('\n') {
            break;
        }
        let line = buf.as_str();
        // STOP WHEN THE DASHBOARD STOPS COLLECTING, so a fleet with no conversation in flight does
        // not hold a connection open for ever waiting on silence.
        if !mail.collect.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }
        match crate::message::ServeLine::parse(line) {
            // A PROTOCOL THIS BUILD DOES NOT KNOW IS NOT A CHANNEL. Reading its frames anyway is
            // how a skewed far side gets misunderstood instead of ignored; the poll still works.
            Some(crate::message::ServeLine::Ready { protocol }) => {
                if protocol != crate::message::SERVE_PROTOCOL {
                    break;
                }
                ready = true;
            }
            // NOTHING BEFORE `Ready`: the first line is always the greeting, so a `Reply` ahead of
            // it is not a far `serve` and its payload is not to be trusted into a human's pane.
            Some(crate::message::ServeLine::Reply { reply }) if ready => {
                if let Ok(mut map) = mail.replies.lock() {
                    let waiting = map.entry(host.ssh.clone()).or_default();
                    // Bounded exactly as a fetched answer is, and for the same reason: the far
                    // side writing this is not necessarily the far side's CLI.
                    if waiting.len() < OUTBOX_COLLECT_MAX
                        && !waiting.iter().any(|r| {
                            r.token == reply.token && r.at == reply.at && r.text == reply.text
                        })
                    {
                        waiting.push(reply);
                    }
                }
            }
            _ => break,
        }
    }
    ready
}

/// One poll's worth of cross-host reply traffic for `host`: collect what it offers, then send the
/// acks the dashboard queued.
///
/// SPLIT OUT OF THE POLL THREAD so it can be driven without one, the same reason `apply_capture`
/// is — a thread that sleeps `POLL_INTERVAL` between iterations is not a unit test's shape, and
/// the whole body went uncovered while CI held the file to 95%.
///
/// BOTH LEGS ARE SKIPPED while this dashboard holds no invitation, so a fleet with no cross-host
/// conversation in flight pays nothing for them existing.
pub(crate) fn drain_reply_mail(host: &RemoteHost, mail: &ReplyMail) {
    if !mail.collect.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let found = fetch_outbox(host);
    if let Ok(mut map) = mail.replies.lock() {
        // REPLACED, not merged: the far outbox is the queue, so what it is not offering any more
        // has been acked or pruned and must not linger here. A FAILED READ CLEARS IT TOO, which is
        // the opposite of what this module does with sessions and panes — and right for the
        // opposite reason: the durable copy is the far outbox, so re-offering costs one poll, while
        // a kept reply would be re-planned against an invitation that may have gone.
        map.insert(host.ssh.clone(), found);
    }
    // Acks the dashboard queued after the text reached a pane. Taken out under the lock so a
    // failed one is simply re-queued by the next delivery pass rather than retried here for ever.
    // ONLY THIS HOST'S: the queue is shared by every poll thread, so another host's ack must be
    // left exactly where it is.
    let mine: Vec<String> = mail
        .acks
        .lock()
        .map(|mut q| {
            let (mine, rest): (Vec<_>, Vec<_>) = q.drain(..).partition(|(ssh, _)| *ssh == host.ssh);
            *q = rest;
            mine.into_iter().map(|(_, token)| token).collect()
        })
        .unwrap_or_default();
    // ONE BUDGET PER POLL. Each ack is a blocking round trip on this thread, ahead of the sleep and
    // the next listing, and every dropped reply queues one — so an unbounded batch let a far host
    // stall its own rows for minutes. What is left over is re-queued by the next delivery pass
    // rather than lost, because the far side re-offers until the ack lands.
    for token in mine.into_iter().take(ACKS_PER_POLL) {
        ack_outbox(host, &token);
    }
}

/// Drop one collected reply on `host`. `true` when the far side confirmed it.
///
/// A FAILED ACK IS NOT AN ERROR WORTH REPORTING, because the far side re-offers until it is
/// acked: the next poll sees the reply again, and the caller's delivered-set turns it into another
/// ack rather than a second delivery into a human's pane.
pub fn ack_outbox(host: &RemoteHost, token: &str) -> bool {
    // ONE OVERDUE KEY FOR ALL OF A HOST'S ACKS: each carries its own token, so a per-argv guard
    // would let one poll leave `ACKS_PER_POLL` stuck far sessions behind a hung outbox.
    run_keyed(
        &host.ack_argv(token),
        &host.ack_argv(""),
        SSH_ANSWER_MAX,
        Stderr::Discard,
        Some(READ_DEADLINE),
    )
    .is_ok_and(|out| out.success())
}

pub fn fetch_document(host: &RemoteHost) -> Result<HostAnswer, String> {
    let argv = host.list_argv();
    let out = run_bounded(&argv, SSH_ANSWER_MAX, Stderr::Keep).map_err(|e| format!("ssh: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    match parse_document(&stdout) {
        Some((registry, sessions)) => Ok(HostAnswer {
            registry,
            sessions,
            // ASKED ONLY ONCE THE LISTING PARSED, so a host that is not answering at all is not
            // asked twice per poll.
            panes: fetch_panes(host),
        }),
        None if out.success() => Err("unreadable listing".to_string()),
        None => Err(short_error(&out.stderr)),
    }
}

/// Which tmux sessions the far server lists, or `None` when it could not be asked.
///
/// `None` IS NOT "NONE OF THEM". Only a ZERO exit is an answer: a non-zero one is "no server
/// running", "tmux is not installed" and "ssh could not get there" at once, and the three are not
/// worth telling apart when reading any of them as "every pane is dead" would call a running
/// session offline. That is the failure this module has already shipped twice.
pub fn fetch_panes(host: &RemoteHost) -> Option<BTreeSet<String>> {
    let argv = host.panes_argv();
    // AND AN OVER-LONG ANSWER IS `None` TOO, not the part of it that fit: this set is what
    // `pane_gone` reads, so a name missing from a SHORT read says a live pane is gone.
    let out = run_bounded(&argv, SSH_ANSWER_MAX, Stderr::Discard).ok()?;
    if !out.success() {
        return None;
    }
    Some(
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .collect(),
    )
}

/// What one poll learned from a host.
#[derive(Debug, Clone)]
pub struct HostAnswer {
    pub registry: Option<String>,
    pub sessions: Vec<SessionSummary>,
    /// `None` when its tmux could not be asked — never "no panes". See [`HostSnapshot::panes`].
    pub panes: Option<BTreeSet<String>>,
}

/// The most far job rows one poll draws. Far above `spawn::MAX_LIVE_CHILDREN`, and the reader's
/// bound, because the answer is the far side's choice.
pub const JOBS_MAX: usize = 64;

/// A far host's child jobs, from `pmtui session --jobs --json`. `None` when the host could not be
/// asked or gave no `session` document; the caller then keeps the job rows it last saw. Never an
/// error, which would freeze that host's rows for a reason nobody can see.
pub fn fetch_jobs(host: &RemoteHost) -> Option<Vec<SessionSummary>> {
    run_bounded(&host.jobs_argv(), SSH_ANSWER_MAX, Stderr::Discard)
        .ok()
        .and_then(|out| parse_jobs(&String::from_utf8_lossy(&out.stdout)))
}

/// The job rows a snapshot already holds, kept when a jobs read could not be asked.
pub fn known_jobs(slot: &HostSnapshot) -> Vec<SessionSummary> {
    slot.sessions.iter().filter(|s| s.job).cloned().collect()
}

/// The job rows in a `session --jobs` document, or `None` when it is not one. A `done` document
/// carries them; a `usage_error` one is an older build that has no such verb, which is an ANSWER
/// — no jobs known — not silence. Each row must say it is a job and carry an id that is one plain
/// path component; past [`JOBS_MAX`] the NEWEST are kept, since the registry appends.
pub fn parse_jobs(stdout: &str) -> Option<Vec<SessionSummary>> {
    #[derive(serde::Deserialize)]
    struct Jobs {
        command: String,
        state: String,
        #[serde(default)]
        jobs: Vec<SessionSummary>,
    }
    let doc = serde_json::from_str::<Jobs>(stdout.trim())
        .ok()
        .filter(|d| d.command == "session")?;
    match doc.state.as_str() {
        "done" => {}
        "usage_error" => return Some(Vec::new()),
        _ => return None,
    }
    let mut jobs: Vec<SessionSummary> = doc
        .jobs
        .into_iter()
        .filter(|j| {
            j.job
                && !j.id.is_empty()
                && j.id.len() <= 128
                && !j.id.contains('/')
                && !j.id.chars().any(char::is_control)
        })
        .collect();
    let excess = jobs.len().saturating_sub(JOBS_MAX);
    jobs.drain(..excess);
    Some(jobs)
}

/// Append `jobs` to a host's listing, skipping an id the listing already has: a row's address is
/// `(host, id)`, so a far side that repeats one must not make two rows answer to it.
pub fn add_jobs(sessions: &mut Vec<SessionSummary>, jobs: Vec<SessionSummary>) {
    for job in jobs {
        if !sessions.iter().any(|s| s.id == job.id) {
            sessions.push(job);
        }
    }
}

/// The most scheduled tasks one host may list. Far above anything a human keeps, and a bound
/// because the SIZE OF THE ANSWER IS THE FAR SIDE'S CHOICE — the same reason [`JOBS_MAX`] exists.
pub const SCHEDULES_MAX: usize = 256;

/// The largest `schedule --list` answer this will read at all. Derived from what a legitimate
/// schedules file can hold, as [`OUTBOX_ANSWER_MAX`] is, rather than borrowed from
/// [`SSH_ANSWER_MAX`]: [`SCHEDULES_MAX`] entries with generous room for each task's prose.
pub const SCHEDULES_ANSWER_MAX: usize = SCHEDULES_MAX * 8 * 1024;

/// What one host said about its scheduled tasks.
///
/// UNKNOWN IS NOT EMPTY, which is the whole reason this is an enum and not a `Vec`: only
/// [`Self::Listed`] carries entries, so no failure can be read as "that host has no tasks". A
/// caller keeps the rows it last saw by leaving its cache alone on every other variant — there is
/// nothing else it could put there.
/// → `docs/DESIGN.md`, "Silence is not death"; `docs/decisions.md`, "a scheduled task's host is
/// its registry, not a field on the task".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteSchedules {
    /// The far `schedule --list` answered. `entries` MAY BE EMPTY and the answer still names the
    /// registry, because a host with no task yet must still be offerable as a destination.
    ///
    /// `registry` is part of the answer rather than something the caller derives: an entry's owner
    /// is `(ssh target, registry, id)`, and two machines can mint the same id.
    Listed {
        registry: String,
        entries: Vec<ScheduleEntry>,
        /// That host's current UTC offset, seconds east, for the ONE thing it answers: what a bare
        /// `at_sod` with no `tz_offset_secs` of its own means over there. `None` from a host that
        /// predates the field, where such a time stays unconvertible rather than being read as if
        /// it were this machine's.
        /// → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
        tz_offset_secs: Option<i64>,
        /// What each task's LAST run came to, keyed by entry id. Empty from a host that predates
        /// the field, which reads as "nothing to report" — the same as a task that never fired.
        last_runs: BTreeMap<String, crate::scheduler::LastRun>,
    },
    /// NOTHING WAS ESTABLISHED, so this is not a verdict about the far host: ssh could not get
    /// there, the answer ran past [`SCHEDULES_ANSWER_MAX`] or its deadline, or a zero exit printed
    /// something this build cannot read.
    Unreachable(String),
    /// The far command RAN and could not print the discriminator: a pmtui that predates this
    /// surface, or no `pmtui` on that `PATH` at all. Told from a bad argument by the `command`
    /// field, because both exit 2.
    Unsupported,
    /// The far `schedule` ran, knew the verb, and said no — in its own words.
    Refused(String),
}

/// Ask one host for its scheduled tasks. See [`RemoteSchedules`] for what each answer means.
pub fn fetch_schedules(host: &RemoteHost) -> RemoteSchedules {
    // BOUNDED AT THE READ, as `fetch_outbox` is and for the same reason: a far host is a machine
    // this dashboard does not own, so a bound over there is not a control here.
    match run_bounded(
        &host.schedules_argv(),
        SCHEDULES_ANSWER_MAX,
        Stderr::Discard,
    ) {
        Err(e) => RemoteSchedules::Unreachable(e),
        Ok(out) => parse_schedules(out.code, &String::from_utf8_lossy(&out.stdout)),
    }
}

/// Which [`RemoteSchedules`] one answer means. Pure, because every distinction here is a rule a
/// test must be able to state without a host — the same split [`classify_capture`] makes.
pub fn parse_schedules(code: Option<i32>, stdout: &str) -> RemoteSchedules {
    // `command` AND `state` IDENTIFY THE DOCUMENT; `registry` and `entries` are optional here
    // because a usage error carries neither, and requiring them would report a new host's refusal
    // as an old host's silence.
    #[derive(serde::Deserialize)]
    struct Doc {
        command: String,
        state: String,
        #[serde(default)]
        detail: String,
        #[serde(default)]
        registry: Option<String>,
        #[serde(default)]
        entries: Option<Vec<ScheduleEntry>>,
        #[serde(default)]
        tz_offset_secs: Option<i64>,
        #[serde(default)]
        last_runs: Option<BTreeMap<String, crate::scheduler::LastRun>>,
    }
    let Some(doc) = serde_json::from_str::<Doc>(stdout.trim())
        .ok()
        .filter(|d| d.command == "schedule")
    else {
        // NO DISCRIMINATOR, SO THE EXIT CODE DECIDES, exactly as `classify_capture` reads one: 255
        // is ssh's own failure and a signal killed our side, so neither concludes anything about
        // the far host; any other non-zero code came back from over there.
        return match code {
            Some(0) => RemoteSchedules::Unreachable("unreadable answer".to_string()),
            Some(255) | None => RemoteSchedules::Unreachable("unreachable".to_string()),
            Some(_) => RemoteSchedules::Unsupported,
        };
    };
    // BOUNDED HERE, like every other number another machine sends: an offset outside a day is not
    // a UTC offset, and letting one through would move a drawn time by days.
    let zone = doc.tz_offset_secs.filter(|secs| secs.abs() <= 86_400);
    match (doc.state.as_str(), doc.registry, doc.entries) {
        ("done", Some(registry), Some(entries)) => {
            let entries = bound_entries(entries);
            RemoteSchedules::Listed {
                last_runs: bound_last_runs(doc.last_runs.unwrap_or_default(), &entries),
                registry,
                entries,
                tz_offset_secs: zone,
            }
        }
        // A refusal in the far side's own words, bounded to one line for a row like any other.
        _ => RemoteSchedules::Refused(short_error(&doc.detail)),
    }
}

/// Keep only the runs that belong to an entry THIS answer also carried, and sanitise each summary.
///
/// TWO BOUNDS, AND BOTH MATTER. A key with no entry is dropped, so a far host cannot make this map
/// grow past the list it is about however many keys it sends — `bound_entries` has already capped
/// that at [`SCHEDULES_MAX`]. And a summary is AGENT-AUTHORED TEXT FROM ANOTHER MACHINE, drawn in a
/// column on this terminal, so it is clamped and stripped of every control byte, bidi and
/// zero-width character exactly as a far job's transcript is.
/// → `docs/decisions.md`, "a scheduled task's last run is read from the receipt it left".
fn bound_last_runs(
    runs: BTreeMap<String, crate::scheduler::LastRun>,
    entries: &[ScheduleEntry],
) -> BTreeMap<String, crate::scheduler::LastRun> {
    runs.into_iter()
        .filter(|(id, _)| entries.iter().any(|e| &e.id == id))
        .map(|(id, mut run)| {
            run.summary = run.summary.map(|text| {
                text.chars()
                    .filter(|c| !c.is_control() && !crate::state::is_invisible_or_directional(*c))
                    .take(FAR_SUMMARY_MAX)
                    .collect()
            });
            (id, run)
        })
        .collect()
}

/// The most characters of a far summary this draws. One line of a column, generously — the receipt's
/// own `SUMMARY_MAX` is 4 KiB, which is prose for a panel and not for a cell.
const FAR_SUMMARY_MAX: usize = 400;

/// Drop what cannot be one of this host's tasks, and keep at most [`SCHEDULES_MAX`].
///
/// DROPPED, NEVER REPAIRED. Every delegated write carries `--expect` with the entry as it was
/// read, and the far host compares it field by field under its own lease — so an entry this side
/// tidied up would be refused there for ever.
///
/// The FIRST claim on an id wins, because two rows answering to one `(ssh, registry, id)` is the
/// trap this surface is built around, and the far side prints the day in order.
fn bound_entries(entries: Vec<ScheduleEntry>) -> Vec<ScheduleEntry> {
    let mut kept: Vec<ScheduleEntry> = Vec::new();
    for entry in entries {
        let usable = !entry.id.is_empty()
            && entry.id.len() <= 128
            && !entry.id.contains('/')
            && !entry.id.chars().any(char::is_control)
            // A LENGTH BOUND ONLY, not a parse. An expression this side cannot read is still drawn
            // honestly as its own text with no next occurrence beside it, which `at_sod` could not
            // manage — a value past 86_400 had no hour, and `fmt_hhmm` drew the clamp as if it were
            // the time the far pmd would fire at. So only an absurd length is dropped here.
            && entry.cron.len() <= 128
            && !kept.iter().any(|k| k.id == entry.id);
        if usable {
            kept.push(entry);
        }
        if kept.len() == SCHEDULES_MAX {
            break;
        }
    }
    kept
}

/// The sessions in a `pmtui message --list --json` document, or `None` when it is not one.
pub fn parse_listing(stdout: &str) -> Option<Vec<SessionSummary>> {
    parse_document(stdout).map(|(_, sessions)| sessions)
}

/// The whole document: the registry the far host read, and its sessions.
pub fn parse_document(stdout: &str) -> Option<(Option<String>, Vec<SessionSummary>)> {
    // BOTH FIELDS ARE REQUIRED, because together they IDENTIFY a listing. With either defaulted,
    // ANY json object parsed as "that host has zero sessions" — so a host that answered some other
    // document had every row dropped, which is the one thing this module must never do. See
    // `docs/decisions.md`. `message --list --json` always prints both.
    #[derive(serde::Deserialize)]
    struct Listing {
        registry: String,
        sessions: Vec<SessionSummary>,
    }
    serde_json::from_str::<Listing>(stdout.trim())
        .ok()
        .map(|l| (Some(l.registry), l.sessions))
}

/// One line of an ssh failure, fit for a row.
///
/// The LAST non-empty line: ssh's first lines are a banner or a warning, not the reason.
pub fn short_error(stderr: &str) -> String {
    let line = stderr
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .unwrap_or("unreachable");
    let line = line.strip_prefix("ssh: ").unwrap_or(line);
    if line.chars().count() > 60 {
        format!("{}…", line.chars().take(59).collect::<String>())
    } else {
        line.to_string()
    }
}

/// One `capture-pane` over ssh. `None` when the pane could not be read at all.
/// What one `capture-pane` over ssh established. The two failures are DIFFERENT facts and the
/// preview says different things about them, so they are not one `None`.
pub(super) enum Capture {
    /// The pane's rows, colours and all.
    Text(String),
    /// The far tmux RAN and refused: no such session. `ssh` reports its own failures as 255, and a
    /// remote command's exit code otherwise, so a non-255 failure is the far end's answer.
    NoPane,
    /// The pane's rows ran past [`SSH_ANSWER_MAX`], so none of them are drawn.
    TooLarge,
    /// Nothing was established: ssh could not connect, authenticate or spawn.
    Unreachable,
}

pub(super) fn capture(host: &RemoteHost, session: &str) -> Capture {
    let argv = host.capture_argv(session, PREVIEW_LINES);
    // AN OVER-LONG CAPTURE IS NOT DRAWN: a truncated one would be drawn as that pane.
    match run_bounded(&argv, SSH_ANSWER_MAX, Stderr::Discard) {
        Ok(out) => classify_capture(out.code, &out.stdout),
        Err(e) if e == ANSWER_TOO_LARGE => Capture::TooLarge,
        Err(_) => Capture::Unreachable,
    }
}

/// Ask one host for a job's rendered transcript. `None` means the host could not be asked, which
/// is NOT an answer about the job — the slot keeps retrying. `Some("")` means it answered and there
/// is nothing to show.
pub(super) fn fetch_job_log(host: &RemoteHost, id: &str, registry: &str) -> Option<String> {
    let argv = host.session_argv(id, registry, &["--job-log"]);
    let out = run_delegated_read(&argv).ok()?;
    Some(parse_job_log(&String::from_utf8_lossy(&out.stdout)))
}

/// The `job_log` field of a `pmtui session --job-log --json` document, with every control byte but
/// a newline removed, and bidi and zero-width characters too: the text is ANOTHER MACHINE'S AGENT'S
/// OUTPUT and it is drawn on this terminal. Returns the empty string for anything that is not such
/// a document, which the caller words as "nothing to show".
///
/// NO TABS, unlike `parse_remote_steering`: that one seeds an editable field a human saves back, so
/// a dropped tab would look like an edit. This is read-only text, and a tab in a transcript moves
/// the cursor on a terminal drawing fixed columns.
///
/// AN ABSENT FIELD IS A BUILD WITHOUT THE VERB, told apart by the CONTRACT and never the wording:
/// an older pmtui answers `unknown argument "--job-log"` with exit 2, and a new build's own usage
/// error does too. Both read as "nothing to show", which is the honest thing to draw either way.
pub(super) fn parse_job_log(stdout: &str) -> String {
    #[derive(serde::Deserialize)]
    struct Doc {
        command: String,
        job_log: Option<String>,
    }
    if stdout.len() > MAX_JOB_LOG_BYTES {
        return String::new();
    }
    let Ok(doc) = serde_json::from_str::<Doc>(stdout.trim()) else {
        return String::new();
    };
    if doc.command != "session" {
        return String::new();
    }
    doc.job_log
        .unwrap_or_default()
        .chars()
        .filter(|c| !crate::state::is_invisible_or_directional(*c))
        .filter_map(|c| match c {
            // The panel draws one rendered line per row, so a dropped newline would collapse a
            // whole run onto one line.
            '\n' => Some('\n'),
            // A TAB BECOMES A SPACE RATHER THAN NOTHING. Dropping it glues the words either side
            // together — `red\tgap` drawn as `redgap` misrepresents the agent's own output — and
            // keeping it moves the cursor on a panel drawing fixed columns. Neither is acceptable,
            // so it is replaced. `parse_remote_steering` KEEPS tabs for the opposite reason: that
            // text seeds an editable field a human saves back, where a dropped tab reads as an edit.
            '\t' => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

/// Which [`Capture`] an exit code means. Pure, because the whole point of the distinction is the
/// code and a test must be able to state it without a host.
pub(super) fn classify_capture(code: Option<i32>, stdout: &[u8]) -> Capture {
    match code {
        Some(0) => Capture::Text(String::from_utf8_lossy(stdout).into_owned()),
        // 255 is SSH'S OWN failure code; anything else came back from the far shell, so the host
        // answered and tmux is what refused. A signal (`None`) killed our side and is not an
        // answer about the pane.
        Some(255) | None => Capture::Unreachable,
        Some(_) => Capture::NoPane,
    }
}
