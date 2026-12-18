//! The pmtui-spawn skill: the procedure an agent follows to hand independent work to a new
//! Standard session, and the shared pre-launch installer that ships it into a session's project
//! root only when the terminal names pmtui (`PMTUI_BIN`).

use std::fs;
use std::path::{Path, PathBuf};

use crate::registry::Engine;
use crate::state::ProjectPaths;
use crate::tmux::ManagedEnv;

use super::{
    CLAUDE_SPAWN_SKILL_LINK_REL_PATH, CLAUDE_SPAWN_SKILL_LINK_TARGET,
    CLAUDE_WORKER_SKILL_LINK_TARGET, SPAWN_SKILL_MD, SPAWN_SKILL_NAME, SPAWN_SKILL_REL_PATH,
    WORKER_SKILL_MD, claude_skill_link_target, ensure_claude_worker_skill_link,
    install_spawn_skill, install_spawn_skill_for_launch,
};

fn launch_env(bin: Option<&str>) -> ManagedEnv {
    ManagedEnv {
        session_id: "bot".into(),
        state_dir: PathBuf::from("/unused/.project-state/sessions/bot-00000000"),
        pmtui_bin: bin.map(PathBuf::from),
        registry: None,
    }
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink())
}

#[test]
fn spawn_skill_body_names_the_command_request_id_and_every_state() {
    let s = SPAWN_SKILL_MD;
    let prose = s.split_whitespace().collect::<Vec<_>>().join(" ");

    assert!(s.starts_with("---\n"), "has YAML frontmatter");
    assert!(
        s.contains("\nname: pmtui-spawn\n"),
        "frontmatter names the skill"
    );
    assert!(
        s.contains("\ndescription: "),
        "has a description for auto-invocation"
    );

    // Step 3: one generated request id, then the exact command with that id.
    assert!(s.contains("id=$(cat /proc/sys/kernel/random/uuid"));
    // `--wait` is IN the command: it is what makes one call come back with the child's result instead
    // of with "it started", which is the difference between reading a receipt and reading a transcript.
    assert!(s.contains(
        "\"$PMTUI_BIN\" spawn --request-id \"$id\" --title \"<short title>\" --message \
         \"<Target / Change / Constraints / Ownership / Acceptance>\" --wait 120 --json"
    ));
    // A lowercase id on a host without /proc (macOS): `is_valid_request_id` is lowercase only.
    assert!(s.contains("uuidgen | tr 'A-F' 'a-f'"));

    // Step 4: stdout JSON is the answer whatever the exit code, and every printed state has a rule.
    // EVERY JOB OUTCOME IS HERE, because the whole point of the receipt is that a parent reads the
    // answer from it. A skill that stopped at `ready` is what sent one to read its child's transcript.
    assert!(prose.contains("Parse the JSON on stdout even when the exit code is nonzero."));
    for state in [
        "`done`",
        "`needs_human`",
        "`ended_without_result`",
        "`cancelled`",
        "`queued`",
        "`in_progress`",
        "`needs_attention`",
        "`failed`",
        "`outcome_unknown`",
    ] {
        assert!(
            s.contains(state),
            "the procedure must say what {state} means"
        );
    }
    // What to DO with the answer, not merely that it exists.
    assert!(
        prose.contains("report `result.summary` to the human"),
        "a finished job's summary must be reported"
    );
    assert!(
        prose.contains("relay `result.summary` as the child's question"),
        "a job that needs a person must be relayed, not re-dispatched"
    );
    // HOW TO CHECK BACK when the length is unknown: one listing for every child, and the same id when
    // it waits again. A skill that only said "wait longer" would be asking a parent to guess.
    // FAN OUT, THEN ASK. Each dispatch waits, so a skill that only showed the single-child call had an
    // agent run five independent children in series — seen in a real session.
    assert!(
        prose.contains("dispatch them all first"),
        "spawning several must say to dispatch before waiting"
    );
    assert!(
        prose.contains("--wait 0"),
        "the fan-out needs the flag that does not wait"
    );
    assert!(
        prose.contains("--status"),
        "the procedure must say how to ask about every child"
    );
    assert!(
        prose.contains("no ids to remember"),
        "the listing's point is that it needs no bookkeeping"
    );
    assert!(
        prose.contains("Never make a new id for the same task"),
        "an unfinished job is checked again under its own id"
    );
    // THE AUTHOR DOES NOT GRADE ITS OWN WORK. A `done` receipt is the harness saying the run
    // succeeded, which is not the acceptance step 2 told the dispatcher to name. The check is its
    // own child, and it reads the author's branch out of its own worktree.
    assert!(
        prose.contains("The author of the work must not grade it."),
        "a checked part needs a checker that wrote none of it"
    );
    assert!(
        prose.contains("verdict: pass"),
        "the checker's verdict must be the first line of its summary"
    );
    // OWNERSHIP IS CHECKED AFTER THE FACT, because the worktree bounds nothing inside itself: a
    // child may write any path in its own tree, so the receipt is where straying is seen.
    // IN THE LISTING'S STEP, not the dispatch arm's: the dispatch form nests the receipt, whose
    // `ReceiptWork` omits an empty field, so the comparison was told to read a key that is missing
    // on exactly the clean case. The listing's `StatusWork` always carries all five.
    assert!(
        prose.contains("This form always carries every")
            && prose.contains("compare `work.touched` with the ownership you named"),
        "the comparison must sit with the form that always carries the field"
    );
    assert!(
        prose.contains("OMITS an empty field"),
        "the dispatch arm must warn that its nested receipt branches on shape"
    );
    assert!(
        prose.contains("A cut list proves nothing."),
        "a truncated `touched` must not read as a clean comparison"
    );
    // AND NEITHER DOES AN EMPTY ONE FROM A DIRTY CHILD: `worktree::collect` fills `touched` from
    // COMMITS, so an uncommitted child reports no paths at all, which reads as "it strayed nowhere".
    assert!(
        prose.contains("An empty list with `work.uncommitted` true also proves nothing"),
        "an uncommitted child's empty path list must not read as a clean comparison"
    );
    // THE CHECKER READS THE COMMIT, IT DOES NOT CHECK THE BRANCH OUT. When the author left
    // uncommitted work its worktree is KEPT with that branch checked out, and git refuses the same
    // branch in a second worktree. THE COMMIT MUST BE ONE THE CHECKER CAN RESOLVE: `work.commit` is
    // in every receipt, while `JobWorktree::base` lives on the ROW, which retirement removes. A
    // merge-base range is empty once the author has landed, since the checker branches from there.
    assert!(
        prose.contains("git show <work.commit>")
            && prose.contains("git checkout --detach <work.commit>"),
        "the checker reads a commit it can resolve, landed or not"
    );
    assert!(
        !prose.contains("git diff <base>..<branch>"),
        "no placeholder a parent cannot substitute"
    );
    assert!(prose.contains("Never spawn a replacement."));
    assert!(s.contains("`error.code`"));

    // `failed` is acted on by its code: only a fixed argument earns a new id.
    assert!(!prose.contains("A new id is fine"), "no blanket retry rule");
    for (codes, rule) in [
        (
            &["`request_conflict`"][..],
            "Rerun the command with the original arguments and the same `--request-id` to check \
             on it. Never make a new id for the same task.",
        ),
        (
            &["`request_unwritable`"][..],
            "rerun the same command, with the same `--request-id`, later.",
        ),
        (&["`dir_not_allowed`"][..], "stop and ask the human."),
        (
            &[
                "`invalid_argument`",
                "`dir_not_found`",
                "`message_too_long`",
                "`invalid_request`",
            ][..],
            "nothing ran. Fix the argument, then retry with a new id.",
        ),
    ] {
        let line = prose
            .split(" - ")
            .find(|item| codes.iter().all(|code| item.contains(code)))
            .unwrap_or_else(|| panic!("no rule names {codes:?}"));
        assert!(line.contains(rule), "{codes:?} must say {rule:?}: {line}");
    }
    assert!(prose.contains("Any other code: stop and tell the human the code and its message."));

    // Steps 1, 2 and 5.
    assert!(prose.contains("Spawn only independent work that can proceed without you."));
    assert!(prose.contains("Do the rest yourself."));
    for part in [
        "target",
        "change",
        "constraints",
        "ownership",
        "observable acceptance",
    ] {
        assert!(
            prose.contains(part),
            "the Message spec must name its {part}"
        );
    }
    assert!(prose.contains("A job cannot spawn."));
    // THERE IS NO CAP ON ASKING, and now none on running either. The skill used to say extra
    // children "wait their turn", under a per-parent cap of five that counted ROWS — so a sibling
    // that failed or was cancelled held its place and five of them blocked a parent for good. The
    // cap is gone; pacing is `spawn::MAX_UNFINISHED_PER_PARENT` at discovery, which an agent never
    // sees. It must not ration, and it must not be sent to a human over a number.
    assert!(
        prose.contains("Ask for the children the work needs"),
        "the skill must not have an agent ration its own fan-out"
    );
    assert!(
        !prose.contains("wait their turn") && !prose.contains("child_limit_reached"),
        "no cap, and no code for one that an agent could never receive"
    );
    // A WORKTREE IS WHERE THE WORK IS. A parent that does not know its child committed elsewhere reports
    // "done" and leaves a human looking at an unchanged checkout.
    assert!(
        prose.contains("work.commit") && prose.contains("work.branch"),
        "the skill must say where a child's commit is"
    );
    assert!(
        prose.contains("landed its commit on your project folder's branch"),
        "and that the child lands it, so the human never merges"
    );
    assert!(
        prose.contains("the commit is still on `work.branch`"),
        "and where work that did not land is"
    );
    // Cancel is part of the procedure: a parent that cannot stop its child has no bound on it at all.
    assert!(
        prose.contains("--cancel"),
        "the procedure must say how to stop a child"
    );

    // The skill is shared by every session in a project root: no per-session path is baked in.
    assert!(
        !s.contains("/.project-state/"),
        "no baked-in per-session path"
    );
}

