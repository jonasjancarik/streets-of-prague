"""shared_files.py: moving a file into place waits while another worker has it open."""

import os
import tempfile
import threading
import time
import unittest
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import build_cache
import shared_files


def write_often(path):
    for n in range(60):
        build_cache.atomic(path, bytes([n]) * 40000)
        got = Path(path).read_bytes()
        if len(got) != 40000 or len(set(got)) != 1:
            return False
    return True


class Replace(unittest.TestCase):
    def test_workers_writing_one_file(self):
        with tempfile.TemporaryDirectory() as tmp, ProcessPoolExecutor(4) as pool:
            self.assertEqual(list(pool.map(write_often, [f"{tmp}/a.bin"] * 4)), [True] * 4)
            self.assertEqual(os.listdir(tmp), ["a.bin"])

    def test_the_same_contents_are_left_alone(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "a.bin"
            path.write_bytes(b"same")
            with open(path, "rb"):  # (nothing may move over it now)
                start = time.monotonic()
                build_cache.atomic(path, b"same")
                self.assertLess(time.monotonic() - start, 1)
            self.assertEqual(os.listdir(tmp), ["a.bin"])

    def test_waits_for_a_reader(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "a.bin"
            path.write_bytes(b"old")
            reader = open(path, "rb")
            threading.Timer(0.3, reader.close).start()
            build_cache.atomic(path, b"new")
            self.assertEqual(path.read_bytes(), b"new")

    def test_gives_up_and_passes_other_errors_on(self):
        def refuse(self, target):
            raise PermissionError("no")
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "a.bin"
            path.write_bytes(b"x")
            (Path(tmp) / "b.bin").write_bytes(b"y")
            start = time.monotonic()
            with self.assertRaises(PermissionError):
                shared_files.patient_replace(refuse, 0.2)(path, Path(tmp) / "b.bin")
            self.assertLess(time.monotonic() - start, 2)
            with self.assertRaises(FileNotFoundError):
                (Path(tmp) / "none").replace(path)


if __name__ == "__main__":
    unittest.main()
