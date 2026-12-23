"""Files shared by a step's workers, on Windows as on macOS and Linux.

The steps write a file under a name of their own and then move it into place, so that
workers sharing a cache never read half a file. On macOS and Linux two workers may move the
same file into place at once, or while a third reads it. Windows refuses that ("Access is
denied") for the instant the other has it open, to the one moving and to the one reading,
and the whole step stopped. Importing this module on Windows (build_cache.py does, which the
steps all import) makes both try again for up to PATIENCE seconds, and leaves a file alone
that another worker has already put there with the same contents. Other systems and other
errors are as before."""

import builtins
import filecmp
import io
import os
import time
from pathlib import Path

PATIENCE = 15.0  # s


def _patiently(do, still, patience):
    end, wait = time.monotonic() + patience, 0.01
    while True:
        try:
            return do()
        except PermissionError:
            if time.monotonic() > end or not still():
                raise
        time.sleep(wait)
        wait = min(wait * 1.5, 0.25)


def patient_replace(plain, patience=PATIENCE):
    def replace(self, target):
        def move():
            try:
                os.rename(self, target)  # (on Windows this never overwrites)
                return self.with_segments(target)
            except FileExistsError:
                pass
            if os.path.isfile(self) and os.path.isfile(target) and filecmp.cmp(self, target, shallow=False):
                os.unlink(self)
                return self.with_segments(target)
            return plain(self, target)
        return _patiently(move, lambda: os.path.exists(self) and not os.path.isdir(target), patience)
    replace.plain = plain
    return replace


def patient_open(plain, patience=PATIENCE):
    def open(file, mode="r", *args, **kwargs):
        try:
            return plain(file, mode, *args, **kwargs)
        except PermissionError:
            if set(mode) - set("rbt") or not isinstance(file, (str, os.PathLike)):
                raise
        return _patiently(lambda: plain(file, mode, *args, **kwargs), lambda: os.path.isfile(file) and os.access(file, os.R_OK), patience)
    open.plain = plain
    return open


if os.name == "nt" and not hasattr(Path.replace, "plain"):
    Path.replace = patient_replace(Path.replace)
    builtins.open = io.open = patient_open(builtins.open)