/// TWO RUNS, AND NOTHING SKIPPED IN EITHER. The job procedure is steps 1 to 7; the session section
/// then restarts at 1 for the five rules that differ, because it is a different form rather than
/// more of the same procedure. A duplicated or skipped number is how a reader loses its place in a
/// list it is meant to follow in order.
#[test]
fn spawn_skill_numbers_the_job_procedure_then_restarts_for_the_session_form() {
    let numbered: Vec<&str> = SPAWN_SKILL_MD
        .lines()
        .filter_map(|line| {
            let (number, _) = line.trim_start().split_once(". ")?;
            (!number.is_empty() && number.chars().all(|c| c.is_ascii_digit())).then_some(number)
        })
        .collect();
    assert_eq!(
        numbered,
        ["1", "2", "3", "4", "5", "6", "7", "1", "2", "3", "4", "5"]
    );
}

#[test]
fn spawn_skill_name_and_paths_are_stable() {
    assert_eq!(SPAWN_SKILL_NAME, "pmtui-spawn");
    assert_eq!(SPAWN_SKILL_REL_PATH, ".agents/skills/pmtui-spawn/SKILL.md");
    assert_eq!(
        CLAUDE_SPAWN_SKILL_LINK_REL_PATH,
        ".claude/skills/pmtui-spawn"
    );
    assert_eq!(
        CLAUDE_SPAWN_SKILL_LINK_TARGET,
        "../../.agents/skills/pmtui-spawn"
    );
    assert_eq!(
        claude_skill_link_target(SPAWN_SKILL_NAME),
        Path::new(CLAUDE_SPAWN_SKILL_LINK_TARGET)
    );
    assert_eq!(
        claude_skill_link_target(super::WORKER_SKILL_NAME),
        Path::new(CLAUDE_WORKER_SKILL_LINK_TARGET),
        "the generalized link helper keeps the worker's exact target"
    );
}

