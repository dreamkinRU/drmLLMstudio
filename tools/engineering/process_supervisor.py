"""Process boundary for trusted orchestration; forced stop requires recovery review."""
import multiprocessing
import time


class UncertainExecution(RuntimeError):
    """The worker stopped without a confirmed terminal result."""


def _entry(target, args, cancel, sender):
    try:
        sender.send(("ok", target(*args, cancel)))
    except Exception:
        sender.send(("error", None))
    finally:
        sender.close()


def supervise(target, args, cancel, *, grace=2.0):
    if cancel.is_set():
        return {"valid": False, "status": "cancelled"}
    ctx = multiprocessing.get_context("spawn")
    stop = ctx.Event()
    receiver, sender = ctx.Pipe(duplex=False)
    process = ctx.Process(target=_entry, args=(target, args, stop, sender))
    started = False
    deadline = None
    try:
        process.start()
        started = True
        sender.close()
        while True:
            if cancel.is_set() and deadline is None:
                stop.set()
                deadline = time.monotonic() + grace
            if deadline is not None and time.monotonic() >= deadline:
                raise UncertainExecution("forced stop; review journal before retry")
            if receiver.poll(0.05):
                try:
                    status, result = receiver.recv()
                except EOFError:
                    raise UncertainExecution("worker exited without result") from None
                if status != "ok":
                    raise UncertainExecution("worker failed; review journal before retry")
                process.join(timeout=0.5)
                if process.is_alive() or process.exitcode != 0:
                    raise UncertainExecution("worker did not exit cleanly")
                return result
            if not process.is_alive():
                raise UncertainExecution("worker exited without result")
    finally:
        sender.close()
        receiver.close()
        if started:
            if process.is_alive():
                process.terminate()
                process.join(timeout=1)
            if process.is_alive():
                process.kill()
                process.join(timeout=1)
            if not process.is_alive():
                process.join()
                process.close()


def run_plan(repo, output, policy, workers, cgroup_parent, plan, cancel):
    from orchestrator import run
    result, _ = run(plan, repo, output, workers=workers, policy=policy,
                    cancel=cancel, cgroup_parent=cgroup_parent)
    return result
