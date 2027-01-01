"""Edits copies of notes in memory. `--real` also takes the account's recent notes; nothing is ever sent, no text is printed."""
import base64
import random
import sys
import time

from pyicloud.services.notes.encoding import encode_new_note
from pyicloud.services.notes.protobuf import notes_pb2 as pb

import note_edit as N


def decode(enc) -> bytes:
    return base64.b64decode(enc.body)


def styles(raw: bytes) -> list[bytes]:
    """For every UTF-16 unit, the style it has."""
    out = []
    for r in N.load(raw).document.note.attribute_run:
        c = pb.AttributeRun()
        c.CopyFrom(r)
        c.length = 1
        out += [c.SerializeToString(deterministic=True)] * r.length
    return out


def visible(raw: bytes) -> list[tuple[int, int]]:
    """The identity of every unit that can be seen, by device and clock."""
    n = N.load(raw).document.note
    ids = [c.replica_uuid for c in n.timestamp.clock]
    return [(ids[s.char_id.replica_id - 1], s.char_id.clock + i) for s in n.substring[1:-1] if not s.tombstone for i in range(s.length)]


def paragraph(text: str, at: int) -> tuple[int, int]:
    end = text.find("\n", at)
    return text.rfind("\n", 0, at) + 1, len(text) if end < 0 else end + 1


def check(raw: bytes, new: str) -> bytes:
    old = N.text_of(raw)
    enc = N.edit(raw, new)
    if enc is None:
        assert old == new
        return raw
    out = decode(enc)
    assert N.text_of(out) == new and out[:2] == raw[:2], "text or container"
    a, b, fresh = N.difference(old, new)
    u = N._units
    before, after = u(old[:a]), u(old[b:])
    va, vb = visible(raw), visible(out)
    assert va[:before] == vb[:before] and (not after or va[-after:] == vb[-after:]), "characters that stay keep their identity"
    assert len(set(vb)) == len(vb), "no identity twice"
    # Outside the paragraphs that were touched not one style is different.
    sa, sb = styles(raw), styles(out)
    head = u(new[: paragraph(new, a)[0]])
    tail = u(new[paragraph(new, a + len(fresh))[1] :])
    assert sa[:head] == sb[:head], "styles before"
    assert not tail or sa[-tail:] == sb[-tail:], "styles after"
    return out


def storm(raw: bytes, rng: random.Random, seconds: float) -> int:
    done, until, now = 0, time.monotonic() + seconds, raw
    while time.monotonic() < until:
        t = N.text_of(now)
        a = rng.randrange(len(t) + 1)
        b = min(len(t), a + rng.choice([0, 0, 1, 3, 20]))
        fresh = rng.choice(["", "x", "two words", "\n", "line\n", "\nline", "a\nb\nc", "ăș€", "🎁", "\n\n"])
        new = t[:a] + fresh + t[b:]
        if not new.strip():
            continue
        now = check(now, new)
        done += 1
        if done % 12 == 0:
            now = raw
    return done


def checklist() -> bytes:
    """A heading and two items, the first one ticked, written as a device would."""
    proto = N.load(base64.b64decode(encode_new_note("Shop", "milk\nbread").body))
    note = proto.document.note
    del note.attribute_run[:]
    for i, line in enumerate(note.note_text.splitlines(keepends=True)):
        r = note.attribute_run.add(length=len(line), timestamp=1)
        r.paragraph_style.paragraph_uuid = bytes([i]) * 16
        if i == 0:
            r.paragraph_style.style_type = 0
        elif line.strip():
            r.paragraph_style.style_type = 103
            r.paragraph_style.checklist.uuid = bytes([100 + i]) * 16
            r.paragraph_style.checklist.done = int(i == 2)
    return N.pack(proto.SerializeToString(), N.GZIP)


def lines(raw: bytes) -> list[tuple]:
    n, at, out = N.load(raw).document.note, 0, []
    per_unit = [r for r in n.attribute_run for _ in range(r.length)]
    for line in n.note_text.splitlines(keepends=True):
        s = per_unit[at].paragraph_style
        out.append((line.strip(), s.style_type if s.HasField("style_type") else None, s.checklist.done if s.HasField("checklist") else None, s.checklist.uuid))
        at += N._units(line)
    return out


