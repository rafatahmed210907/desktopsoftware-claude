"""Keeps the widgets and iCloud the same. Started by the widgets program, and ends with it.

Both talk through files in %LOCALAPPDATA%\\Smooth\\icloud, so nothing listens on the network and no change is lost
when one of them stops:

    state.json     written here: reminders, events and notes, and `seen`, the last change that was dealt with
    ops\\<id>.json  written by the widgets: one change each, done in order, deleted when dealt with

Their panels ask for more through the input and output of this process, see desk.py. No title and no text is ever written to the log.
"""

from __future__ import annotations

import calendar
import ctypes
import gc
import json
import logging
import logging.handlers
import msvcrt
import os
import sys
import threading
import time
import tomllib
from datetime import date, datetime, timedelta, timezone
from pathlib import Path
from uuid import NAMESPACE_URL, uuid5

# The widgets talk to us there, so nothing else may write to it. Without a window there is nowhere to write to anyway.
TALK = (os.fdopen(os.dup(0), "rb"), os.fdopen(os.dup(1), "wb")) if "--talk" in sys.argv else None
sys.stdout = open(os.devnull, "w") if TALK else sys.stdout or open(os.devnull, "w")
sys.stderr = sys.stderr or open(os.devnull, "w")

import slim  # noqa: F401  before pyicloud
import requests
from pyicloud.exceptions import (
    PyiCloud2FARequiredException,
    PyiCloudAPIResponseException,
    PyiCloudAuthRequiredException,
    PyiCloudFailedLoginException,
)
from pyicloud.services.calendar import EventObject
from pyicloud.services.notes import service as notes_service
from tzlocal import get_localzone_name

import desk
import note_edit
import signin

SMOOTH = Path(os.environ.get("SMOOTH_HOME") or Path(os.environ["LOCALAPPDATA"]) / "Smooth")
PLACE = SMOOTH / "icloud"
LOG = logging.getLogger("bridge")
EVERY = 60
# The calendar is read whole now and then, even if Apple says that nothing has changed.
WHOLE = 900
RECENT = 12
SIGN_IN = (PyiCloudAuthRequiredException, PyiCloudFailedLoginException, PyiCloud2FARequiredException)


class Refused(Exception):
    """The change cannot be made, now or later. The text is for the user."""


def write(path: Path, text: str) -> None:
    tmp = path.with_suffix(".tmp")
    tmp.write_text(text, encoding="utf-8")
    for wait in (0.02, 0.1, 0.4, 1):
        try:
            return os.replace(tmp, path)
        except PermissionError:  # the widgets are just reading it
            time.sleep(wait)
    os.replace(tmp, path)


def read(path: Path, default):
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return default


def seconds(d: datetime) -> int:
    """Local seconds as the widgets count them: the clock on the wall, as if it were UTC."""
    return calendar.timegm(d.timetuple())


def wall(s: int) -> datetime:
    return datetime(1970, 1, 1) + timedelta(seconds=s)


def day(d: date) -> dict:
    return {"y": d.year, "m": d.month, "d": d.day}


def local(d: datetime) -> datetime:
    return (d.replace(tzinfo=timezone.utc) if d.tzinfo is None else d).astimezone().replace(tzinfo=None)


def temporary(e: Exception) -> bool:
    """Is it worth trying again later?"""
    if isinstance(e, (requests.RequestException, notes_service.NotesWriteUncertain, OSError)):
        return True
    if isinstance(e, PyiCloudAPIResponseException):
        code = str(getattr(e, "code", "") or "")
        return code in ("", "408", "429") or code.startswith("5")
    return False