#[test]
fn claude_install_writes_the_canonical_body_and_its_exact_alias() {
    let dir = tempfile::tempdir().unwrap();
    let paths = ProjectPaths::for_session(dir.path(), "bot");

    install_spawn_skill(&paths, Engine::Claude).unwrap();

    assert_eq!(
        fs::read_to_string(paths.canonical_spawn_skill_file()).unwrap(),
        SPAWN_SKILL_MD
    );
    let link = paths.claude_spawn_skill_dir();
    assert!(
        is_symlink(&link),
        "Claude reaches the canonical copy through a symlink"
    );
    assert_eq!(
        fs::read_link(&link).unwrap(),
        PathBuf::from(CLAUDE_SPAWN_SKILL_LINK_TARGET)
    );
    assert_eq!(
        fs::read_to_string(link.join("SKILL.md")).unwrap(),
        SPAWN_SKILL_MD
    );
    assert!(
        !dir.path().join("AGENTS.md").exists(),
        "the installer never creates the user's AGENTS.md"
    );
}

#[test]
fn codex_install_writes_only_the_canonical_body() {
    let dir = tempfile::tempdir().unwrap();
    let paths = ProjectPaths::for_session(dir.path(), "bot");

    install_spawn_skill(&paths, Engine::Codex).unwrap();

    assert_eq!(
        fs::read_to_string(paths.canonical_spawn_skill_file()).unwrap(),
        SPAWN_SKILL_MD
    );
    assert!(
        !paths.claude_root_dir().exists(),
        "Codex discovers .agents/skills natively and needs no Claude directory"
    );
}