def rules() -> None:
    raw = checklist()
    assert N.text_of(raw) == "Shop\n\nmilk\nbread\n"
    got = lines(check(raw, "Shop\n\nmilk\neggs\nbread\n"))
    assert [(x[0], x[2]) for x in got[2:]] == [("milk", 1), ("eggs", 0), ("bread", 0)], got
    assert len({x[3] for x in got[2:]}) == 3, "every item has its own id"
    got = lines(check(raw, "Shop\n\noat milk\nbread\n"))
    assert (got[2][0], got[2][2]) == ("oat milk", 1), "an edited item stays ticked"
    got = lines(check(raw, "Shop\ntoday\n\nmilk\nbread\n"))
    assert [x[1] for x in got[:2]] == [0, None], "the line below the title is no title"
    for bad in ("", "  \n"):
        try:
            N.edit(raw, bad)
            raise AssertionError("emptied")
        except N.NotEditable:
            pass
    assert N.edit(raw, N.text_of(raw)) is None


def plain(rich: list[dict]) -> list[dict]:
    """Without what a note cannot hold: the look of a last line that has no character."""
    out = [{"s": p["s"], "n": p["n"], "c": p["c"], "r": p["r"]} for p in rich]
    if not out[-1]["r"]:
        out[-1] = {"s": "body", "n": 0, "c": False, "r": []}
    return out


def joined(runs: list[dict]) -> list[dict]:
    out: list[dict] = []
    for r in runs:
        if not r["t"]:
            continue
        if out and "o" not in r and "o" not in out[-1] and {k: v for k, v in r.items() if k != "t"} == {k: v for k, v in out[-1].items() if k != "t"}:
            out[-1] = {**out[-1], "t": out[-1]["t"] + r["t"]}
        else:
            out.append(r)
    return out


def scramble(rich: list[dict], rng: random.Random) -> list[dict]:
    """What somebody may do in the panel: looks, lists, new and removed lines. Objects stay in order."""
    rich = [{**p, "r": [dict(r) for r in p["r"]]} for p in rich]
    for _ in range(rng.choice([1, 1, 2, 4])):
        k = rng.randrange(len(rich))
        p, what = rich[k], rng.randrange(6)
        if what == 0:
            p["s"] = rng.choice(list(N.NUMBERS))
            p["n"] = rng.choice([0, 0, 1, 3])
            p["c"] = p["s"] == "check" and rng.random() < 0.5
        elif what == 1 and p["s"] == "check":
            p["c"] = not p["c"]
        elif what == 2 and p["r"]:
            i = rng.randrange(len(p["r"]))
            r = p["r"][i]
            if "o" not in r:
                cut = rng.randrange(len(r["t"]) + 1)
                mark = rng.choice([{"b": True}, {"i": True}, {"u": True}, {"x": True}, {"a": "https://example.com"}, {"b": True, "i": True}])
                p["r"][i : i + 1] = [{**r, "t": r["t"][:cut]}, {"t": r["t"][cut:], **mark}]
        elif what == 3:
            rich.insert(k + 1, {"s": rng.choice(["body", p["s"]]), "n": 0, "c": False, "r": [{"t": rng.choice(["new", "ăș 🎁", "a b"])}] if rng.random() < 0.8 else []})
        elif what == 4 and len(rich) > 2 and not any("o" in r for r in p["r"]):
            del rich[k]
        else:
            p["r"].insert(rng.randrange(len(p["r"]) + 1), {"t": rng.choice(["x", "word ", "é"])})
    for p in rich:
        p["r"] = joined(p["r"])
    return rich


def rich_storm(raw: bytes, rng: random.Random, seconds: float) -> int:
    done, until, now = 0, time.monotonic() + seconds, raw
    first = N.paragraphs(raw)
    assert N.edit(raw, rich=first) is None, "shown and saved without a change it stays as it is"
    while time.monotonic() < until:
        want = scramble(N.paragraphs(now), rng)
        if not N.text_from(want).strip():
            continue
        enc = N.edit(now, rich=want)
        if enc is not None:
            out = decode(enc)
            got, asked = plain(N.paragraphs(out)), plain(want)
            # Said without the words, as the note may be somebody's.
            bare = lambda p: (p["s"], p["n"], p["c"], [(len(r["t"]), ascii(r["t"])[:0], *(k for k in r if k != "t")) for r in p["r"]])  # noqa: E731
            assert got == asked, next((f"line {i}: {bare(a)} instead of {bare(b)}, was {[bare(x) for x in N.paragraphs(now)[max(i - 1, 0) : i + 2]]}" for i, (a, b) in enumerate(zip(got, asked)) if a != b), "lines")
            # Ids of paragraphs and of ticks are not there twice.
            ids = [x[0][0].paragraph_style.checklist.uuid for x in N._pieces(N.load(out, True).document.note) if x and N._block(x[0][0])[0] == "check"]
            before = [x[0][0].paragraph_style.checklist.uuid for x in N._pieces(N.load(now, True).document.note) if x and N._block(x[0][0])[0] == "check"]
            assert len(set(ids)) == len(ids) or len(set(before)) != len(before), "no tick belongs to two lines"
            now = out
        done += 1
        if done % 12 == 0:
            now = raw
    return done


