"""Change the text of an Apple note the way a device would: only the characters that differ.

pyicloud can only replace whole notes, and only those without any formatting. Notes written on an iPhone keep a
style, an id and a time for every paragraph, and the history of every character. All of that stays here, except
where the text was changed.
"""

from __future__ import annotations

import base64
import time
import zlib
from difflib import SequenceMatcher
from uuid import uuid4

from pyicloud.services.notes import encoding as E
from pyicloud.services.notes import service as S
from pyicloud.services.notes.protobuf import notes_pb2 as pb

GZIP = b"\x1f\x8b"
# Title, heading, subheading: the line after one of them is ordinary text.
HEADINGS = (0, 1, 2)
# Stands in the text where a picture, a table or a tag is.
OBJECT = "\ufffc"
STYLES = {0: "title", 1: "heading", 2: "subheading", 3: "body", 4: "mono", 100: "bullet", 101: "dash", 102: "number", 103: "check"}
NUMBERS = {name: n for n, name in STYLES.items()}


class NotEditable(ValueError):
    pass


def unpack(raw: bytes) -> bytes:
    """The document in the container pyicloud reads. Devices write gzip, it expects zlib."""
    d = zlib.decompressobj(47)
    data = d.decompress(raw, 4 << 20)
    if not d.eof:
        raise NotEditable("The note is too large")
    return zlib.compress(data)


def pack(data: bytes, like: bytes) -> bytes:
    c = zlib.compressobj(wbits=31 if like[:2] == GZIP else 15)
    return c.compress(data) + c.flush()


def load(raw: bytes, objects: bool = False) -> pb.NoteStoreProto:
    """The document, if everything in it is understood. With `objects`, also one with pictures and the like."""
    try:
        proto = E._load_document(unpack(raw), "This note has a form that cannot be edited here")
    except (ValueError, zlib.error) as e:
        raise NotEditable(str(e)) from None
    note = proto.document.note
    held = sum(r.HasField("attachment_info") for r in note.attribute_run)
    if (held or OBJECT in note.note_text) and not objects:
        raise NotEditable("The note has pictures, tables or other objects")
    if held != note.note_text.count(OBJECT):
        raise NotEditable("This note has a form that cannot be edited here")
    return proto


def text_of(raw: bytes) -> str:
    return load(raw).document.note.note_text


def _units(s: str) -> int:
    return len(s.encode("utf-16-le")) // 2


def difference(old: str, new: str) -> tuple[int, int, str]:
    """`old[start:stop]` becomes the text given back."""
    most = min(len(old), len(new))
    start = 0
    while start < most and old[start] == new[start]:
        start += 1
    end = 0
    while end < most - start and old[-1 - end] == new[-1 - end]:
        end += 1
    return start, len(old) - end, new[start : len(new) - end]


def _between(old: str, new: str) -> list[tuple[int, int, str]]:
    """Like `difference`, but lines that stay between two changes are left alone."""
    a, b, fresh = difference(old, new)
    if a == b and not fresh:
        return []
    if "\n" not in old[a:b] + fresh:
        return [(a, b, fresh)]
    first = a
    was, now = old[a:b].split("\n"), fresh.split("\n")
    was, now = [x + "\n" for x in was[:-1]] + [was[-1]], [x + "\n" for x in now[:-1]] + [now[-1]]
    at = [first]
    for line in was:
        at.append(at[-1] + len(line))
    out = []
    for tag, i1, i2, j1, j2 in SequenceMatcher(None, was, now, autojunk=False).get_opcodes():
        if tag == "equal":
            continue
        pairs = [(i1 + k, was[i1 + k], now[j1 + k]) for k in range(i2 - i1)] if i2 - i1 == j2 - j1 else [(i1, "".join(was[i1:i2]), "".join(now[j1:j2]))]
        for line, o, n in pairs:
            a, b, fresh = difference(o, n)
            if b > a or fresh:
                out.append((at[line] + a, at[line] + b, fresh))
    return out

