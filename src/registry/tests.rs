use super::*;
use tempfile::tempdir;

fn entry(id: &str, enabled: bool) -> ProjectEntry {
    ProjectEntry {
        instance_id: None,
        id: id.into(),
        display_name: None,
        root: PathBuf::from(format!("/tmp/{id}")),
        enabled,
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
    }
}

#[test]
fn round_trips() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("registry.json");
    let reg = Registry {
        projects: vec![entry("a", true), entry("b", false)],
    };
    reg.save(&path).unwrap();
    let back = Registry::load(&path).unwrap();
    assert_eq!(back.projects, reg.projects);
    assert_eq!(Engine::Claude.label(), "claude");
    assert_eq!(Engine::Codex.label(), "codex");
}

#[test]
fn missing_registry_is_empty() {
    let dir = tempdir().unwrap();
    let reg = Registry::load(&dir.path().join("nope.json")).unwrap();
    assert!(reg.projects.is_empty());
}

#[test]
fn enabled_default_true_when_field_absent() {
    let json = r#"{ "projects": [ { "id": "a", "root": "/tmp/a" } ] }"#;
    let reg: Registry = serde_json::from_str(json).unwrap();
    assert!(reg.projects[0].enabled);
}

#[test]
fn agent_loop_entry_round_trips_and_missing_mode_defaults() {
    // AgentLoop mode + resume/cadence fields round-trip; a row with no `mode`
    // field still loads and defaults to AgentLoop via serde.
    let json = r#"{ "projects": [
        { "id": "bot", "display_name": "Release work", "root": "/tmp/bot", "mode": "agent_loop",
          "engine": "claude", "task_title": "Ship task view", "forked_from": "parent", "conversation_id": "uuid-1", "cadence_s": 300 },
        { "id": "old", "root": "/tmp/old" } ] }"#;
    let reg: Registry = serde_json::from_str(json).unwrap();
    let bot = &reg.projects[0];
    assert_eq!(bot.mode, Mode::AgentLoop);
    assert_eq!(bot.display_name.as_deref(), Some("Release work"));
    assert_eq!(bot.engine, Some(Engine::Claude));
    assert_eq!(bot.task_title.as_deref(), Some("Ship task view"));
    assert_eq!(bot.forked_from.as_deref(), Some("parent"));
    assert_eq!(bot.conversation_id.as_deref(), Some("uuid-1"));
    assert_eq!(bot.cadence_s, Some(300));
    let old = &reg.projects[1];
    assert!(old.display_name.is_none());
    assert_eq!(old.mode, Mode::AgentLoop);
    assert!(
        old.task_title.is_none()
            && old.forked_from.is_none()
            && old.conversation_id.is_none()
            && old.cadence_s.is_none()
    );
    // Re-serialize + re-parse to confirm the `agent_loop` rename is stable.
    let round: Registry = serde_json::from_str(&serde_json::to_string(&reg).unwrap()).unwrap();
    assert_eq!(round.projects[0].mode, Mode::AgentLoop);
}

#[test]
fn legacy_retired_modes_load_as_agent_loop_never_wipe_the_registry() {
    // FAIL-SAFE: a pre-purge registry.json carrying the retired `"auto"`/`"interactive"`
    // modes must still LOAD (folding to AgentLoop), not hard-error. A parse error here
    // would make `Registry::load(..).unwrap_or_default()` silently return an EMPTY list,
    // and the next `save` would overwrite every on-disk entry — data loss.
    let json = r#"{ "projects": [
        { "id": "phase", "root": "/tmp/phase", "mode": "auto" },
        { "id": "raw",   "root": "/tmp/raw",   "mode": "interactive" },
        { "id": "now",   "root": "/tmp/now",   "mode": "agent_loop" } ] }"#;
    let reg: Registry = serde_json::from_str(json).expect("legacy modes must not error");
    assert_eq!(reg.projects.len(), 3, "no entry may be dropped on load");
    for p in &reg.projects {
        assert_eq!(p.mode, Mode::AgentLoop, "{} should fold to AgentLoop", p.id);
    }
}