#[test]
fn install_refreshes_a_stale_body_and_leaves_the_worker_skill_alone() {
    let dir = tempfile::tempdir().unwrap();
    let paths = ProjectPaths::for_session(dir.path(), "bot");
    let worker = paths.canonical_worker_skill_file();
    fs::create_dir_all(worker.parent().unwrap()).unwrap();
    fs::write(&worker, WORKER_SKILL_MD).unwrap();
    ensure_claude_worker_skill_link(&paths).unwrap();
    fs::create_dir_all(paths.canonical_spawn_skill_file().parent().unwrap()).unwrap();
    fs::write(paths.canonical_spawn_skill_file(), "an older spawn skill").unwrap();

    install_spawn_skill(&paths, Engine::Claude).unwrap();
    install_spawn_skill(&paths, Engine::Claude).unwrap();

    assert_eq!(
        fs::read_to_string(paths.canonical_spawn_skill_file()).unwrap(),
        SPAWN_SKILL_MD
    );
    assert_eq!(
        fs::read_to_string(paths.claude_project_skill_file()).unwrap(),
        WORKER_SKILL_MD,
        "the worker skill and its alias are untouched"
    );
    assert_eq!(
        fs::read_link(paths.claude_project_skill_dir()).unwrap(),
        PathBuf::from(CLAUDE_WORKER_SKILL_LINK_TARGET)
    );
}

#[test]
fn install_reports_a_blocked_skill_directory_file_or_claude_alias() {
    // `.agents` is a regular file: the canonical directory cannot be created.
    let dir = tempfile::tempdir().unwrap();
    let paths = ProjectPaths::for_session(dir.path(), "bot");
    fs::write(dir.path().join(".agents"), "keep").unwrap();
    let error = install_spawn_skill(&paths, Engine::Codex).unwrap_err();
    assert!(format!("{error:#}").contains("pmtui-spawn"), "{error:#}");
    assert_eq!(
        fs::read_to_string(dir.path().join(".agents")).unwrap(),
        "keep"
    );

    // The SKILL.md path is a directory: the atomic replace cannot land.
    let dir = tempfile::tempdir().unwrap();
    let paths = ProjectPaths::for_session(dir.path(), "bot");
    fs::create_dir_all(paths.canonical_spawn_skill_file()).unwrap();
    let error = install_spawn_skill(&paths, Engine::Codex).unwrap_err();
    assert!(format!("{error:#}").contains("SKILL.md"), "{error:#}");

    // `.claude` is a regular file: the canonical copy lands, the alias is refused.
    let dir = tempfile::tempdir().unwrap();
    let paths = ProjectPaths::for_session(dir.path(), "bot");
    fs::write(paths.claude_root_dir(), "keep").unwrap();
    let error = install_spawn_skill(&paths, Engine::Claude).unwrap_err();
    assert!(format!("{error:#}").contains("Claude"), "{error:#}");
    assert_eq!(
        fs::read_to_string(paths.canonical_spawn_skill_file()).unwrap(),
        SPAWN_SKILL_MD
    );
    assert_eq!(fs::read_to_string(paths.claude_root_dir()).unwrap(), "keep");
}

