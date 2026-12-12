"""Fail-closed HTTP 403 diagnostics for GitHub Actions API with redacted metadata.

Never print Authorization, response body, redirect URL, cookies or token.
No alternate credentials, anonymous fallback, trusted-cache bypass or retry storm.
"""
from urllib.error import HTTPError

SAFE = ("x-ratelimit-limit", "x-ratelimit-remaining", "x-ratelimit-resource",
        "x-ratelimit-reset", "retry-after", "x-github-request-id",
        "x-accepted-github-permissions", "x-oauth-scopes")

def describe_http_error(error):
    if not isinstance(error, HTTPError):
        raise TypeError("expected HTTPError")
    fields = {}
    for key in SAFE:
        raw = (error.headers.get(key) if error.headers else None)
        if raw is not None:
            value = str(raw).strip()
            if key == "x-github-request-id":
                import re
                if not re.fullmatch(r"[A-Za-z0-9:-]{1,128}", value):
                    value = "REDACTED"
            elif key in ("x-ratelimit-resource", "x-accepted-github-permissions"):
                value = value[:128]
            elif key == "x-oauth-scopes":
                value = "<redacted>"
            elif not value.isdecimal():
                value = "REDACTED"
            fields[key] = value
    return {"http_status": error.code, "headers": fields,
            "token_printed": False, "response_body_printed": False,
            "trust_or_gate_bypass": False}

def fail_closed_fetch(request, opener, timeout):
    try:
        return opener(request, timeout=timeout)
    except HTTPError as error:
        import json
        print("GITHUB_API_HTTP_DIAGNOSTIC " +
              json.dumps(describe_http_error(error), sort_keys=True), flush=True)
        raise
