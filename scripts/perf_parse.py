#!/usr/bin/env python3
"""Parse medium perf matrix raw logs and emit CSV/Markdown summaries."""

from __future__ import annotations

import argparse
import csv
import datetime as dt
import re
from collections import defaultdict
from pathlib import Path
from typing import Dict, List, Tuple


LOG_FILE_RE = re.compile(r"^(?P<test>.+)__(?P<mode>default|fallback)__run(?P<run>[0-9]+)\.log$")
REAL_RE = re.compile(r"^real\s+([0-9]+(?:\.[0-9]+)?)$", re.MULTILINE)


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--raw-dir", required=True, help="Directory containing raw *.log files")
    parser.add_argument("--summary-csv", required=True, help="Path to output summary.csv")
    parser.add_argument("--summary-md", required=True, help="Path to output summary.md")
    parser.add_argument("--runs", type=int, default=1, help="Expected run count per mode/test")
    parser.add_argument(
        "--test",
        action="append",
        default=[],
        help="Expected test names in output order (repeatable)",
    )
    return parser.parse_args()


def parse_real_seconds(log_path: Path) -> float:
    text = log_path.read_text(encoding="utf-8", errors="replace")
    matches = REAL_RE.findall(text)
    if not matches:
        raise ValueError(f"Missing '/usr/bin/time -p' real line in {log_path}")
    return float(matches[-1])


def parse_logs(raw_dir: Path) -> Dict[str, Dict[str, Dict[int, float]]]:
    values: Dict[str, Dict[str, Dict[int, float]]] = defaultdict(lambda: defaultdict(dict))
    for log_path in sorted(raw_dir.glob("*.log")):
        match = LOG_FILE_RE.match(log_path.name)
        if not match:
            continue
        test_name = match.group("test")
        mode = match.group("mode")
        run_idx = int(match.group("run"))
        values[test_name][mode][run_idx] = parse_real_seconds(log_path)
    return values


def check_expected_runs(values: Dict[str, Dict[str, Dict[int, float]]], tests: List[str], runs: int) -> None:
    for test_name in tests:
        if test_name not in values:
            raise ValueError(f"No parsed logs for expected test '{test_name}'")
        for mode in ("default", "fallback"):
            seen = values[test_name].get(mode, {})
            expected = set(range(1, runs + 1))
            if set(seen.keys()) != expected:
                raise ValueError(
                    f"Missing runs for test='{test_name}' mode='{mode}'. "
                    f"Expected {sorted(expected)}, got {sorted(seen.keys())}"
                )


def average_seconds(run_values: Dict[int, float]) -> float:
    return sum(run_values.values()) / len(run_values)


def classify(delta_percent: float) -> str:
    if abs(delta_percent) < 0.01:
        return "parity"
    if delta_percent < 0:
        return "faster_default"
    return "slower_default"


def build_rows(
    values: Dict[str, Dict[str, Dict[int, float]]], tests: List[str]
) -> List[Tuple[str, float, float, float, str]]:
    rows: List[Tuple[str, float, float, float, str]] = []
    for test_name in tests:
        default_seconds = average_seconds(values[test_name]["default"])
        fallback_seconds = average_seconds(values[test_name]["fallback"])
        if fallback_seconds == 0:
            raise ValueError(f"Fallback average is zero for '{test_name}', cannot compute delta")
        delta_percent = ((default_seconds - fallback_seconds) / fallback_seconds) * 100.0
        status = classify(delta_percent)
        rows.append((test_name, default_seconds, fallback_seconds, delta_percent, status))
    return rows


def write_csv(csv_path: Path, rows: List[Tuple[str, float, float, float, str]]) -> None:
    csv_path.parent.mkdir(parents=True, exist_ok=True)
    with csv_path.open("w", newline="", encoding="utf-8") as fh:
        writer = csv.writer(fh)
        writer.writerow(
            [
                "test_name",
                "default_seconds",
                "fallback_seconds",
                "delta_percent",
                "status",
            ]
        )
        for test_name, default_seconds, fallback_seconds, delta_percent, status in rows:
            writer.writerow(
                [
                    test_name,
                    f"{default_seconds:.4f}",
                    f"{fallback_seconds:.4f}",
                    f"{delta_percent:.4f}",
                    status,
                ]
            )


def gate_verdict(rows: List[Tuple[str, float, float, float, str]]) -> Tuple[bool, bool, bool]:
    no_slowdown_violation = all(delta_percent <= 10.0 for _, _, _, delta_percent, _ in rows)
    has_required_speedup = any(delta_percent <= -5.0 for _, _, _, delta_percent, _ in rows)
    passed = no_slowdown_violation and has_required_speedup
    return passed, no_slowdown_violation, has_required_speedup


def write_markdown(md_path: Path, rows: List[Tuple[str, float, float, float, str]], runs: int) -> None:
    passed, no_slowdown_violation, has_required_speedup = gate_verdict(rows)
    gate_status = "PASS" if passed else "FAIL"
    generated_at = dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%d %H:%M:%S UTC")

    lines = [
        "# Medium Perf Matrix Summary",
        "",
        f"- Generated: `{generated_at}`",
        f"- Runs per mode/test: `{runs}`",
        "",
        "| test_name | default_seconds | fallback_seconds | delta_percent | status |",
        "| --- | ---: | ---: | ---: | --- |",
    ]

    for test_name, default_seconds, fallback_seconds, delta_percent, status in rows:
        lines.append(
            f"| `{test_name}` | {default_seconds:.2f} | {fallback_seconds:.2f} | {delta_percent:+.2f}% | `{status}` |"
        )

    lines.extend(
        [
            "",
            "## Gate Verdict",
            "",
            f"- Overall: **{gate_status}**",
            f"- Check 1 (no test slower than +10%): {'PASS' if no_slowdown_violation else 'FAIL'}",
            f"- Check 2 (at least one test >=5% faster in default): {'PASS' if has_required_speedup else 'FAIL'}",
        ]
    )

    md_path.parent.mkdir(parents=True, exist_ok=True)
    md_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> int:
    args = parse_args()
    raw_dir = Path(args.raw_dir)
    if not raw_dir.is_dir():
        raise SystemExit(f"Raw directory does not exist: {raw_dir}")
    if args.runs < 1:
        raise SystemExit(f"--runs must be >= 1 (got {args.runs})")

    values = parse_logs(raw_dir)
    tests = args.test if args.test else sorted(values.keys())
    if not tests:
        raise SystemExit(f"No log files found under {raw_dir}")
    check_expected_runs(values, tests, args.runs)

    rows = build_rows(values, tests)
    write_csv(Path(args.summary_csv), rows)
    write_markdown(Path(args.summary_md), rows, args.runs)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
