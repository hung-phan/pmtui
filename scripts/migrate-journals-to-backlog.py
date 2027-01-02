#!/usr/bin/env python3
"""Move the three journals under docs/ into Backlog.md records.

    docs/decisions.md      -> one accepted `backlog decision` per entry
    docs/progress.md       -> one Done `backlog task` per landed change
    docs/review-backlog.md -> one To Do `backlog task` per unticked finding

The docs/ files are NOT deleted. Over 600 source comments cite
`docs/decisions.md` by entry title, so it stays as closed history and the
migrated decision keeps the same title, which is what makes those pointers
resolvable through `backlog decision search`.

Resumable: a title Backlog already holds is skipped, so a run that dies
part-way can simply be repeated.

--tidy then clears the board: every Done journal task moves to completed, and
a decision that NAMES the entry it replaces is marked superseded. It archives
no decision, because a code comment cites a decision by title and an archived
one drops out of `backlog decision search`.

Dry run by default. Pass --apply to write.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
FENCE = re.compile(r"^\s*```")
DATED = re.compile(r"^\d{4}-\d{2}-\d{2}\b")
FOUNDATION = "## The undated foundation"
# backlog shells out to git, whose key may need the agent this host runs.
ENV_NOTE = "set SSH_AUTH_SOCK when backlog reports 'correct access rights'"


def sections(lines: list[str], level: int) -> list[tuple[str, str]]:
    """(title, body) for each heading at `level`. A fenced block is not a heading."""
    mark = "#" * level + " "
    out: list[tuple[str, str]] = []
    title: str | None = None
    buf: list[str] = []
    fenced = False
    for line in lines:
        if FENCE.match(line):
            fenced = not fenced
        elif not fenced and line.startswith(mark):
            if title is not None:
                out.append((title, "\n".join(buf).strip()))
            title, buf = line[len(mark) :].strip(), []
            continue
        if title is not None:
            buf.append(line)
    if title is not None:
        out.append((title, "\n".join(buf).strip()))
    return out


def read(path: str) -> list[str]:
    return (REPO / path).read_text(encoding="utf-8").split("\n")


def parse_decisions() -> tuple[list[tuple[str, str]], list[str]]:
    lines = read("docs/decisions.md")
    cut = lines.index(FOUNDATION)
    records: list[tuple[str, str]] = []
    skipped: list[str] = []

    for title, body in sections(lines[:cut], 2):
        if title == "Charter":
            skipped.append("docs/decisions.md charter (not a decision)")
            continue
        records.append((title, body))

    for topic, body in sections(lines[cut:], 2):
        children = sections(body.split("\n"), 3)
        if not children:
            skipped.append(f"closed group with no entries: {topic}")
            continue
        preamble = body.split("\n### ")[0].strip()
        for title, child in children:
            head = f'From the closed "{topic}" group in `docs/decisions.md`.'
            if topic == FOUNDATION[3:] and preamble:
                head += "\n\n" + preamble
            records.append((title, head + "\n\n" + child))

    # Oldest first, so decision-1 is the oldest and the ids read as history.
    records.reverse()
    return records, skipped


def parse_progress() -> tuple[list[tuple[str, str]], list[str]]:
    records: list[tuple[str, str]] = []
    skipped: list[str] = []
    for title, body in sections(read("docs/progress.md"), 2):
        if DATED.match(title):
            records.append((title, body))
        else:
            skipped.append(f"docs/progress.md non-entry heading: {title}")
    records.reverse()
    return records, skipped


def parse_progress_notes() -> tuple[list[tuple[str, str]], list[str]]:
    """The journal's non-dated sections, which are reference rather than history."""
    records: list[tuple[str, str]] = []
    skipped: list[str] = []
    for title, body in sections(read("docs/progress.md"), 2):
        if DATED.match(title):
            continue
        if title == "Entry format":
            skipped.append("how to write a journal entry (backlog owns this now)")
            continue
        records.append((title, body))
    return records, skipped


def parse_review_backlog() -> tuple[list[tuple[str, str]], list[str]]:
    """Each unticked `- [ ]` bullet, with its continuation lines, is one finding."""
    records: list[tuple[str, str]] = []
    skipped: list[str] = []
    for heading, body in sections(read("docs/review-backlog.md"), 2):
        section = re.sub(r"\s*\(\d+\)$", "", heading)
        bullets: list[list[str]] = []
        open_flags: list[bool] = []
        for line in body.split("\n"):
            mark = re.match(r"^- \[([ x])\] ?(.*)$", line)
            if mark:
                bullets.append([mark.group(2)])
                open_flags.append(mark.group(1) == " ")
            elif bullets:
                bullets[-1].append(line)
        if not any(open_flags):
            skipped.append(f"cleared finding: {section}")
            continue
        for bullet, is_open in zip(bullets, open_flags):
            if not is_open:
                continue
            text = "\n".join(bullet).strip()
            lead = re.sub(r"[*`]", "", text.split("\n")[0]).strip().rstrip(" .·")
            records.append(
                (
                    lead[:90] if lead else section,
                    f'From `docs/review-backlog.md`, "{section}".\n\n{text}',
                )
            )
    return records, skipped


