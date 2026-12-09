"""POSIX process-group timeout supervision. Windows deliberately unsupported."""
import os
import signal
import subprocess

def run_group(command, cwd, stream, timeout):
    if os.name != "posix":
        raise NotImplementedError("Windows Job Object containment not implemented")
    with subprocess.Popen(command, cwd=cwd, stdout=stream, stderr=subprocess.STDOUT,
                          start_new_session=True, shell=False) as process:
        try:
            return process.wait(timeout=timeout)
        finally:
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            process.wait()
