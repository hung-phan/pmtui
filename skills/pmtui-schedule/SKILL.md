---
name: pmtui-schedule
description: Make a folder run a task on a clock. A scheduled task starts a child job at each occurrence of a cron rule, and that job reports and exits. Invoke when work must repeat on a time rather than when you ask for it. Also invoke it to list, retime, disable or remove a task, on this machine or on another host. Use pmtui-spawn instead for work that must run once, now.
---

# Schedule a task on a folder

A scheduled task belongs to a FOLDER. It does not belong to a session. Nothing about it needs a
session to exist, and firing one makes no session. Each occurrence starts a child JOB. That job
does the task, reports a result and exits.

Use this skill only in a session that pmtui manages. If `PMTUI_BIN` is not set, stop here. Do not
run the commands below.

## Step 1: read what is already scheduled

```bash
"$PMTUI_BIN" schedule --list --json
```

`--list` writes nothing and takes no lease. It prints every task with its `id`, `folder`, `cron`,
`tz_offset_secs`, `task` and `enabled`. It prints the `registry` this host resolved. It prints that
registry even when there are no tasks.

A FILE THIS BUILD CANNOT READ ANSWERS EXIT 1 WITH NO `entries` KEY. So an empty `entries` list means
no tasks. An absent `entries` key means the list could not be read. Do not read the second as the
first.

Keep each entry you read. `--edit` and `--delete` need the entry as this command printed it.

## Step 2: choose the rule

A rule is five fields: minute, hour, day-of-month, month and day-of-week. Each field takes `*`, a
number, a range `a-b`, a list `a,b`, or a step `*/n`. Month and day-of-week also take three-letter
names.

| Rule | Runs |
|---|---|
| `0 9 * * *` | 09:00 every day |
| `*/15 * * * *` | every 15 minutes |
| `0 9 * * mon-fri` | 09:00 on weekdays |
| `30 6,18 * * *` | 06:30 and 18:30 |
| `0 3 1 * *` | 03:00 on the first of the month |

Write `--at 09:00` for a daily time. It is sugar for `--cron "0 9 * * *"`. One field reaches disk
either way. Give one of the two flags, never both.

DAY-OF-MONTH AND DAY-OF-WEEK WORK TOGETHER IN TWO DIFFERENT WAYS. Read the first character of each
field to know which way.

- If you restrict BOTH fields, the two are OR'd. So `0 0 13 * fri` runs on the 13th AND on every
  Friday.
- If EITHER field starts with `*`, the two are AND'd. So `0 0 */2 * mon` runs only on a Monday whose
  day of the month is odd.

A step after a plain number runs to the top of the field. So `5/10` in the minute field is the same
as `5-59/10`, which is minute 5, 15, 25, 35, 45 and 55.

A range must put its lower end first. Write `0,6` for the weekend. `sat-sun` does not parse.

## Step 3: say which clock the rule is on

```bash
"$PMTUI_BIN" schedule --create --folder <path> --cron "0 9 * * mon-fri" \
  --tz-offset 25200 --task "<what the job must do>" --op-id "$id" --json
```

`--tz-offset` is seconds east of UTC. `25200` is `+07:00`. `0` is UTC.

OMITTING IT MEANS THE CLOCK OF THE MACHINE THAT RUNS THE COMMAND. That is correct when you schedule
a task on your own host. It is wrong when you mean a time on a different clock.

THE ZONE DECIDES THE DATE FIELDS TOO. It says which day of the week an instant falls on. So a wrong
offset can move `0 0 * * mon` onto Sunday. It does not only move the hour.

`--tz-offset` qualifies a rule. On `--edit` it needs `--at` or `--cron` beside it. Alone it is a
usage error.

## The engine the job runs on

Add `--agent claude` or `--agent codex` to choose the engine. Add `--model <name>` to pin the model.
They are the same two flags a spawned job takes.

