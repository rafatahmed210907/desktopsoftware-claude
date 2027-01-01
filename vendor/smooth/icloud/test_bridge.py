"""The helper as a whole, on the real account: every change goes through a file as the widgets write it.
Makes labelled items only, and removes exactly those again, by their ids. State is kept in a temporary folder.

    python test_bridge.py
"""
import json
import shutil
import sys
import tempfile
import time
from datetime import datetime, timedelta
from pathlib import Path

import bridge as B
import signin

NAME = "Widget test (safe to delete)"
failed = 0


def check(what, good):
    global failed
    failed += not good
    print(("ok   " if good else "FAIL ") + what, flush=True)


def main():
    api = signin.resume()
    place = Path(tempfile.mkdtemp(prefix="bridge-test-"))
    b = B.Bridge(api, place)
    t = time.time()
    b.refresh()
    b.publish()
    s = b.state
    print("     first look", round(time.time() - t, 1), "s:", len(s["todos"]), "to-dos,", len(s["events"]), "events,", sum(e["edit"] for e in s["events"]), "editable,", len(s["notes"]), "notes,", sum(n["edit"] for n in s["notes"]), "editable")
    t = time.time()
    b.refresh()
    print("     second look", round(time.time() - t, 1), "s")
    number = int(time.time() * 1000)

    def send(**op):
        nonlocal number
        number += 1
        b.state["problem"] = None
        (b.ops / f"{number}.json").write_text(json.dumps(op), encoding="utf-8")
        t = time.time()
        b.work()
        print(f"     {op['do']} took {time.time() - t:.1f} s")
        p = b.state["problem"]
        return f"new:{number}", p and p["text"]

    def find(kind, i):
        i = b.state["made"].get(i, i)
        return next((x for x in json.loads((place / "state.json").read_text(encoding="utf-8"))[kind] if x["id"] == i), None)

    made_notes = []
    try:
        i, p = send(do="todo_add", text=NAME, day=None)
        try:
            check("to-do added", p is None and find("todos", i)["text"] == NAME)
            _, p = send(do="todo_set", item=i, text=NAME + " ăș 2")
            check("to-do renamed by its temporary id", p is None and find("todos", i)["text"].endswith("2"))
            _, p = send(do="todo_set", item=i, done=True)
            check("to-do ticked, still shown today", p is None and find("todos", i)["done"])
            _, p = send(do="todo_set", item=i, done=False)
            check("to-do opened", p is None and not find("todos", i)["done"])
        finally:
            _, p = send(do="todo_delete", item=i)
            check("to-do deleted", p is None and find("todos", i) is None)
        _, p = send(do="todo_set", item=i, done=True)
        check(f"a deleted to-do says so: {p}", bool(p))

        start = (datetime.now() + timedelta(days=21)).replace(hour=15, minute=30, second=0, microsecond=0)
        at = B.seconds(start)
        i, p = send(do="event_add", title=NAME, start=at, all_day=False)
        try:
            e = find("events", i)
            check("event added at the right time, one hour", p is None and e and (e["start"], e["end"], e["edit"]) == (at, at + 3600, True))
            _, p = send(do="event_set", item=i, title=NAME + " 2", start=at + 5400, all_day=False, base={"title": NAME, "start": at})
            e = find("events", i)
            check("event moved", p is None and (e["title"], e["start"], e["end"]) == (NAME + " 2", at + 5400, at + 9000))
            _, p = send(do="event_set", item=i, title="x", start=at, all_day=False, base={"title": NAME, "start": at})
            check(f"an edit of something older is refused: {p}", bool(p) and find("events", i)["title"] == NAME + " 2")
            midnight = B.seconds(start.replace(hour=0, minute=0))
            _, p = send(do="event_set", item=i, title=NAME + " 2", start=midnight, all_day=True, base={"title": NAME + " 2", "start": at + 5400})
            e = find("events", i)
            print("     all day:", p, e and (e["start"] - midnight, e["end"] - midnight, e["all_day"]))
            check("event made all day", p is None and e["all_day"] and e["start"] == midnight)
            _, p = send(do="event_set", item=i, title=NAME + " 2", start=at, all_day=False, base={"title": NAME + " 2", "start": midnight})
            e = find("events", i)
            check("and given a time again", p is None and (e["start"], e["end"], e["all_day"]) == (at, at + 3600, False))
        finally:
            _, p = send(do="event_delete", item=i)
            check("event deleted", p is None and find("events", i) is None)

        source = next(n for n in api.notes.recents(limit=80) if not n.is_deleted and not n.is_locked)
        made = api.notes.create_note(NAME, "one\ntwo", folder_id=source.folder_id).id
        made_notes.append(made)
        b.refresh()
        b.publish()
        n = find("notes", made)
        check("a new note arrives and can be edited", bool(n) and n["edit"])
        _, p = send(do="note_set", item=made, base=n["text"], text=n["text"] + "\nthree 🎁")
        check("note changed", p is None and find("notes", made)["text"] == n["text"] + "\nthree 🎁")
        check("what it was is kept", len(list((signin.HOME / "backup" / made).glob("*.note"))) == 1)
        before = {x.id for x in api.notes.recents(limit=80)}
        _, p = send(do="note_set", item=made, base=n["text"], text=NAME + " conflict\nmine")
        new = [x for x in api.notes.recents(limit=80) if x.id not in before]
        made_notes += [x.id for x in new if (x.title or "").startswith(NAME)]
        mine, old = [api.notes.get(x.id).text for x in new if x.id in made_notes], find("notes", made)
        print("     new notes", len(new), "ours", [m[-12:] for m in mine], "old one still listed", old is not None, old and old["text"][-8:])
        check(f"a conflict keeps both: {p}", bool(p) and len(new) == 1 and api.notes.get(new[0].id).text.rstrip("\n").endswith("\nmine") and find("notes", made)["text"].endswith("🎁"))
    finally:
        for x in made_notes:
            api.notes.trash_note(x, expected_change_tag=api.notes.get(x).record_change_tag)
            shutil.rmtree(signin.HOME / "backup" / x, ignore_errors=True)
        print("     moved", len(made_notes), "test notes to Recently Deleted")
        shutil.rmtree(place)
    print("failed:", failed)
    return failed > 0


if __name__ == "__main__":
    sys.exit(main())
