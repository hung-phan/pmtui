//! The prompt a JOB child runs: the parent's Message, under a fixed harness preamble.
//!
//! Procedural, not narrative — the house rule for agent-facing copy. It says what to do, what nobody
//! can do for the child (there is no human at this terminal), and what to end with. It does NOT ask
//! the child to write a file: the result is the harness's final payload, shaped by the schema the argv
//! passes. Everything here is harness-authored except the Message itself.

use std::path::Path;

/// The preamble, kept whole so a reader sees exactly what every job is told.
const PREAMBLE: &str = "\
You are a job worker in a managed session. Do the task below, then stop.

1. Do the task in this directory. Nothing else will assign you work, and no one will follow up.
2. Nobody is at this terminal. Do not ask a question and do not wait for approval. If the task needs
   a decision only a person can make, stop and report `needs_human`, naming the decision.
3. End by returning your report as your final message, with these fields:
   - `outcome`: `done`, `needs_human`, or `failed`
   - `summary`: one or two sentences on what became of the task
   - `detail`: optional evidence, read by the agent that sent you and by a person: the check you
     ran, what you observed, the artifact or commit that holds it, and what stays uncertain
4. Report `done` only for work you finished and checked. Report `failed` with what you tried.
";

/// What a job in its own git worktree is told, inserted before the task.
///
/// COMMITTING IS HOW THE WORK LEAVES: the directory is deleted once the row is retired, so this is
/// a step, not advice. HOW MANY commits is the child's business —
/// [`integrate`](crate::worktree::integrate) applies `base..HEAD`. The child LANDS its own work on
/// the branch it started from. It must not rewrite its commit: a rebased commit drags a sibling's
/// commits into `base..HEAD`, which the receipt then reports as this child's files.
/// See docs/decisions.md, "a child lands its own commit".
const WORKTREE: &str = "\
5. You are on branch %BRANCH%, in a git worktree of your own. The person works in %ROOT%.
   Commit your work on your branch; work you do not commit is lost when this directory is removed.
";

/// The landing step, when the person's checkout was on a branch at launch.
const LAND: &str = "\
6. When the work is finished and checked, land it on %TARGET% in %ROOT%, in the way that is right
   for this repository. Keep your commit as it is: do not rebase, squash or re-create it, because
   your report names it. Update the checkout in %ROOT% itself, not only the branch.
   Land only while %ROOT% is on %TARGET% and has no uncommitted changes to tracked files.
   Never stash, reset, clean, force, push, or delete a lock file. If git refuses, or if you
   cannot land safely, leave the work on your branch.
   Say in your `summary` whether it landed, and why not if it did not.
";

/// When the person's checkout had no branch (a detached HEAD), there is nowhere safe to land.
const NO_LAND: &str = "\
6. Do not land your work anywhere: %ROOT% is not on a branch. Leave it on your branch, and say so
   in your `summary`.
";

/// Where a job runs and where its work lands.
#[derive(Debug, Clone, Copy)]
pub struct Landing<'a> {
    /// The job's own branch, in its worktree.
    pub branch: &'a str,
    /// The person's checkout.
    pub root: &'a Path,
    /// The branch checked out in `root` when the job launched; `None` on a detached HEAD.
    pub target: Option<&'a str>,
}

/// The full prompt for a job carrying `message`, and its branch and the parent checkout when it runs in
/// its own worktree.
pub fn job_prompt(message: &str, landing: Option<Landing<'_>>) -> String {
    let worktree = landing
        .map(|landing| {
            let step = match landing.target {
                Some(target) => LAND.replace("%TARGET%", target),
                None => NO_LAND.to_string(),
            };
            format!("{WORKTREE}{step}")
                .replace("%BRANCH%", landing.branch)
                .replace("%ROOT%", &landing.root.display().to_string())
        })
        .unwrap_or_default();
    format!("{PREAMBLE}{worktree}\nTASK\n{}\n", message.trim())
}
