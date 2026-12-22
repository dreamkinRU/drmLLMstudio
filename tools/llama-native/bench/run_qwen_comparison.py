#!/usr/bin/env python3
"""Reproducible Qwen3.6 vs Qwen3.8 local-generation comparison (AGENT-01 / A04).

Drives the resident local worker (drm-stdio-local-worker, local_wire VERSION=2)
over stdio and records ONLY measured telemetry per turn:

  prompt_tokens, generated_tokens, prefill_ms, decode_ms, first_token_ms,
  finish_reason, output_token_limit  — native Metrics events
  gpu_total_bytes, gpu_free_bytes, gpu_layers_requested — native placement metrics
  gpu_layers_reported, gpu/host model buffer MiB — worker stderr placement.log
  peak worker RAM — OS sampler (Working Set on Windows, VmHWM on Linux)

Derived values (e.g. tokens/s recomputed from decode_ms) are emitted in a
separate "derived" block and are never mixed into "measured".
Prompts are stored as sha256 + byte length, never as raw text.

Physical target: Windows 10 + RX 7800 XT. In a sandbox without the worker
binary or GGUF models, run:  python3 run_qwen_comparison.py --self-test
"""

import argparse
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from qwen_wire import (  # noqa: E402
    VERSION,
    WireError,
    generate_request,
    parse_metrics,
    parse_placement_log,
    receive_frame,
    send_frame,
)


def sample_peak_ram_bytes(pid, stop, platform, result):
    """Poll the worker process peak RSS into result['ram'].
    Windows: Working Set via PowerShell; Linux: VmHWM from /proc."""
    peak = 0
    if platform == "win32":
        script = (
            "while ($true) { $p = Get-Process -Id %d -ErrorAction SilentlyContinue; "
            "if (-not $p) { break }; $p.WorkingSet64; Start-Sleep -Milliseconds 100 }" % pid
        )
        try:
            proc = subprocess.Popen(
                ["powershell", "-NoProfile", "-Command", script],
                stdout=subprocess.PIPE, text=True,
            )
            for line in proc.stdout:
                if stop.is_set():
                    proc.kill()
                    break
                line = line.strip()
                if line.isdigit():
                    peak = max(peak, int(line))
        except OSError:
            result["ram"] = {"peak_bytes": None, "source": "os-sampler-unavailable"}
            return
        result["ram"] = {"peak_bytes": peak or None, "source": "windows-working-set"}
        return
    status = Path(f"/proc/{pid}/status")
    while not stop.is_set():
        try:
            for line in status.read_text().splitlines():
                if line.startswith("VmHWM:"):
                    peak = max(peak, int(line.split()[1]) * 1024)
        except OSError:
            break
        time.sleep(0.1)
    result["ram"] = {"peak_bytes": peak or None, "source": "linux-vmhwm"}


def run_turn(proc, generation_id, prompt, response_mode):
    """One Generate turn; returns measured + derived records."""
    send_frame(proc.stdin, generate_request(generation_id, prompt, [], response_mode))
    text_bytes = 0
    seq = 0
    reports = []
    terminal = None
    while True:
        event = receive_frame(proc.stdout)
        if event is None:
            raise WireError("worker closed stream before terminal")
        kind = event.get("type")
        if kind == "delta":
            if event["id"] != generation_id:
                raise WireError("delta owner mismatch")
            seq += 1
            if event["seq"] != seq or not event["text"]:
                raise WireError("delta sequence/order violation")
            text_bytes += len(event["text"].encode("utf-8"))
        elif kind == "metrics":
            reports.append(parse_metrics(event["report"]))
        elif kind == "terminal":
            terminal = event
            break
        elif kind == "fatal":
            raise WireError(f"worker fatal: {event['error']}")
        else:
            raise WireError(f"unexpected event: {kind}")
    if terminal is None or terminal["id"] != generation_id:
        raise WireError("terminal owner mismatch")
    if terminal["through"] != seq:
        raise WireError("terminal watermark mismatch")
    prefill = next((r for r in reports if r.get("stage") == "prefill"), {})
    decoding = [r for r in reports if r.get("stage") == "decoding"]
    final = reports[-1] if reports else {}

    def metric(key):
        if key in final:
            return final[key]
        for r in reversed(decoding):
            if key in r:
                return r[key]
        return None
    measured = {
        "prompt_tokens": int(prefill["prompt_tokens"]) if "prompt_tokens" in prefill else None,
        "history_turns_used": prefill.get("history_turns_used"),
        "response_policy": final.get("response_policy") or prefill.get("response_policy"),
        "generated_tokens": int(final["generated_tokens"]) if "generated_tokens" in final else None,
        "output_token_limit": int(final["output_token_limit"]) if "output_token_limit" in final else None,
        "finish_reason": final.get("finish_reason"),
        "prefill_ms": int(metric("prefill_ms")) if metric("prefill_ms") is not None else None,
        "first_token_ms": int(metric("first_token_ms")) if metric("first_token_ms") is not None else None,
        "elapsed_ms": int(final["elapsed_ms"]) if "elapsed_ms" in final else None,
        "decode_ms": int(final["decode_ms"]) if "decode_ms" in final else None,
        "worker_tokens_per_second": float(final["tokens_per_second"]) if final.get("tokens_per_second") else None,
        "backend": final.get("backend"),
        "gpu_layers_requested": int(final["gpu_layers_requested"]) if "gpu_layers_requested" in final else None,
        "gpu_total_bytes": int(final["gpu_total_bytes"]) if "gpu_total_bytes" in final else None,
        "gpu_free_bytes_after_load": int(final["gpu_free_bytes"]) if "gpu_free_bytes" in final else None,
        "output_bytes": text_bytes,
        "terminal_error": terminal.get("error"),
    }
    derived = {}
    if measured["decode_ms"] is not None and measured["generated_tokens"]:
        derived["decode_tokens_per_second"] = round(
            measured["generated_tokens"] / (measured["decode_ms"] / 1000.0), 2
        )
    if measured["prefill_ms"] is not None and measured["prompt_tokens"]:
        derived["prefill_tokens_per_second"] = round(
            measured["prompt_tokens"] / (measured["prefill_ms"] / 1000.0), 2
        )
    return measured, derived


