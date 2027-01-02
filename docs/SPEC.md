# pmtui - Product Specification

**Status:** living specification for the product on `main`.

**Purpose:** This document tells you what the product does and what it promises. It does not tell you how
the product is built.

| For this information | Read this document |
|---|---|
| How to install and start | [`README.md`](../README.md) |
| How to use the product each day | [`GUIDE.md`](GUIDE.md) |
| Commands, arguments and exit codes | [`INTERFACES.md`](INTERFACES.md) |
| Design rules, file ownership, file formats, schemas, code structure | [`DESIGN.md`](DESIGN.md) |
| How to develop, verify and test | [`AGENTS.md`](../AGENTS.md) |

> **Language of this document.** This document uses ASD-STE100, Simplified Technical English.
>
> It keeps three words from RFC 2119: MUST, MUST NOT and MAY. STE approves all three. It does not use
> SHOULD, because SHOULD does not give one clear strength. Each requirement here is a MUST or a MAY.
>
> Section 3 lists the Technical Names and the Technical Verbs. "Implementation-defined" means that the
> promise stays true, but the mechanism can change.

---

## Table of Contents

1. [Product intent](#1-product-intent)
2. [Scope](#2-scope)
3. [Product model](#3-product-model)
4. [Features](#4-features)
5. [Modes and operating loop](#5-modes-and-operating-loop)
6. [Reports and continuity](#6-reports-and-continuity)
7. [Who decides, and safety](#7-who-decides-and-safety)
8. [What the person can see and control](#8-what-the-person-can-see-and-control)
9. [Lifecycle, saved state and failures](#9-lifecycle-saved-state-and-failures)
10. [Future directions](#10-future-directions)

---

## 1. Product Intent

An agent that works alone has two opposite faults:

- it stops the person to ask about routine choices that the goal already answers; or
- it becomes idle, blocked, repetitive or unavailable, and does not make this clear.

pmtui keeps Claude and Codex sessions at work on a goal that a person writes. It sends only the
decisions that a person must make to that person.

pmtui adds automation above the permission modes of the engines. It does not replace those modes,
and it does not give permission to use a tool.

The product is correct when all of these are true:

- routine work that agrees with the goal continues without constant attention;
- the limits on what the product can decide stay in force;
- the person can attach to the same conversation at any time;
- the person can see the progress, the open decisions, the automatic answers and the failures; and
- a restart does not repeat work, lose an answer, or change who decides.

## 2. Scope

pmtui is a local supervisor for coding agents. You install and authenticate those agents
yourself.

### In Scope

- persistent Claude and Codex sessions;
- the Standard mode and the Autopilot mode;
- nudges, monitoring, and detection of no progress;
- decisions that a worker raises, and the terminal menus that the product can read;
- a read-only decider that uses the goal to answer routine decisions;
- child jobs that an agent can give independent work to;
- a permanent decision history, and escalation to a person;
- more than one session, including sessions in the same project directory;
- controls to attach, pause, resume, restart, remove and configure; and
- a view of the sessions on another host, and controls for them. See "Sessions on Another Host".

### Not in Scope

- a control plane for more than one user;
- a general terminal or a general process manager;
- a workflow engine that makes its own plan;
- publishing, pushing, merging a pull request, deployment, use of credentials, payments or destructive
  actions without a person;
- a statement that a project is complete, without a person;
- any way around the permission, trust or command approval of Claude or Codex; or
- a dashboard that hides the agent from the person.

## 3. Product Model

### Roles

| Role | What it does |
|---|---|
| **Dashboard** | the view and the controls for the person |
| **Supervisor** | the driver for Autopilot sessions. It is optional. |
| **Worker** | the Claude or Codex agent that does the project work |
| **Decider** | a read-only consult that answers one routine decision from the goal and the project |

### Technical Names

| Name | Meaning |
|---|---|
| **managed session** | one terminal, one conversation, one goal, and the state for them |
| **persistent terminal** | the terminal of a managed session. It stays after the agent ends a turn. |
| **job** | a headless run that does one task, reports a result, and exits |
| **fork** | a new managed session that starts from the conversation of another one |
| **stop** | a decision that the worker cannot make, and that it sends out |
| **goal** | the text that tells the worker what to achieve. A person writes it. |
| **directive** | standing text that makes the decider more strict. A person writes it. |
| **cadence** | the time between two nudges |
| **report** | the current state that the worker writes after each wake |
| **continuity** | bounded notes that help the worker start again |
| **request** | the file that asks for a child job |
| **receipt** | the file that answers a request |
| **registry** | the list of managed sessions |
| **composer** | the field in which the person writes a message |
| **preview** | the panel that shows the terminal of the selected session |
| **worktree** | a second checkout of one git repository, on its own branch |

### Technical Verbs

| Verb | Meaning |
|---|---|
| **to attach** | to connect a person to a persistent terminal |
| **to nudge** | to send the operating message to a worker |
| **to spawn** | to ask for a child job |
| **to escalate** | to send a decision to a person |
| **to retire** | to stop a job, remove its row, and delete its own state |
| **to stage** | to hold a session that a request still creates |

### The Managed Session

The unit of the lifecycle is the managed session. It is not the project directory. Each managed session
owns:

- one persistent terminal and one conversation;
- one goal;
- one mode, Standard or Autopilot;
- the engine and the model for the worker and for the decider;
- the cadence and the monitoring state;
- the current status, the next step, the open stops and the continuity;
- the answers that wait for the worker; and
- a bounded history of decisions and events.

More than one managed session MAY use one project directory. The product MUST keep their identities,
terminals, control state, reports, decisions and histories separate.

A session MAY have a parent. A fork names the session that it came from. A child job names the session
whose agent asked for it. A child job MUST NOT be a parent.

### Session Identity for the Worker

Each launch of a persistent terminal tells the worker which session it is in. The terminal environment
carries the session id, the directory of that session's state, and the path of the dashboard program. The
product omits the last value if there is no dashboard program.

These values send a worker's requests to its own session. They are not authentication. A terminal that
started before the session had these values gets them at the next launch.

### Child Jobs

A job is not a session that a person talks to. It is one headless run. It does its task, it reports a
result, and it exits.

A job runs in its own terminal. A person can attach to it and watch it, and the job continues if the
dashboard restarts. A job gets no session environment, so it cannot spawn, even when it can read the spawn procedure.

A job ends when its process stops. This is a fact.

- The product MUST get the result from the event stream of the run.
- The product MUST NOT get the result from a file on disk.
- The product MUST NOT use idle time to decide that a job is complete.
- The product MUST NOT need a final step from the agent to find the result.
- The product MUST refuse a result that is not valid. It MUST NOT guess the result.
- If a run leaves no result that the product can use, the outcome is `ended_without_result`.
- If the row of a running job is removed before its outcome is recorded, and its terminal is no
  longer running, the answer is `ended_without_result`, once. It is final, so a parent that asks
  again under the same request is answered, not told to ask again. The product MUST NOT keep reporting such a
  job as running, and MUST NOT answer a job whose terminal is still running, or whose state it
  cannot read.

The preview of a job shows the event stream of the run. The dashboard draws the text of the agent, the
tools that it ran, and how the run ended. If the person attaches, the terminal shows the raw stream.

A job runs with the same permission mode as the agent that the supervisor drives in that directory. In
that mode the engine approves safe actions and stops only on dangerous ones. A job gets no more trust than
the agent of its parent.

The dashboard MUST refuse resume, restart, Autopilot, message and fork on a job row. A job has no
conversation, and nobody reads a message to it.

### Job Isolation and Integration

The product gives each job its own worktree if the project is a git repository. The worktree starts on its
own branch from the current HEAD of the project. Children run at the same time in one project, so one
shared checkout lets them write over each other. A branch belongs to one request, because the product uses
a session id again after a job retires.

If the project is not a git repository, or if the product cannot make a worktree, the job runs in the
project directory. The product then says so.

The product tells the job to commit its work on its branch. The directory does not continue after the
row, but the commit does.

Isolation is not integration, and integration belongs to the child. The product tells the job to land
its finished, checked commit on the branch that was checked out in the project directory when the job
started, in the way that is right for that repository. It names that branch. The job MUST keep its
commit as it is, MUST NOT discard or overwrite anyone's work, and MUST NOT push. It lands only while the
project directory is still on that branch with no uncommitted changes to tracked files. A job that
cannot land safely leaves its commit on its branch, and its summary says whether it landed. If the
project directory had no branch checked out, the job is told not to land. The product itself merges
nothing. When a job's row goes, the product deletes the job's branch only if its commits are already on
the HEAD of the project directory and that HEAD is on a branch; every other branch stays, because it is
the last home of its commits. The receipt names the branch, the commit, the files that changed, and
any work that the child did not commit. The receipt has a size limit. It names only some of the files
when there are many. It then also gives the number of files that changed. For work that did not land, a
person can apply that commit from a row that is still listed, and:

- the dashboard MUST ask the person to confirm first;
- the dashboard MUST refuse while the checkout of the person has changes to tracked files; and
- if there is a conflict, the dashboard MUST stop the operation and leave the checkout as it was; and
- the dashboard MUST refuse a commit that is already on the branch of the checkout.

The product MUST NOT delete work that nobody committed. It removes a worktree only if that worktree holds
nothing except commits. If the child left changes that it did not commit, the product keeps the worktree,
the row and the state. This rule holds for every outcome, and for each actor who ended the job. The branch
always continues, because a commit can have no other home.

### Job Outcomes

| Outcome | Meaning | What happens to the row |
|---|---|---|
| `done` | the run reported success | retired, except if it left work that nobody committed |
| `needs_human` | the run stopped on a decision for a person | kept, and does nothing, until a person clears it |
| `failed` | the run reported that the task failed | kept, and does nothing |
| `ended_without_result` | the process is gone and left no usable result | kept, and does nothing |
| `cancelled` | a person or an agent stopped it | retired, except if it left work that nobody committed |

**A person MUST be able to drop a row that the product cannot reach.** Where a removal refuses because
nothing can prove which terminal it would kill, `pmtui session --forget --yes` MUST remove the row and the
registry entry while making NO claim about the child: it MUST NOT kill a terminal, write a receipt, prune a
worktree or delete any state. It MUST name what it kept, because those files are then the person's to deal
with. It MUST NOT be reachable without `--yes`.

**A forget MUST NOT become a delayed kill.** A terminal with no row is ended by the next daemon start, so
forgetting a row whose terminal is RUNNING would kill it later rather than never. The product MUST refuse
while a terminal of that name is present on the server it would be swept from, and MUST name the removal
instead. A server that is dead or silent MUST still pass, because that is the case the verb exists for.
The refusal MUST NOT depend on proving whose terminal it is: the sweep ends a terminal by NAME, so the
name being there is the whole condition. The product MUST name the server it asked, because a row that
records no server cannot be checked on any other.

To retire a job is to stop its terminal, remove its row, and delete the state of that session. It deletes
nothing else. The receipt of the parent holds what the run achieved.

A removal MUST leave nothing of that session behind. After the state of a session is deleted, no part of
the product may write it again. The state folder of the project is also removed, but only while it holds
nothing. State of another session in the same folder MUST stay.

- The product MUST NOT retire the session of a person this way.
- The product MUST NOT retire a job while a person is attached.
- The product answers a finished job from what the job itself recorded, and it MUST NOT delete that
  job's files until a terminal server says the session is gone. Where no server answers, the product
  answers the parent and keeps the row, the log and the working copy. It says so on the row.
- The product MUST NOT retire a job before readiness records its own outcome.
- If a person removes a job row, this is a cancellation, and the product answers it as one.
- A removal deletes the files of the session it was decided against, and of no other session. The
  files of a session are named by its folder and its id, which a later session can hold again. If a
  new session takes that id and folder first, the removal MUST change nothing, and it MUST report
  that the session is no longer the one it was deciding about.
- **A SESSION HAS AN IDENTITY OF ITS OWN, and a destructive or delivering action MUST compare it.**
  A session's folder, its id and its terminal name are all held again by a later session in the same
  folder, so none of them identifies the session a person decided about. Each session carries an
  identity given to it when it is registered, which a rename, a restart and a change of autonomy all
  keep, and which a new session in the same folder never inherits. A confirmation, and a message a
  person composes, MUST record that identity when it OPENS and MUST act only on the session that
  still holds it.
  A refusal MUST say that nothing was changed, MUST distinguish a session that is no longer listed
  from one whose identity changed and from one that has no identity recorded yet, and MUST NOT
  discard what the person typed — the session their text was for still exists.
  A session list written before identities existed MUST keep working: it is given identities once,
  by an operation that is safe to repeat, and a dashboard that can write its own list does this
  before it first offers to act on anything.
- Each session runs on one named terminal server. The product MUST read where a session runs from
  its own record, and it MUST ask that server only. The product MUST NOT answer, stop, or retire a
  session that no record can place. It reports that it cannot place the session, and it MUST name
  every loss a removal would cause and the command that clears the row.
- A person MAY name the terminal server of a session that no record places, and the removal then
  runs against the server they named, as any removal does. The product MUST NOT read that name for
  a session a record DOES place, and it MUST NOT supply one itself. No automatic step may name a
  server: only a person may, and only for one removal at a time.
- A removal that names a server this product is not on MUST refuse, and MUST change nothing. The
  name of a terminal comes from the session alone, so the same name can exist on every server.
- A server name is an address, and a different server can answer it. Where a record names the server
  process a session was launched on, the product MUST stop that session on THAT process, in the same
  request that tests it. It MUST NOT accept a stop that it cannot attribute to that process, and it
  MUST then keep the files and say so.

The product MUST answer a job one time only. It reads the answer from state that retirement deletes, so
the recorded answer wins over a later answer. One harvest runs at a time.

A job whose readiness never finished is still complete. Readiness needs two live observations. A job that
did its task, or that died on a bad argument, can finish before those two observations. What the run left
is the answer. If a job asks for a person, the product leaves it as it is.

## 4. Features

### Child Jobs for a Worker

A worker asks for a child job with one command. That command publishes one request into the state of its
own session. It then waits a bounded time for the result of the child. It continues to wait after the child
starts, because the start of a child is not a result.

A second command lists each child that this session asked for, with the state and the result of each one. A
parent cannot know how long a child needs, so each wait is a guess. The pattern is: ask for the children,
do your own work, then ask about all of them together.

A third command stops one child.

These guarantees hold for all three commands:

- Each command MUST read only the environment of its own session. It MUST NOT touch the registry, the
  terminal multiplexer, the dashboard lock, or the home directory of the person. Each command therefore
  works in a sandbox with a read-only home directory.
- Each command is read-only except for the one request that it publishes.
- The product MUST publish a request one time only, and MUST NOT write over it. The same request id with
  the same arguments asks about the same request. The same request id with other arguments is a conflict,
  and the published request stays.
- A receipt continues after its request. A repeat after cleanup therefore returns the final answer, and
  MUST NOT make a second child.
- A launch that no dashboard confirmed is answered as unknown, and the row stays. The product MUST NOT
  report that the terminal of that child is gone unless a terminal server answered and did not hold it.
  A recorded server name is an address. Silence at that address is not an answer about the child, so
  the product names the server, and says the child may still run and that its files are kept.
- A receipt that is present and cannot be interpreted MUST NOT be read as an absent one. The product
  MUST NOT launch, re-stage, publish an outcome over it, retire the row that produced it, or clear a
  pending stop on that evidence; a command MUST say the receipt cannot be read and MUST NOT report on
  the child. A listing MUST still show the request. The one exception is a receipt carrying
  `unclaimed`, which the product MAY read as absent: that word is a listing's own, no receipt may
  hold it, and a forged one would otherwise take a request id for ever.
- If a command gets no request id, it makes one and reports it.
- A command MUST NOT show the Message. A receipt MUST NOT hold the Message.
- To ask twice for a stop is the same as to ask one time. The command reports that it asked for the stop,
  and the dashboard does the stop.
- The product MUST refuse a request id that this session never asked for.
- If a job already ended, the product reports that outcome, and not a cancellation.

A request command refuses before it publishes if:

- it is not in a managed session;
- the title or the name is not valid;
- the request is too large for the dashboard; or
- it cannot write the request.

Each outcome is one line of text, or one JSON document. The exit status separates a final result, work
that continues, a failure, and a bad command line. A command that prints JSON prints it on a nonzero exit too. An agent MUST read that document. An agent
MUST NOT use the code alone.

`docs/INTERFACES.md` gives the names of the commands, their arguments, their output and their exit codes.

### A Child That Stays

Some work does not end in one run. It needs an agent that keeps a conversation, asks its person a
question, and continues over many turns. The request command MUST therefore offer a second form: a
SESSION instead of a job.

A session a worker asks for is the same thing a person makes in the dashboard. It takes the Message
of the request as its first turn. It is Standard, so nothing drives it until a person turns that on.
It keeps its row and its state when its agent stops, and a person closes it. It is a PEER of the
session that asked for it, so another worker may message it, and it may ask for children of its own.

The two forms differ in what ANSWERS the request. A job answers with a result, so the start of a job
is not an answer. A session has no result to give, so the start of the session IS the answer, and the
product MUST report the request as final once the session is up. A form that never answered would
leave a worker asking about it for as long as the session lived.

The product MUST NOT let a worker stop a session it asked for. A job is work, and a worker may stop
work. A session has its own person, and only that person closes it. The refusal MUST be final rather
than something to ask again, because asking again cannot change it.

### Concurrency

A parent asks for the children the work needs. The product sets no limit on how many children one
parent may have, and no limit on how many run at the same time. It sets no limit on DEPTH either: a
session that a worker asked for may ask for children of its own.

The dashboard paces only how many requests it reads for one parent in one pass. A request read on a
later pass reports that it is in progress. The product MUST NOT write anything that an agent must
then act on.

The product DOES bound how many children are alive at one time, across every parent together. Each
child is a real agent process in its own terminal, so that number is what a person's machine feels.
The bound counts the children that are live and the children already on their way, and not the rows:
a row that belongs to a child which has ended must give its place back.

A request on its way that the product cannot read MUST also give its place back. A receipt that
cannot be interpreted holds the request where it stands. The product keeps its place for a short
time, because a hold that ends inside that time continues from the same point. After that time the
request leaves the queue, with its row, its request and its receipt unchanged, and the product
reports it with the other held requests. It takes a place again only through the same bound as any
other request.

Over the bound the product MUST NOT refuse the request. It leaves the request where it is, reports
it as queued, and starts it when a child ends. The procedure already tells a worker to ask again
under the same request id. The product MUST also say on screen that requests are waiting, because a
person who can see the work is one of the two limits that remain.

The other limits are outside the product: the rate limits of the agent engine, and a person who can
see every child as a row.

A session that was asked for used to be refused its own children. That rule let a worker give away
work, but never give away the coordination of work, and the tree it produced was not the shape of
the task. A job still cannot ask for a child, because the product gives a job no way to name itself
to the command.

A per-parent limit of five used to apply here. It counted ROWS rather than running children, so a
child that failed, was cancelled, or ended with work left uncommitted held a place for as long as
its row did — and a parent with five such rows could never ask for another. Removing it took away
nothing that bounded the work.

### To Stop a Child

The dashboard asks the run to stop. It then waits a short time. It stops the terminal only after that
time. The engines give no way to ask for a final result, so time is all that a stop can give.

- The dashboard MUST NOT wait for a process to die.
- If a job reported before the stop arrived, the product keeps the outcome of the job.

### To Coordinate Work

A session MAY hold a queue of work and keep child jobs at work on it. The product gives it a
procedure for this, published with the others.

The procedure tells the worker to keep its queue in its own continuity file, because the product
compacts its context and the queue MUST survive that. It tells the worker that the file is read back
into its context each time, so a queue longer than a page belongs in a file in the project.

The worker harvests its children when it wakes, so the cadence it asks for is the delay it accepts.
A worker that asks to wake often MUST report what its children are doing each time. A report that
repeats itself is how the product finds a worker that is stuck, so a worker that says only "waiting"
at a fast cadence asks to be treated as stuck.

The procedure does not repeat the spawn procedure. It adds the loop: harvest, decide what each
finished child means, keep the queue current, and fill the free places.

A child job is told its task and nothing else, and nobody is at its terminal. So the procedure tells
the worker that each part it gives away MUST own its own files and name how to check it. That check
MAY be its own part, given to a child that wrote none of the work: a finished job's own report is
the author's account of itself. The product does not rule on a check. It reports what the child's
branch actually contains.

Work that needs a conversation is not ready to give away as a JOB, because a job cannot be asked
anything. The procedure MUST give the worker the other two answers as well: do that part itself, or
ask for a child SESSION for it. It MUST also say what a child session does to the loop. A session
reports no result, so the loop MUST NOT wait for one. The listing of children shows it as started
for as long as it runs, and the procedure MUST say that this is not a result. Its state comes from
the listing of sessions it can reach, and its answers arrive as turns.

The procedure keeps the work going out from the coordinator and the results coming back to it. A
child session is a peer, so two children CAN reach each other. The procedure MUST present that as a
decision rather than as something the product prevents: nobody watches a conversation between two
children, and every turn of it costs money.

Integration belongs to each child: it lands its own commit. The worker MUST NOT ask the person to merge
a child's work, MUST report a child whose work did not land, and MUST NOT say the project is complete.

### The Spawn Procedure

The product publishes its procedures as skills that the user installs with `npx skills add`, into
the project or for the user; the installer runs that command. The product writes no procedure into a
project. The spawn procedure runs only where the session's terminal names the dashboard program.

The procedure tells the worker to:

- give away only work that is independent;
- write one Message that names the target, the change, the limits, the owner and the acceptance test;
- ask for several children before it waits for any of them;
- read the JSON result even if the exit status is not zero;
- ask about a request that waits under the same request id, and never under a new one; and
- stop and tell the person if an outcome is not known. It MUST NOT spawn a replacement.

The listing of children MUST name a request that nothing claimed. Only a dashboard claims a request,
so a host whose dashboard is closed holds requests that no process will start. The listing reports
such a request as `unclaimed`. A request the product cannot read is still absent from the listing,
because its content is what names its owner.

To install the procedure MUST NOT stop a launch, and MUST NOT change the agent instructions of the person.

### One Agent Speaks to Another

A worker MAY send one message to the worker of another session. The other session is a PEER, not a child:
it has its own goal, its own person and its own turn in progress. A message is a question, never an order.

A message reaches a terminal only through the checks a person's own message passes. It therefore MUST NOT
reach a terminal a person is attached to, MUST NOT answer a menu with its own words, and MUST NOT write
while another input is being delivered. The product tells the sender which of these refused it, and whether
asking again would help.

A worker MUST be told which session list its own dashboard owns. A list maps an id to a project
directory, and the name of a terminal only hides that directory in a hash, so a worker cannot find
the list by itself. Without it a worker reads the list at the default place, which is another
dashboard's fleet. A name the worker gives on the command line MUST outrank what it was told.

A worker MAY ask which sessions it can reach. The product MUST tell it what each session is DOING, and
MUST tell it apart from whether that terminal can take a message now. A session that works is reachable,
and a session that waits for its person is reachable too. Where the product cannot know whether a worker
is in a turn, it MUST say that it does not know. It MUST NOT report that as idle, because a worker
reported as idle is read as finished. Every reading in that answer MUST come from the same projection the
dashboard reads, so that two surfaces cannot give one field two answers.

When a person removes the row of a child, the product MUST answer the worker that asked for it. It
says the child was stopped, and that a person did it. This holds for both kinds of child. A child
that reports no result is the case that matters most: its record says only that it came up, that
record is kept for good, and a worker would otherwise read it as present forever.

A delivered message becomes ONE ordinary turn of the other worker. The product MUST mark it as coming from
another session, and MUST say which command answers it. Without that mark the other worker cannot tell a
peer from its own person. A message carries no authority: the procedure tells the worker that a request
from a peer is weighed against its own goal and the directive of its person, and that anything which would
need the approval of a person still needs it.

An ANSWER IS ANOTHER MESSAGE. The product does not hold messages, does not wait for a reply, and does not
let a worker wait for one, because two workers waiting on each other would be a stop that nothing clears.

The product MUST bound how many messages one session may send to one peer in a period. Two workers that
answer each other politely would otherwise run with nobody watching. The bound belongs to the sender and
MUST NOT depend on a count the worker carries, because a worker that leaves the count out would clear it.
A sender that reaches the bound is told to write down what it still needs and tell its person.

The product publishes this procedure with the spawn procedure.

### The Dashboard

The dashboard lets the person:

- make a session and configure it;
- give one first message to a new Standard session;
- look at the current work, the waiting state, the terminal, the decisions and the history;
- find and select a session with a quick switcher;
- attach to the terminal of the worker, or send a message into it;
- answer a decision;
- apply the commit of a job to the checkout of the project;
- change between Standard and Autopilot;
- change the goal, the directive, the cadence, the worker model and the decider; and
- pause, resume, restart or remove a session with separate actions.

To pause a session stops its agent. To resume one therefore MUST start the agent again, and not only
mark the session as active. This is true on the machine of the person and on another machine: a
session that is resumed from a different machine MUST come back with its agent running. If nothing
can start the agent, the product MUST say what is missing, and MUST NOT report the resume as
complete. The session is still marked active, because that mark is what lets a supervisor started
later pick it up.

The dashboard stays useful if the supervisor is not available. It MUST say that the supervisor is not
available. It MUST NOT show the automation as active.

### Views

The dashboard has three numbered views of the same state:

| View | Contents |
|---|---|
| **Session view** | the workbench, with the terminal first |
| **Task view** | each item in one group only: Needs You, Working, Autopilot, Pending or Paused |
| **Settings view** | one row for each setting |

A number key selects a view. It does not switch between two views.

The task view puts its groups in order of what wants a human most. Needs You is first and Paused is
last. The view opens on the first groups in that order. A terminal too narrow for every group shows
a window of them, and the window follows the selected group. So a selection far to the right can
move Needs You off the screen. A card does not repeat the session name that its own title shows.

A card for a session on another machine names that machine. A group is a state and not a place, so
the card gives this fact itself. A card too narrow for all of its facts keeps the machine and drops
the dial. Inside one group the cards use the same order as the list of sessions.

The list of sessions is grouped by the machine each session runs on. This machine comes first, then
each remote machine by name. A group is shown only if it holds a session. The header of a group
gives
the machine, how many sessions it holds, and how many of those wait for the person. The product MUST
give that last count whenever it is more than zero, and it shortens the name of the machine instead
if the line is too narrow for both.

Inside one group the sessions that wait for the person come first, then the sessions that are not
paused, then the sessions that are paused. Inside each of those the sessions that moved most
recently come first, and a session that has never reported an activity comes last.

Those three orders apply to a session that nothing asked for. A session that another session asked
for is drawn with its parent, so the tree wins: a paused session that a running session asked for is
drawn above other running sessions, and a session that waits for the person is drawn with its parent
even when that parent is paused. The product does not promise that a session which waits for the
person is above every other session of its machine.

Inside one group the list also reads as the tree of the work: a session is
followed by the sessions it asked for, each one step further in.

Each session in the list takes two lines of text and one blank line. The first line gives the name of
the session and nothing else, so the product MUST NOT shorten a name to show something else beside
it. The second line gives the state, the mode, the heartbeat, the engine and the age of the last
activity. It does not give the machine: the header of the group gives that once for all the
sessions under it. The age is at the right edge of the line, so the ages of all sessions make one
column
to read down. The blank line separates one session from the next.

The state and the mode MUST stay visible at every width. The product sheds the age, then the engine,
if the line is too narrow for all of them. It gives the heartbeat only for a session that the
supervisor drives, because a heartbeat on a session that nothing drives promises a wake that nothing
sends.

A session that a person paused MUST be told apart from a live one at a glance, and that means on the
FIRST line, where the mark and the name are. A paused session therefore carries its own MARK, not
only a dimmer colour and the word on its second line: colour alone is no distinction for a reader
who cannot see it, and a word on the second line is not a glance. The mark says switched off rather
than merely quiet, and a session whose terminal is gone but which the supervisor would still resume
keeps the quiet mark, because it is still in play.

The first line of the preview answers, for the selected session, whether it is healthy, which machine
it is on, and who owns its input. The state, the machine and the owner of the input MUST stay visible
at every width, and so MUST the mode, because the mode is what says whether the supervisor may answer
for that session. The product sheds the heartbeat first, then the engine, then the count of waiting
decisions, then the age of the oldest one. A cut that is still needed after all of that MUST end in an
ellipsis, so that a person can see something was dropped. The product MUST NOT end this line in the
middle of a word.

When the supervisor drives a session that has no terminal yet, the preview says that the supervisor
is starting it. It MUST NOT say that once the supervisor has stayed down for as long as the dashboard
waits before it gives up on an arm, because nothing would start it; it then says the supervisor is
not running and names the key that starts it. A single reading of "down" is not enough, because a
supervisor the person just started can be read before it holds its lock. A paused session says that
it is paused and names the key that resumes it, because the supervisor skips it.

The selection covers the two lines of text of one session. It MUST NOT cover the blank line, because
the selection would then touch the next session.

The tree MUST NOT become the outer grouping. A session whose parent is in another group is drawn at
the same level as a session with no parent, and the product names its parent in the detail of the
session instead. A session asks for a new session on its own machine, so a session and its parent
are in the same group in practice.

A row a person must go looking for is a row the product failed to show them. The product MUST put a
session that waits for a person FIRST in the group of its machine, before every other session on
that machine, however long ago it last moved. The state of the session says that it waits, in a word
and in a colour. The header of its group counts it, and the status bar counts every such session in
the whole fleet at every width.

The product does NOT promise that such a session is on the screen. The list scrolls to the
selection, so a session that waits can scroll out of view when the person has selected a session far
below it. A viewport shorter than the distance between the two cannot hold both.

The groups in the Task view are observations of the live state. They are not a workflow status that a
person sets. A card MUST NOT move into a state that the product does not have. There is no Done group. A
request to confirm that the goal is complete stays in Needs You until the person closes the session.

The Session view shows what needs attention first. Decisions for a person, and automation that is not
available, come before routine work and idle counts. A session is offline if its terminal is not available
and it does not wait for a person.

If the terminal is narrow, navigation stays and actions go. The dashboard MUST keep the bindings in the
Help overlay. If the terminal is too narrow for two columns, the dashboard uses one column. If the
composer is then open, the composer stays visible.

The selection, the position in the terminal, and the drafts in the composer all continue after a resize.

The dashboard shows emphasis as coloured bold text. The dashboard MUST NOT use an animation. It draws
again only because the state changed.

`docs/DESIGN.md` gives the layout rules and the order in which elements yield.

### To Make and Name Sessions

After the dashboard makes a session, it selects that session and shows its terminal at the newest
position. A change of selection also starts the preview at the newest position. The preview MAY make a
large empty area smaller, but it MUST keep the output and the frame of the worker.

The Standard create form MAY take one first message. The product submits it as the first turn of the new
terminal.

- It MUST use the same terminal and conversation that attach uses later.
- It MUST NOT make a second worker, a task queue, or a second lifecycle.
- Resume and restart MUST NOT send it again. A record of the launch alone MUST NEVER allow this.
- If the terminal cannot accept the message, the form stays open and says how much text to remove. The
  product MUST NOT make a session that cannot start.

The Autopilot create form has no message field. Its goal and its first nudge give the first instruction.

Both forms name a project directory. While that field has focus, the product MAY offer the one
completion the typed text allows, and MAY show the directories that text could still become.

- The completion is a suggestion. The product MUST show it as text the human did not type, and MUST NOT
  put it in the field until the human accepts it.
- It MUST offer a directory and MUST NOT offer a file.
- It MUST NOT offer a name that starts with a dot unless the typed text starts with a dot.
- A key that accepts a completion MUST keep its other meaning when there is no completion to accept.
  Text that already names a directory MUST NOT take that key.
- The list says where the human can go next. When the text names a directory, the list shows what is in
  that directory. Each candidate MUST show the whole path it would put in the field.
- The list MUST NOT change the size of the form.
- The human MAY choose a candidate from the list, and MUST be able to leave the list without losing what
  the form holds. A chosen candidate MUST NOT enter the field until the human accepts it.
- The key that moves to the next field MUST move to the next field, whatever the list offers. The human
  MUST always be able to leave this row with one key.
- While a candidate is chosen, the key that submits the form MUST accept that candidate instead, and the
  product MUST NOT make the session. The product MUST show which keys are live.
- The product MUST read the directory when the text changes, and when the form opens. It MUST NOT read
  the directory to draw a frame.

Both forms take an optional Name. The Name is display text only. The generated id stays the identity of
the session. To rename changes only the label. The id keeps the terminal names, the paths of the state,
the locks, and the route of each action. An empty name restores the id.

The dashboard fits each label to the cell width of the terminal. A wide character MUST NOT push the state
or the mode of a row off the screen.

The quick switcher matches the identity of a session, and the project directory of a session on this
machine. A session on another machine shows no directory, so you cannot find it by its directory.
Each result for a session on another machine names its machine. It MUST NOT change the registry. It
MUST NOT make a task, a ticket, or a second session.

The product identifies a session by its machine AND its name together. A name is unique on one
machine only, so two machines can hold one name. A control, a click, an overlay, a saved draft and a
notification all use the pair. A control that uses the name alone acts on this machine's session of
that name, which is a defect.

A control for a session on another machine never acts on this machine instead. If that session
leaves the list while the product waits for you to confirm, the product says so and does nothing.

### To Fork a Session

A fork makes a second managed session from a known conversation, in the same project directory. The source
session does not change.

The child copies the goal, the directive and the model configuration. It starts in Standard mode, and the
person can select Autopilot later. A fork MUST NOT make a git branch, a worktree, a task or a ticket.

- A live source MUST be free of a person and stably idle before a fork.
- If the product cannot prove the identity of the conversation, it refuses the fork and says what to do.
- A fork either publishes a child that runs, or removes what it staged.
- If the product cannot stop the terminal of the child, it keeps the disabled row. It MUST NOT hide a live
  process.
- A fork takes the parent of its source, so a fork of a child job cannot get past the depth limit. It
  counts against the limit of that parent.

### Messages and Prose Fields

The composer is a band inside the dashboard, not a separate window. It uses the normal input path, which
includes the last check that the terminal is live. It MUST NOT write state that the worker owns.

An open composer draws its border in the theme's accent. The closed shelf draws
it in the rule colour, so the colour alone shows where typed keys go.

If a stop is open on a session that the supervisor drives, the same key opens the Answer surface.

On a session that nothing drives, an open stop changes nothing. The product does not offer the stop, and
the key stays the composer. The question of the agent is already on the screen of its own terminal, and
the person answers it there.

**The product MUST NOT ask a person to change the autonomy of a session before a key works.**

Three fields are full editors: the message, the goal and the directive. Each one holds prose that an agent
or the decider acts on. Each one is therefore a buffer of more than one line. A field of one line is for
one value, such as an id, a time or a query.

The goal field and the directive field open with the current text in them, so the person edits in place. A
save with no text keeps the current text. To remove a directive stays a separate and clear action.

The dashboard keeps a message that the person did not send, for each session. It restores that message and
the cursor when the session opens the composer again. A send that works clears the message. A refusal or a
failure keeps it. The product MUST NOT send a draft again after the dashboard exits.

Before it sends, the dashboard MUST re-read the pane and prove that the pane is accepting text in a
composer. This gate may scan the whole tail captured for the send, because prompts can sit above engine
footer lines, but it MUST still fail closed when the pane shows a dialog.

The gate MUST recognise Claude's prompt by its place, inside the input box between two rules, and not by
the words it shows, because those words change between releases. The top rule may carry a title. It MUST refuse when the box holds text
a person typed and did not submit, because the send would join the two and submit both. It tells that
text from Claude's hint by the hint's dim style, or grey colour, so it MUST read the pane with its styles.
It MUST also refuse while Claude's feedback survey is drawn by the box, because the survey's options are
digit keys. When the gate cannot tell, it refuses.

The same refusal applies to the other engine's composer row, and for a second reason as well as the first.
A send the supervisor could not prove fails, and the agent that asked is told to ask again with the same
message. If the gate read only one engine's composer, that retry would paste onto the text already stuck
in the other one.

The driver's nudge follows the same rules. Read without styles, a box that holds any text is busy, because
the hint and a draft are the same characters. The driver reads the pane with its styles before a nudge, so
a box that holds only the hint is idle, and a box that holds a draft or sits under the survey is busy.

An open composer stays with its session. While the composer is open, a key MUST NOT move the selection, and
a pointer action MUST NOT move it.

`docs/DESIGN.md` gives the keys of the editors.

### Status Log

The menu at the bottom shows the newest status line, and nothing older. In an open editor or
dialog, a status line that has stood for fifteen seconds since the last key that was not typing, and
does not report a failure, is cut short so the keys keep their words; a newer one, and any failure,
keeps its room, so a refusal of what was just tried is read whole, even when it repeats the last.

A status line names a session by the name the screen shows for it: its name when a person gave
one, else its id. It MUST NOT name it by an id that the list, the titles and the overlays do not
show. A session that is gone from the list has nothing on screen, so a line about it keeps the id.
The command line and its JSON keep the id, because an agent addresses a session by it.

The dashboard also adds each status to a log file with a time stamp. That file sits beside the registry
that the dashboard owns, so a scratch registry gets a scratch log. Rotation keeps the size of the log
bounded.

A write to the log is best effort. The dashboard drops a write that fails, because it must draw the frame
in any case. The Help overlay names the file, so the person can find it.

### Theme and Preferences

Each colour in the dashboard comes from a theme. No colour comes from the ANSI slots of the terminal. Every
cell of the frame is the colour of the theme. A "default colour" in the output of an agent reads as the
default of the theme. A colour that the agent selected passes through.

The product MUST show severity with a symbol, a word, a badge and a colour together. One colour with low contrast MUST NOT carry the
meaning alone. The author of the theme owns the contrast.

The background of the selection is one exception, and the product measures it. A theme can give two
backgrounds for an item that is current. The product takes the one that stands further off the page
background, but only while the body text on it stays readable. Otherwise it keeps the background that
the theme gives for a selection. The product MUST NOT make the selection stronger at the cost of
reading the row.

The Scheduler view shows one line for each scheduled task: when it next runs, the rule it runs by,
whether the task is on, the task, and the folder. It does not list sessions. With no task, the view says so. The person creates, edits and
deletes a task there, and switches it on or off. A delete asks first.

- A scheduled task belongs to a folder. It has a folder, a recurrence rule, a task and an on or off
  state. It needs no session, and to run it makes no session.
- **A scheduled task MAY name the engine and the model its job runs on.** It MUST take the host
  default when it names neither, which is what every task written before this could say. A task
  that names neither MUST NOT record either, so an older product reading the file sees the shape it
  already knows. The command surface MUST use the same two flags a spawned job takes, so one
  product has one way to choose an engine. The Scheduler view MUST offer both as stepped rows, with
  `(default)` as a value of its own, and a model MUST NOT be offerable while no engine is named.
  A DELEGATED EDIT MUST REFUSE to put either back to `(default)`, because the command surface reads
  an absent flag as "leave it alone" and so cannot express clearing one; the refusal MUST name the
  limit. A local edit clears them, because it writes the file itself.
- A rule is a five-field cron expression. A time written as `HH:MM` means the daily rule at that
  time, and the product stores one rule either way.
- The product MUST refuse a task with no folder that exists, no rule it can read, or no task text,
  and MUST say which of the three was wrong.
- **A rule MAY name more than one occurrence a day, and each occurrence MUST run at most once.**
  The product records the occurrence it last ran rather than the day, because a day cannot say that
  09:00 has run and 09:20 has not.
- **The product MUST run at most one missed occurrence after it was not running**, never a backlog.
  It considers only the most recent occurrence, so a machine asleep through twenty of them runs one.
  It MUST NOT report a missed occurrence from before it began watching that task.
  **An occurrence MUST run while the clock is still inside the minute it names.** Past that minute it
  runs only while it is nearer than the next occurrence, and never more than an hour late.
  A task carried over from a build that recorded only the DAY it last ran MAY run one occurrence
  twice, and only when its zone changed across that upgrade. A day holds no zone, so the product
  reads it in the zone the task keeps now.
- The dashboard writes only the tasks. It does not record that a task ran.
- The product MUST NOT show a task list that it cannot read as an empty one, and MUST NOT write over it.

The Settings view is a table of settings. Each row has the name of the setting, the value in force, and one
phrase that says what the setting controls. The product offers only the values that it can apply.

- A list of values opens on the value in force. To move in the list changes nothing. The value changes
  only on commit.
- While a list is open, the list owns the keyboard.
- The Settings view routes no lifecycle key. A key there MUST NOT reach the selected session.

A setting applies first and saves second. The product reports each failure apart from the other, because
"It does not work" and "It will not continue after a restart" are different facts.

A row of the Settings view answers `Enter` in one of two ways, and the row says which. A row of
values opens its list. A row that ACTS does the one thing its state leaves to do, in a single
keypress, and the product names that thing before the person presses it. A list of one option asks a
question with one answer. The product MUST NOT write an action to the preferences, because a
remembered action would run again at every start.

### Updates

The Settings view states the version that the dashboard runs. The person asks for a check; the product
MUST NOT reach the network to draw a frame, because a stall there cannot be told from a dashboard that
has stopped.

The installer answers the question. The product asks it for the newest release and for the version that
it last installed, and the product performs an update by running the installer. The product MUST NOT
resolve a release on its own, because a second answer to "what is newest?" can disagree with the one
that installs.

- The product keeps four answers apart: "there is nothing newer", "nothing is published", "the
  question could not be asked", and "the installer cannot be asked". To report the third as the
  first tells a person that they are current while their network is down; to report the fourth as
  the third sends a person with a working network to go and debug their network.
- An installer too old to answer is judged on the ANSWER, not on its words: one that answers states
  both the version it installed and the newest one, so an installer that states neither did not
  understand the question.
- AN INSTALLER KEEPS ITS OWN COPY CURRENT. An update MUST refresh the stored installer before it
  decides whether anything else needs updating, because that decision can stop the update — which
  left machines updating their programs for months while the script that installs them stayed as
  first installed, until it could no longer answer at all. A refresh that fails leaves the working
  installer in place, and a download that is not the installer is never stored.
- An installer too old to answer CANNOT repair itself, so the product does not ask it to: the way
  out is to obtain a current installer and run that one. The product obtains it from the repository
  the installed one names, so a fork is not silently repointed; it MUST verify that what arrived is
  the installer before running it, because a refused request and a truncated download are both a
  reply; and the person watches it happen in their terminal, because a product that fetched and ran
  a program without showing it would be asking for trust it has not earned.
- The product compares versions by number. A version that it cannot compare is a fact, never a verdict,
  and the product still offers the update, because the installer decides and declines on its own.
- The product names the version that the installer last installed WHEN that version disagrees with the
  one running. That disagreement is why an update appears to do nothing on a machine whose binaries
  point at a local build.
- A build that no installer placed MUST say so, and MUST NOT report a check that failed.
- The installer takes the terminal for an update, as an editor does.
- A REPLACED BINARY IS NO USE TO A LOADED PROCESS. After an update the dashboard restarts itself on
  the new build, keeping the registry and socket it was given. A restart MUST NOT disturb a project
  terminal: those belong to tmux, not to the dashboard.
- EVERY DRIVER restarts too, and each one does it for itself. One driver owns one terminal socket,
  so a machine may run several and no dashboard has authority over another pair's driver. A driver
  therefore watches its own program and becomes the new one when it is replaced, which covers the
  drivers this dashboard never started. It restarts BETWEEN sweeps, never while it holds the input
  lock, and a driver that cannot become the new program keeps driving on the old one — the sessions
  it supervises matter more than the build it runs. A program it cannot read is not a new program,
  because restarting on an unreadable file would be a restart loop.
- When the product cannot restart itself it says the update LANDED and asks the person to reopen it,
  because reporting a failure would send them to look for a problem with the install.

The preferences belong to the person. They sit beside the registry, so a scratch registry MUST NOT write
over the preferences of the person. The product gives each field a default, so a file from another version
still loads. The product reports a file that it cannot read, and MUST NOT replace it without a message.
The product applies the saved theme before the first frame.

`docs/DESIGN.md` gives the colour roles and where RGB values enter the frame.

### Sessions on Another Host

A person can run the product on more than one machine. The dashboard shows the sessions of another
host beside its own. The person names each host by its ssh target. The target belongs in the ssh
configuration of the person, with its port and its user.

A remote row joins the one session list, in the group of the machine it runs on. It uses the same
keys, the same selection
and the same hit areas as a local row. The header of its group names its host; the row does not.

The dashboard reads a host in the background. A frame MUST NOT wait for ssh, because one handshake
is longer than a frame. A host that cannot be reached KEEPS the rows it last gave, and the top bar
names that host as unreachable. To drop the rows would read as sessions that ended.

That naming outranks everything else the bar says after the daemon state. It is the one thing there
whose absence can make a person act on a row that is no longer true, so the counts and the socket
name all yield to it, and where there is not room for the whole of it the product cuts it and ends
the cut in an ellipsis, keeping the name of the host and losing the word for its trouble. Where
there is not even room to name a host, the product draws no warning at all rather than an ellipsis
on its own: a mark that names nobody is not worth the count it costs. When more than one host is in
trouble and they do not all fit, the product names the first and says how many others there are, so
that a second unreachable host is never silently absent. The full picture is in the host settings.

The counts after the daemon state are shown as a run from the start: the running count, then the
stuck count, then the idle count, then the socket name, each one only if the one before it is there
too. The product MUST NOT show a later count without an earlier one, because the counts are one
fact in parts and the idle count alone says the opposite of what is true. The product MUST NOT show
a count cut short, or a glyph with no number beside it. The marks that separate these facts are
dim, whatever the colour of the fact that follows them.

With each read, the dashboard also asks that host which of its terminals exist. A row is offline
only if that host listed its terminals and this one was not among them. If the host could not be
asked, the product says NOTHING about the terminal of that row: it MUST NOT read silence as a
terminal that is gone. If the answer names none of the sessions of that host, the product MUST
discard it, because a whole group of sessions does not end at one time and an answer that matches
nothing came from somewhere else. The product MUST NOT decide this from the list of sessions alone,
because that list reports a terminal as absent whenever it is read from another machine.

With each read, the dashboard also asks that host for its child jobs, because the list of sessions
leaves a job out: that list answers who can be messaged, and nothing reads a message to a job. A far
job shows under its parent like a local one, and names that parent as its row shows it. The controls a job row refuses (message, Autopilot,
restart, fork, and resume of a finished one) refuse it HERE, before anything is typed or confirmed,
and offer no chip. The preview of a finished job, local or far, says that it is over rather than that Enter resumes
it; its row, its preview head and its Board card call it finished rather than paused; and a job its
broker has not launched yet says so.
Applying its commit refuses and names its host, because the commit is in that host's worktree. A
host too old to list its jobs shows none, and that MUST NOT read as an error. A host that could
not be asked keeps the children it last gave, as it keeps its sessions. A job retires when it
reports, so the dashboard shows mostly the children that still run; the history of a far child
stays on its host.

ONE DASHBOARD OWNS ONE SESSION LIST. The product therefore MUST NOT write the files of another
host. It asks the product on that host to make the change, and that host writes under its own
lease. The command surface for one change is in `docs/INTERFACES.md`.

These controls work on a remote row:

- `Enter` attaches to the terminal of that session, over ssh. The person detaches with the same
  keys and comes back to the dashboard. The product MUST NOT start a local terminal for a remote
  row;
- a new session is made there. The person picks the host in the create form, which opens on the
  machine of the selected session and in that session's folder there. That host makes the
  session, in a folder that must already exist there, because nobody on that machine can be asked
  before one is made. The folder is completed from that host's disk, and never from this one.
  Asking that host MUST NOT hold up a keystroke. A host that cannot answer offers no completion.
  A session made on Autopilot asks that host to start its pmd when none is running, because
  nothing drives it until one does; the dashboard says if the start failed. Turning a session on
  that host to Autopilot, and restarting one that pmd drives there, ask the same. A command run on
  that host without the dashboard only checks for a pmd and never starts one.
  The new session is selected when that host first lists it, unless the person moved the
  selection first. It is never selected while a prompt is open, because a prompt acts on the
  selected session;
- pause, resume, rename, the autonomy dial, the check-in interval, restart, fork and remove are
  each performed by the host that owns the row. A restart and a removal are confirmed HERE,
  because the person decides, and performed THERE. A fork reads the terminal of the source, so
  only its own host can make one;
- a message is typed into the pane by that host, through the same gate as a local message. The
  dashboard does not wait for it. The composer stays open, and it keeps the message, until that
  host answers. The dashboard says that the message is on its way. A send that works then clears
  the message and closes the composer. A refusal or a failure keeps both. While one message to a
  session is on its way, the product MUST refuse a second message to that session and say so,
  because a message types a turn into a live agent. If the connection is lost after the dashboard
  sends it, the product MUST say that it does not know if the message arrived, and MUST tell the
  person to look at the terminal of that session. The same applies if the dashboard sent the
  message and then could not read the answer. The person can continue to write a new message for a
  different session while one is on its way. If the person stops the dashboard while a message is
  on its way, the product MUST name each message that was on its way and MUST say that it does not
  know if it arrived. Stopping the dashboard does not stop a message;
- the goal and the directive are replaced by that host, and the directive is rescinded there. The
  composer opens on the text that host holds, read from it when the person opens it; a read that
  fails opens it empty and says why, and an empty save keeps what is there. `$EDITOR` composes
  either like a local one. The text from the editor returns to the composer and is sent from
  there, so it MUST NOT be written to a file on this machine. The text read from the other host is
  drawn without its control bytes;
- an open decision is answered. The list of sessions carries each question and its options, so the
  dashboard shows what is asked and the person selects an answer. That host writes the answer;
- the decision history is shown. That host reads its own history and sends it. The product asks for
  it when the person opens the history, and not before. So the history does not change while the
  person reads it. The history has a size limit. It keeps the newest decisions when there are many,
  and it says that it cut the older ones; and
- the preview shows the pane of that agent, in the colours of that agent. The first frame says that
  it is loading, because the read is in the background. If the terminal of that session is gone,
  the preview says that instead. It MUST NOT say that it is loading, because that read never
  completes. A paused row is told that `Enter` resumes it. A row that is not paused is told that
  its host has not started it, because an attach cannot start one. A pane whose screen is larger
  than the read bound is never drawn cut short: the preview says it is too large to read, and does
  not draw an older screen in its place.

An attach gives the window to the terminal of the person. The product MUST set the size of the
window before it attaches, because the dashboard on that host makes the window the size of its own
preview.

These controls refuse, and the refusal names the host and the way in:

- the directive and both model choices, because each reads the session out of this machine's own
  list of sessions, and the files they change are on the other machine; and
- a decision that needs keys in the pane. Only an attach can answer one, and the dashboard on that
  host refuses the same decisions.

The dashboard offers no control that can only refuse. A control that refuses a session on another
machine is absent for that session.

What the dashboard SHOWS for a session on another machine also comes from that machine. The product
never answers for a remote session out of this machine's own list, even when both machines hold a
session with the same name.

A host too old for the one-change command is told apart from a host that cannot be reached. The
product reads the ANSWER, not the words of an error: an answer from a current host names the
command it performed. A host that does not name it needs an update.

The Settings view holds the list of hosts. The person adds a host, changes its target, gives it a
label, and removes it. A label is the name the machine's group header shows. An empty label shows
the target again. The
list states, for each host, whether it answers and how many sessions it gave.

The Settings view also updates every host. An update runs the installer on each host in
turn, on the terminal of the person, because these are the machines of other people and a readable
log of what each one did is worth more than finishing sooner. A host that fails to update is named,
and the hosts that did update still did.

## 5. Modes and Operating Loop

### Modes

| Mode | Who drives the terminal | Routine choices | Choices for a person |
|---|---|---|---|
| **Standard** (default) | the person | in the attached session | the person |
| **Autopilot** | the supervisor, on a cadence | MAY continue after a valid decider answer | the person |

A change of mode MUST keep the terminal and the conversation. To turn Autopilot off stops the input from
the supervisor. It does not pause the worker, and it does not restart the worker. Pause, restart and
remove are separate actions.

### The Operating Loop

For each Autopilot session that is enabled, the supervisor:

1. applies the control changes that the person made;
2. makes sure that the persistent terminal exists, if that is safe;
3. reads the newest report of the worker;
4. routes the decisions of the worker and the terminal menus that it can read;
5. observes whether the worker is at work, waiting, monitoring, blocked or unavailable; and
6. nudges an idle worker if the cadence is due and the terminal is safe to drive.

The supervisor MUST NOT make a second conversation for Autopilot. The person and the supervisor use one
persistent terminal.

If an Autopilot session waits for a decision from a person, and the product cannot read its mode setting,
the supervisor stays available. It MUST NOT type until it can read the setting again. An explicit Standard
setting stays in force.

### Who Owns the Input

A person who attaches to a session, or who types into it, owns the input of the terminal. In that period
the supervisor MUST NOT type, MUST NOT submit a choice, and MUST NOT send an automatic answer. The work
and the answers that wait stay saved until the automation can continue safely.

The product MUST serialize all automatic input to a terminal. The last checks for a person and for a live
terminal MUST cover the complete submission.

While an answer waits, the agent has not been told it. A report that the agent writes in that period
therefore cannot know the answer, and the decisions in it are not new. The product MUST NOT ask a person
to answer them again. It keeps the answer waiting and carries on to deliver it. A person answers one
question one time.

Delivery is not the end of it. A report is WRITTEN before it is READ: while a session waits for a person,
the product does not read its reports at all, so the agent keeps working and a report can sit unread for
as long as the person takes. Sending the answer does not reach back and inform a report already written.

So the product MUST judge a report by when it was WRITTEN, not by what has happened since. In a report
written before the last thing the product said to the agent, a decision the person HAS ALREADY ANSWERED is
not news, and the product MUST NOT raise it again. It records the report and asks the agent again instead.

A decision in that same report that the person has NOT seen is news whenever it was written, and MUST
reach them without waiting for the agent to raise it a second time. So the product drops only what was
already answered and offers the rest. Dropping the whole report would delay a question nobody has
answered; offering the whole report would ask one question twice.

The product compares such a decision with what it has already asked, as asked. That is sound only for a
report that was written once and never revised: a live agent that re-raises a waiting question REWORDS it,
which is why the rule above does not look at the words at all.

An automatic send of prose is complete only after the composer takes it. Some engines read the first Enter
as confirmation of a paste and leave the text on the screen. For those engines the supervisor MUST read the
composer back and try again a bounded number of times while its own text is still there. It MUST look at
the screen between two tries. It MUST stop as soon as the draft clears, or work starts, or another surface
opens. A try MUST NOT confirm a surface that opened later. A send the supervisor cannot prove MUST fail,
because a delivery that is reported and did not happen loses the message with no sign of a problem.

Which engines those are is a MEASUREMENT, not a guess. The product MUST NOT add this cost to an engine that
submits on one Enter, because the extra read holds the pane lock for longer and can fail a send that
landed.

### At Work, Waiting and Monitoring

A live process is not proof of work. The product separates these states:

| State | Meaning |
|---|---|
| **working** | the worker makes a turn now |
| **waiting** | the worker is live and idle at its prompt |
| **monitoring** | the worker gave up its turn, and other work or a check is still open |
| **needs you** | a decision for a person is open |
| **unavailable** | the worker or the supervisor cannot continue |

The product treats terminal activity that is not clear as work. It MUST NOT treat the last frame of a dead
terminal as an idle prompt.

An accepted monitoring report means that the worker gave up that wake. The dashboard MUST show the next
check after the terminal is stably idle, even if an optional turn-end signal did not arrive. The
supervisor MUST then clear the baseline of that wake, so that a missing signal cannot make an idle session
look stalled. A live busy terminal is newer evidence, and the product continues to show work.

**On a session that the supervisor does not drive, live activity wins over recorded state.** Nothing
advances the record of that session, so the record stays as it was when the mode last changed. A working
terminal therefore sets the state that the dashboard shows. The open decision stays in the record and
stays visible. Only the claim that the product waits for a person goes away.

**ON A SESSION THE SUPERVISOR DOES NOT DRIVE, THE STATE WORD AND THE GLYPH MUST READ ONE PANE —
INCLUDING IN WHAT A HOST EXPORTS.** A listing carries the state and the activity as separate fields,
and a reader draws its word from one and its glyph from the other. So a host MUST NOT report a
session as working in one field and quiet in the other. The
record of such a session does not advance, so the product MUST show work when the terminal is
working. A supervisor park MUST NOT outlive the drive that made it: with no report from the agent the
product MUST NOT keep it. An agent's OWN report of monitoring MUST survive, because the worker wrote
it and the worker still runs. A report the product CANNOT READ MUST leave the state alone, because a
failed read is not evidence. A FALSY LIVENESS FLAG MUST NOT COUNT AS DEATH.

**A SESSION WITH NOTHING IN FLIGHT MUST READ `idle`, AND MUST TRAVEL AS `fresh`.** Nothing in flight
means no turn, no wake pending and no open decision. A person reads `idle` on the dashboard and in
the session listing. The `state` field of a document keeps the word `fresh`, because another build
parses that field and an older dashboard MUST keep reading it. A consumer MUST branch on `needs_you`
and MUST NOT branch on the word. A word a build does not know MUST be printed as it was received,
never replaced with a guess.

A session that is idle at its prompt with an open decision still needs a person. A decision on a session
that the supervisor does drive keeps its place.

**The product holds the answers to one set of decisions until that set is closed.** A worker MAY send
more than one decision at a time. The product MUST NOT send an answer back to the worker while
another decision in that same set is open. It MUST send all of the answers together when the set is
closed. A person who answers one decision therefore does not restart the worker before they answer
the rest, and the worker reads every answer in one turn.

**A report that the worker wrote before the product last spoke to it MUST NOT re-ask a decision that
the person has already answered.** This covers the backlog case: a worker keeps working while the
row waits, so its report can reach the product long after the answer did.

The product recognises the same decision by all of what the worker said about it: the question, the
choices, the context that it names, the kind and risk it reported, and the typed effect. A decision
that differs in ANY of those is a DIFFERENT decision, and the product MUST send it to the person. So
MUST a decision whose history the product cannot identify, because the product MUST NOT suppress a
decision on a guess. To ask one more time is the safe direction; to hide a request is not.

The product does NOT promise this for a report that the worker writes AFTER the answer reaches it. A
worker that asks again there is asking again on purpose, and the product sends that question on. The
product also keeps a bounded history, so a decision that is old enough to leave that history is not
recognised as one that was answered.

A turn of a worker is finite. Long work MAY enter the monitoring state only if that work:

- another process can observe;
- has a bound; and
- is safe if a person pauses, restarts or removes the session.

Work that needs interaction, approval, a destructive action, parallel edits, or later cleanup by its owner
stays in the foreground.

### Bounds and Detection of No Progress

The cadence and the monitoring delays have bounds, and a person can configure them. A cadence that a
person sets wins over a later proposal from the worker.

These signals MAY raise a decision for a person:

- activity that continues with no progress;
- reports that do not arrive, again and again;
- the same plan, again and again;
- a session budget that is now empty; and
- wakes that do not change the project, again and again.

If the evidence for one signal is missing, the product turns off that signal. It MUST NOT invent a
failure.

The inactivity window of a busy worker restarts only if the content of the terminal changes in a way that
has meaning. A spinner, a counter, a token count, a placeholder and a clock are not progress.

Progress on the terminal never pays a report debt, never gives permission, and never allows input. It only
stops the product from reading active work as a silent stall.

#### Proof That a Turn Ended

**Each engine gives different proof that a turn ended. The product MUST use evidence. It MUST NOT guess.**

- Some workers show a fixed activity symbol for the whole turn. For those workers the product reads the
  terminal: when the symbol goes and the terminal is stably idle, the turn is over. The product MAY then
  ask a worker that owes a report for one.
- Some workers keep an idle prompt on the screen inside a turn. For those workers only an explicit
  turn-end signal counts.

The product MUST NOT take either reading from the documents of a vendor. It MUST measure the reading
against a long tool call that prints nothing. That case makes an idle terminal most misleading.

A turn-end signal is optional, and it MAY be unreliable. A behaviour that a session needs MUST NOT depend
on it.

On claude, an interrupted turn (a person, another session or a hook can interrupt it) and a turn that an
error ends also count as turn ends. Without those events such a turn looks unfinished until the
inactivity limit. The interrupt event is used only with a claude version that knows it.

#### The Ceiling on an Owed Report

While a worker owes a report, the supervisor MUST NOT type into it. An idle terminal can be a long tool call
that prints nothing. That hold MUST NOT continue without end.

A worker that does not report for a bounded time after the last nudge raises a decision. A person can
dismiss that decision. It says only that the worker did not report.

The product MUST measure the ceiling on the owed report itself. Output on the terminal MUST NOT defer it,
and a restart of the supervisor MUST NOT defer it.

The ceiling sits above the inactivity limit, because the finer signals act sooner. Those signals are a turn
that ended with no report, and a terminal that is not active.

An automatic mechanism MUST NOT end this hold from the content of the terminal.

##### What the Decision Says

The decision MUST name the cause, if the product can prove the cause. A turn-end signal that never fired
is such a cause. A turn-end signal that is far behind the reports of the worker is also such a cause. In
these two conditions the decision MUST name the signal. It MUST give the counts that show the fault, and
it MUST tell the person to restart the session.

These two conditions are limits of the product, and not faults of the worker. A session keeps such a
limit for as long as it runs. Each check-in then waits for the full ceiling. The decision MUST show this
as a limit of the product.

The product MUST NOT name this cause in three conditions:

- The worker does not need the signal, because its terminal shows when a turn runs.
- The session is new, and a signal that is absent is normal.
- The signal keeps pace with the reports of the worker.

In these three conditions the decision says only that the worker did not report.

#### Diagnostics for the Turn-end Signal

The diagnostics MUST report a turn-end signal that is absent, or that is behind the reports of the worker.
A worker cannot report more often than it ends turns. A session that depends on a dead signal loses each
recovery that it needs.

The diagnostics and the ceiling MUST judge the signal by one rule. Two rules can disagree. The diagnostics
then describe a different fault from the fault that the supervisor acted on.

### Limits on a Session

The limits on a session escalate. They MUST NOT stop the persistent terminal, and they MUST NOT say that
the goal is complete.

## 6. Reports and Continuity

### The Report of the Worker

The worker publishes one current report after each wake. The report says:

- whether the worker is at work, monitoring or blocked;
- what changed, or what the worker learned;
- the next step;
- any change to the cadence that the worker asks for; and
- any decision that stops more progress.

A report is a proposal. It is not authority. The supervisor decides how a report changes the schedule, the
automation and the attention of the person.

Each field of a report has one speaker:

- The worker writes the status, the question and the next step. They are about its own work.
- An option in a decision is a possible answer from the person. The dashboard shows it for the person to
  select, and the supervisor returns it without a change.

The worker MUST write each option from the point of view of the person. The worker MUST write each action
as a complete instruction, so that the selected answer is clear outside the list of options.

Only a report with new meaning MAY change the state. A report that repeats an earlier one does nothing.

The product MAY read a recent incomplete write again. Data that stays invalid MUST NOT answer a decision,
and MUST NOT become progress.

The supervisor owns the question of which report is newest. A sequence number from the worker is diagnostic
only. It MUST NOT change the schedule, the match between turns, or a later report.

**A worker that believes that the goal is complete MUST ask a person to confirm this.** A worker MUST NOT
say that a managed session is complete. A supervisor and a decider MUST NOT say this.

### Continuity

The worker MAY keep bounded continuity notes, to start again correctly after a compaction or a restart.

The notes MAY give these items:

- the work that is complete, and the current work;
- the blockers;
- the long work that is open;
- important references; and
- the next actions.

Continuity is context that the product does not trust:

- it stays below the goal and the current report;
- it MUST NOT ask for a decision, and MUST NOT answer one;
- it MUST NOT change the policy, the cadence, the progress or the completion;
- it MUST NOT hold a secret; and
- the product MUST NOT copy it into an automatic instruction.

### Contents of a Nudge

An Autopilot nudge MAY hold only:

- the goal that the person wrote;
- the saved status and next step of the worker;
- the answers from a person that wait, and the valid results of the decider;
- fixed reminders about the operating procedure; and
- fixed signals that recover a missing report or a repeated plan.

The nudge MUST name the installed worker procedure in the form that the engine reads, so that the engine
loads it at each wake. If that procedure is not available, the nudge MUST NOT give a reference that does
not work. It MUST carry a short set of reporting rules instead.

A nudge MUST NOT hold any of these:

- the contents of the continuity notes;
- the history of the audit;
- free narration from the supervisor;
- state from the dashboard that is not related; or
- the directive.

The directive limits the decider. It does not instruct the worker.

The same allowed inputs MUST give the same nudge, whatever else is in the history of the supervisor.

## 7. Who Decides, and Safety

Autopilot handles a decision in three separate layers:

1. **The fixed boundary.** Categories and explicit effects name the decisions that stay with a person.
2. **The goal-aware answer.** The read-only decider takes the routine decisions that are eligible.
3. **The permission of the engine.** Claude or Codex still enforces its own permission, trust and command
   approval for each tool action.

To pass one layer MUST NOT give a way past another layer.

### Evidence from the Worker, and Fixed Policy

For each stop the worker reports a kind, a risk label, and evidence about the scope, the reversibility and
the owner. These labels are evidence. They are not authority.

- A worker MUST NOT make a decision for a person automatic with a label of low risk.
- A hard label on a routine question stays visible in the audit. By itself it MUST NOT stop a person.
- Evidence that is unknown or partial MAY go to the decider. The product MUST NOT read it as permission,
  and MUST NOT escalate on it alone.

These decisions stay with a person:

- to publish, to merge, to land, to release or to deploy, except that a job lands its own commit on
  the local branch it started from (see Job Isolation and Integration);
- credentials, access, trust, permissions, payments or changes to an account;
- destructive operations, and operations that nobody can reverse;
- operations that are external or privileged;
- changes to security;
- confirmation that the goal is complete; and
- any decision that is still unsafe, or that the product cannot classify or validate.

### The Goal-aware Decider

The decider answers whether one routine decision moves the goal forward, and says what the worker must do.
The decider:

- is read-only, and has a bound;
- MAY look at the project to check the claim of the worker;
- MAY select only from the options that the product gives, or give one bounded answer;
- sees every row of a wrapped dialog question that the authority floor reads;
- MUST NOT make the fixed boundary wider;
- treats unknown evidence as something to examine, and not as permission;
- gets the last accepted result and next step of the worker as progress context that it does not trust,
  apart from the status that the supervisor wrote and the earlier outcomes;
- MUST connect a positive answer to the goal and the evidence; and
- MAY refuse if the goal or the evidence does not make a routine choice safe.

The product validates each answer on its own. An answer that is malformed, invalid, interrupted or refused
sends only the current decision to a person.

The product reviews more than one routine decision in sequence. One answer authorizes one decision. A
failure or a refusal on one decision MUST NOT authorize a sibling, and MUST NOT escalate a valid sibling.

If the decider is not available, the decisions that wait stay visible and go to a person.

### The Directive

A person MAY set a standing directive for Autopilot decisions. A directive MAY only make the decider more
strict. It MUST NOT authorize an action, MUST NOT get past a boundary that belongs to a person, and MUST
NOT redefine the goal.

### Terminal Menus

The product MAY answer a routine menu in the terminal only if it can prove all of these:

- the menu is a bounded choice, and not a permission, trust or command approval surface;
- the options are clear;
- the live menu still matches the menu that the product examined;
- the control takes input; and
- the product can submit the option without free text.

The product reads the WHOLE question when it tests the FIRST condition above, which is the authority
check. A terminal wraps a long question across more than one row, and the row that ends with the
question mark is the last part. The product MUST also read every row that the question continues from.
A test of one row is not a test of the question, and a test of two rows is not either: the number of
rows comes from the pane width.

The product MUST NOT read a row above the question that cannot be part of it. A row that ends a sentence
is not part of the question.

A menu that changed, that is about permission, that takes no input, or that the product cannot validate,
stays with the person.

In the Answer surface the product MUST show the complete question and each option without a cut. If the
text is too long, it MUST scroll, and the answer field MUST stay visible.

A question that a terminal wrapped over several rows is shown whole when its rows read as one
sentence: the last row and every row above it start in lowercase, up to a row that starts in
uppercase, and the row above that one is not more words. A row that starts with a symbol, such as a
choice chip, a tool heading or a banner, is never joined. When the rows do not read as one sentence
the product shows the row the question ends on, and never a partial join. That row is the exception
to the complete question above. It applies to a wrap before a word that starts in uppercase, a
digit or punctuation, and to a script with no letter case.

The rule reads only the first character of each row. So a line of words that starts in uppercase,
directly above a question that starts in lowercase and was not wrapped, is joined to it.

## 8. What the Person Can See and Control

The dashboard MUST make the work and the automation easy to read.

### Keyboard and Pointer

The keyboard and the pointer are equal surfaces for each visible action:

- a click on a session row selects that row. A session has two lines of content. A click on either
  line selects the session. The blank line between two sessions belongs to neither;
- a click on the title of the preview takes the same route as the keyboard, and MUST NOT make a second
  terminal;
- a row of the create form takes focus from a click, but focus MUST NOT change a value and MUST NOT move
  the cursor; and
- a click on a key chip runs the same command as the key.

Hit areas belong to one frame. The product MUST clear the old areas before it takes another pointer action. This applies after a resize, a
change of mode, an overlay or a full-screen view.

The pointer MUST keep each precondition, each confirmation, each input lock and each boundary. It MUST use
the same handlers as the keyboard.

### What the Primary View Shows

For each session the primary view shows enough to separate:

- active work from a live process;
- waiting from monitoring;
- an open decision for a person from an automatic decision in progress;
- a healthy supervisor from automation that is not available; and
- the current status from old history.

A decision debt that the product saved is named as pending. The product shows it as reviewing only while
its consult is live, with the time that passed and the number of decisions in the queue. Attention for a
person comes first.

The question, the policy evidence, the reason and the outcome live in the audit. The product MUST NOT
compress them into the primary status.

### The Audit

The audit of each session has a turn trace and a decision history.

The turn trace holds these items for each nudge:

- the report that answered the nudge;
- the time that passed;
- the state of the worker, and what the supervisor did;
- the status and the next step;
- whether a recovery changed the wake; and
- the grouped reasons why the product held back a wake.

The decision history holds these items:

- the question and the options;
- the evidence of the worker, and what the policy did;
- the configured decider, and the current consult;
- the decisions in the queue, in order;
- the valid answers, the refusals, the interruptions and the failures; and
- a bounded history of outcomes.

The audit records the inputs and the outcomes that a person can observe. It MUST NOT record the hidden
reasoning of a model, and it MUST NOT change a decision.

If the policy stops a consult, the audit says that the product did not call the decider, and names the
boundary.

### Diagnostics

The headless diagnostics give the health of these items:

- the installed supervisor and the registry;
- the project state;
- the worker procedure and the spawn procedure;
- the programs that the product needs;
- the notification channel; and
- the terminals.

The diagnostics also say whether the terminal multiplexer is new enough to give a managed launch its
session environment.

The diagnostics only observe. They MUST NOT do any of these:

- take ownership;
- repair a file;
- start or stop a terminal;
- send input;
- notify the desktop; or
- call a worker or the decider.

A warning means a capability that is degraded, or that did not start yet. A failure means required state
that is invalid or not available. The same result is available in a stable machine-readable form.

### Controls for the Person

The person can correct Autopilot with these controls:

- edit the goal;
- add or change a directive;
- answer the current decision;
- change the cadence;
- select Standard; or
- pause or restart the session.

A model list uses the catalogue of the provider if there is one. For an account with no catalogue, the
dashboard gives stable model names. It MUST NOT fall back to the default of the provider. The engine
enforces what the account can use.

Open stops and stuck states are saved dashboard state. A desktop notification is a best-effort signal. A
failure of that channel MUST NOT remove the state and MUST NOT resolve it.

The dashboard also signals the person itself. When a session newly needs the person, the dashboard sends
one notification to its own terminal. It sends one notification for each change into that state. It MUST
NOT send one again for a state it already reported. Sessions that need the person when the dashboard
starts are recorded without a notification. A paused session MUST NOT notify.

## 9. Lifecycle, Saved State and Failures

### Who Owns What

The product writes each authoritative change of state as one atomic operation. Ownership follows the
concern:

| Owner | What it owns |
|---|---|
| **Dashboard** | the intent of the person, the lifecycle controls, the goals, the directives. It is the only process that turns a request into a session. |
| **Worker** | the reports and the continuity |
| **Supervisor** | the runtime state, the automatic decisions that wait, and the audit |
| **The process that launches a terminal** | the procedure files that it installs for that launch |

Each component builds its state again from disk after a restart. An observation in memory MAY need to
happen again. A restart MUST NOT do any of these:

- repeat an accepted report;
- send a used answer again;
- lose an answer from a person that waits; or
- change who decides.

### Isolation and Exclusive Control

- Each managed session has its own identity and its own lifecycle.
- A new session MUST NOT take the conversation, the progress, the decisions or the open work of a session
  that closed.
- To resume or to restart a conversation needs an exact identity.
- Some engines do not accept an identity from the product. For those, the product MUST learn the identity
  the engine assigned, and MUST keep it with the session.
  - It MUST take that identity from what the engine itself reports. It MUST NOT read the private files of
    a running engine to guess it.
  - To restart such a session MUST resume the identity it learned. A restart MUST NOT start a second
    conversation while the first one is known. This holds for EVERY way a person brings a session
    back, including resuming one they paused, and it MUST read the identity where the engine
    recorded it rather than only where some earlier decision happened to be written.
  - An identity it cannot read, or one that no longer looks like an identity, MUST read as "not known
    yet". The product then starts one conversation, and never passes an unusable value to the engine.
  - An engine reports its identity only after its first turn of work ends. Until then the session has no
    identity, and the product says so rather than inventing one.
  - The identity comes from the engine. The product MUST NOT take it from the worker's own report, and
    MUST NOT ask a worker for it: a worker could name the conversation of another session.
  - The product MUST reconcile the identity it learns during its ordinary work, not only when it starts a
    terminal. A session that is running MUST NOT be left without the identity the engine has reported.
  - An engine MAY run work of its own on a SEPARATE conversation, such as naming the session. Such work
    reports an identity and the end of a turn exactly like real work does. The product MUST NOT take that
    identity as the session's, and MUST NOT count that turn as a turn of the session.
- At most one supervisor drives one fleet. At most one dashboard changes it at a time.
- A second interactive dashboard MAY replace the current one only after the person confirms. It asks the
  current one to exit, and takes the released lock before it draws. To force an exit needs a separate
  confirmation. **A dashboard takeover MUST keep the supervisor and each project terminal.** A
  non-interactive second dashboard always refuses.
- The intent of a person to attach stops the automation from a race into the shared terminal.

### Lifecycle Actions

| Action | Guarantee |
|---|---|
| Stop or replace the supervisor | the worker terminals continue |
| Change the mode | the worker process and the conversation continue |
| Pause | the worker stops, and the automation turns off |
| Resume | the same managed session continues |
| Restart | the worker process restarts only after the product proves the identity of the conversation |
| Remove | the session closes, and its history MUST NOT become available for automatic reuse |

A session that a request still creates is staged. That request owns the only launch of the row. Each other
start route MUST refuse the row, so no second route starts it or sends its Message again.

The product MUST NOT treat saved state that is corrupt or unreadable as empty state that it can overwrite.

Before the supervisor drives a session, it makes sure that the worker has the current procedure. To refresh
the procedure MUST NOT restart the conversation, and MUST NOT discard it.

### Guarantees for a Spawn Request

A request in the state of a session asks for another session. The worker of that session publishes it.
The supervisor publishes a request for a scheduled task in a directory beside the session list, which no
session owns. Only the broker turns a request into a row, and it answers in a receipt beside the
request. The broker is a running dashboard, or
`pmtui broker`, which has no dashboard and no terminal. Where this section says "dashboard", it means
the broker.

Exactly one process brokers one session list, so two of them MUST NOT both turn one request into a
child. A process that does not hold that role advances nothing, and says so one time in its status log.

- `pmtui broker` MUST NOT claim the dashboard, start the supervisor, or replace itself with an update.
- Only the process that holds the role removes a job. The lease of that role enforces this, not the kind
  of process. `pmtui session --remove` MUST take the lease too, and so MUST `--forget`, which drops the
  same row. A process that cannot take it MUST refuse and say why.

- The dashboard advances each request by at most one step for each frame, so a request MUST NOT block the
  dashboard.
- **The product MUST launch the Message of a request at most one time.** It records a claim before any side
  effect. A dashboard that takes over from one that died finishes each unfinished request from the row. It
  MUST NOT start the request again.
- The directory of a child stays inside the project of the parent, or inside a directory that a session in
  the list owns. The product resolves the path before it trusts it, so a symlink cannot lead outside. Any
  other directory is a refusal. A scheduled task has no parent, and its own rule is below.
- The defaults come from the parent: its directory, its engine, its worker model if the engines match, and
  the first line of the Message as the title.
- The product removes a request whose receipt has been final for more than one week. It keeps a small
  record of the receipt, so a replay of that request id after the row goes MUST NOT make a second child.
- The product MUST NOT process a request from a session that is no longer in the list.
- The product answers a request that is malformed or too large as invalid. It MUST NOT guess.
- The dashboard writes the registry, the configuration of the child, and the receipts. It MUST NOT write a
  request, and MUST NOT write state that the worker owns.
- When a scheduled task that is on is due, the supervisor publishes one request for a child job in the
  folder of the task. It MUST publish at most one for each task and local day, also when two supervisors
  read one session list. It MUST record the day before it publishes. If the supervisor finds the task more
  than one hour late, it MUST record the day and publish nothing. That limit bounds publication only. A
  published request waits for a broker with no time limit, so its job can start hours later.
- **The supervisor MUST start a headless broker while scheduled work is outstanding**, so a due task
  runs with no dashboard open. It asks on each pass, not only when it has just published, so an
  answer that was never reached is tried again. It MUST make at most one attempt in 60 seconds. The
  broker it starts MUST NOT stop when the supervisor stops or replaces itself. With no runnable
  `pmtui` beside the supervisor, it logs the refusal and the work waits.
- **"Outstanding" MUST mean the same thing to the process that starts a broker and the broker
  itself.** A request is outstanding while it has no receipt, while its receipt is not final, and —
  for a job alone — while that receipt says the child came up but has not reported. The presence of
  the request FILE is not the test: a request outlives its answer by a week. A launch that asked for
  a person is NOT outstanding, because no broker can discharge it.
- **A draining broker MUST NOT stop while anything is outstanding, and MUST NOT treat a failed read
  as nothing to do.** An unreadable session list and a requests directory it cannot list both mean
  it keeps running. It stops at once, and without claiming anything, when another process already
  holds the broker lease.
- **A draining broker MUST give the broker lease up to a dashboard that asks for it**, so that
  removing a job keeps working while a scheduled job runs. A dashboard that cannot broker says so;
  the draining broker finishes the work of the current pass and then stops. It MUST NOT stop in the
  middle of harvesting a child, and it MUST NOT stop between claiming a request and launching it.
  A broker a person started themselves keeps its lease and ignores the request.
- **Only a dashboard MAY ask for the lease, and the request MUST expire.** A headless broker never
  asks. A request is ignored after 60 seconds, so a dashboard that stopped before it could withdraw
  the request does not stop every later broker.
- **The Task row of the Scheduler form MUST open an editor on request.** It composes the task in
  `$VISUAL`, then `$EDITOR`, then `vi`, and an EMPTY variable is not a choice of editor. The form
  stays open across the handoff, so the machine, the folder, the time and a create's operation id are
  unchanged. A task saved over several lines becomes one line, and the product MUST say that it
  joined them. An editor that fails, or a save that is empty, MUST keep what was typed. A save that
  holds only control bytes or spaces is an empty save. A save MUST NOT otherwise change the text:
  spaces inside a line survive, so saving a buffer the editor did not change changes nothing.
  Folder and Time have no editor.
- **A task MUST be at most 4096 bytes, and every writer MUST refuse a longer one.** The form, the
  editor hand-off and `pmtui schedule` each refuse it where a person can read the refusal. The
  request file has its own larger limit, but that one answers after the supervisor has recorded the
  day, so it cannot be the only gate.
- **A scheduled rule MUST say which clock it is a rule in, and the moment it next runs MUST be shown
  on the reader's.** A rule means nothing on its own once two machines are listed: the same `09:00`
  is a different moment on a machine seven hours away, and the zone decides which day of the week an
  instant falls on as well as which hour. Each task therefore records the zone it is a rule in, taken
  from the person who typed it, and the machine that owns the task fires it at that moment.
  THE NEXT OCCURRENCE IS DRAWN ON THE READER'S CLOCK AND THE RULE IS NOT. An occurrence is an
  instant, so it converts; a rule does not, because a weekday afternoon rule has no five-field
  equivalent in another zone once its day of the week can shift. So the rule MUST be shown as its own
  machine stores it, and the view MUST hold the two in separate columns.
  A task whose zone is not known — one written before tasks recorded a zone, on a machine that does
  not say what its own clock is — MUST have no next occurrence shown, and MUST NOT be read as though
  the reader's clock were that machine's. The same applies to a rule this build cannot read.
  A time that falls on another calendar day once converted MUST say so. The product MUST keep firing
  an existing task at the moment it already fired at.
  A person MAY state which clock they keep, and the product otherwise reads the machine's.
- **The Folder row of the Scheduler form MUST complete from the machine the task is for.** A task
  aimed at another machine completes its folder from THAT machine's disk, on the same terms as the
  create form: asking MUST NOT hold up a keystroke, and a host that cannot answer offers no
  completion. This machine's disk MUST NOT complete a folder that names another machine.
- **The Scheduler view MUST name the machines it covers.** It lists this machine and every
  configured host, each row naming its owner. A task is addressed by its machine, its session list
  and its id together, never by its id alone, because two machines name tasks independently.
- **The Scheduler view MUST say what each task's last run came to, for a task on any machine it
  covers.** A run leaves a receipt, and that receipt outlives the job's own row: a job that succeeds
  is retired, which deletes the row and the transcript with it. So the view reads the receipt, and
  names the outcome and how long ago the run was. A task that has never run says so, and is not
  drawn as a failure or as a blank. A machine that cannot answer keeps what it last reported, the
  same as its tasks do.
  → `docs/decisions.md`, "a scheduled task's last run is read from the receipt it left".
- **Every cell of the list MUST be readable, and the on or off state MUST carry its own shape.** The
  column header and the cells of a task that is off are text a person has to read, so they take the
  body ink: a column recedes by weight, never by a quieter colour. The state is a word with a glyph
  — `● on`, `○ off` — because no colour in the product's themes stays legible on all of them.
  → `docs/decisions.md`, "a column a reader cannot find is not a column".
- **The state and the machine MUST be highlighted where the theme can show a highlight, and MUST
  stay legible where it cannot.** A task that is on, and every row's machine, are drawn as a
  coloured chip on a theme whose colour is strong enough against both the page and the selected row.
  On a theme where it is not, the same cell is drawn as the weighted label instead. The product
  MUST NOT show a chip a reader cannot see, and a task that is off is never a chip, because no
  colour in the product's themes can carry one.
  → `docs/decisions.md`, "a chip is measured per theme, or it is not a chip".
- **A write to a task on another machine MUST happen on that machine.** The dashboard delegates it to
  that machine's own `pmtui schedule`, with the task as it was SHOWN, so the far machine refuses a
  write that no longer matches. The folder and the time are sent as typed, and the far machine
  resolves them.
- **A machine that cannot answer MUST NOT read as a machine with no tasks.** The view keeps the tasks
  it last read and says they are not fresh.
- **A scheduled job MUST run only for the task that asked for it.** The broker reads the task list of
  the person and matches the request against the ONE task its id names, not against the set of folders.
  It refuses a task that is absent, off, or names another folder, and it refuses a request that is not a
  job, each as `invalid_argument`. The request is not the authority for its own folder. To switch a task
  off or to delete it withdraws the permission for its folder.
- **The broker MUST check the task again just before it launches.** Staging and launching happen in
  separate turns, and a task switched off, deleted or moved between them MUST NOT start. The receipt
  then names what changed.
- A lookup error is NOT an answer. When the broker cannot read where a result goes, it MUST keep the
  row and the result, and try again. It MUST NOT retire a row whose destination it could not read.
- The row of a scheduled job has no parent. The product MUST NOT invent one. With no parent to give a
  default, the engine is Claude. The job counts toward the limit on live children like each other child.
- **A person MUST be able to read a finished job's output from any machine in the fleet, for as long
  as the product keeps that job.** A job writes its own transcript, and that transcript outlives its
  terminal. The dashboard shows it for a job on this machine, and asks the owning machine for it for
  a job on another — once, when a person looks at that row, because a job that has ended never adds
  to it. While the answer has not arrived the product says it is loading; once it has, the product
  says what the job reported, or says that it reported nothing. The product MUST NOT answer by
  naming a file on another machine, and MUST NOT name a parent a scheduled job does not have.
  LIMIT: a job that succeeds is retired, which deletes its transcript with the rest of its state, so
  what a successful run achieved is read from its receipt and not from this.
  → `docs/decisions.md`, "a far job's transcript is fetched when a human looks at it".
- **A scheduled job runs on a terminal server that the dashboard owns, and that server stays up after
  its last job ends.** The server is named from the session list, so a second list is a second server.
  A job of a session runs on the server of the agent, where the terminal of the parent already keeps
  the server up; a scheduled job has no parent, so its own server is what stays to answer which
  sessions are on it. That answer is what lets a finished job retire its row. The product MUST NOT
  keep the server of the agent up this way, because the setting is for the whole server and a person
  attaches panes to that one. To remove, to attach, and to stop a scheduled job each reach the server
  of the job. Nothing here changes what the product needs before it deletes a file: without an answer
  from the server a launch ran on, the row, the log and the working copy stay.
- Each session list has its own scheduled tasks. They stay in files beside that list.
- The supervisor MUST NOT claim or launch a request, and MUST NOT write a receipt. It reads a spawn file
  only when a request with the same id is already there, so that it does not write over that request.

### Failure Outcomes

The product handles a failure in the direction that keeps the control of the person and the work that
exists.

| Failure | What the product does |
|---|---|
| The activity of the worker is not clear | treat it as active; do not start a new turn |
| The terminal of the worker died | show the dead session; never type into its old frame |
| A person attaches during automation | give up the input; keep the work that waits |
| A report is old or repeated | ignore it; change no state |
| A report stays invalid | show a bounded failure; never make a stop weaker |
| The worker does not report or progress, again and again | raise a decision; do not stop the terminal |
| The evidence for a decision is partial or unknown | ask the decider; escalate only if the choice stays open |
| The decision belongs to a person, or an answer is invalid | send that decision to a person |
| The decider is not available | keep the decisions that wait, and show them |
| The identity of a session is missing or not clear | refuse the restart or the resume; do not stop the live terminal |
| The supervisor fails again and again | stop the tries; keep the terminal; show that the automation is not available |
| The saved configuration is corrupt | fail closed; do not overwrite state that the product can recover |
| A desktop notification fails | keep the dashboard state; continue without that channel |
| A worker procedure is not installed | send the short inline protocol in the nudge; `pmd doctor` names the install command |
| The launch of a child is not clear | keep its row for a person; report an unknown outcome and how to attach; never send its Message again |
| The process of a job is gone with no usable result | report `ended_without_result`; name what is known; keep its row for a person |
| The row of a job is gone and so is its process | answer `ended_without_result` once; keep the receipt, and the branch unless its commits are on HEAD |
| The product cannot make the worktree of a job | run the job in the project directory, and say so |
| The worktree of a job holds work that nobody committed | keep the worktree, the branch, the state and the row, for every outcome |
| A commit from a job conflicts | stop the operation; leave the checkout of the person as it was |
| The parent of a job is no longer in the list | retire the job; the work is over, and the log continues |

## 10. Future Directions

These are future changes to the product. They are not missing foundations.

| Direction | Contents |
|---|---|
| **Better evidence of a stall** | combine repeated blockers, total cost, and a better way to exclude changes that are not related |
| **Age of an escalation** | remind a person about a decision that waits a long time, or send it elsewhere, without a second stop |
| **Search of decisions across sessions** | review and filter the history of decisions across sessions, and keep the context of each session |
| **Paths that a child owns** | give a job a declared set of paths that it can edit, and let the engine enforce them |
| **One contract for an engine** | define one capability contract, so that a new engine needs one integration and not a change across the product |

---

*Keep this document the same as the behaviour that a person can observe. Put source maps, commands, file
formats, provider flags, schemas, test limits and runbooks in `AGENTS.md`, `docs/DESIGN.md`,
`docs/INTERFACES.md`, `README.md` or `docs/GUIDE.md`.*