#[test]
fn update_appends_without_wiping_and_refuses_a_corrupt_file() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("registry.json");

    // Absent: `update` starts from default and writes the first entry.
    Registry::update(&path, |r| r.projects.push(entry("a", true))).unwrap();
    assert_eq!(Registry::load(&path).unwrap().projects.len(), 1);

    // Present + valid: a second update APPENDS, keeping the first — no wipe.
    Registry::update(&path, |r| r.projects.push(entry("b", true))).unwrap();
    let ids: Vec<_> = Registry::load(&path)
        .unwrap()
        .projects
        .into_iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(ids, vec!["a".to_string(), "b".to_string()]);

    // CORRUPT: a garbage file must make `update` Err WITHOUT saving — the data-loss guard.
    // The old `load().unwrap_or_default()` + push + save would have wiped it to a one-entry
    // list here.
    std::fs::write(&path, b"{ this is not json").unwrap();
    assert!(
        Registry::update(&path, |r| r.projects.push(entry("c", true))).is_err(),
        "update must refuse a corrupt registry, not default-then-save"
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "{ this is not json",
        "the corrupt bytes are left untouched — nothing was overwritten"
    );
}

#[test]
fn enabled_filter() {
    let reg = Registry {
        projects: vec![entry("a", true), entry("b", false), entry("c", true)],
    };
    let ids: Vec<&str> = reg.enabled().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "c"]);
}

#[test]
fn entry_without_worker_model_loads_as_none() {
    let json = r#"{"id":"x","root":"/tmp","enabled":true,"mode":"agent_loop","engine":"claude"}"#;
    let e: ProjectEntry = serde_json::from_str(json).expect("legacy entry must parse");
    assert_eq!(e.worker_model, None);
}

#[test]
fn worker_model_round_trips() {
    let json = r#"{"id":"x","root":"/tmp","enabled":true,"mode":"agent_loop","engine":"codex","worker_model":"openai.gpt-5.6-sol"}"#;
    let e: ProjectEntry = serde_json::from_str(json).expect("must parse");
    assert_eq!(e.worker_model.as_deref(), Some("openai.gpt-5.6-sol"));
}

fn launch(state: LaunchState, outcome: Option<SpawnOutcome>) -> LaunchRecord {
    LaunchRecord {
        server: None,
        request_id: "550e8400-e29b-41d4-a716-446655440000".into(),
        args_hash: "ab12".into(),
        state,
        outcome,
        kind: LaunchKind::Job,
        branch: None,
        base_commit: None,
        land_target: None,
        socket: None,
    }
}

#[test]
fn legacy_entry_without_spawn_fields_loads_with_none() {
    let json = r#"{"id":"x","root":"/tmp","enabled":false,"mode":"agent_loop","engine":"claude"}"#;
    let e: ProjectEntry = serde_json::from_str(json).expect("legacy entry must parse");
    assert_eq!(e.spawned_by, None);
    assert_eq!(e.launch, None);
    assert!(
        !e.is_staged_spawn(),
        "a paused row with no launch record is not a staged spawn"
    );
}

