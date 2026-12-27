import hashlib
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock

from source_store import BUCKET
from stage_opponent import RuntimeStore, stage


class RuntimeTests(unittest.TestCase):
    def test_only_a_pinned_linux_library_is_staged_once(self):
        data = b"\x7fELF\x02\x01\x01" + bytes(9) + b"\x03\x00\x3e\x00"
        digest = hashlib.sha256(data).hexdigest()
        self.assertEqual(RuntimeStore.path(None, digest), f"/{BUCKET}/runtime/v1/{digest}.so")
        store = Mock()
        with TemporaryDirectory() as folder:
            parent = Path(folder)
            for bad, size in [(digest.upper(), len(data)), (digest, 0), (digest, 64 * 1024 * 1024 + 1)]:
                with self.assertRaises(ValueError):
                    stage(store, parent, bad, size)
            store.get.assert_not_called()
            store.get.return_value = bytes(len(data))
            with self.assertRaises(ValueError):
                stage(store, parent, digest, len(data))
            store.get.return_value = data
            with self.assertRaises(ValueError):
                stage(store, parent, "a" * 64, len(data))
            self.assertEqual(list(parent.iterdir()), [])
            stage(store, parent, digest, len(data))
            with self.assertRaises(FileExistsError):
                stage(store, parent, digest, len(data))
            self.assertEqual((parent / "trace7-opponent/opponent.so").read_bytes(), data)
