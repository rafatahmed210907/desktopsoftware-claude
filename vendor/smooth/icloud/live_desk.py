"""What the panels ask for, against iCloud, on labelled items of our own that are removed again. One part: events, reminders, notes or read."""
import sys
import time
from datetime import datetime, timedelta
from pathlib import Path
from tempfile import mkdtemp

import bridge
import desk
from signin import resume

NAME = "Widget test (safe to delete)"
part = sys.argv[1]
b = bridge.Bridge(resume(), Path(mkdtemp()))
d = b.desk
day = (datetime.now() + timedelta(days=33)).replace(hour=15, minute=0, second=0, microsecond=0)
S = desk.stamp


def timed(what, f):
    t = time.time()
    out = f()
    print(f"{what}: {time.time() - t:.1f} s")
    return out


def refused(f):
    try:
        f()
    except desk.Refused:
        return True
    return False


def events():
    cals = d.calendars()
    main = next(c["id"] for c in cals if c["main"])
    other = next((c["id"] for c in cals if c["edit"] and c["id"] != main), None)
    mine = lambda: sorted((e for e in d.events(S(day - timedelta(days=3)), S(day + timedelta(days=60))) if e["title"].startswith(NAME)), key=lambda e: e["start"])  # noqa: E731
    base = {"title": NAME, "place": "Somewhere", "url": "https://example.com/a", "notes": "one\ntwo", "free": True, "all_day": False, "start": S(day), "end": S(day + timedelta(minutes=45)), "cal": main, "alerts": [30, 0], "repeat": None}
    keys = ("title", "place", "url", "notes", "free", "all_day", "start", "end", "cal")
    try:
        i = d.event_save(None, base)["id"]
        e = d.event(i)
        assert {k: e[k] for k in keys} == {k: base[k] for k in keys} and sorted(e["alerts"]) == [0, 30], e
        new = {**base, "title": NAME + " b", "all_day": True, "start": S(day.replace(hour=0)), "end": S(day.replace(hour=0) + timedelta(days=2)), "alerts": [1440], "free": False, "notes": ""}
        d.event_save(i, new, etag=e["etag"])
        n = d.event(i)
        assert {k: n[k] for k in keys} == {k: new[k] for k in keys} and n["alerts"] == [1440], n
        assert refused(lambda: d.event_save(i, base, etag=e["etag"])), "an old revision"
        d.event_save(i, {**base, "repeat": {"freq": "weekly", "interval": 1, "count": 4, "days": []}})
        m = mine()
        assert len(m) == 4 and all(x["repeats"] for x in m), m
        print("single event and making it repeat ok")
        x = d.event(m[1]["id"])
        d.event_save(m[1]["id"], {**base, **{k: x[k] for k in ("start", "end", "repeat", "alerts")}, "title": NAME + " one"}, "this")
        m = mine()
        assert [x["title"].endswith("one") for x in m] == [False, True, False, False], [x["title"] for x in m]
        x = d.event(m[2]["id"])
        later = S(desk.moment(x["start"]) + timedelta(hours=1)), S(desk.moment(x["end"]) + timedelta(hours=1))
        d.event_save(m[2]["id"], {**base, "repeat": x["repeat"], "alerts": x["alerts"], "title": NAME + " every", "start": later[0], "end": later[1]}, "all")
        m = mine()
        assert sum(x["title"].endswith("every") and x["start"].endswith("16:00") for x in m) >= 3 and m[0]["start"][:10] == S(day)[:10], m
        d.event_delete(m[-1]["id"], "this")
        assert len(mine()) == len(m) - 1
        print("this and all events of a series ok")
        if other:
            x = d.event(mine()[0]["id"])
            d.event_save(x["id"], {**base, **{k: x[k] for k in ("title", "start", "end", "repeat", "alerts")}, "cal": other}, "all")
            m = mine()
            assert m and all(y["cal"] == other for y in m), m
            print("to another calendar ok")
        for x in mine():
            if x["id"] in {y["id"] for y in mine()}:
                d.event_delete(x["id"], "all")
    finally:
        for _ in range(3):
            for x in mine():
                try:
                    d.event_delete(x["id"], "all")
                except desk.Refused:
                    pass
        print("left:", len(mine()))


