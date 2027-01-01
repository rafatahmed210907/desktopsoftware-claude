"""What the panels of the widgets can ask for: the whole calendar, all notes and all reminders, with everything about them.

It lives in the helper, so that only one program uses the Apple session. The widgets start the helper and talk to it through its
input and output (`serve`), which nobody else can reach. Texts are never written to the log.
"""

from __future__ import annotations

import base64
import json
import logging
import os
import threading
import time
from calendar import monthrange
from datetime import date, datetime, timedelta
from html.parser import HTMLParser
from uuid import uuid4
from zoneinfo import ZoneInfo

from pyicloud.exceptions import PyiCloudAPIResponseException
from pyicloud.services.calendar import EventObject
from pyicloud.services.notes import service as S
from pyicloud.services.notes.models.cloudkit import CKRecord
from pyicloud.services.reminders.models import domain as R
from tzlocal import get_localzone_name

import note_edit

LOG = logging.getLogger("bridge")
TRASH = S._TRASH_FOLDER_ID
HOME_FOLDER = "DefaultFolder-CloudKit"
ELSEWHERE = "This was changed elsewhere in the meantime. Open it again to see it"


class Refused(Exception):
    """Not possible. The text is for the user."""


def stamp(d: datetime) -> str:
    return d.strftime("%Y-%m-%dT%H:%M")


def moment(s: str) -> datetime:
    return datetime.fromisoformat(s).replace(tzinfo=None, second=0, microsecond=0)


def apple(v) -> datetime:
    return datetime(*[int(n) for n in v[1:6]])


def here(d: datetime) -> datetime:
    return d.astimezone().replace(tzinfo=None) if d.tzinfo else d


# Repeating.

FREQ = ("daily", "weekly", "monthly", "yearly")
DAYS = ("MO", "TU", "WE", "TH", "FR", "SA", "SU")
KNOWN_RULE = {"guid", "pGuid", "freq", "interval", "count", "until", "weekDays", "weekStart", "recurrenceMasterStartDate", "recurrenceMasterEndDate", "localizedRecurrenceRuleDisplayString"}


def months_on(d: datetime, n: int) -> datetime | None:
    y, m = divmod(d.year * 12 + d.month - 1 + n, 12)
    return d.replace(year=y, month=m + 1) if d.day <= monthrange(y, m + 1)[1] else None


def following(d: datetime, freq: int, interval: int, weekdays: set[int]) -> datetime:
    """The next time after `d` for a rule as the panels can make them. Weekdays from 0, Monday."""
    if freq == 4:
        return d + timedelta(hours=interval)
    if freq == 0:
        return d + timedelta(days=interval)
    if freq == 1:
        if not weekdays:
            return d + timedelta(weeks=interval)
        monday = d - timedelta(days=d.weekday())
        later = [w for w in sorted(weekdays) if w > d.weekday()]
        return monday + timedelta(days=later[0]) if later else monday + timedelta(weeks=interval, days=min(weekdays))
    for k in range(1, 60):
        n = months_on(d, k * interval * (12 if freq == 3 else 1))
        if n:
            return n
    raise Refused("The next date of this reminder could not be found")


class Rows(HTMLParser):
    """The words in the cells of each table of a page."""

    def __init__(self):
        super().__init__()
        self.tables: list[list[list[str]]] = []
        self.open = False

    def handle_starttag(self, tag, attrs):
        if tag == "table":
            self.tables.append([])
        elif tag == "tr" and self.tables:
            self.tables[-1].append([])
        elif tag in ("td", "th") and self.tables and self.tables[-1]:
            self.tables[-1][-1].append("")
            self.open = True
        elif tag in ("br", "div", "p") and self.open and self.tables[-1][-1][-1]:
            self.tables[-1][-1][-1] += "\n"

    def handle_endtag(self, tag):
        if tag in ("td", "th"):
            self.open = False

    def handle_data(self, data):
        if self.open:
            self.tables[-1][-1][-1] += data


