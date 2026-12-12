import io
import unittest
from urllib.error import HTTPError
from email.message import Message
from github_http_diagnostics import describe_http_error, fail_closed_fetch

class GithubHttpDiagnosticTests(unittest.TestCase):
    def make_error(self, headers=None):
        h=Message()
        for k,v in (headers or {}).items():
            h[k]=v
        return HTTPError("https://api.github.com/repos/a/b/actions/runs",403,"Forbidden",h,io.BytesIO(b"secret body"))

    def test_only_allowlisted_metadata_without_secrets(self):
        err=self.make_error({"X-RateLimit-Remaining":"0", "X-RateLimit-Limit":"5000",
                             "X-Accepted-Github-Permissions":"actions=read",
                             "X-GitHub-Request-Id":"ABCD:EF01:002", "Set-Cookie":"secret",
                             "Authorization":"Bearer secret", "X-Oauth-Scopes":"write:repo"})
        result=describe_http_error(err)
        self.assertEqual(result["http_status"],403)
        self.assertEqual(result["headers"]["x-ratelimit-remaining"],"0")
        self.assertNotIn("set-cookie",result["headers"])
        self.assertNotIn("authorization",result["headers"])
        self.assertEqual(result["headers"]["x-oauth-scopes"],"<redacted>")
        self.assertFalse(result["trust_or_gate_bypass"])

    def test_fail_closed_never_turns_403_to_pass(self):
        err=self.make_error({"X-RateLimit-Remaining":"100"})
        def opener(request,timeout):
            raise err
        with self.assertRaises(HTTPError):
            fail_closed_fetch("request",opener,30)

    def test_no_headers_still_fails_with_status(self):
        e=self.make_error()
        result=describe_http_error(e)
        self.assertEqual(result["headers"],{})
        self.assertFalse(result["token_printed"])

    def test_untrusted_control_characters_redacted(self):
        e=self.make_error({"X-Github-Request-Id":"abc\\nBearer x",
                           "Retry-After":"not-a-number"})
        x=describe_http_error(e)["headers"]
        self.assertEqual(x["x-github-request-id"],"REDACTED")
        self.assertEqual(x["retry-after"],"REDACTED")

if __name__=="__main__":
    unittest.main()
