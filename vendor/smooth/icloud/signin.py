"""Sign in to iCloud and check, without changing anything, what the widgets could show.

The password is asked for here, handed to Apple through pyicloud, and never written down. What stays on this PC
is the session Apple gives out, in %LOCALAPPDATA%\\icloud-bridge\\session. Whoever has those files can use the
account's iCloud data, so they belong in no backup or shared folder.

    python signin.py           sign in, then check
    python signin.py --check   only check, with the session that is there
    python signin.py --talk    for the app: one line of JSON for each step and each answer
"""

import getpass
import json
import os
import sys
import time
from datetime import datetime, timedelta
from pathlib import Path

import requests
from pyicloud import PyiCloudService
from pyicloud.exceptions import PyiCloudAcceptTermsException, PyiCloudFailedLoginException

HOME = Path(os.environ["LOCALAPPDATA"]) / "icloud-bridge"
SESSION = HOME / "session"
ACCOUNT = HOME / "account.json"
RESULT = HOME / "check.json"


def confirm(api: PyiCloudService) -> bool:
    """The second factor. True once Apple trusts this PC."""
    if api.security_key_names:
        print("Touch your security key:", ", ".join(api.security_key_names))
        api.confirm_security_key()
    else:
        if not api.request_2fa_code():
            print("Apple offered no way to send a code.")
            return False
        for _ in range(3):
            code = input("Six-digit code from your iPhone: ").strip().replace(" ", "")
            if api.validate_2fa_code(code):
                break
            print("Apple did not accept that code.")
            if not api.request_2fa_code():
                return False
        else:
            return False
    return api.is_trusted_session or api.trust_session()


def sign_in() -> PyiCloudService | None:
    account = input("Apple Account email: ").strip()
    password = getpass.getpass("Password (nothing appears while you type): ")
    try:
        api = PyiCloudService(account, password, cookie_directory=str(SESSION), refresh_interval=None)
    except PyiCloudFailedLoginException:
        print("Apple did not accept the sign-in. It needs your normal Apple Account password, not an app-specific one.")
        return None
    except PyiCloudAcceptTermsException:
        print("Apple has new terms. Accept them at https://www.icloud.com, then run this again.")
        return None
    if api.requires_2fa and not confirm(api):
        return None
    ACCOUNT.write_text(json.dumps({"account": account}), encoding="utf-8")
    return api


def resume() -> PyiCloudService | None:
    """The saved session, without ever asking for a password."""
    if not ACCOUNT.exists():
        print("Not signed in yet.")
        return None
    account = json.loads(ACCOUNT.read_text(encoding="utf-8"))["account"]
    api = PyiCloudService(account, cookie_directory=str(SESSION), refresh_interval=None, authenticate=False)
    if not api.get_auth_status()["authenticated"]:
        print("The session has ended. Sign in again.")
        return None
    return api


def reminders(api: PyiCloudService) -> dict:
    lists = [x for x in api.reminders.lists() if not x.is_group]
    return {"lists": len(lists)}


def notes(api: PyiCloudService) -> dict:
    recent = list(api.notes.recents(limit=5))
    readable = next((n for n in recent if not n.is_locked), None)
    text = api.notes.get(readable.id).text if readable else None
    return {"recent": len(recent), "text_readable": bool(text)}


def calendar(api: PyiCloudService) -> dict:
    now = datetime.now()
    events = api.calendar.get_events(now - timedelta(days=7), now + timedelta(days=30))
    return {"calendars": len(api.calendar.get_calendars()), "events_near_today": len(events)}


def check(api: PyiCloudService) -> bool:
    """Only numbers are written to the result, no titles and no texts."""
    print("\nChecking. If your iPhone asks to allow access to iCloud data on the web, allow it.")
    result = {"at": int(time.time())}
    for name, look in (("calendar", calendar), ("reminders", reminders), ("notes", notes)):
        try:
            result[name] = {"ok": True, **look(api)}
        except Exception as e:  # each one is reported on its own
            result[name] = {"ok": False, "error": type(e).__name__, "detail": str(e)[:200]}
        print(f"  {name}: {result[name]}")
    RESULT.write_text(json.dumps(result, indent=1), encoding="utf-8")
    return all(result[n]["ok"] for n in ("calendar", "reminders", "notes"))


class Step:
    """Signing in for the app, which asks for what Apple wants next: nothing ("done"), a "code" or a security "key"."""

    def __init__(self, service=PyiCloudService):
        self.service, self.api, self.account = service, None, ""

    def sign_in(self, asked: dict) -> str:
        self.account = asked["account"].strip()
        self.api = self.service(self.account, asked.pop("password"), cookie_directory=str(SESSION), refresh_interval=None)
        if not self.api.requires_2fa:
            return self.done()
        if self.api.security_key_names:
            return "key"
        return self.again(asked)

    def again(self, _asked: dict) -> str:
        if not self.api.request_2fa_code():
            raise Refused("Apple did not answer as expected. Try again later.")
        return "code"

    def code(self, asked: dict) -> str:
        if not self.api.validate_2fa_code(asked["code"].strip().replace(" ", "")):
            raise Refused("Apple did not accept that code.")
        return self.trust()

    def key(self, _asked: dict) -> str:
        self.api.confirm_security_key()
        return self.trust()

    def trust(self) -> str:
        if not (self.api.is_trusted_session or self.api.trust_session()):
            raise Refused("Apple did not accept this PC. Try again.")
        return self.done()

    def done(self) -> str:
        ACCOUNT.write_text(json.dumps({"account": self.account}), encoding="utf-8")
        return "done"

    def answer(self, asked: dict) -> dict:
        do = asked.get("do")
        try:
            if do not in ("sign_in", "again", "code", "key") or do != "sign_in" and self.api is None:
                raise Refused("Signing in was interrupted. Start again.")
            return {"step": getattr(self, do)(asked)}
        except Refused as e:
            return {"error": str(e)}
        except PyiCloudFailedLoginException:
            return {"error": "Apple did not accept the email or the password. It has to be the normal password of your Apple Account."}
        except PyiCloudAcceptTermsException:
            return {"error": "Apple has new terms. Accept them at icloud.com, then try again."}
        except (ConnectionError, requests.ConnectionError, requests.Timeout):
            return {"error": "Apple could not be reached. Check your internet connection."}
        except Exception:  # what it says may have something of the account in it
            return {"error": "Apple did not answer as expected. Try again later."}


class Refused(Exception):
    pass


def talk() -> int:
    """Nothing of what is asked is printed or written down. It ends when the app closes its side."""
    sink, sys.stdout = sys.stdout.buffer, sys.stderr
    step = Step()
    for line in sys.stdin.buffer:
        sink.write(json.dumps(step.answer(json.loads(line))).encode() + b"\n")
        sink.flush()
    return 0


def main() -> int:
    HOME.mkdir(parents=True, exist_ok=True)
    if "--talk" in sys.argv[1:]:
        return talk()
    api = resume() if "--check" in sys.argv[1:] else sign_in()
    if api is None:
        return 1
    fine = check(api)
    print("\nAll three work." if fine else "\nSigned in, but not everything could be read.")
    return 0 if fine else 2


if __name__ == "__main__":
    sys.exit(main())