def listing(kind: str) -> list[dict]:
    done = subprocess.run(
        ["backlog", kind, "list", "--json"],
        cwd=REPO,
        capture_output=True,
        text=True,
    )
    if done.returncode != 0:
        return []
    try:
        payload = json.loads(done.stdout)
    except json.JSONDecodeError:
        return []
    found = next((value for value in payload.values() if isinstance(value, list)), [])
    return [item for item in found if isinstance(item, dict)]


def archive_journal(apply: bool) -> int:
    """A landed change is history, not board work. Move every Done journal task off."""
    stale = [
        item["id"]
        for item in listing("task")
        if item.get("status") == "Done"
        and "journal" in (item.get("labels") or [])
        and not item.get("archived")
    ]
    print(f"archive: {len(stale)} Done journal tasks to move to completed")
    missed = 0
    for index, task in enumerate(stale, 1):
        if not run(["backlog", "task", "archive", task], apply):
            missed += 1
        if apply and index % 50 == 0:
            print(f"  archive: {index}/{len(stale)}")
    if apply:
        print(f"  archive: {len(stale) - missed} moved, {missed} failed")
    return missed


def supersede_declared(apply: bool) -> int:
    """Only a decision that NAMES the entry it replaces is superseded mechanically."""
    by_title = {item["title"]: item["id"] for item in listing("decision")}
    lines = read("docs/decisions.md")
    pairs: list[tuple[str, str]] = []
    for level in (2, 3):
        for title, body in sections(lines, level):
            claim = re.search(r"\*\*Supersedes\*\*\s*—\s*\"([^\"]+)\"", body)
            if claim and title in by_title and claim.group(1) in by_title:
                pairs.append((claim.group(1), title))
    print(f"supersede: {len(pairs)} declared pairs both sides of which exist")
    missed = 0
    for old, new in pairs:
        print(f"  {by_title[old]} superseded by {by_title[new]}: {old}")
        argv = ["backlog", "decision", "supersede", by_title[old], "--with", by_title[new]]
        if not run(argv, apply):
            missed += 1
    return missed


def held_titles(kind: str) -> set[str]:
    done = subprocess.run(
        ["backlog", kind, "list", "--json"],
        cwd=REPO,
        capture_output=True,
        text=True,
    )
    if done.returncode != 0:
        return set()
    try:
        payload = json.loads(done.stdout)
    except json.JSONDecodeError:
        return set()
    items = next(
        (value for value in payload.values() if isinstance(value, list)),
        [],
    )
    return {item["title"] for item in items if isinstance(item, dict) and "title" in item}


def run(argv: list[str], apply: bool) -> bool:
    if not apply:
        return True
    done = subprocess.run(argv, cwd=REPO, capture_output=True, text=True)
    if done.returncode == 0:
        return True
    print(
        f"FAILED rc={done.returncode}: {argv[1]} {argv[2]} {argv[3][:60]!r}\n"
        f"{done.stdout}{done.stderr}\n({ENV_NOTE})",
        file=sys.stderr,
    )
    return False


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--apply", action="store_true", help="write; otherwise dry run")
    ap.add_argument(
        "--only",
        choices=("decisions", "progress", "notes", "findings", "all"),
        default="all",
    )
    ap.add_argument("--limit", type=int, help="stop after N records of each kind")
    ap.add_argument(
        "--tidy",
        action="store_true",
        help="move Done journal tasks to completed and mark declared supersessions",
    )
    args = ap.parse_args()

    if args.tidy:
        return 1 if archive_journal(args.apply) + supersede_declared(args.apply) else 0

    groups = {
        "decisions": parse_decisions,
        "progress": parse_progress,
        "notes": parse_progress_notes,
        "findings": parse_review_backlog,
    }
    wanted = groups if args.only == "all" else {args.only: groups[args.only]}

    held_by_kind = {
        "decisions": held_titles("decision"),
        "progress": held_titles("task"),
        "findings": held_titles("task"),
        "notes": held_titles("doc"),
    }
    failures = 0

    for kind, parse in wanted.items():
        records, skipped = parse()
        if args.limit:
            records = records[: args.limit]
        held = held_by_kind[kind]
        fresh = [record for record in records if record[0] not in held]
        print(
            f"{kind}: {len(records)} parsed, {len(records) - len(fresh)} already in "
            f"backlog, {len(fresh)} to create, {len(skipped)} not migrated"
        )
        for note in skipped:
            print(f"  not migrated: {note}")
        if not args.apply:
            for title, _ in fresh[:3]:
                print(f"  would create: {title}")
            continue

        missed = 0
        for index, (title, body) in enumerate(fresh, 1):
            if kind == "decisions":
                argv = [
                    "backlog", "decision", "create", title,
                    "--context", body, "-s", "accepted", "--plain",
                ]
            elif kind == "progress":
                argv = [
                    "backlog", "task", "create", title,
                    "-s", "Done", "--force", "--final-summary", body,
                    "-l", "journal", "--no-dod-defaults", "--plain",
                ]
            elif kind == "notes":
                argv = [
                    "backlog", "doc", "create", title,
                    "-c", body, "-l", "caveat", "--plain",
                ]
            else:
                argv = [
                    "backlog", "task", "create", title,
                    "-s", "To Do", "--description", body,
                    "-l", "review-finding", "--plain",
                ]
            if not run(argv, args.apply):
                missed += 1
            if index % 25 == 0:
                print(f"  {kind}: {index}/{len(fresh)}")
        failures += missed
        print(f"  {kind}: {len(fresh) - missed} created, {missed} failed")

    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