def changes(old: str, new: str) -> list[tuple[int, int, str]]:
    """Everything that differs, in order: `old[start:stop]` becomes the text. Objects are never part of it."""
    out, at = [], 0
    for o, n in zip(old.split(OBJECT), new.split(OBJECT), strict=True):
        out += [(at + a, at + b, fresh) for a, b, fresh in _between(o, n)]
        at += len(o) + 1
    return out


def own_replica() -> bytes:
    """Apple notes remember which device wrote what. This PC is one device, not a new one with each change."""
    from signin import HOME

    path = HOME / "device.id"
    try:
        found = path.read_bytes()
        if len(found) == 16:
            return found
    except OSError:
        pass
    HOME.mkdir(parents=True, exist_ok=True)
    found = uuid4().bytes
    path.write_bytes(found)
    return found


def _clock(note: pb.Note, length: int) -> tuple[int, int, int]:
    """Make this PC the writer of `length` new units: (its number, its first unit, the time of the change)."""
    own, known = own_replica(), list(note.timestamp.clock)
    stamp = max(r.replica_clock[1].clock for r in known)
    mine = next((i for i, r in enumerate(known) if r.replica_uuid == own), None)
    if mine is None:
        if len(known) + 1 >= E._MAX_REPLICAS:
            raise NotEditable("The note was changed on too many devices")
        mine = sum(r.replica_uuid < own for r in known)
        for span in note.substring[1:-1]:
            for ident in (span.char_id, span.timestamp):
                if ident.replica_id > mine:
                    ident.replica_id += 1
        clock = pb.TextVectorTimestamp.Replica.Clock
        first = max(r.replica_clock[0].clock for r in known)
        note.timestamp.clock.insert(mine, pb.TextVectorTimestamp.Replica(replica_uuid=own, replica_clock=[clock(clock=first), clock(clock=0)]))
    r = note.timestamp.clock[mine]
    first = r.replica_clock[0].clock
    if first + length >= E._END_CLOCK or stamp + 1 >= E._END_CLOCK:
        raise NotEditable("The note was changed too often")
    r.replica_clock[0].clock = first + length
    r.replica_clock[1].clock = stamp + 1
    return mine + 1, first, stamp


def _history(note: pb.Note, start: int, stop: int, length: int, by: tuple[int, int, int]) -> None:
    """Strike out the units from start to stop and put `length` new ones there."""
    replica, clock, stamp = by
    ident = pb.TextIdentifier
    fresh = pb.TextSubstring(char_id=ident(replica_id=replica, clock=clock), timestamp=ident(replica_id=replica, clock=stamp), length=length)
    out: list[pb.TextSubstring] = []
    offset, placed = 0, length == 0
    for span in note.substring[1:-1]:
        if span.tombstone:
            out.append(span)
            continue
        size, at = span.length, 0
        for cut in sorted({min(max(c - offset, 0), size) for c in (start, stop)} | {size}):
            if not placed and offset + at == start:
                out.append(fresh)
                placed = True
            if cut > at:
                part = E._copy_span(span, at, cut - at)
                if start <= offset + at and offset + cut <= stop:
                    part.tombstone = True
                    part.timestamp.CopyFrom(ident(replica_id=replica, clock=stamp))
                out.append(part)
                at = cut
        offset += size
    if not placed:
        out.append(fresh)
    E._replace_linear_spans(note, out)


def _sized(run: pb.AttributeRun, length: int) -> pb.AttributeRun:
    return E._resize_attribute_run(run, length)