#[test]
fn launch_record_round_trips_snake_case() {
    let cases = [
        (LaunchState::Pending, None, r#""state":"pending""#),
        (LaunchState::Attempted, None, r#""state":"attempted""#),
        (LaunchState::Started, None, r#""state":"started""#),
        (
            LaunchState::FailedBeforeStart,
            None,
            r#""state":"failed_before_start""#,
        ),
        (
            LaunchState::Started,
            Some(SpawnOutcome::Ready),
            r#""outcome":"ready""#,
        ),
        (
            LaunchState::Started,
            Some(SpawnOutcome::NeedsAttention),
            r#""outcome":"needs_attention""#,
        ),
        (
            LaunchState::Attempted,
            Some(SpawnOutcome::OutcomeUnknown),
            r#""outcome":"outcome_unknown""#,
        ),
    ];
    for (state, outcome, needle) in cases {
        let mut e = entry("child", false);
        e.spawned_by = Some("parent".into());
        e.launch = Some(launch(state, outcome));
        let json = serde_json::to_string(&e).unwrap();
        assert!(json.contains(needle), "{needle} missing from {json}");
        assert!(json.contains(r#""spawned_by":"parent""#), "{json}");
        assert!(json.contains(r#""args_hash":"ab12""#), "{json}");
        let back: ProjectEntry = serde_json::from_str(&json).unwrap();
        assert_eq!(back, e);
    }
}

#[test]
fn absent_spawn_fields_are_not_serialized() {
    let json = serde_json::to_string(&entry("a", true)).unwrap();
    assert!(!json.contains("spawned_by"), "{json}");
    assert!(!json.contains("launch"), "{json}");
    let json = serde_json::to_string(&launch(LaunchState::Pending, None)).unwrap();
    assert!(!json.contains("outcome"), "{json}");
}

#[test]
fn only_a_disabled_row_mid_spawn_is_staged() {
    for (state, enabled, staged) in [
        (LaunchState::Pending, false, true),
        (LaunchState::Attempted, false, true),
        (LaunchState::FailedBeforeStart, false, true),
        (LaunchState::Started, false, false),
        (LaunchState::Pending, true, false),
        (LaunchState::Attempted, true, false),
    ] {
        let mut e = entry("child", enabled);
        e.launch = Some(launch(state, None));
        assert_eq!(e.is_staged_spawn(), staged, "{state:?} enabled={enabled}");
    }
}

/// CONCURRENT WRITERS DO NOT LOSE EACH OTHER'S CHANGES.
///
/// The atomic replace in `save` only stops a torn file. Without the write lease both threads load
/// the same bytes and the second save discards the first's row — which is the race a CLI mutating
/// a registry a dashboard is watching would hit constantly. Many threads, each adding its own
/// row: all of them must survive.
#[test]
fn concurrent_updates_do_not_lose_rows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("registry.json");
    Registry::default().save(&path).unwrap();

    const WRITERS: usize = 12;
    std::thread::scope(|s| {
        for n in 0..WRITERS {
            let path = path.clone();
            s.spawn(move || {
                Registry::update(&path, |reg| {
                    reg.projects.push(entry(&format!("row-{n}"), true));
                })
                .expect("each update succeeds");
            });
        }
    });

    let reg = Registry::load(&path).expect("still parses");
    assert_eq!(
        reg.projects.len(),
        WRITERS,
        "every writer's row survived; got {:?}",
        reg.projects.iter().map(|p| &p.id).collect::<Vec<_>>()
    );
}

/// The lease must not change the corrupt-file guarantee: a broken registry is still never
/// overwritten, lock or no lock.
#[test]
fn a_corrupt_registry_is_still_refused_under_the_lock() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("registry.json");
    std::fs::write(&path, "{not json").unwrap();
    assert!(Registry::update(&path, |reg| reg.projects.clear()).is_err());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "{not json",
        "the broken file is untouched"
    );
}

#[test]
fn the_write_lease_actually_excludes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("registry.json");
    Registry::default().save(&path).unwrap();
    let lock = crate::lease::write_lock_path(&path);

    let held = crate::lease::acquire_with_retry(&lock, 10, std::time::Duration::from_millis(5))
        .expect("the lock file is creatable")
        .expect("nobody else holds it");
    // WHILE HELD, a second acquire must fail — including from this same process. If flock did not
    // exclude here the lease would be decorative and `update` would serialise nothing.
    assert!(
        crate::lease::acquire_with_retry(&lock, 2, std::time::Duration::from_millis(5))
            .expect("probe runs")
            .is_none(),
        "the lease must exclude a second writer"
    );
    // And a contended `update` REFUSES rather than writing unlocked, which is the behaviour that
    // keeps a lost update impossible.
    let err = Registry::update(&path, |reg| reg.projects.push(entry("sneaky", true)))
        .expect_err("a contended update refuses");
    assert!(
        err.to_string().contains("nothing was changed"),
        "it says the write did not happen: {err}"
    );
    drop(held);
    // Released, the same write succeeds.
    Registry::update(&path, |reg| reg.projects.push(entry("fine", true))).expect("now it writes");
    assert_eq!(Registry::load(&path).unwrap().projects.len(), 1);
}

/// THE MIGRATION STAMPS ONLY WHAT IS MISSING, and is safe to run on every dashboard start.
#[test]
fn stamping_row_identities_mints_only_the_missing_ones_and_preserves_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    reg.projects.push(entry("a", true));
    reg.projects.push(entry("b", true));
    reg.projects[1].instance_id = Some("already-mine".into());
    reg.save(&path).unwrap();

    let stamped = Registry::lease(&path)
        .unwrap()
        .migrate_instance_ids()
        .unwrap();
    assert_eq!(stamped, 1, "only the row with no token is stamped");
    let after = Registry::load(&path).unwrap();
    let minted = after.projects[0]
        .instance_id
        .clone()
        .expect("a was stamped");
    assert_eq!(
        after.projects[1].instance_id.as_deref(),
        Some("already-mine"),
        "an existing token is never replaced"
    );

    // IDEMPOTENT, and a second run writes NOTHING: a no-op rewrite would touch the mtime of a file
    // other processes watch for nothing.
    let before = std::fs::metadata(&path).unwrap().modified().unwrap();
    assert_eq!(
        Registry::lease(&path)
            .unwrap()
            .migrate_instance_ids()
            .unwrap(),
        0
    );
    assert_eq!(
        std::fs::metadata(&path).unwrap().modified().unwrap(),
        before
    );
    assert_eq!(
        Registry::load(&path).unwrap().projects[0]
            .instance_id
            .as_deref(),
        Some(minted.as_str()),
        "a rerun keeps the token it already minted"
    );
}

/// A WRITER THAT PREDATES THE FIELD drops it on save, so a machine can go from stamped back to
/// unstamped. The rerun must mint a NEW token there — any confirmation captured against the old one
/// is then correctly refused, which is the whole point of failing closed.
#[test]
fn a_row_whose_token_was_erased_is_stamped_again_with_a_different_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    reg.projects.push(entry("a", true));
    reg.save(&path).unwrap();
    Registry::lease(&path)
        .unwrap()
        .migrate_instance_ids()
        .unwrap();
    let first = Registry::load(&path).unwrap().projects[0]
        .instance_id
        .clone()
        .unwrap();

    // What an old `session --rename` does to the row: rewrite it without the field.
    Registry::update(&path, |reg| reg.projects[0].instance_id = None).unwrap();
    assert_eq!(
        Registry::lease(&path)
            .unwrap()
            .migrate_instance_ids()
            .unwrap(),
        1
    );
    let second = Registry::load(&path).unwrap().projects[0]
        .instance_id
        .clone()
        .unwrap();
    assert_ne!(first, second, "the replacement token is a new one");
}

/// LOSING A ROW IS WORSE THAN NOT STAMPING ONE. An unlocked lease means the lock file itself could
/// not be used, and a read-modify-write under it can drop a concurrent writer's row — so identity
/// stamping, unlike an ordinary mutation, refuses rather than proceeding.
#[test]
fn stamping_refuses_a_lease_that_does_not_actually_hold_its_lock() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("registry.json");
    let mut reg = Registry::default();
    reg.projects.push(entry("a", true));
    reg.save(&path).unwrap();

    // The shape `Registry::lease` hands back when `acquire_with_retry` itself errored. Built here
    // rather than simulated, because a read-only mount is not reproducible in a unit test.
    let unlocked = WriteLease {
        path: &path,
        _lease: None,
    };
    assert!(!unlocked.is_locked());
    let err = unlocked
        .migrate_instance_ids()
        .expect_err("an unheld lease refuses");
    assert!(
        !err.is_retryable(),
        "a broken lock path does not fix itself: {err}"
    );
    assert!(
        err.to_string().contains("write lease"),
        "it says what it refused for: {err}"
    );
    assert!(
        Registry::load(&path).unwrap().projects[0]
            .instance_id
            .is_none(),
        "and it stamped nothing"
    );
}

/// A SAVE WRITES THROUGH AN ALIAS, NOT OVER IT. `write_json_atomic` renames a temporary file into
/// place and a rename REPLACES a symlink with a regular file, so saving through an alias used to
/// split one fleet into two registries that then diverged in silence.
/// → `docs/decisions.md`, "a derived path is only as unique as the spelling it came from".
#[test]
fn saving_through_an_alias_writes_the_target_and_keeps_the_link() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real/registry.json");
    std::fs::create_dir_all(real.parent().unwrap()).unwrap();
    Registry::default().save(&real).unwrap();
    let alias = dir.path().join("alias.json");
    std::os::unix::fs::symlink(&real, &alias).unwrap();

    Registry::update(&alias, |reg| {
        reg.projects.push(entry("demo", true));
    })
    .unwrap();

    assert!(
        std::fs::symlink_metadata(&alias).unwrap().is_symlink(),
        "the alias must still be a link, or the fleet has split in two"
    );
    assert_eq!(
        Registry::load(&real).unwrap().projects.len(),
        1,
        "and the row must be in the target, not in a new file beside it"
    );
}
