---
name: pmtui-spawn
description: Dispatch one independent part of your task to a child job. A child job is one headless agent run that does the task, reports a result and exits. Invoke when another agent could do that part without you. Dispatch it with one complete Message, poll for its result, and act on the JSON. Use --session instead when the part needs an agent that stays, which makes a persistent session you can message.
---

# Spawn a child job

A child is a JOB. It is one agent run. It does the task, it reports a result, and it exits. It is
not a session you talk to. You cannot message it, and it cannot ask you anything.

Use this skill only in a session that pmtui manages. If `PMTUI_BIN` is not set, stop here. Do
not run the commands below.

1. Spawn only independent work that can proceed without you. Do the rest yourself.
2. Write the Message as a complete spec. Name the target. Name the change. Name the constraints.
   Name the ownership, which is the set of files the child may edit. Name the observable acceptance.
   The child is told the Message and nothing else.
3. Make one request id, and keep it. Every later check uses that same id. The cancel uses it too.

   ```bash
   id=$(cat /proc/sys/kernel/random/uuid 2>/dev/null || uuidgen | tr 'A-F' 'a-f')
   "$PMTUI_BIN" spawn --request-id "$id" --title "<short title>" --message "<Target / Change / Constraints / Ownership / Acceptance>" --wait 120 --json
   ```

   `--wait` sets how long to wait for the child's RESULT. The limit is 120 seconds. A short task
   returns its result inside this one call.

   TO SPAWN SEVERAL: dispatch them all first with `--wait 0`, then ask once:

   ```bash
   for task in "<task 1>" "<task 2>" "<task 3>"; do
     id=$(cat /proc/sys/kernel/random/uuid 2>/dev/null || uuidgen | tr 'A-F' 'a-f')
     echo "request $id: $task"
     "$PMTUI_BIN" spawn --request-id "$id" --title "<a short title for this task>" --message "$task" --wait 0 --json
   done
   ```

   Record each printed id with its task. Read their outcomes with step 5. Name the ownership even
   in a git repository: two children sent to one file conflict when the second one lands.

4. Parse the JSON on stdout even when the exit code is nonzero. Read `state`, then do what
   "What each state means" below says for it. For `done`, also do the two checks after that list.
5. Use this step only for `in_progress` or `queued`. Do your own work. At your next pause, ask
   about every child in one call:

   ```bash
   "$PMTUI_BIN" spawn --status --json
   ```

   You get one line per child, with its state and what it reported, and no ids to remember. Check it
   once at each later pause or wake, until its `state` is one the list below calls an answer. This
   listing uses the RECEIPT's words. So it never says `in_progress` or `queued`. A starting child is
   `claimed`, `staged` or `launching`. A running job is `ready`. A request no dashboard has taken is
   `unclaimed`. Ask about any of those with the dispatch command again, with the same `--request-id`
   and arguments. Never make a new id for the same task. Cancel a child when it is no longer worth
   the wait.
6. To stop a child you no longer want, cancel it by id:

   ```bash
   "$PMTUI_BIN" spawn --request-id "$id" --cancel --json
   ```

   The command reports `cancel_requested`. Check it as in step 5, until the receipt reads
   `cancelled`.
7. A job cannot spawn. A session can, at any depth. Ask for the children the work needs.

## What each state means

- `done`: report `result.summary` to the human. In a git repository the child landed its commit
  on your project folder's branch. Its summary says whether it landed. When it did not land, the
  commit is still on `work.branch`. Report the branch and the reason. Then do the two checks
  after this list.

  A child also answers `result.detail`, up to 16 KB, holding the evidence behind its summary. Read
  it at `.receipt.result.detail`. A top-level `.detail` is a pending hint instead, so never read
  that one for evidence. The `--status` listing drops the field, and your own dispatch returns the
  whole receipt. So keep the answer your dispatch already gave you.

  TO READ IT LATER, REPEAT THE DISPATCH COMMAND of step 3, with the same id and the same arguments.
  That is a dispatch and not a read. Changed arguments are refused as a conflict. A terminal
  receipt whose request file is gone PUBLISHES A SECOND CHILD. So repeat it only for a child the
  listing already calls finished, and only with the arguments you sent.

  `detail` is the child's own account, and `work.commit` is observed from git. So check any claim
  you act on against the artifact it names. A child may answer no `detail` at all, and a failed
  codex run and a fallback report both do. Missing evidence never shows success, and never earns a
  new dispatch.
- `needs_human`: relay `result.summary` as the child's question. Do not dispatch it again.
- `ended_without_result`: the run stopped before anyone read its result. Tell the human, and name
  `error.message`. Its branch can still hold finished work. Do not dispatch the task again until
  the human says so. Then use a new id.
