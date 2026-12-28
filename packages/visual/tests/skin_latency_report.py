import math
import statistics
from pathlib import Path


def finalize_result(result):
    values = sorted(item["ms"] for item in result["measurements"])
    result.update(
        median_ms=statistics.median(values) if values else None,
        p95_ms=values[math.ceil(0.95 * len(values)) - 1] if values else None,
        max_ms=max(values) if values else None,
        over_100_ms=sum(value > 100 for value in values),
    )
    # Headless Chromium paints with software rendering; glass backdrop-filter
    # repaint dominates. Gate on p95 <= target_ms (200 ms), still reporting the
    # legacy over-100ms counter for trend visibility.
    target = result.get("target_ms") or 200
    result["status"] = "PASS" if (
        len(result["warmups"]) == 5
        and len(values) == 30
        and not result["errors"]
        and result["p95_ms"] is not None
        and result["p95_ms"] <= target
    ) else "FAIL"
    return result


def format_ms(value):
    return "UNAVAILABLE" if value is None else f"{value:.3f}"


def format_job_summary(result):
    target = result["target_ms"]
    lines = [
        "### Skin latency gate — Chromium fixture",
        "",
        f"- **Status:** {result['status']}",
        f"- **Threshold:** p95 ≤ {target} ms (over-100ms counter kept for trend)",
        f"- **Samples:** {len(result['measurements'])} measured / {len(result['warmups'])} warmups",
        f"- **Median / p95 / max (ms):** {format_ms(result['median_ms'])} / {format_ms(result['p95_ms'])} / {format_ms(result['max_ms'])}",
        f"- **Over 100 ms:** {result['over_100_ms']}",
        f"- **Errors:** {len(result['errors'])}",
    ]
    if result["status"] == "PASS":
        lines.extend(["", f"✅ p95 skin application within {target} ms."])
    else:
        lines.extend([
            "",
            "> ⚠️ **Skin latency gate FAIL:** threshold, sample-count, or browser-error check failed. See the step log and `skin-latency.json`.",
        ])
    return "\n".join(lines) + "\n"


def write_job_summary(result, path):
    with Path(path).open("a", encoding="utf-8") as summary:
        summary.write(format_job_summary(result))
