#!/usr/bin/env python3
"""Run the CPU, GPU or application checks and keep a report that can replay failures."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parent.parent
CPU = ("cpu-libs", "cpu-cli", "installer")
GPU = ("exports", "gpu-libs", "sanitizer")
APP = ("apps",)
GROUPS = {"cpu": CPU, "gpu": GPU, "app": APP}
COMMANDS = {
    "cpu-libs": "test --no-fail-fast -p zlocm-isa -p zlocm-loader -p zlocm-ptx -p zlocm-entry",
    "cpu-cli": "test -p zlocm-cli --lib --bin zlocm-diagnose",
    "installer": "test -p zlocm-cli --test install",
    "exports": "test -p zlocm-cli --test exports",
    "gpu-libs": "test --workspace --exclude zlocm-cli --tests --no-fail-fast",
    "sanitizer": "test -p zlocm-cli --test sanitizer",
    "apps": "test -p zlocm-cli --test image",
}


def jobs(group, cases, image=None, label=None):
    """Make an independently replayable job for each selected test."""
    if cases and group != "app":
        raise ValueError("--case is for application tests")
    if group == "app":
        image = image or os.environ.get("ZLOCM_IMAGE")
        if not image:
            raise ValueError("set ZLOCM_IMAGE to run application tests")
        return [dict(job="apps", case=case, image=image, label=label) for case in cases or [None]]
    return [dict(job=job) for job in GROUPS[group]]


def run(job, log):
    """Rebuild the command from the job name; the report never supplies executable paths."""
    command = [os.environ.get("CARGO", "cargo"), *COMMANDS[job["job"]].split()]
    if job.get("case"):
        case = job["case"]
        if not case.isidentifier():
            raise ValueError(f"invalid Rust test name: {case!r}")
        command += [case, "--", "--exact", "--nocapture"]
    else:
        command += ["--", "--nocapture"]
    env = os.environ.copy()
    if job["job"] == "apps":
        env["ZLOCM_IMAGE"] = job["image"]
    with log.open("w") as output:
        result = subprocess.run(command, cwd=ROOT, env=env, stdout=output, stderr=subprocess.STDOUT, check=False)
    if job.get("case") and result.returncode == 0:
        with log.open(errors="replace") as output:
            if any(line.strip() == "running 0 tests" for line in output):
                return 1
    return result.returncode


def save(report, rows):
    tmp = report.with_suffix(".tmp")
    tmp.write_text(json.dumps(rows, indent=2) + "\n")
    tmp.replace(report)


def execute(selected, directory):
    directory.mkdir(parents=True, exist_ok=True)
    report = directory / "report.json"
    if report.exists():
        raise ValueError(f"{report} already exists, choose a new output directory")
    rows = []
    for index, job in enumerate(selected):
        log = directory / f"{index + 1:02d}-{job['job']}.log"
        rows.append(dict(job, log=log.name, status=None))
    save(report, rows)
    for row in rows:
        label = " ".join(filter(None, [row.get("label"), row["job"], row.get("case")]))
        log = directory / row["log"]
        print(f"{label} -> {log}", flush=True)
        start = time.monotonic()
        row["status"] = run(row, log)
        row["seconds"] = round(time.monotonic() - start, 3)
        save(report, rows)
        print(f"{label}: exit {row['status']} in {row['seconds']:.1f}s", flush=True)
    print(f"Report: {report}")
    return int(any(row["status"] != 0 for row in rows))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, help="output directory (default: a new directory under target/checks)")
    sub = parser.add_subparsers(dest="command", required=True)
    start = sub.add_parser("run")
    start.add_argument("group", choices=GROUPS)
    start.add_argument("--case", action="append", default=[], help="exact application test name, repeatable")
    retry = sub.add_parser("retry")
    retry.add_argument("report", type=Path)
    compare = sub.add_parser("compare", help="run the same application tests on two reference environments")
    compare.add_argument("reference")
    compare.add_argument("candidate")
    compare.add_argument("--case", action="append", default=[])
    args = parser.parse_args()
    try:
        if args.command == "run":
            selected = jobs(args.group, args.case)
        elif args.command == "compare":
            cases = args.case or ["consumers", "torch_smoke", "torch_ops"]
            selected = jobs("app", cases, args.reference, "reference") + jobs("app", cases, args.candidate, "candidate")
        else:
            selected = [row for row in json.loads(args.report.read_text()) if row["status"] != 0]
        if not selected:
            print("No failed or incomplete tests to replay")
            return 0
        directory = args.out
        if directory is None:
            parent = ROOT / "target/checks"
            parent.mkdir(parents=True, exist_ok=True)
            directory = Path(tempfile.mkdtemp(prefix="run-", dir=parent))
        return execute(selected, directory)
    except (OSError, ValueError, KeyError) as error:
        parser.exit(2, f"{parser.prog}: {error}\n")


if __name__ == "__main__":
    raise SystemExit(main())