def with_object() -> bytes:
    """Colours the panel knows nothing of, and a picture between two lines."""
    proto = N.load(base64.b64decode(encode_new_note("Trip", "one\n@\ntwo").body))
    note = proto.document.note
    note.note_text = note.note_text.replace("@", N.OBJECT)
    per_unit = [r for r in note.attribute_run for _ in range(r.length)]
    del note.attribute_run[:]
    for ch, r in zip(note.note_text, per_unit):
        one = note.attribute_run.add()
        one.CopyFrom(r)
        one.length = 1
        if ch == N.OBJECT:
            one.attachment_info.attachment_identifier = "PIC"
            one.attachment_info.type_uti = "public.jpeg"
        elif ch in "two":
            one.color.red = 1
    return N.pack(proto.SerializeToString(), N.GZIP)


def rich_rules() -> None:
    raw = with_object()
    p = N.paragraphs(raw)
    assert [x["r"][0].get("o") for x in p if x["r"]] == [None, None, "PIC", None], p
    both = [{**x, "r": [dict(r) for r in x["r"]]} for x in p]
    both[-2 if not both[-1]["r"] else -1]["r"][0]["b"] = True
    i = next(i for i, x in enumerate(both) if x["r"] and x["r"][0]["t"] == "one")
    both[i]["r"][0]["t"] = "won"
    out = decode(N.edit(raw, rich=both))
    runs = N.load(out, True).document.note.attribute_run
    assert sum(r.length for r in runs if r.font_weight == 1 and r.color.red == 1) == 3, "bold is added and the colour stays"
    assert [r.attachment_info.attachment_identifier for r in runs if r.HasField("attachment_info")] == ["PIC"]
    gone = [{**x, "r": [r for r in x["r"] if "o" not in r]} for x in p]
    try:
        N.edit(raw, rich=gone)
        raise AssertionError("a picture was lost")
    except N.NotEditable:
        pass
    # One PC is one device, however often it writes.
    now = raw
    for k in range(300):
        want = N.paragraphs(now)
        want[0]["r"] = [{"t": f"Trip {k}"}]
        now = decode(N.edit(now, rich=want))
    assert len(N.load(now, True).document.note.timestamp.clock) == 2, "one more device than before"


if __name__ == "__main__":
    rng = random.Random(7)
    if "--real" not in sys.argv:
        rules()
        rich_rules()
        print("rules ok")
        made = (checklist(), base64.b64decode(encode_new_note("T", "b").body))
        print("made-up notes:", sum(storm(r, rng, 4) for r in made), "edits ok")
        print("with looks:", sum(rich_storm(r, rng, 4) for r in (*made, with_object())), "edits ok")
    if "--real" in sys.argv:
        from pyicloud.services.notes.models.cloudkit import CKRecord

        from signin import resume

        # Every note of the account, in memory only.
        api = resume()
        ids = [s.id for s in api.notes.iter_all() if not s.is_deleted and not s.is_locked]
        count = refused = edits = 0
        for k in range(0, len(ids), 40):
            for rec in api.notes._raw.lookup(ids[k : k + 40]).records:
                raw = rec.fields.get_value("TextDataEncrypted") if isinstance(rec, CKRecord) else None
                try:
                    N.load(raw, True)
                except (N.NotEditable, TypeError) as e:
                    refused += 1
                    print("refused:", type(e).__name__, str(e)[:80])
                    continue
                if not N.paragraphs(raw) or not N.text_from(N.paragraphs(raw)).strip():
                    continue
                count += 1
                edits += rich_storm(raw, rng, 0.15)
        print("real notes:", count, "refused", refused, "| edits ok:", edits)