- `cancelled`: something stopped it on purpose. Do not retry it in silence.
- `in_progress`: the child still works. Go to step 5.
- `queued`: no child exists yet. The request waits to start. Go to step 5.
- `unclaimed`: only `--status` shows this state. No child runs this request yet. A dashboard must
  be open on this host to start it. Report the `request_id` and the state you saw. DO NOT SAY WHY.
  A dashboard advances one request for each frame, so a busy one leaves a request unclaimed for
  many frames. Two polls that agree prove nothing about a dashboard. Do not wait for it without
  end.
- `needs_attention`: tell the human that the child needs a person at its terminal. The human
  attaches to the child's row in the dashboard.
- `failed`: act on `error.code`, as "What each error code means" below says.
- `outcome_unknown`: stop and tell the human. Never spawn a replacement.
- `unreadable`: only `--status` shows this state. A receipt is there and this pmtui cannot read it,
  so nothing here says what the child did. Tell the human, name the `request_id` and relay
  `summary`. Never spawn a replacement: the id is taken, and the child may be running.
- `ready`: only `--status` shows this state. For a JOB it means the run is still going, so go to
  step 5. For a SESSION it means the teammate is up. Read `kind` to tell them apart.
- `claimed`, `staged`, `launching`: only `--status` shows these. A dashboard took the request and
  the child is starting. Go to step 5.
- Any other state: a newer pmtui wrote a word this one does not list. Stop, tell the human the
  state and the `request_id`, and spawn no replacement.

**Check 1: read the `work` fields by their form.** The dispatch command nests the receipt, which
OMITS an empty field. So in its output, read `work.commit`, `work.touched` and `work.uncommitted`
as absent when they are empty. The `--status` form always carries them.

**Check 2: compare what the child touched.** Use `--status` for this. This form always carries
every `work` field, so compare `work.touched` with the ownership you named in step 2. Report a path outside it
to the human. Do not report the part finished. `work.touched_total` is the real count:

- A total above the list length means this listing cut the list. A cut list proves nothing.
- An empty list with `work.uncommitted` true also proves nothing. An uncommitted child records no
  paths at all.

## What each error code means

A `failed` state carries `error.code`. Act on it:

- `request_conflict`: this id already names a request with other arguments. Rerun the command with
  the original arguments and the same `--request-id` to check on it. Never make a new id for the
  same task. `--wait` is not one of the arguments it compares.
- `request_unwritable`: rerun the same command, with the same `--request-id`, later.
- `dir_not_allowed`: stop and ask the human.
- `invalid_argument`, `dir_not_found`, `message_too_long` or `invalid_request`: nothing ran. Fix
  the argument, then retry with a new id.
- `job_failed`: the child ran, and it reports that the task failed. Read `result.summary`, then
  decide. Any retry needs a new id.
- `receipt_unreadable`: a receipt is already there for this id and this pmtui cannot read it. Stop.
  Tell the human the `request_id` and the message. NEVER retry and never make a new id for the same
  task: the id is taken, and the child it speaks for may be running. The human repairs it by
  upgrading pmtui or restoring the receipt.
- Any other code: stop and tell the human the code and its message.

## Let a second child check the work

A `done` receipt is the author's own claim. The author of the work must not grade it.

For a part whose result matters, dispatch a second job. Give it a Message that names the first
child's `work.commit` and `work.branch`. Tell it to inspect that work and to run the acceptance you
named. Tell it to write `verdict: pass` or `verdict: fail` as the first line of its summary. Give it
no authority to change the work, and tell it to land nothing.

Tell the checker to read the work with `git show <work.commit>`. When that commit is not in its own
HEAD, it runs `git checkout --detach <work.commit>` in its own worktree first. Do not tell it to
check the author's branch out. Do not report the author's part finished until you read the verdict.
On `verdict: fail` the work has already landed. Dispatch a job to fix it, and name the failure.

Use a checker only for a part the human will rely on.

## Ask for a session instead of a job

Add `--session` to ask for a SESSION instead of a job. A session is a persistent agent, the same
thing a human makes with `n` in the dashboard. It takes your Message as its first turn.

```bash
"$PMTUI_BIN" spawn --session --request-id "$id" --name "<short name>" --message "<the goal, and the first step>" --wait 60 --json
```

Read `state` from the JSON. `ready` means the session is up. Exit 0 means the same. This form waits
for no result, because a session reports none.

A session is a PEER after that. Talk to it with your `pmtui-message` skill. Address it by the `id`
inside `session`.

Five rules change for a session:

1. It reports no result. Nothing writes `result` or `work` for it.
2. You cannot cancel it. Its human closes it with `d`.
3. It stays on the dashboard after its agent exits.
4. It can ask for children of its own. A job cannot, because a job gets no way to ask.
5. It has its own human and its own goal. It carries no orders from you.

Ask for a session only when the work needs many turns, or an answer from you.

## Work on another machine

A spawn starts a child on your own machine only. To get work done on another machine, ask your
human in your marker.
