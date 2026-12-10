"""Validated operation evidence for recovery; no side effects."""
from dataclasses import dataclass, asdict
import json
from agent_resume import SHA

@dataclass(frozen=True)
class Intent:
    operation: str
    target: str
    expected_head: str
    verification: str
    next_action: str

    def __post_init__(self):
        for value in (self.operation, self.target, self.verification, self.next_action):
            if not isinstance(value, str) or not value.strip():
                raise ValueError("missing intent field")
        if not isinstance(self.expected_head, str) or not SHA.fullmatch(self.expected_head):
            raise ValueError("invalid expected head")

@dataclass(frozen=True)
class Evidence:
    intent: Intent
    observed_head: str
    reference: str

    def __post_init__(self):
        if not isinstance(self.intent, Intent):
            raise ValueError("invalid intent")
        if not isinstance(self.observed_head, str) or not SHA.fullmatch(self.observed_head):
            raise ValueError("invalid observed head")
        if not isinstance(self.reference, str) or not self.reference.strip():
            raise ValueError("missing evidence reference")

    def encode(self):
        return json.dumps(asdict(self), sort_keys=True)
