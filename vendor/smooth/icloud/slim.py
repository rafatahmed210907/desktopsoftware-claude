"""Leaves out the parts of pyicloud that the helper never uses, which saves about a third of its memory.

pyicloud loads everything when it is imported: photos, mail, drive, security keys and so on. Imported before pyicloud, this puts an
empty module in the place of each. Using something of them raises an error. Signing in needs some, so signin.py runs without this.
If another version of pyicloud cannot do without them, everything is loaded as usual.
"""
import importlib.abc
import importlib.machinery
import sys
import types
import warnings

SERVICES = ("account", "contacts", "drive", "find_my", "hidemyemail", "invites", "mail", "photos", "ubiquity")
OUT = ("fido2", "keyring", "srp", *(f"pyicloud.services.{s}" for s in SERVICES))


class Absent(Exception):
    def __init__(self, *_args, **_more):
        raise RuntimeError("This part of pyicloud was left out")


class Hollow(types.ModuleType):
    def __getattr__(self, name):
        if name.startswith("__"):
            raise AttributeError(name)
        return Absent


class Finder(importlib.abc.MetaPathFinder, importlib.abc.Loader):
    def find_spec(self, name, _path=None, _target=None):
        if any(name == o or name.startswith(o + ".") for o in OUT):
            return importlib.machinery.ModuleSpec(name, self, is_package=True)
        return None

    def create_module(self, spec):
        return Hollow(spec.name)

    def exec_module(self, _module):
        pass


def load() -> bool:
    """True if it could be done without them."""
    if "pyicloud" in sys.modules:
        return False
    finder = Finder()
    sys.meta_path.insert(0, finder)
    try:
        with warnings.catch_warnings():
            # Only for guessing how a text is encoded. Without it requests takes UTF-8, which is what Apple sends.
            warnings.simplefilter("ignore")
            if "requests" not in sys.modules:
                sys.modules.update(charset_normalizer=None, chardet=None)
            import requests  # noqa: F401
        import pyicloud  # noqa: F401
        from pyicloud.services import calendar, notes, reminders  # noqa: F401
        return True
    except Exception:  # noqa: BLE001
        sys.meta_path.remove(finder)
        for name in [n for n, m in sys.modules.items() if isinstance(m, Hollow) or n.split(".")[0] == "pyicloud"]:
            del sys.modules[name]
        return False


SLIM = load()
