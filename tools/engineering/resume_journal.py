"""Versioned journal stored as a single CAS document."""
from dataclasses import dataclass, asdict, replace
import json
from agent_resume import Checkpoint
from resume_evidence import Intent, Evidence
from resume_store import encode, decode

@dataclass(frozen=True)
class Journal:
    checkpoint: Checkpoint
    intent: Intent | None = None
    evidence: tuple[Evidence, ...] = ()

    def __post_init__(self):
        if self.checkpoint.pending != (self.intent.operation if self.intent else None):
            raise ValueError("pending intent mismatch")
        if tuple(e.intent.operation for e in self.evidence) != self.checkpoint.completed:
            raise ValueError("evidence history mismatch")

    def begin(self, intent, revision):
        self.checkpoint._check(revision)
        if intent.operation in self.checkpoint.completed:
            if next(e.intent for e in self.evidence if e.intent.operation == intent.operation) != intent:
                raise ValueError("operation ID reused")
            return self
        if self.intent is not None:
            if self.intent == intent:
                return self
            raise ValueError("unresolved intent")
        if intent.expected_head != self.checkpoint.head:
            raise ValueError("stale expected head")
        return replace(self, checkpoint=self.checkpoint.begin(intent.operation, revision), intent=intent)

    def confirm(self, evidence, revision):
        self.checkpoint._check(revision)
        if evidence in self.evidence:
            return self
        if self.intent != evidence.intent:
            raise ValueError("evidence does not match pending intent")
        return Journal(self.checkpoint.confirm(evidence.intent.operation,
                       evidence.observed_head, revision), None, self.evidence + (evidence,))

    def encode(self):
        return json.dumps({"version": 2, **asdict(self)}, sort_keys=True) + "\n"

    @classmethod
    def decode(cls, raw):
        def unique(pairs):
            out = {}
            for k, v in pairs:
                if k in out:
                    raise ValueError("duplicate key")
                out[k] = v
            return out
        d = json.loads(raw, object_pairs_hook=unique)
        if set(d) != {"version", "checkpoint", "intent", "evidence"} or d["version"] != 2:
            raise ValueError("unsupported journal schema")
        return cls(decode(json.dumps(d["checkpoint"])),
                   Intent(**d["intent"]) if d["intent"] is not None else None,
                   tuple(Evidence(Intent(**e["intent"]), e["observed_head"], e["reference"])
                         for e in d["evidence"]))

def persist(backend, revision, change):
    raw, token = backend.read()
    before = Journal.decode(raw)
    before.checkpoint._check(revision)
    after = change(before)
    if after == before:
        return before
    if after.checkpoint.task != before.checkpoint.task or after.checkpoint.revision != revision + 1:
        raise ValueError("invalid journal transition")
    backend.cas(token, after.encode())
    return after