class Desk:
    def __init__(self, bridge):
        self.bridge, self.api, self.lock = bridge, bridge.api, bridge.lock
        self.rev = {"events": 0, "todos": 0, "notes": 0}
        self.index: dict[str, dict] = {}
        self.folders: dict[str, dict] = {}
        self.pins: dict[str, bool] = {}
        self.token: str | None = None
        self.failed = 0
        # An event that was sent and not answered: what was asked for, and its id.
        self.open: tuple[str, str] | None = None
        self.lists: dict = {}
        self.items: dict[str, R.Reminder] = {}

    def call(self, name: str, args: dict):
        if name not in ACTIONS:
            raise Refused("Unknown request")
        if name == "changes":  # asked every few seconds, and answered also while something else takes long
            return self.rev
        if name == "objects":  # pictures take a while, and the rest need not wait for them
            return self.objects(**args)
        with self.lock:
            out = getattr(self, name)(**args)
        if ACTIONS[name]:
            # The cards on the desktop should show it at once.
            self.bridge.look_now = True
        return out

    def changes(self):
        return self.rev

    # Calendar.

    def params(self) -> dict:
        c = self.api.calendar
        return {**c.default_params, "dsid": c.session.service.data["dsInfo"]["dsid"]}

    def calendars(self) -> list[dict]:
        self.known = {c["guid"]: c for c in self.api.calendar.get_calendars()}
        rows = [{"id": g, "title": c.get("title") or "", "color": c.get("color") or "#888888", "edit": not c.get("readOnly"), "main": bool(c.get("isDefault")), "order": c.get("order") or 0} for g, c in self.known.items()]
        return sorted(rows, key=lambda c: c["order"])

    def times(self, e: dict) -> tuple[datetime, datetime]:
        start = apple(e.get("localStartDate") or e["startDate"])
        if e.get("allDay"):
            start = start.replace(hour=0, minute=0)
            return start, start + timedelta(days=max(1, round(int(e.get("duration") or 1440) / 1440)))
        end = apple(e.get("localEndDate") or e["endDate"])
        return start, max(start, end)

    def short(self, e: dict) -> dict:
        start, end = self.times(e)
        return {"id": f"{e['pGuid']}/{e['guid']}", "cal": e["pGuid"], "title": e.get("title") or "", "place": e.get("location") or "", "start": stamp(start), "end": stamp(end), "all_day": bool(e.get("allDay")),
                "repeats": bool(e.get("recurrence") or "__" in e["guid"])}

    def events(self, first: str, last: str) -> list[dict]:
        raw = self.api.calendar.refresh_client(moment(first), moment(last))
        out = []
        for e in raw.get("Event") or []:
            try:
                out.append(self.short(e))
            except (KeyError, TypeError, ValueError):
                continue
        return out

    def full(self, item: str) -> tuple[str, str, dict]:
        home, _, guid = item.partition("/")
        c = self.api.calendar
        try:
            full = c.session.get(f"{c._calendar_event_detail_url}/{home}/{guid}", params=self.params()).json()
        except PyiCloudAPIResponseException as e:
            if str(e.code) == "404":
                raise Refused("This event is no longer there") from None
            raise
        if not full.get("Event"):
            raise Refused("This event is no longer there")
        return home, guid, full

    @staticmethod
    def before(a: dict) -> int | None:
        """Minutes before the start; after it they are negative. None for an alert of another kind."""
        m = a.get("measurement")
        if a.get("isLocationBased") or not isinstance(m, dict):
            return None
        n = (((int(m.get("weeks") or 0) * 7 + int(m.get("days") or 0)) * 24 + int(m.get("hours") or 0)) * 60) + int(m.get("minutes") or 0)
        return n if m.get("before") else -n

    def why_not(self, home: str, full: dict) -> str:
        e = full["Event"][0]
        if e.get("readOnly") or self.known.get(home, {}).get("readOnly"):
            return "This calendar can only be read."
        if full.get("Invitee") or e.get("invitees"):
            return "This event has guests. Apple writes to them about changes, so it can only be changed on your iPhone or on icloud.com."
        if e.get("hasAttachments"):
            return "This event has attachments, so it can only be changed on your iPhone or on icloud.com."
        return ""

    def event(self, id: str) -> dict:
        if not hasattr(self, "known"):
            self.calendars()
        home, _, full = self.full(id)
        e = full["Event"][0]
        out = self.short(e)
        rule = (full.get("Recurrence") or [None])[0]
        repeat = None
        if rule:
            until = rule.get("until")
            repeat = {"freq": rule.get("freq"), "interval": int(rule.get("interval") or 1), "count": rule.get("count") or 0, "until": apple(until).strftime("%Y-%m-%d") if until else "", "days": rule.get("weekDays") or [],
                      "odd": bool(set(rule) - KNOWN_RULE) or rule.get("freq") not in FREQ, "text": rule.get("localizedRecurrenceRuleDisplayString") or ""}
        guests = [{"name": g.get("commonName") or g.get("email") or "", "status": g.get("inviteeStatus") or "", "host": bool(g.get("isOrganizer"))} for g in full.get("Invitee") or []]
        out.update(url=e.get("url") or "", notes=e.get("description") or "", free=bool(e.get("transparent")), etag=e["etag"], alerts=[self.before(a) for a in full.get("Alarm") or []], repeat=repeat, guests=guests,
                   why=self.why_not(home, full), tz=e.get("tz") or "")
        return out

    def rule(self, want: dict | None, guid: str) -> list[dict]:
        if not want:
            return []
        freq = want.get("freq")
        if freq not in FREQ:
            raise Refused("This kind of repeat is not known")
        # Of an occurrence the series is meant.
        series = guid.split("__")[0]
        out = {"guid": f"{series}*MME-RID", "pGuid": series, "freq": freq, "interval": min(max(int(want.get("interval") or 1), 1), 999)}
        days = [d for d in DAYS if d in (want.get("days") or [])]
        if freq == "weekly" and days:
            out["weekDays"] = days
        if want.get("count"):
            out["count"] = min(max(int(want["count"]), 1), 999)
        elif want.get("until"):
            d = date.fromisoformat(want["until"])
            out["until"] = [int(d.strftime("%Y%m%d")), d.year, d.month, d.day, 23, 59, 1439]
        return [out]

    @staticmethod
    def alarm(minutes: int, guid: str) -> dict:
        left, m = abs(int(minutes)), {"before": minutes > 0}
        for k, size in (("weeks", 10080), ("days", 1440), ("hours", 60), ("minutes", 1)):
            m[k], left = divmod(left, size)
        return {"guid": f"{guid}:{uuid4()}", "pGuid": guid, "messageType": "message", "isLocationBased": False, "measurement": {**m, "seconds": 0}}

    def tags(self, *homes: str) -> dict:
        return {"Collection": [{"guid": h, "ctag": self.api.calendar.get_ctag(h)} for h in homes]}

    def send(self, home: str, guid: str, scope: str, body: dict, method: str | None, etag: str | None) -> None:
        c, p = self.api.calendar, self.params()
        if method:
            p.update(methodOverride=method, ifMatch=etag)
        try:
            c.session.post(f"{c._calendar_refresh_url}/{home}/{guid}{'/' + scope if scope else ''}", params=p, json=body)
        except PyiCloudAPIResponseException as e:
            if str(e.code) in ("409", "412"):
                raise Refused(ELSEWHERE) from None
            raise

    def put_times(self, event: dict, home: str, start: datetime, end: datetime, whole: bool) -> None:
        if whole:
            start, end = (d.replace(hour=0, minute=0) for d in (start, end))
            end = max(end, start + timedelta(days=1))
        if end <= start:
            raise Refused("The end must be after the start")
        shape = EventObject(home, start_date=start, end_date=end)
        event.update(allDay=whole, duration=shape.duration, tz=None if whole else get_localzone_name())
        for k, d, first in (("startDate", start, True), ("localStartDate", start, True), ("endDate", end, False), ("localEndDate", end, False)):
            event[k] = shape.dt_to_list(d, first)

    def event_save(self, id: str | None, data: dict, scope: str = "", etag: str = "") -> dict:
        """`data`: title, place, url, notes, free, all_day, start, end, cal, alerts, repeat. Scope for a repeating one: this, future, all."""
        if not hasattr(self, "known"):
            self.calendars()
        target = data["cal"]
        if self.known.get(target, {"readOnly": True}).get("readOnly"):
            raise Refused("This calendar can only be read")
        start, end, whole = moment(data["start"]), moment(data["end"]), bool(data["all_day"])
        if id is None:
            # Asked once more because no answer came, it may be there already.
            asked = json.dumps(data, sort_keys=True)
            if self.open and self.open[0] == asked and self.copied(self.open[1]):
                new = self.open[1]
            else:
                new = self.create(target, data, start, end, whole, asked)
            self.open = None
            return {"id": new}
        home, guid, full = self.full(id)
        why = self.why_not(home, full)
        if why:
            raise Refused(why)
        event = dict(full["Event"][0])
        if etag and event["etag"] != etag:
            raise Refused(ELSEWHERE)
        repeats = bool(full.get("Recurrence"))
        scope = scope if repeats and scope in ("this", "future", "all") else ("all" if repeats else "")
        was = self.event(id)
        if target != home:
            if scope not in ("", "all"):
                raise Refused("A repeating event can only go to another calendar as a whole")
            return {"id": self.move(was, home, guid, event, target, data, start, end, whole)}
        event.update(title=data["title"].strip() or "New Event", location=data["place"], url=data["url"], description=data["notes"], transparent=bool(data["free"]))
        moved = (stamp(start), stamp(end), whole) != (was["start"], was["end"], was["all_day"])
        rule_changed = self.normal(data.get("repeat")) != self.normal(was["repeat"]) and scope != "this"
        old_start = moment(was["start"])
        if scope == "all":
            # Of a series the first day counts, not the one that was clicked.
            first, last = apple(event["masterStartDate"]), apple(event["masterEndDate"])
            if moved:
                foreign = not was["all_day"] and event.get("tz") not in (None, "", get_localzone_name())
                picky = full["Recurrence"][0].get("weekDays") or set(full["Recurrence"][0]) - KNOWN_RULE
                if foreign or (start.date() != old_start.date() and picky and not rule_changed):
                    raise Refused("The days of this series cannot be moved together. Change only this event or the future ones")
                new = datetime.combine(first.date(), start.time()) + (start.date() - old_start.date())
                self.put_times(event, home, new, new + (end - start), whole)
            else:
                for k, v in (("startDate", "masterStartDate"), ("localStartDate", "masterStartDate"), ("endDate", "masterEndDate"), ("localEndDate", "masterEndDate")):
                    event[k] = event[v]
                del first, last
        elif moved:
            self.put_times(event, home, start, end, whole)
        alarms = full.get("Alarm") or []
        if data["alerts"] != was["alerts"]:
            kept = [a for a in alarms if self.before(a) is None]
            alarms = kept + [self.alarm(m, guid) for m in dict.fromkeys(m for m in data["alerts"] if m is not None)]
        event["alarms"] = [a["guid"] for a in alarms]
        rules = full.get("Recurrence") or []
        if rule_changed:
            rules = self.rule(data.get("repeat"), guid)
            if rules:
                event.update(recurrence=rules[0]["guid"], recurrenceMaster=True)
            else:
                event.pop("recurrence", None)
                event["recurrenceMaster"] = False
        self.send(home, guid, scope, {"Event": event, "Invitee": [], "Alarm": alarms, "Recurrence": rules, "ClientState": self.tags(home)}, "PUT", event["etag"])
        return {"id": id if not scope and not rules else None}

    @staticmethod
    def normal(r: dict | None):
        if not r:
            return None
        return r.get("freq"), int(r.get("interval") or 1), int(r.get("count") or 0), (r.get("until") or "") if not r.get("count") else "", tuple(d for d in DAYS if d in (r.get("days") or [])) if r.get("freq") == "weekly" else ()

    def create(self, home: str, data: dict, start: datetime, end: datetime, whole: bool, asked: str = "") -> str:
        if whole:
            start, end = (d.replace(hour=0, minute=0) for d in (start, end))
            end = max(end, start + timedelta(days=1))
        if end <= start:
            raise Refused("The end must be after the start")
        shape = EventObject(home, title=data["title"].strip() or "New Event", start_date=start, end_date=end, all_day=whole, location=data["place"])
        body = shape.request_data
        event = body["Event"]
        event.update(url=data["url"], description=data["notes"], transparent=bool(data["free"]))
        if whole:
            event["tz"] = None
        alarms = [self.alarm(m, shape.guid) for m in dict.fromkeys(m for m in data["alerts"] if m is not None)]
        event["alarms"] = [a["guid"] for a in alarms]
        rules = self.rule(data.get("repeat"), shape.guid)
        if rules:
            event.update(recurrence=rules[0]["guid"], recurrenceMaster=True)
        if asked:
            self.open = asked, f"{home}/{shape.guid}"
        self.send(home, shape.guid, "", {**body, "Alarm": alarms, "Recurrence": rules, "ClientState": self.tags(home)}, None, None)
        return f"{home}/{shape.guid}"

    def move(self, was: dict, home: str, guid: str, event: dict, target: str, data: dict, start: datetime, end: datetime, whole: bool) -> str:
        """Apple does not take an event from one calendar into another: a copy is made, and only when it is there the first one goes."""
        if was["repeat"]:
            if was["repeat"]["odd"] or None in was["alerts"]:
                raise Refused("This series can only go to another calendar on your iPhone")
            first = apple(event["masterStartDate"])
            length, shift = end - start, start.date() - moment(was["start"]).date()
            start = datetime.combine(first.date(), start.time() if not whole else datetime.min.time()) + shift
            end = start + length
        elif None in was["alerts"]:
            raise Refused("This event can only go to another calendar on your iPhone")
        new = self.create(target, data, start, end, whole)
        if not self.copied(new):
            raise Refused("The copy in the other calendar could not be found. The event is still in the first one")
        self.remove(home, guid, "all" if was["repeat"] else "", event["etag"])
        return new

    def copied(self, new: str) -> bool:
        home, _, guid = new.partition("/")
        c = self.api.calendar
        try:
            return bool(c.session.get(f"{c._calendar_event_detail_url}/{home}/{guid}", params=self.params()).json().get("Event"))
        except PyiCloudAPIResponseException:
            return False

    def remove(self, home: str, guid: str, scope: str, etag: str) -> None:
        self.send(home, guid, scope, {"Event": {}, "ClientState": self.tags(home)}, "DELETE", etag)

    def event_delete(self, id: str, scope: str = "") -> None:
        home, guid, full = self.full(id)
        why = self.why_not(home, full)
        if why:
            raise Refused(why)
        repeats = bool(full.get("Recurrence"))
        self.remove(home, guid, (scope if scope in ("this", "future", "all") else "this") if repeats else "", full["Event"][0]["etag"])

    # Reminders.

    def reminder_lists(self) -> list[dict]:
        rows = []
        self.lists = {}
        for x in self.api.reminders.lists():
            if x.deleted or x.is_group:
                continue
            self.lists[x.id] = x
            color = "#0a84ff"
            try:
                c = json.loads(x.color or "{}")
                if all(isinstance(c.get(k), (int, float)) for k in ("red", "green", "blue")):
                    color = "#" + "".join(f"{round(min(max(c[k], 0), 1) * 255):02x}" for k in ("red", "green", "blue"))
            except ValueError:
                pass
            rows.append({"id": x.id, "title": x.title, "color": color})
        return rows

    def reminders(self, done: bool = False) -> list[dict]:
        if not self.lists:
            self.reminder_lists()
        out = []
        for x in self.lists.values():
            got = self.api.reminders.list_reminders(x, include_completed=done, download_assets=False)
            for r in got.reminders:
                if r.deleted:
                    continue
                self.items[r.id] = r
                out.append(self.row(r, x.id, got))
        return out

    @staticmethod
    def raw(i: str) -> str:
        return i.rpartition("/")[2].upper()

    def row(self, r: R.Reminder, where: str, got) -> dict:
        def of(pool, ids):
            by = {self.raw(k): v for k, v in pool.items()}
            return [by[self.raw(i)] for i in ids if self.raw(i) in by]

        due = ""
        if r.due_date:
            due = r.due_date.strftime("%Y-%m-%d") if r.all_day else stamp(here(r.due_date))
        rule = next(iter(of(got.recurrence_rules, r.recurrence_rule_ids)), None)
        alarms = of(got.alarms, r.alarm_ids)
        triggers = of(got.triggers, [a.trigger_id for a in alarms])
        url = next((a for a in of(got.attachments, r.attachment_ids) if isinstance(a, R.URLAttachment)), None)
        return {"id": r.id, "list": where, "title": r.title, "notes": r.desc or "", "done": r.completed, "done_at": stamp(here(r.completed_date)) if r.completed_date else "", "due": due, "all_day": bool(r.all_day) or not due,
                "priority": r.priority, "flagged": r.flagged, "tags": [h.name for h in of(got.hashtags, r.hashtag_ids)], "url": url.url if url else "", "repeat": self.show_rule(rule), "parent": r.parent_reminder_id or "",
                "early": [{"n": -a.count, "unit": a.unit.name.lower()} for a in r.early_reminders], "places": [{"title": t.title or t.address, "leaving": t.proximity == R.Proximity.LEAVING} for t in triggers if isinstance(t, R.LocationTrigger)],
                "urgent": bool(r.urgent and r.urgent.enabled), "pictures": sum(isinstance(a, R.ImageAttachment) for a in of(got.attachments, r.attachment_ids)), "edit": not r.undecodable_text_fields,
                "created": stamp(here(r.created)) if r.created else ""}

    @staticmethod
    def show_rule(rule) -> dict | None:
        if rule is None:
            return None
        odd = bool(rule.frequency_invalid or rule.days_of_the_month or rule.months_of_the_year or rule.weeks_of_the_year or rule.days_of_the_year or rule.set_positions or any(d.week_number for d in rule.days_of_the_week))
        # Apple counts the days from Sunday, 1.
        return {"freq": ("daily", "weekly", "monthly", "yearly", "hourly")[int(rule.frequency)], "interval": rule.interval, "count": rule.occurrence_count, "days": [DAYS[(d.day_of_the_week - 2) % 7] for d in rule.days_of_the_week], "odd": odd}

    def fetch(self, id: str) -> tuple[R.Reminder, object]:
        known = self.items.get(id)
        where = self.lists.get(known.list_id) if known else None
        if where is None:
            raise Refused("This reminder is no longer there")
        r = self.api.reminders.get(id, list_context=where)
        if r.deleted:
            raise Refused("This reminder is no longer there")
        return r, where

    def one(self, id: str) -> dict:
        """As it is in iCloud now."""
        r, where = self.fetch(id)
        self.items[id] = r
        s = self.api.reminders
        pairs = s.alarms_for(r) if r.alarm_ids else []

        class Got:
            recurrence_rules = {x.id: x for x in (s.recurrence_rules_for(r) if r.recurrence_rule_ids else [])}
            hashtags = {x.id: x for x in (s.tags_for(r) if r.hashtag_ids else [])}
            attachments = {x.id: x for x in (s.attachments_for(r) if r.attachment_ids else [])}
            alarms = {p.alarm.id: p.alarm for p in pairs}
            triggers = {p.trigger.id: p.trigger for p in pairs if p.trigger}

        return self.row(r, where.id, Got)

    @staticmethod
    def put_due(r: R.Reminder, due: str) -> None:
        if not due:
            r.due_date, r.all_day = None, False
        elif "T" in due:
            zone = get_localzone_name()
            r.due_date, r.all_day, r.time_zone = moment(due).replace(tzinfo=ZoneInfo(zone)), False, zone
        else:
            r.due_date, r.all_day, r.time_zone = datetime.fromisoformat(due), True, None

    def reminder_save(self, id: str | None, data: dict) -> dict:
        if id is not None:
            return self.change(id, data)
        if not self.lists:
            self.reminder_lists()
        if not data["title"].strip():
            raise Refused("A reminder needs a title")
        target = self.lists.get(data["list"])
        if target is None:
            raise Refused("This list is no longer there")
        made = self.api.reminders.create(target, data["title"].strip(), parent_reminder_id=data.get("parent") or None, flagged=bool(data.get("flagged")))
        self.items[made.id] = made.model_copy(update={"list_id": target.id})
        # It is there now. Were the rest to fail as a whole, it would be made twice.
        for k in [k for k in data if k not in ("title", "list", "parent", "flagged")]:
            try:
                self.change(made.id, {k: data[k]})
            except Refused:
                raise
            except Exception as e:  # noqa: BLE001
                LOG.warning("%s of a new reminder: %s", k, type(e).__name__)
        return self.one(made.id)

    def change(self, id: str, data: dict) -> dict:
        """Only the properties in `data` are changed: title, notes, due, priority, flagged, tags, url, repeat, early, list."""
        s = self.api.reminders
        if not self.lists:
            self.reminder_lists()
        if "title" in data and not data["title"].strip():
            raise Refused("A reminder needs a title")
        r, where = self.fetch(id)
        if any(k in data for k in ("title", "notes", "due", "priority", "flagged")):
            if "title" in data:
                r.title = data["title"].strip()
            if "notes" in data:
                r.desc = data["notes"]
            if "priority" in data:
                r.priority = int(data["priority"]) if int(data["priority"]) in (0, 1, 5, 9) else 0
            if "flagged" in data:
                r.flagged = bool(data["flagged"])
            if "due" in data:
                self.put_due(r, data["due"])
            s.update(r)
            if "due" in data and "T" in data["due"]:
                r, where = self.fetch(id)
                # Apple devices ring only if there is an alarm besides the date.
                if not any(isinstance(p.trigger, R.DateTrigger) for p in (s.alarms_for(r) if r.alarm_ids else [])):
                    s.add_date_alarm(r)
        if "tags" in data:
            r, where = self.fetch(id)
            want = {t.strip().lstrip("#").replace(" ", "_"): None for t in data["tags"] if t.strip().lstrip("#")}
            there = s.tags_for(r) if r.hashtag_ids else []
            for h in there:
                if h.name not in want:
                    s.delete_hashtag(r, h)
            for name in want:
                if name not in {h.name for h in there}:
                    s.create_hashtag(r, name)
        if "url" in data:
            r, where = self.fetch(id)
            old = next((a for a in (s.attachments_for(r) if r.attachment_ids else []) if isinstance(a, R.URLAttachment)), None)
            url = data["url"].strip()
            if url and "://" not in url:
                url = "https://" + url
            if old and not url:
                s.delete_attachment(r, old)
            elif old and url != old.url:
                s.update_attachment(old, url=url)
            elif url and not old:
                s.create_url_attachment(r, url)
        if "repeat" in data:
            r, where = self.fetch(id)
            old, want = (s.recurrence_rules_for(r) if r.recurrence_rule_ids else []), data["repeat"]
            if want and not r.due_date:
                raise Refused("A repeating reminder needs a date")
            if want and self.show_rule(next(iter(old), None)) != want:
                days = [R.RecurrenceDayOfWeek(day_of_the_week=(DAYS.index(d) + 1) % 7 + 1) for d in want.get("days") or [] if d in DAYS] if want["freq"] == "weekly" else []
                values = {"frequency": R.RecurrenceFrequency(("daily", "weekly", "monthly", "yearly", "hourly").index(want["freq"])), "interval": max(1, int(want.get("interval") or 1)), "occurrence_count": max(0, int(want.get("count") or 0)),
                          "days_of_the_week": days}
                if old:
                    s.update_recurrence_rule(old[0], **values, days_of_the_month=[], months_of_the_year=[], weeks_of_the_year=[], days_of_the_year=[], set_positions=[])
                else:
                    s.create_recurrence_rule(r, **values)
            elif not want:
                for x in old:
                    s.delete_recurrence_rule(r, x)
        if "early" in data:
            r, where = self.fetch(id)
            s.set_early_reminders(r, [R.EarlyReminder(count=-abs(int(a["n"])), unit=R.EarlyReminderUnit[a["unit"].upper()]) for a in data["early"] if int(a["n"])])
        if data.get("list") and data["list"] != where.id:
            target = self.lists.get(data["list"])
            if target is None:
                raise Refused("This list is no longer there")
            r, where = self.fetch(id)
            s.move(r, target)
            self.items[id] = r.model_copy(update={"list_id": target.id})
        return self.one(id)

    def reminder_done(self, id: str, done: bool) -> dict:
        s = self.api.reminders
        r, where = self.fetch(id)
        if done and r.recurrence_rule_ids:
            rule = next(iter(s.recurrence_rules_for(r)), None)
            shown = self.show_rule(rule)
            if rule is None or shown["odd"] or rule.occurrence_count or not r.due_date:
                raise Refused("This repeating reminder can only be ticked on your iPhone")
            due = r.due_date.replace(tzinfo=None) if r.all_day else here(r.due_date)
            # It goes on to the next date that has not passed, and one that is done stays behind.
            now = datetime.combine(date.today(), datetime.min.time()) if r.all_day else datetime.now()
            new = following(due, int(rule.frequency), rule.interval, {DAYS.index(d) for d in shown["days"]})
            while new < now:
                new = following(new, int(rule.frequency), rule.interval, {DAYS.index(d) for d in shown["days"]})
            s.create(where, r.title, r.desc or "", completed=True, due_date=r.due_date, all_day=r.all_day, priority=r.priority, time_zone=r.time_zone)
            self.put_due(r, new.strftime("%Y-%m-%d") if r.all_day else stamp(new))
            s.update(r)
        else:
            r.completed = bool(done)
            if not done:
                r.completed_date = None
            s.update(r)
        return self.one(id)

    def reminder_delete(self, id: str) -> None:
        r, _ = self.fetch(id)
        self.api.reminders.delete(r)
        self.items.pop(id, None)

    # Notes.

    def scan(self) -> None:
        """Folders, notes and pins: everything at first, then only what has changed since."""
        try:
            self.look()
            self.failed = 0
        except Exception:
            # Apple forgets after a while where somebody was. Then everything is read once more.
            self.failed += 1
            if self.failed > 1:
                self.token = None
            raise

    def look(self) -> None:
        notes = self.api.notes
        fields = [*notes._coerce_keys([S.NotesDesiredKey.TITLE_ENCRYPTED, S.NotesDesiredKey.SNIPPET_ENCRYPTED, S.NotesDesiredKey.MODIFICATION_DATE, S.NotesDesiredKey.DELETED, S.NotesDesiredKey.FOLDER]), "ParentFolder", "IsPinned", "Note"]
        token = self.token
        if token is None:
            self.index, self.folders, self.pins = {}, {}, {}
        for zone in notes._raw.changes(zone_req=S.CKZoneChangesZoneReq(zoneID=S.NOTES_ZONE, desiredRecordTypes=["Note", "PasswordProtectedNote", "Folder", "Note_UserSpecific"], desiredKeys=fields, syncToken=token, reverse=False)):
            for r in zone.records:
                if not isinstance(r, CKRecord):
                    gone = getattr(r, "recordName", None)
                    self.index.pop(gone, None)
                    self.folders.pop(gone, None)
                    continue
                get = r.fields.get_value
                if r.recordType == "Folder":
                    if r.deleted or get("Deleted"):
                        self.folders.pop(r.recordName, None)
                        continue
                    parent = getattr(get("ParentFolder"), "recordName", None)
                    self.folders[r.recordName] = {"id": r.recordName, "title": notes._decode_encrypted(get("TitleEncrypted")) or "", "parent": parent or "", "tag": r.recordChangeTag}
                elif r.recordType == "Note_UserSpecific":
                    self.pins[getattr(get("Note"), "recordName", "")] = bool(get("IsPinned"))
                elif r.deleted or get("Deleted"):
                    self.index.pop(r.recordName, None)
                else:
                    when = get("ModificationDate")
                    self.index[r.recordName] = {"id": r.recordName, "title": notes._decode_encrypted(get("TitleEncrypted")) or "", "snippet": notes._decode_encrypted(get("SnippetEncrypted")) or "",
                                                "folder": notes._extract_folder_id(r) or "", "edited": stamp(here(when)) if when else "", "locked": r.recordType == "PasswordProtectedNote"}
            if zone.syncToken:
                self.token = str(zone.syncToken)

    def notes_list(self) -> dict:
        self.scan()
        names = {HOME_FOLDER: "Notes", TRASH: "Recently Deleted"}
        folders = [{**f, "title": names.get(f["id"]) or f["title"], "fixed": f["id"] in names} for f in self.folders.values()]
        for i, name in names.items():
            if i not in self.folders:
                folders.append({"id": i, "title": name, "parent": "", "tag": "", "fixed": True})
        return {"folders": folders, "home": HOME_FOLDER, "trash": TRASH, "notes": sorted(({**n, "pinned": self.pins.get(n["id"], False)} for n in self.index.values()), key=lambda n: n["edited"], reverse=True)}

    def note(self, id: str) -> dict:
        notes, why = self.api.notes, ""
        record = notes._lookup_note_record(id, require_single=True)
        if record.recordType == "PasswordProtectedNote":
            return {"id": id, "tag": "", "why": "This note is locked. It can only be opened on your iPhone.", "rich": []}
        try:
            _, folder = note_edit.writable(notes, id, None, True)
            if folder == TRASH:
                why = "This note is in Recently Deleted. Recover it to change it."
        except note_edit.NotEditable as e:
            why = str(e) + "."
        try:
            rich = note_edit.paragraphs(note_edit.body_of(record))
        except note_edit.NotEditable as e:
            text = notes.get(id).text or ""
            rich, why = [{"s": "body", "n": 0, "c": False, "r": [{"t": line}] if line else []} for line in text.split("\n")], why or str(e) + "."
        when = record.fields.get_value("ModificationDate")
        return {"id": id, "tag": record.recordChangeTag, "why": why, "rich": rich, "edited": stamp(here(when)) if when else ""}

    def note_save(self, id: str | None, rich: list, tag: str = "", folder: str = "") -> dict:
        notes = self.api.notes
        text = note_edit.text_from(rich)
        if not text.strip():
            raise Refused("An empty note is not saved")
        fresh = id is None
        if fresh:
            title, _, rest = text.strip("\n").partition("\n")
            got = notes.create_note(title.strip()[:200] or "New Note", rest, folder_id=folder or HOME_FOLDER)
            id, tag = got.id, got.record_change_tag
        try:
            return {"id": id, "tag": note_edit.save(notes, id, tag, None, self.bridge.keep, rich)}
        except S.NoteRevisionConflict:
            record, at = note_edit.writable(notes, id, None, True)
            try:
                # It is what was saved here before, and only the answer was lost.
                if note_edit.edit(note_edit.body_of(record), None, rich) is None:
                    return {"id": id, "tag": record.recordChangeTag}
            except note_edit.NotEditable:
                pass
            # Neither is lost: what was written here becomes a note of its own.
            title, _, rest = text.strip("\n").partition("\n")
            plain = (title.strip()[:80] or "Note") + " (from PC)"
            got = notes.create_note(plain, rest.replace(note_edit.OBJECT, ""), folder_id=HOME_FOLDER if at == TRASH else at)
            return {"id": got.id, "tag": got.record_change_tag, "copy": True}
        except note_edit.NotEditable as e:
            raise Refused(str(e)) from None
        except Exception as e:  # noqa: BLE001
            if not fresh:
                raise
            # The note is there with its words. Asked again with its id it gets its looks, and there is no second one.
            LOG.warning("looks of a new note: %s", type(e).__name__)
            return {"id": id, "tag": tag, "again": True}

    def note_move(self, id: str, folder: str) -> None:
        note_edit.relocate(self.api.notes, id, folder)

    def note_trash(self, id: str) -> None:
        note_edit.relocate(self.api.notes, id, TRASH)

    def note_pin(self, id: str, pinned: bool) -> None:
        notes = self.api.notes
        notes.set_note_pinned(id, pinned=pinned, expected_change_tag=notes._lookup_note_record(id, require_single=True).recordChangeTag)
        self.pins[id] = pinned

    def folder_add(self, title: str, parent: str = "") -> dict:
        return {"id": self.api.notes.create_folder(title.strip(), parent_id=parent or None).id}

    def folder_rename(self, id: str, title: str) -> None:
        self.api.notes.rename_folder(id, title.strip(), expected_change_tag=self.folder(id)["tag"])

    def folder_delete(self, id: str) -> None:
        """Only an empty one. Apple makes sure of it too."""
        f = self.folder(id)
        if any(n["folder"] == id for n in self.index.values()) or any(x["parent"] == id for x in self.folders.values()):
            raise Refused("Only an empty folder can be deleted here")
        self.api.notes.delete_folder(id, expected_change_tag=f["tag"], confirm_empty=True)

    def folder(self, id: str) -> dict:
        self.scan()
        if id not in self.folders or id in (HOME_FOLDER, TRASH):
            raise Refused("This folder cannot be changed")
        return self.folders[id]

    def objects(self, id: str) -> dict:
        """What lies in a note besides text: small pictures, tables as rows, and the names of the rest."""
        notes, out = self.api.notes, {}
        with self.lock:
            record = notes._lookup_note_record(id, require_single=True)
            found = {a.id: a for a in notes._resolve_attachments_for_record(record)}
            # A note does not always name all that lies in it.
            lie = [(r["o"], r.get("k") or "") for p in note_edit.paragraphs(note_edit.body_of(record)) for r in p["r"] if "o" in r]
            wanted = [o for o, _ in lie if o not in found]
            for r in notes._raw.lookup(wanted).records if wanted else []:
                a = notes._build_attachment_from_record(r) if isinstance(r, CKRecord) else None
                if a:
                    found[a.id] = a
        for a in found.values():
            one = {"name": a.filename or "", "kind": a.uti or ""}
            if "table" not in (a.uti or "") and (a.preview_url or a.thumbnail_url or ((a.uti or "").startswith("public.") and a.download_url)):
                try:
                    picture = a.model_copy(update={"download_url": a.preview_url or a.thumbnail_url or a.download_url})
                    data = b"".join(notes.stream_attachment(picture))
                    kind = next((k for m, k in ((b"\x89PNG", "png"), (b"\xff\xd8", "jpeg"), (b"GIF8", "gif")) if data.startswith(m)), None)
                    if kind and len(data) < 6 << 20:
                        one["picture"] = base64.b64encode(data).decode()
                except (S.NotesError, OSError):
                    pass
            out[a.id] = one
        tables = [o for o, k in lie if "table" in k]
        if tables:
            page = Rows()
            with self.lock:
                page.feed(notes.render_note(id))
            for o, rows in zip(tables, page.tables):
                out.setdefault(o, {"name": "", "kind": "table"})["rows"] = [[c.strip() for c in r] for r in rows]
        return out


