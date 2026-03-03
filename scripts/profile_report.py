#!/usr/bin/env python3
from __future__ import annotations

import argparse
from collections import defaultdict
from datetime import datetime, timezone
from pathlib import Path
import re
import sys

PROFILE_RE = re.compile(r"PROFILE\|component=([^|]+)\|ms=([0-9]+(?:\.[0-9]+)?)")


def parse_log(path: Path) -> tuple[dict[str, float], dict[str, int]]:
    totals: dict[str, float] = defaultdict(float)
    counts: dict[str, int] = defaultdict(int)
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        match = PROFILE_RE.search(line)
        if not match:
            continue
        component, ms = match.groups()
        value = float(ms)
        totals[component] += value
        counts[component] += 1
    return totals, counts


def parse_mode_spec(spec: str) -> tuple[str, Path]:
    if "=" not in spec:
        raise ValueError(
            f"invalid mode/log mapping '{spec}'. Expected format: <mode>=<log_path>"
        )
    mode, raw_path = spec.split("=", 1)
    mode = mode.strip()
    path = Path(raw_path).expanduser()
    if not mode:
        raise ValueError(f"missing mode in mapping '{spec}'")
    if not path.is_file():
        raise ValueError(f"log file does not exist: {path}")
    return mode, path


def render_mode_table(
    mode: str,
    totals: dict[str, float],
    counts: dict[str, int],
) -> list[str]:
    rows = sorted(totals.items(), key=lambda kv: kv[1], reverse=True)
    total_ms = sum(totals.values())
    lines: list[str] = [f"### {mode}", "", "| Rank | Component | Total ms | Share | Samples | Avg ms |", "| --- | --- | ---: | ---: | ---: | ---: |"]
    for idx, (component, ms) in enumerate(rows, start=1):
        sample_count = counts.get(component, 0)
        share = (ms / total_ms * 100.0) if total_ms else 0.0
        avg = (ms / sample_count) if sample_count else 0.0
        lines.append(
            f"| {idx} | `{component}` | {ms:.3f} | {share:.2f}% | {sample_count} | {avg:.3f} |"
        )
    if not rows:
        lines.append("| - | _no profile lines found_ | 0.000 | 0.00% | 0 | 0.000 |")
    lines.append("")
    return lines


def render_comparison(
    lhs_mode: str,
    rhs_mode: str,
    lhs_totals: dict[str, float],
    rhs_totals: dict[str, float],
) -> list[str]:
    components = sorted(set(lhs_totals) | set(rhs_totals))
    rows = []
    for component in components:
        lhs = lhs_totals.get(component, 0.0)
        rhs = rhs_totals.get(component, 0.0)
        delta = lhs - rhs
        pct = (delta / rhs * 100.0) if rhs != 0 else float("inf") if delta else 0.0
        rows.append((component, lhs, rhs, delta, pct))
    rows.sort(key=lambda row: abs(row[3]), reverse=True)

    lines = [
        f"## {lhs_mode} vs {rhs_mode}",
        "",
        "| Component | "
        + f"{lhs_mode} ms | {rhs_mode} ms | Delta ms ({lhs_mode}-{rhs_mode}) | Delta % vs {rhs_mode} |",
        "| --- | ---: | ---: | ---: | ---: |",
    ]
    for component, lhs, rhs, delta, pct in rows:
        pct_str = "inf" if pct == float("inf") else f"{pct:.2f}%"
        lines.append(f"| `{component}` | {lhs:.3f} | {rhs:.3f} | {delta:.3f} | {pct_str} |")
    if not rows:
        lines.append("| _no components_ | 0.000 | 0.000 | 0.000 | 0.00% |")
    lines.append("")
    return lines


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Aggregate vm-profile logs into a markdown hotspot report."
    )
    parser.add_argument(
        "--out-dir",
        required=True,
        help="Output directory where profile_breakdown.md will be written.",
    )
    parser.add_argument(
        "mode_logs",
        nargs="+",
        help="Mode/log mappings in the format <mode>=<log_path>.",
    )
    args = parser.parse_args()

    out_dir = Path(args.out_dir).expanduser()
    out_dir.mkdir(parents=True, exist_ok=True)

    mode_totals: dict[str, dict[str, float]] = defaultdict(lambda: defaultdict(float))
    mode_counts: dict[str, dict[str, int]] = defaultdict(lambda: defaultdict(int))
    mode_files: dict[str, list[Path]] = defaultdict(list)

    try:
        for spec in args.mode_logs:
            mode, path = parse_mode_spec(spec)
            totals, counts = parse_log(path)
            mode_files[mode].append(path)
            for component, ms in totals.items():
                mode_totals[mode][component] += ms
            for component, count in counts.items():
                mode_counts[mode][component] += count
    except ValueError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2

    lines: list[str] = []
    lines.append("# Profiling Breakdown")
    lines.append("")
    lines.append(
        f"- Generated (UTC): {datetime.now(timezone.utc).strftime('%Y-%m-%d %H:%M:%S')}"
    )
    lines.append("")
    lines.append("## Inputs")
    lines.append("")
    for mode in sorted(mode_files):
        for path in mode_files[mode]:
            lines.append(f"- `{mode}`: `{path}`")
    lines.append("")

    lines.append("## Hotspots By Mode")
    lines.append("")
    for mode in sorted(mode_totals):
        lines.extend(
            render_mode_table(mode, dict(mode_totals[mode]), dict(mode_counts[mode]))
        )

    if "default" in mode_totals and "fallback" in mode_totals:
        lines.extend(
            render_comparison(
                "default",
                "fallback",
                dict(mode_totals["default"]),
                dict(mode_totals["fallback"]),
            )
        )
    elif len(mode_totals) >= 2:
        modes = sorted(mode_totals.keys())
        lhs, rhs = modes[0], modes[1]
        lines.extend(
            render_comparison(
                lhs,
                rhs,
                dict(mode_totals[lhs]),
                dict(mode_totals[rhs]),
            )
        )

    report_path = out_dir / "profile_breakdown.md"
    report_path.write_text("\n".join(lines), encoding="utf-8")
    print(report_path)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