class Bridge:
    def __init__(self, api, place: Path = PLACE):
        self.api, self.place, self.ops = api, place, place / "ops"
        self.ops.mkdir(parents=True, exist_ok=True)
        old = read(place / "state.json", {})
        self.state = {"seen": 0, "status": "ok", "made": {}, "todos": [], "events": [], "notes": [], "problem": None, **old}
        self.reminders: dict = {}
        self.ticked: dict = {}
        # What was read before the last start need not be read again, as long as the note is the same.
        self.texts: dict = {n["id"]: (None, n) for n in self.state["notes"] if n.get("edit")}
        self.written = ""
        self.whole = 0.0
        self.cursors: dict = {}
        self.calendars: dict = {}
        self.tried: dict = {}
        # The panels ask from other threads; the Apple session is used by one at a time.
        self.lock = threading.RLock()
        self.look_now = False
        self.desk = desk.Desk(self) if api else None

    # What is in iCloud.

    def publish(self) -> None:
        self.state.pop("at", None)
        now = json.dumps(self.state, ensure_ascii=False)
        if now != self.written:  # the widgets read it again each time it is written
            write(self.place / "state.json", now)
            self.written = now

    def changed(self, name: str, cursor: str) -> bool:
        """Has anything happened since the last look? Also once a day, as 'today' is another day then."""
        now = (cursor, date.today())
        was, self.cursors[name] = self.cursors.get(name), now
        return was != now

    def refresh(self, force: bool = False) -> None:
        for name, look in (("todos", self.look_todos), ("events", self.look_events), ("notes", self.look_notes)):
            try:
                if name == "notes":  # many, one after the other: what the panels ask goes in between
                    found = look(force)
                else:
                    with self.lock:
                        found = look(force)
                if found is not None:
                    # A calendar that was read again may still be the same.
                    if name != "events" or found != self.state[name]:
                        self.desk.rev[name] += 1
                    self.state[name] = found
            except SIGN_IN:
                raise
            except Exception as e:
                self.cursors.pop(name, None)
                LOG.warning("%s: %s", name, type(e).__name__)
                if not temporary(e):
                    LOG.warning("%s: not expected", name)

    def target_list(self):
        lists = [x for x in self.api.reminders.lists() if not x.is_group and not x.deleted]
        wanted = read(signin.HOME / "settings.json", {}).get("list")
        return next((x for x in lists if x.title == wanted), lists[0] if lists else None)

    def look_todos(self, force: bool):
        if not self.changed("todos", self.api.reminders.sync_cursor()) and not force:
            return None
        found = {}
        for x in self.api.reminders.lists():
            if x.is_group or x.deleted:
                continue
            for r in self.api.reminders.list_reminders(x, include_completed=False, download_assets=False).reminders:
                if not r.deleted and not r.completed:
                    found[r.id] = (r, x)
        self.reminders = found
        return self.todos()

    def todos(self) -> list:
        today = date.today()
        self.ticked = {i: t for i, t in self.ticked.items() if t[2] == today and i not in self.reminders}
        rows = []
        for (r, _), done in [(v, False) for v in self.reminders.values()] + [(t[:2], True) for t in self.ticked.values()]:
            due = r.due_date and (r.due_date.date() if r.all_day else local(r.due_date).date())
            rows.append((done, due or date.max, r.created or datetime.min.replace(tzinfo=timezone.utc),
                         {"id": r.id, "text": r.title, "done": done, "day": day(due or today), "edit": not r.recurrence_rule_ids and not r.undecodable_text_fields}))
        rows.sort(key=lambda r: (r[0], r[1], r[2].timestamp() if r[2].year > 1970 else 0))
        return [r[3] for r in rows]

    def look_events(self, force: bool) -> list | None:
        self.calendars = {c["guid"]: c for c in self.api.calendar.get_calendars()}
        tags = str([(g, c.get("ctag"), c.get("etag"), c.get("readOnly")) for g, c in self.calendars.items()])
        late = time.monotonic() >= self.whole
        if not self.changed("events", tags) and not force and not late:
            return None
        now = datetime.now()
        raw = self.api.calendar.refresh_client(now - timedelta(days=60), now + timedelta(days=370))
        repeats = {r.get("pGuid") for r in raw.get("Recurrence") or []}
        zone = get_localzone_name()
        out = []
        for e in raw.get("Event") or []:
            try:
                start, end = (datetime(*[int(n) for n in (e.get(k) or e[other])[1:6]]) for k, other in (("localStartDate", "startDate"), ("localEndDate", "endDate")))
            except (KeyError, TypeError, ValueError):
                continue
            where = self.calendars.get(e.get("pGuid"), {})
            plain = not (e.get("readOnly") or where.get("readOnly", True) or e.get("recurrenceMaster") or e.get("recurrenceException") or e.get("recurrence") or e.get("invitees")
                         or e.get("hasAttachments") or e["guid"] in repeats or "__" in e["guid"]) and e.get("tz") in (None, "", zone)
            out.append({"id": f"{e['pGuid']}/{e['guid']}", "title": e.get("title") or "", "place": e.get("location") or "", "start": seconds(start), "end": max(seconds(end), seconds(start)),
                        "all_day": bool(e.get("allDay")), "edit": plain})
        out.sort(key=lambda e: e["start"])
        self.whole = time.monotonic() + WHOLE
        return out

    def pinned(self) -> list[str]:
        """Notes that lie on the desktop, also when they are not among the recent ones."""
        try:
            items = tomllib.loads((SMOOTH / "config.toml").read_text(encoding="utf-8")).get("desktop", {}).get("items", [])
        except (OSError, ValueError):
            return []
        ids = [i["text"].split("\n")[0].removeprefix("icloud:") for i in items if isinstance(i, dict) and i.get("kind") == "note" and str(i.get("text", "")).startswith("icloud:")]
        return [i for i in dict.fromkeys(ids) if i not in ("", "latest")]

    def look_notes(self, force: bool):
        pinned = self.pinned()
        with self.lock:
            if not self.changed("notes", f"{self.api.notes.sync_cursor()} {pinned}") and not force:
                return None
            # Deleted ones are among them for a while, and would take the place of others.
            found = [n for n in self.api.notes.recents(limit=5 * RECENT) if not n.is_deleted and not n.is_locked]
        recent = {n.id: n.modified_at for n in found[:RECENT]}
        out = []
        for i in [*recent, *(p for p in pinned if p not in recent)]:
            when = recent.get(i)
            then, one = self.texts.get(i, (None, None))
            if when and then is None and one and one["edited"] == seconds(local(when)):
                then = when
                self.texts[i] = (when, one)
            if when is None or then != when:
                with self.lock:
                    one = self.note(i)
                time.sleep(0.02)
                if one is None:
                    self.texts.pop(i, None)
                    continue
                self.texts[i] = (when, one)
            out.append(self.texts[i][1])
        self.texts = {n["id"]: self.texts[n["id"]] for n in out}
        return out

    def note(self, i: str) -> dict | None:
        notes = self.api.notes
        try:
            n = notes.get(i)
        except (notes_service.NoteNotFound, notes_service.NoteLockedError):
            return None
        if n.is_deleted or n.folder_id == notes_service._TRASH_FOLDER_ID:
            return None
        text, edit = n.text or "", False
        try:
            # With a letter more it goes through every check a real change does.
            note_edit.prepare(notes, i, n.record_change_tag, text + "x")
            edit = not any(ord(c) < 32 and c != "\n" for c in text) and len(text) <= 20000
        except (note_edit.NotEditable, ValueError, notes_service.NotesError):
            pass
        return {"id": i, "title": n.title or "", "text": text, "edit": edit, "edited": seconds(local(n.modified_at)) if n.modified_at else 0}

    # What the widgets want.

    def waiting(self) -> list[Path]:
        return sorted((p for p in self.ops.glob("*.json") if p.stem.isdigit()), key=lambda p: int(p.stem))

    def work(self) -> bool:
        """Do what waits. True if something was done."""
        did = False
        for path in self.waiting():
            number = int(path.stem)
            op = read(path, None)
            if number > self.state["seen"]:
                try:
                    if not isinstance(op, dict):
                        raise Refused("A change could not be read")
                    with self.lock:
                        self.do(number, op)
                    self.desk.rev[op["do"].split("_")[0].replace("event", "events").replace("todo", "todos").replace("note", "notes")] += 1
                except SIGN_IN:
                    raise
                except Refused as e:
                    self.state["problem"] = {"id": number, "text": str(e)}
                except Exception as e:
                    LOG.warning("change %s: %s", op.get("do"), type(e).__name__)
                    self.tried[number] = self.tried.get(number, 0) + 1
                    if temporary(e):
                        return did
                    self.state["problem"] = {"id": number, "text": "iCloud did not accept the change"}
                self.state["seen"] = number
                did = True
                # First what has come of it, then the change goes. Seen twice it is not done twice.
                self.publish()
            path.unlink(missing_ok=True)
        return did

    def do(self, number: int, op: dict) -> None:
        item = self.state["made"].get(op.get("item"), op.get("item"))
        {"todo_add": self.todo_add, "todo_set": self.todo_set, "todo_delete": self.todo_delete, "todo_save": self.todo_save, "event_add": self.event_add, "event_set": self.event_set,
         "event_delete": self.event_delete, "note_set": self.note_set, "note_rich": self.note_rich}[op["do"]](number, item, op)
        LOG.info("%s done", op["do"])

    def made(self, number: int, real: str) -> None:
        self.state["made"] = dict([*self.state["made"].items(), (f"new:{number}", real)][-200:])

    def todo_add(self, number, _item, op) -> None:
        target = self.target_list()
        if target is None:
            raise Refused("There is no list in Reminders")
        service = self.api.reminders
        if self.tried.get(number):
            # The last attempt may have arrived although no answer did.
            for r in service.list_reminders(target, download_assets=False).reminders:
                if r.title == op["text"] and r.created and time.time() - r.created.timestamp() < 900:
                    self.made(number, r.id)
                    self.reminders[r.id] = (r, target)
                    self.state["todos"] = self.todos()
                    return
        due = datetime(op["day"]["y"], op["day"]["m"], op["day"]["d"]) if op.get("day") else None
        r = service.create(target, op["text"], due_date=due, all_day=due is not None)
        self.made(number, r.id)
        self.reminders[r.id] = (service.get(r.id, list_context=target), target)
        self.state["todos"] = self.todos()

    def reminder(self, item: str):
        r, where = self.reminders.get(item) or (self.ticked.get(item) or (None, None))[:2]
        if r is None:
            raise Refused("This reminder is no longer there")
        r = self.api.reminders.get(item, list_context=where)
        if r.deleted:
            raise Refused("This reminder is no longer there")
        if r.recurrence_rule_ids:
            raise Refused("Repeating reminders can only be changed on your iPhone")
        return r, where

    def todo_set(self, _number, item, op) -> None:
        r, where = self.reminder(item)
        if "text" in op:
            r.title = op["text"]
        if "done" in op:
            r.completed = bool(op["done"])
        self.api.reminders.update(r)
        r = self.api.reminders.get(item, list_context=where)
        self.reminders.pop(item, None)
        self.ticked.pop(item, None)
        if r.completed:
            self.ticked[item] = (r, where, date.today())
        else:
            self.reminders[item] = (r, where)
        self.state["todos"] = self.todos()

    def todo_delete(self, _number, item, _op) -> None:
        r, _ = self.reminder(item)
        self.api.reminders.delete(r)
        self.reminders.pop(item, None)
        self.ticked.pop(item, None)
        self.state["todos"] = self.todos()

    def todo_save(self, _number, item, op) -> None:
        """Properties that were changed in the panel and not saved yet when the widgets ended."""
        self.desk.reminders(True)
        try:
            self.desk.reminder_save(item, op["data"])
        except desk.Refused as e:
            raise Refused(str(e)) from None
        self.state["todos"] = self.look_todos(True) or []

    def span(self, op: dict, length: int) -> tuple[datetime, datetime, bool]:
        start, whole = wall(op["start"]), bool(op.get("all_day"))
        if whole:
            start = start.replace(hour=0, minute=0)
            return start, start + timedelta(minutes=max(1440, length // 1440 * 1440)), True
        return start, start + timedelta(minutes=length if 0 < length else 60), False

    def event_add(self, number, _item, op) -> None:
        service = self.api.calendar
        home = next((c["guid"] for c in service.get_calendars() if c.get("isDefault") and not c.get("readOnly")), None)
        if home is None:
            raise Refused("There is no calendar to add this to")
        start, end, whole = self.span(op, 60)
        # The same change has the same id, so it cannot be there twice.
        guid = str(uuid5(NAMESPACE_URL, f"smooth-icloud-{number}")).upper()
        known = bool(self.tried.get(number)) and any(e["guid"] == guid for e in service.get_events(start, end))
        if not known:
            service.add_event(EventObject(home, guid=guid, title=op["title"], start_date=start, end_date=end, all_day=whole))
        self.made(number, f"{home}/{guid}")
        self.state["events"] = self.look_events(True)

    def detail(self, item: str) -> tuple[str, str, dict, dict]:
        home, _, guid = item.partition("/")
        service = self.api.calendar
        params = {**service.default_params, "dsid": service.session.service.data["dsInfo"]["dsid"]}
        try:
            full = service.session.get(f"{service._calendar_event_detail_url}/{home}/{guid}", params=params).json()
        except PyiCloudAPIResponseException as e:
            if str(e.code) == "404":
                raise Refused("This event is no longer there") from None
            raise
        known = next((e for e in self.state["events"] if e["id"] == item), None)
        if known is None or not known["edit"] or not full.get("Event") or full.get("Invitee") or full.get("Recurrence"):
            raise Refused("This event can only be changed on your iPhone")
        return home, guid, params, full

    def event_set(self, _number, item, op) -> None:
        home, guid, params, full = self.detail(item)
        service, event = self.api.calendar, dict(full["Event"][0])
        was = seconds(datetime(*[int(n) for n in event["startDate"][1:6]]))
        start, end, whole = self.span(op, 60 if event.get("allDay") and not op.get("all_day") else int(event.get("duration") or 60))
        if event["title"] == op["title"] and was == seconds(start) and bool(event.get("allDay")) == whole:
            return  # an earlier attempt has arrived
        if event["title"] != op["base"]["title"] or was != op["base"]["start"]:
            raise Refused("This event was changed elsewhere in the meantime")
        shape = EventObject(home, start_date=start, end_date=end)
        event.update(title=op["title"], allDay=whole, duration=shape.duration, tz=None if whole else event.get("tz") or get_localzone_name())
        for k, d, first in (("startDate", start, True), ("localStartDate", start, True), ("endDate", end, False), ("localEndDate", end, False)):
            event[k] = shape.dt_to_list(d, first)
        body = {"Event": event, "Invitee": [], "Alarm": full.get("Alarm", []), "ClientState": {"Collection": [{"guid": home, "ctag": service.get_ctag(home)}]}}
        try:
            service.session.post(f"{service._calendar_refresh_url}/{home}/{guid}", params={**params, "methodOverride": "PUT", "ifMatch": event["etag"]}, json=body)
        except PyiCloudAPIResponseException as e:
            if str(e.code) in ("409", "412"):
                raise Refused("This event was changed elsewhere in the meantime") from None
            raise
        self.state["events"] = self.look_events(True)

    def event_delete(self, _number, item, _op) -> None:
        home, guid, _, _ = self.detail(item)
        self.api.calendar.remove_event(self.api.calendar.get_event_detail(home, guid, as_obj=True))
        self.state["events"] = self.look_events(True)

    def keep(self, i: str, raw: bytes) -> None:
        """The note as it was before a change, the last twenty of each."""
        folder = signin.HOME / "backup" / i
        folder.mkdir(parents=True, exist_ok=True)
        (folder / f"{time.time_ns()}.note").write_bytes(raw)
        for old in sorted(folder.glob("*.note"))[:-20]:
            old.unlink()

    def note_rich(self, _number, item, op) -> None:
        """One that was typed into its panel and not saved yet when the widgets ended."""
        try:
            got = self.desk.note_save(item, op["rich"], op.get("tag") or "", op.get("folder") or "")
            if got.get("again"):
                self.desk.note_save(got["id"], op["rich"], got["tag"])
        except (desk.Refused, notes_service.NoteNotFound, notes_service.NoteLockedError) as e:
            text = note_edit.text_from(op["rich"]).replace(note_edit.OBJECT, "").strip("\n")
            if not text.strip():
                raise Refused(str(e)) from None
            # Nobody has it in front of them any more, so it must not be lost.
            title, _, rest = text.partition("\n")
            self.api.notes.create_note(f"{title.strip()[:80] or 'Note'} (from PC)", rest, folder_id=desk.HOME_FOLDER)
            raise Refused("The note could not be changed. Your text is in a new note ending in (from PC)") from None

    def note_set(self, _number, item, op) -> None:
        notes = self.api.notes
        try:
            n = notes.get(item)
            if (n.text or "") != op["text"]:
                if (n.text or "") != op["base"]:
                    raise notes_service.NoteRevisionConflict("changed")
                note_edit.save(notes, item, n.record_change_tag, op["text"], self.keep)
        except notes_service.NoteRevisionConflict:
            # Neither is lost: the note stays as it is there, and what was typed here becomes one of its own.
            lines = op["text"].strip().split("\n")
            notes.create_note(f"{lines[0].strip()[:80] or 'Note'} (from PC)", "\n".join(lines[1:]).strip("\n"), folder_id=n.folder_id)
            self.texts.pop(item, None)
            self.state["notes"] = self.look_notes(True) or []
            raise Refused("The note was also changed elsewhere. Your text is in a new note ending in (from PC)") from None
        except note_edit.NotEditable as e:
            raise Refused(str(e)) from None
        now = self.note(item)
        self.texts.pop(item, None)
        self.state["notes"] = [now if x["id"] == item and now else x for x in self.state["notes"]]


class Parent:
    """The widgets program. Its handle is kept, so that another program with the same number is not taken for it."""

    def __init__(self, pid: int | None):
        self.k = ctypes.WinDLL("kernel32")
        self.k.OpenProcess.restype = ctypes.c_void_p
        self.k.WaitForSingleObject.argtypes = [ctypes.c_void_p, ctypes.c_uint32]
        self.pid, self.h = pid, pid and self.k.OpenProcess(0x00100000, False, pid)

    def there(self, wait: float) -> bool:
        """Wait that long, or until it ends."""
        if self.pid is None:
            time.sleep(wait)
            return True
        return bool(self.h) and self.k.WaitForSingleObject(self.h, int(wait * 1000)) == 0x102


def rest() -> None:
    """Most of what was loaded at the start is never looked at again. Windows can have that memory."""
    gc.collect()
    k = ctypes.WinDLL("kernel32")
    k.GetCurrentProcess.restype = ctypes.c_void_p
    k.SetProcessWorkingSetSize.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t]
    k.SetProcessWorkingSetSize(k.GetCurrentProcess(), ctypes.c_size_t(-1).value, ctypes.c_size_t(-1).value)


def main() -> int:
    PLACE.mkdir(parents=True, exist_ok=True)
    signin.HOME.mkdir(parents=True, exist_ok=True)
    handler = logging.handlers.RotatingFileHandler(signin.HOME / "bridge.log", maxBytes=200_000, backupCount=1, encoding="utf-8")
    handler.setFormatter(logging.Formatter("%(asctime)s %(message)s"))
    LOG.addHandler(handler)
    LOG.setLevel(logging.INFO)
    # One for these widgets; a test has a place of its own.
    lock = open(PLACE / "bridge.lock", "w")
    parent = Parent(int(sys.argv[sys.argv.index("--parent") + 1]) if "--parent" in sys.argv else None)
    # When the widgets start again the last helper may need a moment to go.
    for _ in range(40):
        try:
            msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
            break
        except OSError:
            time.sleep(0.5)
    else:
        return 0
    bridge, look, again, signed_out = None, 0.0, 0.0, False
    busy, gone = desk.serve(lambda: bridge.desk if bridge else None, *TALK, lambda: signed_out) if TALK else (list, list)
    LOG.info("started")
    while parent.there(0.4) and not gone():
        now = time.monotonic()
        try:
            if bridge is None and now >= again:
                again = now + 30
                api = signin.resume()
                signed_out = api is None
                if signed_out:
                    state = Bridge(None)
                    if state.state["status"] != "signin":
                        state.state["status"] = "signin"
                        state.publish()
                else:
                    bridge, look = Bridge(api), 0.0
                    bridge.state["status"] = "ok"
            if bridge and now >= again and bridge.waiting():
                again = now if bridge.work() and not bridge.waiting() else now + 15
            if bridge and (now >= look or bridge.look_now):
                bridge.look_now = False
                look = now + EVERY
                bridge.refresh()
                bridge.publish()
                if bridge.desk.token is None:  # the whole list takes a while the first time, so it is there before it is asked for
                    with bridge.lock:
                        bridge.desk.scan()
                    rest()
        except SIGN_IN as e:
            LOG.warning("sign-in needed: %s", type(e).__name__)
            if bridge:
                bridge.state["status"] = "signin"
                bridge.publish()
            bridge, again, signed_out = None, now + 30, True
        except Exception as e:
            LOG.warning("%s", type(e).__name__)
            look = again = now + 20
    # What was asked last still gets to Apple.
    for _ in range(75):
        if not busy():
            break
        time.sleep(0.2)
    LOG.info("ended")
    return 0


if __name__ == "__main__":
    sys.exit(main())