# Name, and whether something is changed by it.
ACTIONS = {"changes": False, "calendars": False, "events": False, "event": False, "event_save": True, "event_delete": True, "reminder_lists": False, "reminders": False, "one": False, "reminder_save": True, "reminder_done": True,
           "reminder_delete": True, "notes_list": False, "note": False, "note_save": True, "note_move": True, "note_trash": True, "note_pin": True, "folder_add": True, "folder_rename": True, "folder_delete": True, "objects": False}


def answer(desk: Desk | None, asked: dict) -> dict:
    if desk is None:
        return {"error": "iCloud cannot be reached at the moment"}
    try:
        return {"ok": desk.call(str(asked.get("do")), asked.get("with") or {})}
    except (Refused, note_edit.NotEditable) as e:
        return {"error": str(e)}
    except S.NoteRevisionConflict:
        return {"error": ELSEWHERE}
    except Exception as e:  # noqa: BLE001
        # The names of our own places in the code help, and hold nothing of the user.
        place = e.__traceback__
        while place and place.tb_next and os.path.dirname(place.tb_next.tb_frame.f_code.co_filename) == os.path.dirname(__file__):
            place = place.tb_next
        LOG.warning("panel %s: %s at line %s", asked.get("do"), type(e).__name__, place.tb_lineno if place else 0)
        return {"error": "iCloud did not answer as expected. Try again in a moment"}


