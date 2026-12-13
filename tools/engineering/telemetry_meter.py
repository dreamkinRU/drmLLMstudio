"""Local measurement helpers; never fabricate provider usage."""
from time import monotonic_ns
import logging
from concurrent.futures import CancelledError
from asyncio import CancelledError as AsyncCancelledError
from telemetry_contract import validate

def _failed(record, start, status, error):
    try:
        record.update(status=status, duration_ms=(monotonic_ns()-start)//1000000)
        validate(record)
    except Exception as telemetry_error:
        try:
            if hasattr(error, "add_note"):
                error.add_note("Telemetry validation failed: " + type(telemetry_error).__name__)
        except Exception:
            pass  # Preserve the original operation exception.

def measure(record, operation):
    validate(record)
    start = monotonic_ns()
    try:
        result = operation()
    except (CancelledError, AsyncCancelledError) as error:
        _failed(record, start, "cancelled", error)
        raise
    except Exception as error:
        _failed(record, start, "failure", error)
        raise
    try:
        record.update(status="success", duration_ms=(monotonic_ns()-start)//1000000)
        validate(record)
    except Exception as telemetry_error:
        # Do not turn a committed operation into an apparent failure.
        try:
            logging.getLogger(__name__).error("Post-operation telemetry failed: %s", type(telemetry_error).__name__)
        except Exception:
            # A failing diagnostic sink must not mask a committed result.
            pass
    return result

def usage(input_tokens=None, output_tokens=None, cached=None, reasoning=None, source="unavailable"):
    return dict(input=input_tokens, output=output_tokens, cached_input=cached, reasoning=reasoning, source=source)