def _runs(note: pb.Note, old: str, start: int, stop: int, fresh: str) -> list[pb.AttributeRun]:
    """The styles for the new text. Each entry is (run, text, was there before)."""
    a, b = _units(old[:start]), _units(old[:stop])
    before: list[pb.AttributeRun] = []
    gone: list[pb.AttributeRun] = []
    after: list[pb.AttributeRun] = []
    offset = 0
    for run in note.attribute_run:
        end = offset + run.length
        for part, lo, hi in ((before, offset, min(end, a)), (gone, max(offset, a), min(end, b)), (after, max(offset, b), end)):
            if hi > lo:
                part.append(_sized(run, hi - lo))
        offset = end
    if start and old[start - 1] != "\n" or not gone:
        like = (before or after or gone)[-1 if before else 0]
    else:
        like = gone[0]
    now = int(time.time())
    middle = []
    for line in fresh.splitlines(keepends=True) if fresh else []:
        run = _sized(like, _units(line))
        run.ClearField("attachment_info")
        if run.HasField("timestamp"):
            run.timestamp = now
        middle.append(run)
    entries = [(r, True) for r in before] + [(r, False) for r in middle] + [(r, True) for r in after]
    _paragraphs(entries, old[:start] + fresh + old[stop:], a, a + _units(fresh))
    return [r for r, _ in entries]


def _paragraphs(entries: list[tuple[pb.AttributeRun, bool]], text: str, first: int, last: int) -> None:
    """One style for each paragraph the change has touched, and no id twice."""
    wide = text.encode("utf-16-le")
    # Paragraphs may begin within a run, so those around the change are split there.
    cuts, at = set(), 0
    for line in text.split("\n"):
        at += _units(line) + 1
        cuts.add(at)
    # Up to where the paragraph with the last changed character ends.
    edge = min(c for c in cuts if c > last)
    split: list[tuple[pb.AttributeRun, bool, int]] = []
    offset = 0
    for run, kept in entries:
        end, at = offset + run.length, offset
        near = end >= first and offset < edge
        for cut in [c for c in sorted(cuts) if near and offset < c < end] + [end]:
            split.append((_sized(run, cut - at), kept, at))
            at = cut
        offset = end
    seen: set[bytes] = set()
    begin = 0
    for line in text.split("\n"):
        end = begin + _units(line) + 1
        if end == first:
            # The line above stays as it is, but a new one below it must not share its ids.
            for s in (s for s in split if begin <= s[2] < end):
                above = s[0].paragraph_style
                seen |= {above.paragraph_uuid, above.checklist.uuid, b""}
        elif end > first and begin <= last:
            runs = [s for s in split if begin <= s[2] < end]
            old = [s for s in runs if s[1]]
            words = [s for s in old if wide[2 * s[2] : 2 * (s[2] + s[0].length)] != b"\n\x00"]
            if runs:
                style = pb.ParagraphStyle()
                style.CopyFrom((words or old or runs)[0][0].paragraph_style)
                if not words and seen:
                    # A line that is new, or what Enter left of one.
                    if style.HasField("checklist"):
                        style.checklist.done = 0
                    if style.HasField("style_type") and style.style_type in HEADINGS:
                        style.ClearField("style_type")
                for holder, name in ((style, "paragraph_uuid"), (style.checklist if style.HasField("checklist") else None, "uuid")):
                    if holder is not None and holder.HasField(name):
                        if getattr(holder, name) in seen:
                            setattr(holder, name, uuid4().bytes)
                        seen.add(getattr(holder, name))
                seen.add(b"")
                styled = any(s[0].HasField("paragraph_style") for s in runs)
                for run, _, _ in runs:
                    if styled:
                        run.paragraph_style.CopyFrom(style)
        begin = end
    entries[:] = [(r, k) for r, k, _ in split]


def _pieces(note: pb.Note) -> list[list[tuple[pb.AttributeRun, str, int]]]:
    """For each paragraph its parts: (style, text, number of the run it is from). The line end belongs to its paragraph."""
    wide, offset = note.note_text.encode("utf-16-le"), 0
    out: list[list] = [[]]
    for n, run in enumerate(note.attribute_run):
        text = wide[2 * offset : 2 * (offset + run.length)].decode("utf-16-le", "surrogatepass")
        offset += run.length
        for i, line in enumerate(text.split("\n")):
            if i:
                out[-1][-1] = (_sized(run, out[-1][-1][0].length + 1), out[-1][-1][1] + "\n", n) if out[-1] and out[-1][-1][2] == n and not out[-1][-1][1].endswith("\n") else None
                out.append([])
            # An empty part is kept for a moment: the line end that may follow is put on it.
            out[-1].append((_sized(run, _units(line)), line, n))
        out[-1] = [p for p in out[-1] if p[1]]
    return [[p for p in line if p and p[1]] for line in out]


