"""The steps of signing in, with a made-up Apple. Needs no account and no network."""
import json
import sys
import tempfile
from pathlib import Path

import signin
from pyicloud.exceptions import PyiCloudFailedLoginException

signin.ACCOUNT = Path(tempfile.mkdtemp()) / "account.json"


class Apple:
    security_key_names, requires_2fa, is_trusted_session = None, True, False

    def __init__(self, account, password, **_more):
        if password != "right":
            raise PyiCloudFailedLoginException("wrong for " + account)

    def request_2fa_code(self):
        return True

    def validate_2fa_code(self, code):
        return code == "123456"

    def confirm_security_key(self):
        raise ValueError("someone@example.com")

    def trust_session(self):
        return True


class WithKey(Apple):
    security_key_names = ["Blue"]


def main() -> int:
    s = signin.Step(Apple)
    first = {"do": "sign_in", "account": " a@example.com ", "password": "right"}
    checks = {
        "a code without an account": "error" in s.answer({"do": "code", "code": "123456"}),
        "a wrong password": "password" in s.answer({"do": "sign_in", "account": "a@example.com", "password": "no"}).get("error", ""),
        "then a code": s.answer(first) == {"step": "code"} and "password" not in first,
        "a wrong code": "code" in s.answer({"do": "code", "code": "1"}).get("error", "") and not signin.ACCOUNT.exists(),
        "another code": s.answer({"do": "again"}) == {"step": "code"},
        "the right one": s.answer({"do": "code", "code": "123 456"}) == {"step": "done"},
        "only the account is kept": json.loads(signin.ACCOUNT.read_text()) == {"account": "a@example.com"},
        "nothing else can be called": "error" in s.answer({"do": "done"}),
    }
    k = signin.Step(WithKey)
    checks["a security key"] = k.answer({"do": "sign_in", "account": "a", "password": "right"}) == {"step": "key"}
    checks["errors say nothing of the account"] = "example.com" not in k.answer({"do": "key"})["error"]
    for name, ok in checks.items():
        print("ok  " if ok else "FAIL", name)
    return 0 if all(checks.values()) else 1


if __name__ == "__main__":
    sys.exit(main())