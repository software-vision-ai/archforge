"""Runs every test marked `#[ignore]` in this checkout and in an older one, in release, on the same
machine, and fails when this checkout does worse. The long runs are long.py's.

    python3 .github/night/speed.py <this checkout> <older checkout>

The ignored tests are measurements, which the gate leaves out because their limits hold only on a
quiet machine in release. Each runs RUNS times, the two versions in turn, so a slow minute of the
machine meets both. A version misses a limit only when it misses it every time, and its time is its
best one. This is a fault of this version:

- it misses a limit that the older one keeps;
- its best time is over SLOWER times the older one's, and over LEAST seconds more.

The limits were set on a developer's machine, and GitHub's are slower. So a limit that both miss, or
that a test new since the older version misses, says nothing about Archforge by itself: it is listed
as a warning and fails nothing. A new test's limit is kept by whoever adds it, on their machine.
"""

import json
import os
import subprocess
import sys
import time
from pathlib import Path

RUNS = 3
SLOWER = 1.5
LEAST = 0.5
# Seconds one run may take.
LONGEST = 900
# The ignored tests this machine cannot run, by name, with the reason. Every other one runs, so a
# new measurement needs no entry anywhere. The helpers other tests start as a process of their own
# do nothing when run alone.
LEFT_OUT = {
    "a_real_round_trip": "needs a real key and a running Archforge",
    "tests::the_system_store_round_trips_a_secret": "needs the system's credential store",
}


def programs(checkout):
    """The checkout's test programs in release: {(package folder, target): (program, folder)}."""
    build = ["cargo", "test", "--release", "--locked", "--workspace", "--no-run", "--message-format=json"]
    out = subprocess.run(build, cwd=checkout, stdout=subprocess.PIPE, text=True, check=True).stdout
    found = {}
    for line in out.splitlines():
        message = json.loads(line) if line.startswith("{") else {}
        if message.get("reason") == "compiler-artifact" and message.get("executable") and message["profile"]["test"]:
            folder = Path(message["manifest_path"]).parent
            target = message["target"]
            key = (str(folder.relative_to(checkout)), target["kind"][0], target["name"])
            found[key] = (message["executable"], folder)
    return found


def ignored(program, folder):
    """The names of the program's ignored tests."""
    out = subprocess.run([program, "--ignored", "--list", "--format", "terse"], cwd=folder, stdout=subprocess.PIPE, text=True, check=True).stdout
    return [line.removesuffix(": test") for line in out.splitlines() if line.endswith(": test") and not line.split("::")[-1].startswith("long_run_")]


def run(program, folder, test):
    """One run of one test: whether it passed, its seconds and what it printed."""
    started = time.monotonic()
    try:
        done = subprocess.run(
            [program, "--ignored", "--exact", test, "--nocapture"], cwd=folder, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=LONGEST
        )
        passed, out = done.returncode == 0, done.stdout.decode(errors="replace")
    except subprocess.TimeoutExpired as e:
        passed, out = False, (e.stdout or b"").decode(errors="replace") + f"\nstopped after {LONGEST} seconds"
    return passed, time.monotonic() - started, out


def verdict(this, older):
    """What the runs say, each side a list of (passed, seconds): 'ok', 'warning' or 'fault', and why."""
    kept = any(passed for passed, _ in this)
    if not older:
        return ("ok", "new since the older version") if kept else ("warning", "misses its limit on this machine, and the older version has no such test")
    if kept != any(passed for passed, _ in older):
        return ("ok", "keeps a limit the older version misses") if kept else ("fault", "misses a limit the older version keeps")
    now, then = (min(seconds for passed, seconds in side if passed == kept) for side in (this, older))
    if now > SLOWER * then and now - then > LEAST:
        return "fault", f"takes {now / then:.1f} times as long as the older version"
    return ("ok", "") if kept else ("warning", "both versions miss the limit on this machine")


def main():
    this, older = (Path(p).resolve() for p in sys.argv[1:3])
    mine, theirs = programs(this), programs(older)
    rows, faults, ran = [], 0, 0
    for key, (program, folder) in sorted(mine.items()):
        there = theirs.get(key)
        known = set(ignored(*there)) if there else set()
        for test in ignored(program, folder):
            name = f"{key[0]} {key[2]} {test}"
            if test in LEFT_OUT:
                rows.append(("not run", name, "", "", LEFT_OUT[test]))
                continue
            ran += 1
            sides = {"this": (program, folder), "older": there if test in known else None}
            runs = {"this": [], "older": []}
            for n in range(RUNS):
                for side, where in sides.items():
                    if where:
                        passed, seconds, out = run(*where, test)
                        runs[side].append((passed, seconds))
                        print(f"::group::{name}, {side} version, run {n + 1}: {'passed' if passed else 'FAILED'} in {seconds:.2f} s\n{out}\n::endgroup::", flush=True)
            result, why = verdict(runs["this"], runs["older"])
            faults += result == "fault"
            if result != "ok":
                print(f"::{'error' if result == 'fault' else 'warning'}::{name}: {why}", flush=True)
            rows.append((result, name, *(f"{min(s for _, s in runs[side]):.2f}" if runs[side] else "" for side in sides), why))
    tag = os.environ.get("OLDER", "older")
    table = [f"| Result | Test | main, s | {tag}, s | |", "| --- | --- | ---: | ---: | --- |", *(f"| {' | '.join(row)} |" for row in rows)]
    print("\n".join(table))
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8") as f:
            f.write("\n".join(table) + "\n")
    if not ran:
        sys.exit("no ignored test was found, so nothing was measured")
    if faults:
        sys.exit(f"{faults} of {ran} measurements are worse than in {tag}")


if __name__ == "__main__":
    main()
