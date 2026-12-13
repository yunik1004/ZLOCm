import json
import os
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

RUNNER = Path(__file__).resolve().parents[1] / "run.py"


class RunnerTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.cargo = self.root / "cargo"

    def run_runner(self, directory, *args):
        command = [sys.executable, "-B", RUNNER, "--out", directory, *args]
        return subprocess.run(command, env={**os.environ, "CARGO": str(self.cargo)}, capture_output=True, text=True)

    def make_cargo(self):
        self.cargo.write_text('#!/bin/sh\nprintf "%s\\n" "$*"\n')
        self.cargo.chmod(0o700)

    def test_launch_failures_are_logged_and_replayed(self):
        first = self.root / "first"
        report = first / "report.json"
        failed = self.run_runner(first, "run", "cpu")
        self.assertEqual(failed.returncode, 1, failed.stderr)
        original = report.read_text()
        failures = json.loads(original)
        self.assertEqual([row["status"] for row in failures], [127, 127, 127])
        for row in failures:
            self.assertIn(f"Cannot start {self.cargo}", (first / row["log"]).read_text())

        self.make_cargo()
        retry = self.root / "retry"
        result = self.run_runner(retry, "retry", report)
        self.assertEqual(result.returncode, 0, result.stderr)
        successes = json.loads((retry / "report.json").read_text())
        self.assertEqual([row["job"] for row in successes], [row["job"] for row in failures])
        self.assertEqual([row["status"] for row in successes], [0, 0, 0])
        self.assertEqual(report.read_text(), original)

    def test_one_run_owns_the_output_directory(self):
        self.make_cargo()
        output = self.root / "shared"
        with ThreadPoolExecutor(max_workers=2) as pool:
            runs = [pool.submit(self.run_runner, output, "run", "cpu") for _ in range(2)]
            results = sorted((run.result() for run in runs), key=lambda result: result.returncode)
        self.assertEqual([result.returncode for result in results], [0, 2])
        self.assertIn("already exists", results[1].stderr)
        report = json.loads((output / "report.json").read_text())
        self.assertEqual([row["status"] for row in report], [0, 0, 0])
        for row in report:
            self.assertIn("--nocapture", (output / row["log"]).read_text())
