//! A scheduled task may name the engine and the model its job runs on, and an entry that names
//! neither still fires exactly as it did before the fields existed.
//!
//! The fixtures come from [`super::fire`], because the fact under test is what reaches the
//! PUBLISHED REQUEST — the only thing a broker reads — rather than what the struct holds.

use std::path::PathBuf;

use crate::registry::Engine;
use crate::scheduler::ScheduleEntry;
use crate::scheduler::fire::keep_schedules;

use super::fire::{at, fixture, requests};

const NINE: u32 = 9 * 3_600;

fn entry(folder: &std::path::Path, agent: Option<Engine>, model: Option<String>) -> ScheduleEntry {
    ScheduleEntry {
        id: "morning".into(),
        folder: folder.to_path_buf(),
        cron: "0 9 * * *".into(),
        tz_offset_secs: None,
        task: "sweep the overnight failures".into(),
        agent,
        model,
        enabled: true,
    }
}

/// THE ENTRY'S CHOICE REACHES THE REQUEST. The broker resolves a `None` from the dashboard, so an
/// entry that asked for codex and got the default back would run the wrong engine in silence.
#[test]
fn a_scheduled_entry_carries_its_engine_and_model_into_the_request() {
    let work = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![entry(
        work.path(),
        Some(Engine::Codex),
        Some("gpt-5-codex".into()),
    )]);

    let fired = keep_schedules(&registry, at(1, NINE), 0);

    assert_eq!(fired.published, vec!["morning".to_string()]);
    let published = requests(&registry);
    assert_eq!(published.len(), 1, "{published:?}");
    assert_eq!(published[0].args.agent, Some(Engine::Codex));
    assert_eq!(published[0].args.model.as_deref(), Some("gpt-5-codex"));
}

/// EITHER FIELD ALONE IS ENOUGH: a task can name a model on the default engine, or an engine and
/// let that engine choose the model.
#[test]
fn an_engine_without_a_model_and_a_model_without_an_engine_both_travel() {
    let work = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![entry(work.path(), Some(Engine::Claude), None)]);
    keep_schedules(&registry, at(1, NINE), 0);
    let published = requests(&registry);
    assert_eq!(published[0].args.agent, Some(Engine::Claude));
    assert_eq!(published[0].args.model, None);

    let work = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![entry(work.path(), None, Some("opus".into()))]);
    keep_schedules(&registry, at(1, NINE), 0);
    let published = requests(&registry);
    assert_eq!(published[0].args.agent, None);
    assert_eq!(published[0].args.model.as_deref(), Some("opus"));
}

/// AN ENTRY THAT NAMES NEITHER FIRES AS IT ALWAYS DID — which is every entry in every schedules
/// file written before these fields existed. `None` reaches the request, so the dashboard resolves
/// the default from the parent row exactly as it did before.
#[test]
fn an_entry_that_names_neither_publishes_the_request_it_always_did() {
    let work = tempfile::tempdir().unwrap();
    let (_d, registry) = fixture(vec![entry(work.path(), None, None)]);

    keep_schedules(&registry, at(1, NINE), 0);

    let published = requests(&registry);
    assert_eq!(published.len(), 1, "{published:?}");
    assert_eq!(published[0].args.agent, None, "no engine was asked for");
    assert_eq!(published[0].args.model, None, "no model was asked for");
    assert_eq!(published[0].args.message, "sweep the overnight failures");
    assert_eq!(published[0].args.dir.as_deref(), Some(work.path()));
}

/// A FILE WRITTEN BEFORE THESE FIELDS STILL READS. They are optional-with-default for the reason
/// `at_sod` measured: serde fails a `Vec<ScheduleEntry>` as a unit, so a required field would make
/// one old entry take a whole host's list down.
/// → `docs/decisions.md`, "an old build refuses the whole list, and that is the safe failure".
#[test]
fn an_entry_written_before_these_fields_reads_as_no_choice() {
    let entry: ScheduleEntry = serde_json::from_str(
        r#"{"id":"e1","folder":"/tmp/proj","cron":"0 9 * * *","task":"sweep","enabled":true}"#,
    )
    .expect("parsed");

    assert_eq!(entry.agent, None);
    assert_eq!(entry.model, None);
    assert_eq!(entry.cron, "0 9 * * *");
}

/// AND AN OLDER READER SEES NO NEW KEY AT ALL. `skip_serializing_if` is what keeps that true: a
/// `null` written for every task would be a field an older build must still ignore, and the
/// contract it is ignored under is "an unknown field", not "a known field holding nothing".
#[test]
fn a_task_with_no_choice_writes_no_key_for_it() {
    let bare = ScheduleEntry {
        id: "e1".into(),
        folder: PathBuf::from("/tmp/proj"),
        cron: "0 9 * * *".into(),
        tz_offset_secs: None,
        task: "sweep".into(),
        agent: None,
        model: None,
        enabled: true,
    };

    let json = serde_json::to_string(&bare).expect("serialises");
    assert!(!json.contains("agent"), "{json}");
    assert!(!json.contains("model"), "{json}");

    let chosen = ScheduleEntry {
        agent: Some(Engine::Codex),
        model: Some("gpt-5-codex".into()),
        ..bare.clone()
    };
    let json = serde_json::to_string(&chosen).expect("serialises");
    assert!(json.contains(r#""agent":"codex""#), "{json}");
    assert!(json.contains(r#""model":"gpt-5-codex""#), "{json}");
    assert_eq!(
        serde_json::from_str::<ScheduleEntry>(&json).expect("round trips"),
        chosen
    );
}
