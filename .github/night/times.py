"""Writes how long each job of this Night run took, beside the runs on main before it.

    python3 .github/night/times.py

It needs `gh` with a token that reads the repository's Actions, and the variables GitHub sets in a
job. A job that took far longer than usual gets a warning, and so does one that ran before and is
gone. Neither fails the run: GitHub's machines differ, and speed.py is what judges Archforge's speed.
"""

import json
import os
import statistics
import subprocess
from datetime import datetime

EARLIER = 10  # Runs to compare with.
FEWEST = 3  # Earlier times a job needs before one can be called unusual: its seeds change every night.
OWN = "The time each job took"  # The job this runs in, which has no time yet.
SLOWER, MINUTES = 1.5, 5  # Far longer: this many times the usual, and by at least this many minutes.


def api(path):
    """What GitHub answers for `path` of the repository."""
    out = subprocess.run(["gh", "api", f"repos/{os.environ['GITHUB_REPOSITORY']}/{path}"], stdout=subprocess.PIPE, text=True, check=True).stdout
    return json.loads(out)


def minutes(run):
    """The jobs of `run` that ended by themselves: {name: (minutes, how they ended)}."""
    at = datetime.fromisoformat
    jobs = api(f"actions/runs/{run}/jobs?per_page=100")["jobs"]
    ended = [j for j in jobs if j["conclusion"] in ("success", "failure") and j["name"] != OWN]
    return {j["name"]: ((at(j["completed_at"]) - at(j["started_at"])).total_seconds() / 60, j["conclusion"]) for j in ended}


def table(now, before, gate):
    """The table as Markdown lines, and the warnings. `gate` says whether this run has the gate."""
    rows, warnings = ["| Job | Minutes | Usually | |", "| --- | ---: | ---: | --- |"], []
    for name, (took, how) in sorted(now.items()):
        usual = [run[name][0] for run in before if name in run]
        middle = statistics.median(usual) if usual else None
        said = "failed" if how == "failure" else ""
        if len(usual) >= FEWEST and took > SLOWER * middle and took > middle + MINUTES:
            said = f"{said}, far longer than usual".removeprefix(", ")
            warnings.append(f"{name} took {took:.0f} minutes, usually {middle:.0f}")
        rows.append(f"| {name} | {took:.1f} | {'' if middle is None else f'{middle:.1f}'} | {said} |")
    for name in sorted(before[0].keys() - now.keys()) if before else []:
        if gate or not name.startswith("The gate"):
            rows.append(f"| {name} | | {before[0][name][0]:.1f} | did not run to its end |")
            warnings.append(f"{name} ran the last time and has no result now")
    return rows, warnings


def main():
    this = int(os.environ["GITHUB_RUN_ID"])
    runs = api(f"actions/workflows/night.yml/runs?branch=main&status=completed&per_page={EARLIER + 1}")["workflow_runs"]
    before = [m for r in runs if r["id"] != this and r["conclusion"] in ("success", "failure") if (m := minutes(r["id"]))][:EARLIER]
    rows, warnings = table(minutes(this), before, os.environ["GITHUB_EVENT_NAME"] != "pull_request")
    text = "\n".join([f"### Times, beside the median of {len(before)} earlier run(s) on main", "", *rows, ""])
    print(text)
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as f:
        f.write(text)
    for w in warnings:
        print(f"::warning::{w}")


if __name__ == "__main__":
    main()