def reminders():
    lists = timed("lists", d.reminder_lists)
    made = []
    day1, t = day.strftime("%Y-%m-%d"), S(day)
    try:
        r = d.reminder_save(None, {"title": NAME, "list": lists[0]["id"]})
        made.append(r["id"])
        want = {"title": NAME + " b", "notes": "one\ntwo", "due": t, "priority": 1, "flagged": True, "tags": ["tagone", "tagtwo"], "url": "https://example.com/a", "repeat": {"freq": "weekly", "interval": 2, "count": 0, "days": ["MO", "WE"], "odd": False}, "early": [{"n": 2, "unit": "hours"}]}
        r = timed("everything at once", lambda: d.reminder_save(made[0], want))
        assert {k: (sorted(r[k]) if k == "tags" else r[k]) for k in want} == want, r
        assert d.items[made[0]].alarm_ids, "it rings"
        r = d.reminder_done(made[0], True)
        made += [x["id"] for x in d.reminders(True) if x["title"].startswith(NAME) and x["id"] not in made]
        assert not r["done"] and r["due"] > t and len(made) == 2, r
        print("all properties, and ticking a repeating one ok; next", r["due"][:10], "after", t[:10])
        r = d.reminder_save(made[0], {"due": day1, "tags": ["tagtwo"], "url": "", "repeat": None, "early": [], "priority": 0, "flagged": False, "notes": ""})
        assert (r["due"], r["tags"], r["url"], r["repeat"], r["early"], r["priority"], r["flagged"], r["notes"]) == (day1, ["tagtwo"], "", None, [], 0, False, ""), r
        sub = d.reminder_save(None, {"title": NAME + " sub", "list": lists[0]["id"], "parent": made[0]})
        made.append(sub["id"])
        assert d.raw(sub["parent"]) == d.raw(made[0]), sub
        if len(lists) > 1:
            assert d.reminder_save(made[0], {"list": lists[1]["id"]})["list"] == lists[1]["id"]
            rows = {x["id"]: x["list"] for x in d.reminders()}
            assert rows[made[0]] == rows[made[2]] == lists[1]["id"], "its subtask goes with it"
        assert d.reminder_done(made[0], True)["done"] and not d.reminder_done(made[0], False)["done"]
        print("taking away, subtask, another list, tick and untick ok")
    finally:
        rows = [x for x in d.reminders(True) if x["title"].startswith(NAME)]
        for x in sorted(rows, key=lambda x: not x["parent"]):
            d.reminder_delete(x["id"])
        print("left:", sum(x["title"].startswith(NAME) for x in d.reminders(True)))


def notes():
    n = timed("all notes", d.notes_list)
    before = len(n["notes"])
    made = folder = None
    p = lambda s, t, **k: {"s": s, "n": 0, "c": False, "r": [{"t": t, **k}] if t else []}  # noqa: E731
    try:
        folder = d.folder_add(NAME)["id"]
        rich = [p("title", NAME), p("heading", "Head"), {**p("check", "milk"), "c": True}, p("check", "bread"), p("body", "bold", b=True), p("body", "link", a="https://example.com/a")]
        got = timed("new note", lambda: d.note_save(None, rich, folder=folder))
        made = got["id"]
        x = d.note(made)
        assert x["rich"][: len(rich)] == rich and not x["why"], x["rich"]
        rich[3]["c"] = True
        again = timed("save", lambda: d.note_save(made, rich, x["tag"]))
        assert d.note(made)["rich"][3]["c"] and again["id"] == made
        d.note_pin(made, True)
        n = timed("only what changed", d.notes_list)
        row = next(r for r in n["notes"] if r["id"] == made)
        assert row["pinned"] and row["folder"] == folder and len(n["notes"]) == before + 1, row
        d.folder_rename(folder, NAME + " b")
        assert refused(lambda: d.folder_delete(folder)), "a folder with a note stays"
        d.note_move(made, n["home"])
        d.note_trash(made)
        assert "Recently Deleted" in d.note(made)["why"]
        d.note_move(made, folder)
        assert not d.note(made)["why"]
        print("folder, pin, move, delete and recover ok")
    finally:
        if made:
            d.note_trash(made)
        if folder:
            d.folder_delete(folder)
        n = d.notes_list()
        print("left:", sum(f["title"].startswith(NAME) for f in n["folders"]), "folders;", sum(r["title"].startswith(NAME) and r["folder"] != n["trash"] for r in n["notes"]), "notes outside Recently Deleted")


def read():
    """Only reading, and only counts are said."""
    timed("calendars", d.calendars)
    e = timed("a month", lambda: d.events("2026-12-28T00:00", "2027-02-07T00:00"))
    print("events", len(e))
    for x in e[:3]:
        d.event(x["id"])
    print("open reminders", len(timed("open reminders", d.reminders)))
    n = timed("notes", d.notes_list)
    print("notes", len(n["notes"]), "folders", len(n["folders"]), "pinned", sum(x["pinned"] for x in n["notes"]))
    seen, t = {"editable": 0, "not": 0}, time.time()
    shown = 0
    for x in n["notes"][:12]:
        got = d.note(x["id"])
        seen["not" if got["why"] else "editable"] += 1
        held = [r["o"] for p in got["rich"] for r in p["r"] if "o" in r]
        if held and shown < 3:
            shown += 1
            o = timed("pictures", lambda: d.objects(x["id"]))
            print("  objects", len(held), "found", sum(h in o for h in held), "with picture", sum("picture" in o.get(h, {}) for h in held))
    print(seen, round(time.time() - t, 1), "s")


{"events": events, "reminders": reminders, "notes": notes, "read": read}[part]()
