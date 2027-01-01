"""Sign in to iCloud and check, without changing anything, what the widgets could show.

The password is asked for here, handed to Apple through pyicloud, and never written down. What stays on this PC
is the session Apple gives out, in %LOCALAPPDATA%\\icloud-bridge\\session. Whoever has those files can use the
account's iCloud data, so they belong in no backup or shared folder.

    python signin.py           sign in, then check
    python signin.py --check   only check, with the session that is there
"""

import getpass
import json
import os
import sys
import time
from datetime import datetime, timedelta
from pathlib import Path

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


def main() -> int:
    HOME.mkdir(parents=True, exist_ok=True)
    api = resume() if "--check" in sys.argv[1:] else sign_in()
    if api is None:
        return 1
    fine = check(api)
    print("\nAll three work." if fine else "\nSigned in, but not everything could be read.")
    return 0 if fine else 2


if __name__ == "__main__":
    sys.exit(main())