def _inline(run: pb.AttributeRun) -> tuple:
    return run.font_weight in (1, 3), run.font_weight in (2, 3), bool(run.underlined), bool(run.strikethrough), run.link or ""


def _block(run: pb.AttributeRun) -> tuple:
    s = run.paragraph_style
    name = STYLES.get(s.style_type, "body") if s.HasField("style_type") else "body"
    return name, s.indent_amount if s.HasField("indent_amount") else 0, bool(name == "check" and s.checklist.done)


def paragraphs(raw_or_note) -> list[dict]:
    """The note as its panel shows it."""
    note = raw_or_note if isinstance(raw_or_note, pb.Note) else load(raw_or_note, True).document.note
    out = []
    for pieces in _pieces(note):
        style, indent, done = _block(pieces[0][0]) if pieces else ("body", 0, False)
        runs: list[dict] = []
        for run, text, _ in pieces:
            text = text.removesuffix("\n")
            if run.HasField("attachment_info"):
                runs.append({"t": OBJECT, "o": run.attachment_info.attachment_identifier, "k": run.attachment_info.type_uti})
                continue
            look = {k: v for k, v in zip("biuxa", _inline(run)) if v}
            if not text:
                continue
            if runs and "o" not in runs[-1] and {k: v for k, v in runs[-1].items() if k != "t"} == look:
                runs[-1]["t"] = (runs[-1]["t"] + text).encode("utf-16-le", "surrogatepass").decode("utf-16-le", "surrogatepass")
            else:
                runs.append({"t": text, **look})
        out.append({"s": style, "n": indent, "c": done, "r": runs})
    return out


def text_from(rich: list[dict]) -> str:
    text = "\n".join("".join(r["t"] for r in p["r"]) for p in rich)
    return text.encode("utf-16-le", "surrogatepass").decode("utf-16-le")


def _restyle(note: pb.Note, rich: list[dict]) -> list[tuple[int, int]]:
    """Give the paragraphs the looks they should have. What the panel does not know stays. The units that were changed."""
    lines = _pieces(note)
    if len(lines) != len(rich):
        raise NotEditable("The change could not be verified")
    touched: list[tuple[int, int]] = []
    out: list[tuple[pb.AttributeRun, int]] = []
    now, offset = int(time.time()), 0
    for pieces, want in zip(lines, rich):
        begin, size = offset, sum(p[0].length for p in pieces)
        offset += size
        if not pieces:
            continue
        name = want["s"] if want["s"] in NUMBERS else "body"
        block = name, min(max(int(want.get("n") or 0), 0), 99), bool(name == "check" and want.get("c"))
        have = _block(pieces[0][0])
        if have != block:
            style = pb.ParagraphStyle()
            style.CopyFrom(pieces[0][0].paragraph_style)
            style.style_type = NUMBERS[name]
            style.ClearField("starting_list_item_number")
            style.ClearField("indent_amount")
            if block[1]:
                style.indent_amount = block[1]
            if name == "check":
                if len(style.checklist.uuid) != 16:
                    style.checklist.uuid = uuid4().bytes
                style.checklist.done = int(block[2])
            else:
                style.ClearField("checklist")
            for run, _, _ in pieces:
                run.paragraph_style.CopyFrom(style)
            touched.append((begin, begin + size))
        ends, looks, at = [], [], begin
        for r in want["r"]:
            at += _units(r["t"])
            ends.append(at)
            looks.append((bool(r.get("b")), bool(r.get("i")), bool(r.get("u")), bool(r.get("x")), r.get("a") or ""))
        at = begin
        for run, text, n in pieces:
            stop = at + run.length
            if run.HasField("attachment_info"):
                out.append((run, n))
                at = stop
                continue
            while at < stop:
                k = next((k for k, e in enumerate(ends) if e > at), None)
                cut = stop if k is None else min(stop, ends[k])
                part = _sized(run, cut - at)
                if k is not None and _inline(part) != looks[k]:
                    bold, italic, under, strike, link = looks[k]
                    for field, value in (("font_weight", bold + 2 * italic), ("underlined", int(under)), ("strikethrough", int(strike)), ("link", link)):
                        if value:
                            setattr(part, field, value)
                        else:
                            part.ClearField(field)
                    touched.append((at, cut))
                    if part.HasField("timestamp"):
                        part.timestamp = now
                out.append((part, n))
                at = cut
    if touched:
        runs: list[tuple[pb.AttributeRun, int]] = []
        for run, n in out:
            # What was one run and still looks the same becomes one again.
            if runs and runs[-1][1] == n and _sized(runs[-1][0], 1) == _sized(run, 1) and not run.HasField("attachment_info"):
                runs[-1] = _sized(run, runs[-1][0].length + run.length), n
            else:
                runs.append((run, n))
        del note.attribute_run[:]
        note.attribute_run.extend(r for r, _ in runs)
    joined: list[tuple[int, int]] = []
    for a, b in sorted(touched):
        if joined and a <= joined[-1][1]:
            joined[-1] = joined[-1][0], max(b, joined[-1][1])
        else:
            joined.append((a, b))
    return joined