def serve(current, source, sink, signed_out):
    """Answer the widgets: one line of JSON for each question and each answer, with the same number. `current` gives the Desk, or
    None as long as there is none. Each question has a thread, so that a slow one does not hold up the others. What it gives back
    says whether something is still being answered, and whether the widgets have closed their side."""
    one, open_, gone = threading.Lock(), set(), threading.Event()

    def reply(asked: dict) -> None:
        for _ in range(100):
            if current() is not None or signed_out():
                break
            time.sleep(0.4)
        if current() is None and signed_out():
            said = {"id": asked.get("id"), "error": "Apple wants you to sign in again. Do that in the app, under Weather and accounts"}
        else:
            said = {"id": asked.get("id"), **answer(current(), asked)}
        line = json.dumps(said).encode() + b"\n"
        try:
            with one:
                sink.write(line)
                sink.flush()
        except (OSError, ValueError):
            pass
        finally:
            open_.discard(threading.current_thread())

    def listen() -> None:
        for line in source:
            try:
                asked = json.loads(line)
            except ValueError:
                continue
            if isinstance(asked, dict):
                t = threading.Thread(target=reply, args=(asked,), daemon=True)
                open_.add(t)
                t.start()
        gone.set()

    threading.Thread(target=listen, daemon=True).start()
    return lambda: bool(open_), gone.is_set