def spawn_worker(worker, model, settings, staging):
    rw = staging / "rw"
    rw.mkdir(parents=True, exist_ok=True)
    env = {
        "DRM_LOCAL_RESIDENT": "1",
        "DRM_LOCAL_MODEL_PATH": str(model),
        "DRM_LOCAL_BACKEND": settings["backend"],
        "DRM_LOCAL_CONTEXT": str(settings["context"]),
        "DRM_LOCAL_OUTPUT_TOKENS": str(settings["output_tokens"]),
        "DRM_LOCAL_THREADS": str(settings["threads"]),
        "DRM_LOCAL_GPU_LAYERS": str(settings["gpu_layers"]),
        "PATH": os.environ.get("PATH", ""),
    }
    log = open(staging / "placement.log", "wb")
    proc = subprocess.Popen(
        [str(worker)], cwd=rw, env=env,
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log,
    )
    return proc, log


def wait_ready(proc):
    while True:
        event = receive_frame(proc.stdout)
        if event is None:
            raise WireError("worker exited during startup")
        if event.get("type") == "ready":
            if event.get("version") != VERSION:
                raise WireError("wire VERSION mismatch")
            return parse_metrics(event["report"])
        if event.get("type") == "fatal":
            raise WireError(f"worker fatal during startup: {event['error']}")


def run_model(worker, model, prompts, settings, runs, warm, response_mode, out):
    """Cold mode: `runs` fresh worker processes, one turn each.
    Warm mode: one worker process, `runs` sequential turns (model stays loaded)."""
    model_id = model.stem
    plan = [1] * runs if not warm else [runs]
    run_id = 0
    while plan:
        run_id += 1
        turns_in_process = plan[0]
        with tempfile.TemporaryDirectory(prefix="drm-bench-") as staging:
            proc, log = spawn_worker(worker, model, settings, Path(staging))
            stop = threading.Event()
            ram = {}
            ram_thread = threading.Thread(
                target=sample_peak_ram_bytes,
                args=(proc.pid, stop, sys.platform, ram), daemon=True,
            )
            ram_thread.start()
            try:
                ready = wait_ready(proc)
                out.write(json.dumps({
                    "record": "load", "model": model_id, "run": run_id,
                    "measured": {
                        "model_load_ms": int(ready["model_load_ms"]) if "model_load_ms" in ready else None,
                        "load_attempt": ready.get("load_attempt"),
                        "model_layers": ready.get("model_layers"),
                        "gpu_layers_initial_requested": ready.get("gpu_layers_initial_requested"),
                        "backend": ready.get("backend"),
                        "device": ready.get("device"),
                        "gpu_total_bytes": ready.get("gpu_total_bytes"),
                        "gpu_free_bytes": ready.get("gpu_free_bytes"),
                    },
                }) + "\n")
                out.flush()
                for turn in range(1, turns_in_process + 1):
                    prompt = prompts[(run_id + turn - 2) % len(prompts)]
                    measured, derived = run_turn(proc, turn, prompt, response_mode)
                    measured["prompt_sha256"] = hashlib.sha256(prompt.encode()).hexdigest()
                    measured["prompt_bytes"] = len(prompt.encode())
                    log.flush()
                    placement = parse_placement_log(
                        Path(staging, "placement.log").read_text(errors="replace")
                    )
                    measured.update({
                        "gpu_layers_reported": placement["gpu_layers_reported"],
                        "gpu_layers_reported_total": placement["gpu_layers_reported_total"],
                        "gpu_model_buffer_mib": placement["gpu_model_buffer_mib"],
                        "host_model_buffer_mib": placement["host_model_buffer_mib"],
                    })
                    out.write(json.dumps({
                        "record": "turn", "model": model_id, "run": run_id,
                        "turn": turn, "cache": "warm" if warm else "cold",
                        "measured": measured, "derived": derived,
                    }) + "\n")
                    out.flush()
            finally:
                stop.set()
                ram_thread.join(timeout=5)
                try:
                    proc.kill()
                    proc.wait(timeout=10)
                except Exception:
                    pass
                log.close()
            out.write(json.dumps({
                "record": "process", "model": model_id, "run": run_id,
                "measured": {"worker_peak_ram": ram.get("ram")},
            }) + "\n")
            out.flush()
        plan = plan[1:]


