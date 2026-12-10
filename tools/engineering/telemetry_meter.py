"""Local measurement helpers; never fabricate provider usage."""
from time import monotonic_ns
from concurrent.futures import CancelledError
from asyncio import CancelledError as AsyncCancelledError
from telemetry_contract import validate

def measure(record, operation):
    validate(record)
    start = monotonic_ns()
    try:
        result = operation()
    except (CancelledError, AsyncCancelledError):
        record.update(status="cancelled", duration_ms=(monotonic_ns()-start)//1000000)
        raise
    except Exception:
        record.update(status="failure", duration_ms=(monotonic_ns()-start)//1000000)
        raise
    record.update(status="success", duration_ms=(monotonic_ns()-start)//1000000)
    validate(record)
    return result

def usage(input_tokens=None, output_tokens=None, cached=None, reasoning=None, source="unavailable"):
    return dict(input=input_tokens, output=output_tokens, cached_input=cached, reasoning=reasoning, source=source)
