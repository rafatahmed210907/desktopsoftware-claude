"""A helper of its own, asked through its input and output as the panels do. It only reads, and says only counts.

    python live_talk.py
"""
import json
import os
import subprocess
import sys
import time
from pathlib import Path
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ASKS = [("calendars", {}), ("events", {"first": "2026-12-28T00:00", "last": "2027-02-08T00:00"}), ("reminder_lists", {}), ("reminders", {"done": False}), ("notes_list", {}), ("changes", {}), ("no_such_thing", {})]

with TemporaryDirectory(ignore_cleanup_errors=True) as home:
    (Path(home) / "icloud").mkdir()
    began = time.time()
    p = subprocess.Popen([sys.executable, str(HERE / "bridge.py"), "--talk", "--parent", str(os.getpid())], cwd=HERE, env={**os.environ, "SMOOTH_HOME": home}, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    try:
        for n, (name, what) in enumerate(ASKS, 1):
            p.stdin.write(json.dumps({"id": n, "do": name, "with": what}).encode() + b"\n")
        p.stdin.flush()
        good = 0
        for _ in ASKS:
            said = json.loads(p.stdout.readline())
            name = ASKS[said["id"] - 1][0]
            ok = said.get("ok")
            size = len(ok["notes"]) if name == "notes_list" and ok else len(ok) if ok is not None else said.get("error")
            good += ("ok" in said) != (name == "no_such_thing")
            print(f"{time.time() - began:5.1f} s  {name}: {size}", flush=True)
        print("good:", good, "of", len(ASKS))
    finally:
        p.kill()
        p.wait()
        time.sleep(1)  # the one that the environment has started ends with it
sys.exit(good != len(ASKS))