"""Recovery decisions never repeat an unresolved external mutation."""
from dataclasses import dataclass
from resume_journal import Journal, persist
from resume_evidence import Evidence

@dataclass(frozen=True)
class Decision:
    status: str
    next_action: str

def recover(backend, verify):
    raw, _ = backend.read()
    journal = Journal.decode(raw)
    if journal.intent is None:
        return Decision("READY", journal.evidence[-1].intent.next_action
                        if journal.evidence else "inspect task")
    evidence = verify(journal.intent)
    if evidence is None:
        return Decision("BLOCKED", journal.intent.verification)
    if not isinstance(evidence, Evidence) or evidence.intent != journal.intent:
        raise ValueError("unrelated recovery evidence")
    persist(backend, journal.checkpoint.revision,
            lambda current: current.confirm(evidence, journal.checkpoint.revision))
    return Decision("RECOVERED", journal.intent.next_action)