def self_test():
    import io
    from qwen_wire import send_frame as sf
    buf = io.BytesIO()
    req = generate_request(1, "привет", [("q", "a")], "fast")
    sf(buf, req)
    buf.seek(0)
    assert receive_frame(buf) == req
    assert receive_frame(buf) is None
    m = parse_metrics("stage=decoding\ngenerated_tokens=5\ntokens_per_second=12.34\n")
    assert m == {"stage": "decoding", "generated_tokens": "5", "tokens_per_second": "12.34"}
    p = parse_placement_log(
        "drm_resident_load_attempt=1\nload_tensors: offloaded 65/65 layers to GPU\n"
        "drm_resident_load_attempt=2\nload_tensors: offloaded 48/65 layers to GPU\n"
        "load_tensors: Vulkan0 model buffer size = 4000.50 MiB\n"
        "load_tensors: CPU_Mapped model buffer size = 1500.00 MiB\n"
        "load_tensors: Vulkan0 compute buffer size = 200.00 MiB"
    )
    assert p["gpu_layers_reported"] == 48 and p["gpu_layers_reported_total"] == 65
    assert p["gpu_model_buffer_mib"] == 4000.5 and p["host_model_buffer_mib"] == 1500.0
    try:
        generate_request(0, "x", [], "fast")
        raise AssertionError("zero id accepted")
    except WireError:
        pass
    print("SELF_TEST_PASS")


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--worker", help="path to drm-stdio-local-worker binary")
    ap.add_argument("--model", action="append", required=False, help="GGUF path; repeat for each model")
    ap.add_argument("--prompts", help="JSON file with a list of prompt strings")
    ap.add_argument("--runs", type=int, default=5)
    ap.add_argument("--warm", action="store_true", help="reuse one worker process across runs")
    ap.add_argument("--response-mode", default="model_default", choices=["model_default", "fast"])
    ap.add_argument("--backend", default="auto")
    ap.add_argument("--context", type=int, default=4096)
    ap.add_argument("--output-tokens", type=int, default=512)
    ap.add_argument("--threads", type=int, default=8)
    ap.add_argument("--gpu-layers", type=int, default=1024)
    ap.add_argument("--out", required=False, help="JSONL report path (default stdout)")
    args = ap.parse_args()
    if args.self_test:
        self_test()
        return 0
    if not (args.worker and args.model and args.prompts and args.out):
        ap.error("--worker, --model (repeatable), --prompts and --out are required")
    prompts = json.loads(Path(args.prompts).read_text(encoding="utf-8"))
    if not isinstance(prompts, list) or not all(isinstance(p, str) and p.strip() for p in prompts):
        ap.error("--prompts must be a JSON list of non-empty strings")
    settings = {
        "backend": args.backend, "context": args.context,
        "output_tokens": args.output_tokens, "threads": args.threads,
        "gpu_layers": args.gpu_layers,
    }
    out = open(args.out, "w", encoding="utf-8")
    out.write(json.dumps({
        "record": "config", "wire_version": VERSION, "runs": args.runs,
        "warm": args.warm, "response_mode": args.response_mode, "settings": settings,
        "models": [Path(m).stem for m in args.model],
        "note": "measured fields only; derived fields are in a separate block",
    }) + "\n")
    for model in args.model:
        run_model(args.worker, Path(model), prompts, settings,
                  args.runs, args.warm, args.response_mode, out)
    out.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
