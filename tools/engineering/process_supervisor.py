"""Process boundary for trusted orchestration; forced stop requires recovery review."""
import multiprocessing
import time
import queue
import threading
import math
import os
from contextlib import nullcontext


class UncertainExecution(RuntimeError):
    """The worker stopped without a confirmed terminal result."""


def _entry(target, args, cancel, sender, admitted):
    try:
        if not admitted.wait(timeout=30):
            return
        sender.send(("ok", target(*args, cancel)))
    except Exception:
        sender.send(("error", None))
    finally:
        sender.close()


def supervise(target, args, cancel, *, grace=2.0, timeout=3600.0):
    for value in (grace, timeout):
        if type(value) not in (int, float) or not 0 < value <= 86400 or not math.isfinite(value):
            raise ValueError("invalid supervisor deadline")
    if cancel.is_set():
        return {"valid": False, "status": "cancelled"}
    ctx = multiprocessing.get_context("spawn")
    stop = ctx.Event()
    receiver, sender = ctx.Pipe(duplex=False)
    admitted = ctx.Event()
    process = ctx.Process(target=_entry, args=(target, args, stop, sender, admitted))
    started = False
    deadline = None
    messages = queue.Queue(maxsize=1)
    def receive():
        try:
            messages.put(receiver.recv())
        except Exception:
            messages.put(("error", None))
    reader = threading.Thread(target=receive, daemon=True)
    containment = nullcontext(None)
    if os.name == "nt":
        from windows_job import job
        containment = job()
    with containment as assign:
        return _supervise_started(process, sender, receiver, reader, messages, stop, admitted, assign, cancel, grace, timeout)


def _supervise_started(process, sender, receiver, reader, messages, stop, admitted, assign, cancel, grace, timeout):
    started = False
    deadline = None
    try:
        process.start()
        started = True
        if assign is not None:
            assign(process.sentinel)
        admitted.set()
        sender.close()
        reader.start()
        expires = time.monotonic() + timeout
        while True:
            if (cancel.is_set() or time.monotonic() >= expires) and deadline is None:
                stop.set()
                deadline = time.monotonic() + grace
            if deadline is not None and time.monotonic() >= deadline:
                raise UncertainExecution("forced stop; review journal before retry")
            try:
                status, result = messages.get(timeout=0.05)
            except queue.Empty:
                if not process.is_alive() and messages.empty():
                    reader.join(timeout=0.1)
                    if not messages.empty():
                        continue
                    raise UncertainExecution("worker exited without result")
                continue
            else:
                if status != "ok":
                    raise UncertainExecution("worker failed; review journal before retry")
                process.join(timeout=0.5)
                if process.is_alive() or process.exitcode != 0:
                    raise UncertainExecution("worker did not exit cleanly")
                return result
    finally:
        sender.close()
        try:
            if started:
                _stop_process(process)
        finally:
            if reader.ident is not None:
                reader.join(timeout=0.5)
            receiver.close()


def _stop_process(process):
    if process.is_alive():
        process.terminate()
        process.join(timeout=1)
    if process.is_alive():
        process.kill()
        process.join(timeout=1)
    if process.is_alive():
        raise UncertainExecution("worker survived termination; manual cleanup required")
    process.join()
    process.close()



def run_plan(repo, output, policy, workers, cgroup_parent, plan, cancel):
    return run_pinned_plan(repo, output, policy, workers, cgroup_parent, plan, None, cancel)


def run_pinned_plan(repo, output, policy, workers, cgroup_parent, plan, revision, cancel):
    from orchestrator import run
    result, dest = run(plan, repo, output, workers=workers, policy=policy,
                       cancel=cancel, cgroup_parent=cgroup_parent, expected_revision=revision)
    return dict(result, recovery_directory=str(dest))
