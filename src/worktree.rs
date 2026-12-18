//! A job's own git worktree: where a spawned child writes, and how its work comes back.
//!
//! Children run at the same time in the same project, so without this they share one checkout.
//! A worktree gives each its own files and branch while sharing `.git`, which is what makes the
//! work reachable afterwards: a child's commit is already in the parent's object store.
//!
//! ISOLATION IS NOT INTEGRATION. Nothing here merges a child's work on its own: the CHILD lands
//! its commit, as its prompt tells it, and [`integrate`] is the dashboard's `a` for work that did
//! not land. And nothing here deletes uncommitted work: [`prune`] refuses a dirty worktree, which
//! outlives its row.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result, bail};

/// A worktree created for one job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobWorktree {
    /// Where the child runs.
    pub path: PathBuf,
    /// The branch it was created on, which is where its commits land.
    pub branch: String,
    /// The commit it started from, so "what did this child change" has an answer.
    pub base: String,
}

/// What a job left in its worktree.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JobWork {
    pub branch: String,
    /// The branch's TIP, when the child committed anything at all. Its history back to
    /// [`JobWorktree::base`] is what [`integrate`] applies, so this names where that range ends
    /// rather than the only commit there is.
    pub commit: Option<String>,
    /// Files its commits changed, relative to the base — the whole range, which is what lands.
    pub touched: Vec<String>,
    /// Changes it did NOT commit. A dirty worktree is never pruned.
    pub dirty: bool,
}

impl JobWork {
    /// Whether this work is safe to throw away: nothing uncommitted, nothing to integrate.
    pub fn is_empty(&self) -> bool {
        self.commit.is_none() && !self.dirty
    }
}

/// What came of integrating one commit into the parent checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Integration {
    /// Applied; the parent checkout's HEAD is now this commit.
    Applied(String),
    /// Refused before touching anything, with the reason.
    Refused(String),
    /// It conflicted. The cherry-pick was aborted, so the checkout is as it was.
    Conflicted(String),
}

