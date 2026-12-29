"""Runs the long runs: the tests that meet more the longer they run, with new seeds every night.

    python3 .github/night/long.py plan <folder>    build them, and put their programs in the folder
    python3 .github/night/long.py run <folder>     run the one the variable JOB describes

A long run is a test whose name starts with `long_run_` and that is marked `#[ignore = "a long run"]`.
It reads its first seed from LONG_SEED and its number of rounds from LONG_ROUNDS, and names the seed
in what it prints when it fails. `plan` finds every one, so a new one needs no entry anywhere.

A test that goes on after a fault prints each on a line of its own that starts with `FAULT `, and
fails at its end. Of any other test the panic is the fault. known.json holds the faults that have a
ticket: `run` fails only for one that is not in it, so a red run always means something new.
"""

import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PREFIX = "long_run_"
# Tests with more rounds a night than their own default: how many jobs share them, each with seeds
# of its own, and the rounds of each job.
MORE = {
    "long_run_branches_made_at_random": (10, 100),
    "long_run_once_everyone_followed": (1, 100),
}
# The seeds of one job, and of one run: more than any test uses in a night.
JOB, RUN = 1_000_000, 100_000_000


def plan(folder):
    """Builds the workspace's tests and copies the programs that hold a long run to `folder`."""
    folder.mkdir(parents=True, exist_ok=True)
    root = Path.cwd()
    build = ["cargo", "test", "--locked", "--workspace", "--no-run", "--message-format=json"]
    out = subprocess.run(build, stdout=subprocess.PIPE, text=True, check=True).stdout
    jobs = []
    for line in out.splitlines():
        message = json.loads(line) if line.startswith("{") else {}
        if message.get("reason") != "compiler-artifact" or not message.get("executable") or not message["profile"]["test"]:
            continue
        program, package = Path(message["executable"]), Path(message["manifest_path"]).parent
        listed = subprocess.run([program, "--ignored", "--list", "--format", "terse"], cwd=package, stdout=subprocess.PIPE, text=True, check=True).stdout
        tests = [t.removesuffix(": test") for t in listed.splitlines() if t.endswith(": test")]
        long = [t for t in tests if t.split("::")[-1].startswith(PREFIX)]
        if long:
            shutil.copy(program, folder / program.name)
            subprocess.run(["strip", "--strip-debug", folder / program.name], check=True)
        for test in long:
            name = test.split("::")[-1]
            parts, rounds = MORE.get(name, (1, None))
            for part in range(parts):
                shown = name.removeprefix(PREFIX).replace("_", " ") + (f", part {part + 1}" if parts > 1 else "")
                jobs.append({"shown": shown, "test": test, "program": program.name, "package": str(package.relative_to(root)), "rounds": rounds})
    if missing := set(MORE) - {j["test"].split("::")[-1] for j in jobs}:
        sys.exit(f"not found, so nothing would run them: {', '.join(sorted(missing))}")
    for n, job in enumerate(jobs):
        job["part"] = n
    print(json.dumps(jobs, indent=1))
    if output := os.environ.get("GITHUB_OUTPUT"):
        with open(output, "a", encoding="utf-8") as f:
            f.write(f"jobs={json.dumps(jobs)}\n")


def faults(out):
    """The faults a failed test's output holds, each as one line."""
    found = [line.removeprefix("FAULT ") for line in out.splitlines() if line.startswith("FAULT ")]
    # What a panic says stands under the line that says where it happened.
    panics = re.findall(r"^thread '.*?' (?:\(\d+\) )?panicked at .*:\n(.+(?:\n(?!note: |\n|thread ').+)*)", out, re.MULTILINE)
    # The panic at the end of a test that has named its faults only counts them.
    found += [" ".join(p.split()) for p in panics if not (found and p.startswith("FAULTS "))]
    return found or ["failed without saying why; see the log"]


def ticket(known, test, fault):
    """The ticket of a known fault, or None."""
    return next((k["ticket"] for k in known if k["test"] == test and re.search(k["fault"], fault)), None)


def run(folder):
    """Runs one job's test and fails for a fault that has no ticket."""
    job = json.loads(os.environ["JOB"])
    test, name = job["test"], job["test"].split("::")[-1]
    seed = int(os.environ["GITHUB_RUN_NUMBER"]) * RUN + job["part"] * JOB
    # Where .cargo/config.toml says the fonts are, beside the checkout: only Cargo reads that file, and the
    # program is started without it.
    fonts = {"CRAFT_FONTS_DIR": str(Path.cwd().parent / "craft-fonts")}
    env = fonts | os.environ | {"LONG_SEED": str(seed)} | ({"LONG_ROUNDS": str(job["rounds"])} if job["rounds"] else {})
    print(f"LONG_SEED={seed} LONG_ROUNDS={job['rounds'] or 'its own'} {test}", flush=True)
    program = folder.resolve() / job["program"]
    program.chmod(0o755)
    lines = []
    with subprocess.Popen(
        [program, "--ignored", "--exact", test, "--nocapture"], cwd=job["package"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace"
    ) as running:
        for line in running.stdout:
            print(line, end="", flush=True)
            lines.append(line)
    out = "".join(lines)
    known = [k for k in json.loads((HERE / "known.json").read_text(encoding="utf-8")) if k["test"] == name]
    said, new = [], 0
    if running.returncode == 0:
        # A name that is gone runs nothing and passes.
        if not re.search(r"^test result: ok\. 1 passed", out, re.MULTILINE):
            sys.exit(f"{test} did not run")
        said = [f"{k['ticket']} was not met: once it is repaired, its entry in .github/night/known.json can go" for k in known]
        for line in said:
            print(f"::notice::{line}")
    else:
        for fault in faults(out):
            key = ticket(known, name, fault)
            new += not key
            said.append(f"{key or '**new**'}: {fault[:400]}")
            print(f"::{'notice' if key else 'error'} title={key or 'New fault'}::{name}, LONG_SEED={seed}: {fault[:400]}")
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8") as f:
            result = "passed" if running.returncode == 0 else f"{new} new, {len(said) - new} known"
            f.write(f"**{job['shown']}**, `LONG_SEED={seed}`: {result}\n\n" + "".join(f"- {s}\n" for s in said))
    if new:
        sys.exit(f"{new} new fault(s) in {test}")


if __name__ == "__main__":
    {"plan": plan, "run": run}[sys.argv[1]](Path(sys.argv[2]))
