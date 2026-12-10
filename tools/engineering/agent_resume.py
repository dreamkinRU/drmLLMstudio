"""Pure checkpoint transitions; persistence must use a remote compare-and-swap."""
from dataclasses import dataclass, replace
import re

SHA = re.compile(r"[0-9a-f]{40}")

@dataclass(frozen=True)
class Checkpoint:
    task: int
    head: str
    revision: int = 0
    pending: str | None = None
    completed: tuple[str, ...] = ()

    def __post_init__(self):
        if type(self.task) is not int or self.task <= 0:
            raise ValueError("invalid task")
        if not isinstance(self.head, str) or not SHA.fullmatch(self.head):
            raise ValueError("invalid head")
        if type(self.revision) is not int or self.revision < 0:
            raise ValueError("invalid revision")
        if not isinstance(self.completed, tuple) or any(
            not isinstance(x, str) or not x for x in self.completed
        ):
            raise ValueError("invalid completed operations")
        if len(set(self.completed)) != len(self.completed):
            raise ValueError("duplicate operations")
        if self.pending is not None and (
            not isinstance(self.pending, str) or not self.pending
            or self.pending in self.completed
        ):
            raise ValueError("invalid pending operation")

    def begin(self, operation: str, expected_revision: int):
        self._check(expected_revision)
        if not isinstance(operation, str) or not operation:
            raise ValueError("invalid operation")
        if operation in self.completed or operation == self.pending:
            return self
        if self.pending is not None:
            raise ValueError("reconcile pending operation first")
        return replace(self, pending=operation, revision=self.revision + 1)

    def confirm(self, operation: str, observed_head: str, expected_revision: int):
        """Call only after independently verifying the remote outcome."""
        self._check(expected_revision)
        if operation in self.completed:
            return self
        if self.pending is None or self.pending != operation:
            raise ValueError("operation not pending")
        return replace(self, head=observed_head, pending=None,
                       completed=self.completed + (operation,),
                       revision=self.revision + 1)

    def _check(self, expected_revision):
        if type(expected_revision) is not int or expected_revision != self.revision:
            raise ValueError("stale revision")