/// `git -C <dir> <args…>`, trimmed stdout, non-zero exit is an error.
fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .context("run git")?;
    if !out.status.success() {
        bail!(
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Whether `dir` is inside a git working tree — the one question that decides whether a job gets a
/// worktree at all. A project that is not a repository keeps the old behaviour: the child runs in the
/// project directory itself.
pub fn is_repo(dir: &Path) -> bool {
    git(dir, &["rev-parse", "--is-inside-work-tree"])
        .map(|out| out == "true")
        .unwrap_or(false)
}

/// The branch checked out in `repo`, or `None` on a detached HEAD or outside a repository. This is
/// where a job is told to land, read when it starts, so a later checkout elsewhere is not a target.
pub fn checked_out_branch(repo: &Path) -> Option<String> {
    git(repo, &["symbolic-ref", "--quiet", "--short", "HEAD"])
        .ok()
        .filter(|branch| !branch.is_empty())
}

/// The branch name for one job: its session id and the head of its request id.
///
/// The request id is in there because SESSION IDS ARE REUSED — a retired job frees its id for the next
/// child — and `git worktree add -b` refuses a branch that already exists. Two jobs that share an id
/// across time must not share a branch.
pub fn branch_name(session_id: &str, request_id: &str) -> String {
    let short: String = request_id.chars().take(8).collect();
    format!("pm/{session_id}-{short}")
}

/// Create `at` as a worktree of `repo` on a fresh branch from the repo's current HEAD.
///
/// The parent directory is created first; `at` itself must not exist, which `git worktree add` enforces.
pub fn create(repo: &Path, at: &Path, branch: &str) -> Result<JobWorktree> {
    let base =
        git(repo, &["rev-parse", "HEAD"]).context("the repository has no HEAD to branch from")?;
    if let Some(parent) = at.parent() {
        std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    let at_str = at.to_string_lossy().to_string();
    git(
        repo,
        &["worktree", "add", "--quiet", "-b", branch, &at_str, &base],
    )
    .with_context(|| format!("add a worktree for {branch}"))?;
    Ok(JobWorktree {
        path: at.to_path_buf(),
        branch: branch.to_string(),
        base,
    })
}

/// The branch's tip when the child has committed something, `None` when it has not.
///
/// THE CHEAP HALF OF [`collect`], and the only part a FRAME may call: the dashboard draws job
/// rows twice a second, and `collect` also runs `git diff` plus a `git status` that walks the
/// whole working tree, which in a large repository takes longer than a tick. This reads one ref.
///
/// A worktree that is gone, or whose HEAD cannot be read, has committed nothing.
pub fn committed_tip(worktree: &JobWorktree) -> Option<String> {
    if !worktree.path.is_dir() {
        return None;
    }
    git(&worktree.path, &["rev-parse", "HEAD"])
        .ok()
        .filter(|head| !head.is_empty() && *head != worktree.base)
}

/// Read what the job did in its worktree: its commit, what that changed, and whether anything is
/// uncommitted.
///
/// THE FULL READING; a caller that only wants the commit wants [`committed_tip`]. A worktree that
/// is gone reports empty work rather than an error — the caller is finishing a job either way.
pub fn collect(worktree: &JobWorktree) -> JobWork {
    let mut work = JobWork {
        branch: worktree.branch.clone(),
        ..JobWork::default()
    };
    if !worktree.path.is_dir() {
        return work;
    }
    if let Some(head) = committed_tip(worktree) {
        work.commit = Some(head.clone());
        work.touched = git(
            &worktree.path,
            &["diff", "--name-only", &format!("{}..{head}", worktree.base)],
        )
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    }
    // `--porcelain` covers staged, unstaged AND untracked. A status this CANNOT READ counts as
    // dirty: the only consumer is the cleanup that deletes the directory, so the unknown answer
    // must be the one that keeps it. Reading a failure as clean ran `--force` over unseen work.
    work.dirty = match git(&worktree.path, &["status", "--porcelain"]) {
        Ok(status) => !status.trim().is_empty(),
        Err(_) => true,
    };
    work
}

/// Remove a job's worktree directory, keeping its branch and commits.
///
/// REFUSES A DIRTY WORKTREE: everything else about a job is reconstructible from its receipt, but
/// uncommitted changes exist nowhere else. `git worktree remove`, so the repo's bookkeeping goes too.
pub fn prune(repo: &Path, worktree: &JobWorktree) -> Result<()> {
    if collect(worktree).dirty {
        bail!(
            "{} has uncommitted changes, so it is kept",
            worktree.path.display()
        );
    }
    if worktree.path.exists() {
        git(
            repo,
            &[
                "worktree",
                "remove",
                "--force",
                &worktree.path.to_string_lossy(),
            ],
        )?;
    }
    // A worktree whose directory a purge already removed leaves admin files behind; this is what makes
    // the repository forget it.
    let _ = git(repo, &["worktree", "prune"]);
    Ok(())
}

/// Delete a job's branch ONLY when its commits are already on `repo`'s HEAD, as after the child
/// landed them. `git branch -d`, never `-D`: a branch is the last place an unlanded commit lives,
/// so git's own merged check is what decides, and an unlanded branch is an error that keeps it.
pub fn drop_branch(repo: &Path, branch: &str) -> Result<()> {
    git(repo, &["branch", "-d", branch]).map(|_| ())
}

/// Apply a child's WHOLE BRANCH to the parent checkout, as a cherry-pick of `base..head`.
///
/// THE RANGE, NOT THE TIP. A child commits as often as it likes and [`collect`] reports the files
/// changed across the whole branch, so picking only `head` applied part of the work while the
/// dashboard named the full file count as applied.
///
/// Refuses rather than guesses: an empty range, not a repository, or a checkout with changes of
/// its own. On a conflict the pick is `--abort`ed, which undoes the WHOLE sequence and not just
/// the commit that failed, so the human's checkout is exactly as they left it.
pub fn integrate(repo: &Path, base: &str, head: &str) -> Integration {
    if base.is_empty() || head.is_empty() || base == head {
        return Integration::Refused("there is no commit to integrate".into());
    }
    if !is_repo(repo) {
        return Integration::Refused(format!("{} is not a git repository", repo.display()));
    }
    // A child lands its own work, so its commit is often on this branch already; picking it again
    // would conflict or apply nothing.
    if git(repo, &["merge-base", "--is-ancestor", head, "HEAD"]).is_ok() {
        return Integration::Refused("its work is already on this branch".into());
    }
    // TRACKED changes only. Every managed project has an untracked `.project-state/`, and that is
    // where the children's worktrees live, so reading untracked paths as "the human has uncommitted
    // work" would refuse every integration in a repo that does not ignore it. A pick that would
    // really overwrite an untracked file is stopped by git itself, and lands below as a conflict.
    if !git(repo, &["status", "--porcelain", "--untracked-files=no"])
        .unwrap_or_default()
        .trim()
        .is_empty()
    {
        return Integration::Refused(
            "this checkout has uncommitted changes; commit or stash them first".into(),
        );
    }
    match git(repo, &["cherry-pick", &format!("{base}..{head}")]) {
        // A pick that succeeded moved HEAD, so reading it cannot meaningfully fail; an empty answer is
        // reported as-is rather than turned into a refusal of work that already landed.
        Ok(_) => Integration::Applied(git(repo, &["rev-parse", "HEAD"]).unwrap_or_default()),
        Err(error) => {
            // Leave nothing half-applied. `--quit` would keep the index; `--abort` is what puts the
            // checkout back where the human left it.
            let _ = git(repo, &["cherry-pick", "--abort"]);
            Integration::Conflicted(format!("{error:#}"))
        }
    }
}

#[cfg(test)]
mod tests;
