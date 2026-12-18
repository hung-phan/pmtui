//! The prompt a job child runs: what every job is told, and the extra step a job in its own worktree
//! gets.

use std::path::Path;

use crate::spawn::{Landing, job_prompt};

/// THE MESSAGE IS LAST, after a fixed preamble, and it is the only part a parent writes. The harness says
/// what nobody can do for the child — there is no human at that terminal — and what to end with.
#[test]
fn the_preamble_comes_first_and_the_task_last() {
    let prompt = job_prompt("  Rename the flag.  ", None);

    assert!(prompt.starts_with("You are a job worker"), "{prompt}");
    assert!(
        prompt.trim_end().ends_with("Rename the flag."),
        "the task is the last thing it reads: {prompt}"
    );
    assert!(
        prompt.contains("Nobody is at this terminal"),
        "a job is told nobody will answer it: {prompt}"
    );
    assert!(
        prompt.contains("`needs_human`"),
        "and what to do about a decision only a person can make: {prompt}"
    );
    assert!(
        !prompt.contains("branch"),
        "a job with no worktree is told nothing about one: {prompt}"
    );
}

/// A JOB IN ITS OWN WORKTREE IS TOLD TO COMMIT, by name, BEFORE the task, and then to land that commit
/// on the person's checkout itself. The directory is deleted when its row retires, so committing is a
/// step rather than advice; landing is the child's job, so the person never has to merge.
#[test]
fn a_worktree_job_is_told_to_commit_on_its_own_branch() {
    let prompt = job_prompt(
        "Rename the flag.",
        Some(Landing {
            branch: "pm/proj-2-550e8400",
            root: Path::new("/work/proj"),
            target: Some("main"),
        }),
    );

    assert!(
        prompt.contains("branch pm/proj-2-550e8400"),
        "the branch is named: {prompt}"
    );
    assert!(prompt.contains("Commit your work"), "{prompt}");
    // HOW MANY commits is the child's business, and this asserts the prompt does NOT claim otherwise.
    // It used to demand exactly one, because `a` applied only the branch's tip while the receipt listed
    // the whole branch's files — a child that made three commits had two left behind under a status line
    // reporting the full count as applied. The fix is `integrate`'s `base..HEAD` range
    // (`every_commit_on_a_childs_branch_applies_not_only_the_tip`), not a sentence asking a model nicely.
    assert!(
        !prompt.contains("ONE commit"),
        "correctness must not rest on the child obeying a commit count: {prompt}"
    );
    assert!(
        prompt.contains("work you do not commit is lost"),
        "it says what uncommitted work costs: {prompt}"
    );
    assert!(
        prompt.contains("land it on main in /work/proj"),
        "it lands its own work on the person's checkout, named: {prompt}"
    );
    assert!(
        prompt.contains("push") && prompt.contains("Never stash, reset, clean, force"),
        "landing never publishes and never costs anyone their work: {prompt}"
    );
    assert!(
        prompt.contains("Keep your commit as it is"),
        "a rewritten commit would carry a sibling's files into this child's receipt: {prompt}"
    );
    assert!(
        prompt.contains("Land only while /work/proj is on main"),
        "the target is the branch at launch, not whatever is checked out later: {prompt}"
    );
    assert!(
        prompt.contains("whether it landed"),
        "and its report says whether it did: {prompt}"
    );
    // Order matters: the instruction is part of the procedure, not an afterthought under the task.
    let commit_at = prompt.find("Commit your work").expect("the commit step");
    let task_at = prompt.find("Rename the flag.").expect("the task");
    assert!(commit_at < task_at, "the step comes before the task");
    assert!(
        prompt.trim_end().ends_with("Rename the flag."),
        "and the task is still last: {prompt}"
    );
}

/// A PERSON'S CHECKOUT ON A DETACHED HEAD HAS NO BRANCH TO LAND ON, so the job is told to leave its
/// work where it is rather than invent a target.
#[test]
fn a_detached_checkout_gets_no_landing_step() {
    let prompt = job_prompt(
        "Rename the flag.",
        Some(Landing {
            branch: "pm/proj-2-550e8400",
            root: Path::new("/work/proj"),
            target: None,
        }),
    );

    assert!(
        prompt.contains("Do not land your work anywhere"),
        "{prompt}"
    );
    assert!(!prompt.contains("land it on"), "{prompt}");
    assert!(
        prompt.contains("Commit your work"),
        "it still commits: {prompt}"
    );
}
