"""Local measurement helpers; never fabricate provider usage."""
from time import monotonic_ns
from telemetry_contract import validate

def measure(record, operation):
    start = monotonic_ns()
    try:
        result = operation()
    except Exception:
        record.update(status="failure", duration_ms=(monotonic_ns()-start)//1000000)
        validate(record)
        raise
    record.update(status="success", duration_ms=(monotonic_ns()-start)//1000000)
    validate(record)
    return result

def usage(input_tokens=None, output_tokens=None, cached=None, reasoning=None, source="unavailable"):
    return dict(input=input_tokens, output=output_tokens, cached_input=cached, reasoning=reasoning, source=source)