def edit(raw: bytes, new: str | None = None, rich: list[dict] | None = None) -> E.EncodedNote | None:
    """The fields to store for the note with its new text, or None if it is the same. Raises if anything is in doubt.
    Either plain text, or the paragraphs with their looks (then objects may be there, as long as none is missing)."""
    proto = load(raw, rich is not None)
    note = proto.document.note
    old = note.note_text
    if rich is not None:
        new = text_from(rich)
        was = [r.attachment_info.attachment_identifier for r in note.attribute_run if r.HasField("attachment_info")]
        if was != [r["o"] for p in rich for r in p["r"] if "o" in r] or new.count(OBJECT) != len(was):
            raise NotEditable("Pictures, tables and files can only be moved or removed on your iPhone")
    if old == new and rich is None:
        return None
    if len(new.encode("utf-8")) > E.MAX_INLINE_NOTE_BYTES:
        raise NotEditable("The note is too long")
    if not new.strip():
        raise NotEditable("A note cannot be emptied from here")
    by = None
    if old != new:
        todo = changes(old, new)
        # A rare sign that is there already may stay, but none is added.
        known = set(old) - {OBJECT}
        E._validate_text("".join(c for _, _, fresh in todo for c in fresh if c not in known))
        by = _clock(note, sum(_units(fresh) for _, _, fresh in todo))
        clock = by[1]
        for start, stop, fresh in reversed(todo):
            now = note.note_text
            runs = _runs(note, now, start, stop, fresh)
            _history(note, _units(now[:start]), _units(now[:stop]), _units(fresh), (by[0], clock, by[2]))
            clock += _units(fresh)
            note.note_text = now[:start] + fresh + now[stop:]
            del note.attribute_run[:]
            note.attribute_run.extend(runs)
    if rich is not None:
        ranges = _restyle(note, rich)
        if by is None and not ranges:
            return None
        by = by or _clock(note, 0)
        for start, stop in ranges:
            spans = []
            for span, chosen in E._split_visible_range(note, start, stop):
                if chosen:
                    span.timestamp.CopyFrom(pb.TextIdentifier(replica_id=by[0], clock=by[2]))
                spans.append(span)
            E._replace_linear_spans(note, spans)
    body = pack(proto.SerializeToString(), raw)
    # What is sent is read back with the same strictness as what came from Apple.
    if load(body, rich is not None).document.note.note_text != new:
        raise NotEditable("The change could not be verified")
    title, _, rest = new.replace(OBJECT, " ").strip().partition("\n")
    snippet = " ".join(rest.split())[:200] or E._EMPTY_SNIPPET
    b64 = lambda b: base64.b64encode(b).decode("ascii")  # noqa: E731
    return E.EncodedNote(title=b64(title.strip().encode()), snippet=b64(snippet.encode()), body=b64(body))