Omit them and the job takes the host default. Every task written before these flags does that, and
nothing changes for it.

`--edit` applies each flag only when you give it. So you can retime a task and leave its engine
alone. An unknown engine name is a usage error.

There is no flag that puts a task back to the default. The absent flag means "leave it alone". A
person can clear it in the Scheduler view, but only for a task on their own machine.

Name an engine when the task needs one. A task that reads a long transcript and a task that edits
code do not need the same engine. Do not name a model you have not used on that host.

## Step 4: make the operation id, and keep it

A create is IDEMPOTENT ON `--op-id`. The entry id becomes `sched-` plus that operation id. So the
schedules file is itself the record of your operation.

```bash
id=$(cat /proc/sys/kernel/random/uuid 2>/dev/null || uuidgen | tr 'A-F' 'a-f')
```

Make the id ONCE. Use that same id for every retry of the same create. A reply over ssh can be
lost. The retry then finds the entry its own first attempt wrote. It answers 0 with
`changed: false`.

A NEW ID FOR A NEW TASK, ALWAYS. An operation id already naming a different folder, rule or task is
exit 1. A deleted id stays deleted, so a create under it is refused. Use a new id to schedule that
work again.

## Step 5: branch on the exit code

Read `exit_code` from the JSON. Branch on that number, and not on the text.

- **0** means applied. This includes "already in that state", so a retry is not an error. Read
  `changed` to learn whether this call was the one that wrote.
- **3** means ask again under the SAME arguments. Another writer held the lease. Nothing was
  committed. Send the same command again later.
- **1** means a retry cannot work. Read `detail`. There is no such entry, or the write was stale,
  or this host does not have that folder.
- **2** means your arguments are wrong.

`changed` and `pmd_ready` are different facts. `changed` says whether this call wrote. `pmd_ready`
says whether a supervisor holds the lease and will fire the task. A task saved with no supervisor
is saved and does not run. Pass `--start-pmd` to start one.

## Step 6: change or remove a task

`--edit` and `--delete` NEED `--expect`, which is the entry as `--list` printed it. The write lands
only while the entry on disk still equals it in every field. Anything else is exit 1.

```bash
"$PMTUI_BIN" schedule --edit <entry-id> --expect '<the entry JSON from --list>' \
  --cron "*/30 9-17 * * mon-fri" --tz-offset 25200 --json
```

Send only the fields you mean to change. The comparison still covers the whole entry. That is how a
write refuses to land over somebody else's change.

`--enable` and `--disable` are ABSOLUTE, never a toggle. A toggle is not safe to retry.

```bash
"$PMTUI_BIN" schedule --disable <entry-id> --json
```

A disabled task authorises nothing. Its folder stops being a folder a scheduled job may run in.

On a lost reply, reconcile by listing. Never blind-retry a create or a toggle.

## A task on another machine

Add `--registry` and run the command over ssh on the host that owns the file. The host of a task is
simply where its schedules file lives. There is no host field on a task.

A rule you write for a far host is read on the zone you send. So pass `--tz-offset` with your own
offset when you mean your own morning.

## What the schedule promises

A rule MAY name more than one occurrence a day. Each occurrence runs AT MOST ONCE.

A MISSED OCCURRENCE IS SKIPPED, NEVER STACKED UP. The supervisor looks only at the most recent
occurrence. A machine asleep through twenty of them runs one on waking. It runs that one only while
its moment is still the nearer one. That means within an hour, and never past the halfway point to
the next occurrence.

So do not write a task that assumes every occurrence ran. Make the job read the state it needs.

A task is at most 4096 bytes. Every writer refuses a longer one.

## Do not use this skill for

- **Work that must run once, now.** Use `pmtui-spawn`. A schedule is a clock, not a queue.
- **A reminder to yourself.** Your own cadence and your decision marker already do that.
- **Work that needs a conversation.** A scheduled job reports and exits. It cannot ask you
  anything.