#[test]
fn launch_installer_ships_the_skill_only_with_a_terminal_that_names_pmtui() {
    let dir = tempfile::tempdir().unwrap();
    let paths = ProjectPaths::new(dir.path());

    install_spawn_skill_for_launch(dir.path(), Engine::Claude, &launch_env(None)).unwrap();
    assert!(
        !paths.canonical_spawn_skill_file().exists(),
        "without PMTUI_BIN the skill's command could not run, so nothing is installed"
    );
    assert!(!paths.claude_spawn_skill_dir().exists());

    install_spawn_skill_for_launch(dir.path(), Engine::Claude, &launch_env(Some("/opt/pmtui")))
        .unwrap();
    assert_eq!(
        fs::read_to_string(paths.canonical_spawn_skill_file()).unwrap(),
        SPAWN_SKILL_MD
    );
    assert!(is_symlink(&paths.claude_spawn_skill_dir()));
}

/// THE SESSION FORM IS A DIFFERENT ASK, and the skill must keep it apart from the job's vocabulary.
/// A `ready` that an agent reads with the job rules in mind is a launch mistaken for a finish; a
/// cancel it believes in is a poll with no exit; and a peer it believes it commands is this
/// product's one standing refusal. Each of those is a line here.
#[test]
fn the_skill_tells_the_two_forms_apart() {
    // Whitespace is collapsed because the file is hard-wrapped: a sentence spans lines.
    let prose = SPAWN_SKILL_MD
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        prose.contains("Add `--session` to ask for a SESSION instead of a job."),
        "the flag is the whole difference, so it is named: {prose}"
    );
    assert!(
        prose.contains("`ready` means the session is up."),
        "`ready` must be given its meaning for THIS form"
    );
    assert!(
        prose.contains("This form waits for no result, because a session reports none."),
        "and it must say no result is coming"
    );
    assert!(
        prose.contains("You cannot cancel it. Its human closes it with `d`."),
        "a session is not cancellable, and the skill says who closes it"
    );
    assert!(
        prose.contains("It carries no orders from you."),
        "a session is a peer, and a peer takes no orders"
    );
    assert!(
        prose.contains("pmtui-message"),
        "it must point at how to talk to the session it just made"
    );
    // The job's own rules stay put, so the two cannot be read as one procedure.
    assert!(prose.contains("A job cannot spawn."));
    // A SPAWNED SESSION CANNOT SPAWN EITHER, and the skill must not promise that it can: the
    // depth rule is in `plan_child`, which refuses ANY parent whose own `spawned_by` is set,
    // whatever kind it is. A job differs by being unable to run the command at all — it is given
    // no `ManagedEnv` — but the outcome a coordinator plans around is the same refusal.
    // A SESSION MAY COORDINATE, at any depth: the old `nested_spawn_refused` rule is gone, and the
    // asymmetry that remains is about REACHABILITY rather than permission — a job is given no
    // `ManagedEnv`, so it cannot name itself to the command at all.
    assert!(
        prose.contains(
            "It can ask for children of its own. A job cannot, because a job gets no way to ask."
        ),
        "a session's own children are allowed, and the job's difference is named"
    );
    assert!(
        !prose.contains("nested_spawn_refused"),
        "a code nothing can construct must not be left in a procedure"
    );
}