def writable(notes, note_id: str, tag: str | None, trash: bool = False):
    """The note, if it is a private one of this account whose text lies in the note itself. Only what is changed is sent, so what
    is not known here (pictures, the log of who did what) stays as it is."""
    record = notes._lookup_note_record(note_id, require_single=True)
    if tag is not None and record.recordChangeTag != tag:
        raise S.NoteRevisionConflict("The note has changed in the meantime")
    get = record.fields.get_value
    folder = get("Folder")
    if (
        record.recordType != "Note"
        or record.deleted
        or get("Deleted")
        or not notes._is_private_record(record)
        or get("TextDataAsset") is not None
        or not isinstance(folder, S.CKReference)
        or not folder.recordName.strip()
        or (folder.zoneID is not None and folder.zoneID.zoneName != S.NOTES_ZONE_NAME)
        or get("Folders") != [folder]
        or (record.parent is not None and record.parent.recordName != folder.recordName)
    ):
        raise NotEditable("The note is shared, or of a kind that cannot be changed here")
    if folder.recordName == S._TRASH_FOLDER_ID and not trash:
        raise NotEditable("The note is in Recently Deleted")
    return record, folder.recordName


def _submit(notes, record, folder: str, fields: dict) -> str:
    # Apple gives a note its short id only when it is first opened on the web or shared.
    short = {"shortGUID": record.shortGUID} if record.shortGUID else {"createShortGUID": True}
    written = S.NotesWriteRecord(recordName=record.recordName, recordChangeTag=record.recordChangeTag, parent=S.CKWriteParent(recordName=folder), fields=fields, **short)
    return notes._raw.modify_note(S.NotesModifyOperation(operationType="update", record=written)).record_change_tag


def body_of(record) -> bytes:
    raw = record.fields.get_value("TextDataEncrypted")
    if not isinstance(raw, bytes):
        raise NotEditable("The note is stored in a form that cannot be edited here")
    return raw


def prepare(notes, note_id: str, tag: str, new: str | None, rich: list[dict] | None = None):
    """Everything a save needs, checked, without saving: (record, folder, fields, bytes as they are now), or None if nothing changes."""
    record, folder = writable(notes, note_id, tag)
    # Not one that somebody else can see.
    notes._verify_note_source_folder(folder)
    raw = body_of(record)
    enc = edit(raw, new, rich)
    if enc is None:
        return None
    value = S.NotesWriteField
    fields = {"SnippetEncrypted": value(value=enc.snippet), "TextDataEncrypted": value(value=enc.body), "ModificationDate": value(value=time.time_ns() // 1_000_000)}
    if enc.title:
        fields["TitleEncrypted"] = value(value=enc.title)
    return record, folder, fields, raw


def save(notes, note_id: str, tag: str, new: str | None, keep=None, rich: list[dict] | None = None) -> str:
    """Store the text. `tag` is the revision the edit was made from: Apple refuses it if the note has changed since.
    `keep` is given the bytes of the note as it was. Gives back the new revision."""
    ready = prepare(notes, note_id, tag, new, rich)
    if ready is None:
        return tag
    record, folder, fields, raw = ready
    if keep:
        keep(note_id, raw)
    return _submit(notes, record, folder, fields)


def relocate(notes, note_id: str, folder_id: str) -> str:
    """Into another folder, also into and out of Recently Deleted."""
    record, source = writable(notes, note_id, None, True)
    notes._verify_note_source_folder(source)
    if source == folder_id:
        return record.recordChangeTag
    notes._verify_note_source_folder(folder_id)
    now, value = time.time_ns() // 1_000_000, S.NotesWriteField
    ref = S.NotesFolderReference(recordName=folder_id, zoneID=S.NOTES_ZONE_REQ)
    fields = {"Folder": value(value=ref), "Folders": value(value=[ref]), "FoldersModificationDate": value(value=now)}
    if source == S._TRASH_FOLDER_ID:
        fields["ModificationDate"] = value(value=now)
    return _submit(notes, record, folder_id, fields)
