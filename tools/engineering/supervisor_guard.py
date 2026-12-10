"""Trusted output directory guard; removal requires offline recovery review."""
import json
import os
from pathlib import Path
import uuid
from process_supervisor import UncertainExecution


def guarded_execute(output, execute):
    root = Path(output).resolve()
    try:
        root.mkdir(parents=True, exist_ok=True)
    except OSError as exc:
        raise UncertainExecution("cannot establish execution directory") from exc
    marker = root / ".supervisor-pending"
    execution_id = uuid.uuid4().hex
    try:
        fd = os.open(marker, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    except FileExistsError:
        raise UncertainExecution("previous execution requires recovery review") from None
    except OSError as exc:
        raise UncertainExecution("cannot establish execution guard") from exc
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as stream:
            json.dump({"schema": 1, "execution_id": execution_id}, stream)
            stream.flush()
            os.fsync(stream.fileno())
        sync_directory(root)
        result = execute()
        marker.unlink()
        try:
            sync_directory(root)
        except OSError:
            # Re-establish quarantine if deletion durability is unknown.
            with marker.open("x", encoding="utf-8") as stream:
                json.dump({"schema": 1, "execution_id": execution_id}, stream)
                stream.flush()
                os.fsync(stream.fileno())
            raise
        return result
    except Exception as exc:
        raise UncertainExecution("execution marker requires recovery review") from exc


def sync_directory(root):
    if os.name == "posix":
        fd = os.open(root, os.O_RDONLY | os.O_DIRECTORY)
        try:
            os.fsync(fd)
        finally:
            os.close(fd)
