"""Minimal stdlib client for the drm-llm local resident wire (VERSION=2).

Frame: u32 little-endian byte length followed by one JSON object.
EOF between frames is normal; truncation inside a frame is fatal.
Mirrors crates/drm-llm/src/local_wire.rs send()/receive().
"""

import json
import struct

VERSION = 2
MAX_FRAME = 1024 * 1024
MAX_HISTORY = 24
MAX_PROMPT_BYTES = 128 * 1024
MAX_DELTA_BYTES = 64 * 1024


class WireError(Exception):
    pass


def send_frame(out, value):
    payload = json.dumps(value, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    if not payload or len(payload) > MAX_FRAME:
        raise WireError("frame length out of bounds")
    out.write(struct.pack("<I", len(payload)))
    out.write(payload)
    out.flush()


def receive_frame(stream):
    header = stream.read(4)
    if not header:
        return None
    if len(header) != 4:
        raise WireError("truncated frame header")
    (n,) = struct.unpack("<I", header)
    if n == 0 or n > MAX_FRAME:
        raise WireError("frame length out of bounds")
    payload = stream.read(n)
    if len(payload) != n:
        raise WireError("truncated frame payload")
    try:
        return json.loads(payload.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise WireError(f"frame decode failed: {exc}") from exc


def generate_request(generation_id, prompt, history, response_mode):
    request = {
        "type": "generate",
        "id": generation_id,
        "prompt": prompt,
        "history": [{"user": t[0], "assistant": t[1]} for t in history],
        "response_mode": response_mode,
    }
    if generation_id == 0 or not prompt.strip():
        raise WireError("invalid request identity or prompt")
    if len(history) > MAX_HISTORY:
        raise WireError("history exceeds MAX_HISTORY")
    total = len(prompt.encode("utf-8")) + sum(
        len(u.encode("utf-8")) + len(a.encode("utf-8")) for u, a in history
    )
    if total > MAX_PROMPT_BYTES:
        raise WireError("prompt+history exceeds MAX_PROMPT_BYTES")
    if any(not u or not a for u, a in history):
        raise WireError("history turns must be non-empty")
    return request


def parse_metrics(report):
    """Parse the worker's key=value metrics report into a dict.

    Values stay strings exactly as emitted; callers convert explicitly so a
    measured field is never silently replaced by a derived one.
    """
    metrics = {}
    for line in report.splitlines():
        if "=" in line:
            key, _, value = line.partition("=")
            metrics[key.strip()] = value.strip()
    return metrics


def parse_placement_log(text):
    """Extract the last native load attempt's offloaded layer count and the
    allocated model buffers (MiB), mirroring resident_worker.rs parsing."""
    layers = layers_total = None
    gpu_mib = host_mib = 0.0
    attempt = text.rsplit("drm_resident_load_attempt=", 1)[-1]
    for line in reversed(attempt.splitlines()):
        if "offloaded " in line and " layers to GPU" in line:
            tail = line.split("offloaded ", 1)[1].split(" layers to GPU", 1)[0]
            ratio, _, suffix = tail.partition(" layers to GPU")
            if not suffix.strip() and "/" in ratio:
                n, _, total = ratio.partition("/")
                try:
                    n, total = int(n), int(total)
                except ValueError:
                    break
                if total > 0 and 0 <= n <= total:
                    layers, layers_total = n, total
                break
    for line in attempt.splitlines():
        if "load_tensors:" not in line or "model buffer size" not in line:
            continue
        details = line.split("load_tensors:", 1)[1]
        name, _, size = details.partition("model buffer size")
        size = size.strip()
        if not size.startswith("=") or not size.endswith("MiB"):
            continue
        try:
            mib = float(size[1:].strip()[:-3].strip())
        except ValueError:
            continue
        if not (0.0 <= mib <= 1_048_576.0):
            continue
        name = name.strip()
        if name.startswith("Vulkan") and name[6:].isdigit() and name[6:]:
            gpu_mib += mib
        elif name.startswith("CPU") or name == "Vulkan_Host":
            host_mib += mib
    return {
        "gpu_layers_reported": layers,
        "gpu_layers_reported_total": layers_total,
        "gpu_model_buffer_mib": round(gpu_mib, 2) if gpu_mib else None,
        "host_model_buffer_mib": round(host_mib, 2) if host_mib else None,
    }
