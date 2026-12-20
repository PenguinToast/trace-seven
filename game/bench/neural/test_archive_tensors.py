"""The only copy of an original must survive any failed retirement or restore."""
from importlib.util import find_spec
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import time
import unittest
from unittest.mock import patch

import archive_tensors as tapes


@unittest.skipUnless(find_spec('zstandard'), 'The offline tape packer needs zstandard')
class TapeRetention(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.enterContext(patch.object(tapes, 'ROOT', root))
        self.path = root/'rust-tensors-e-standard.jsonl'
        self.data = b'[[0,1],[1,0]]\n'*4096
        self.path.write_bytes(self.data)
        self.old = time.time_ns()-72*3600*10**9

    def test_restore_is_lossless_and_cannot_replace_a_new_recording(self):
        with self.assertRaisesRegex(ValueError, 'Recent tape'):
            tapes.handle(self.path.name, 'pack')
        os.utime(self.path, ns=(self.old, self.old))
        tapes.handle(self.path.name, 'pack')
        self.assertFalse(self.path.exists())
        tapes.handle(self.path.name, 'restore')
        self.assertEqual(self.path.read_bytes(), self.data)
        self.path.write_bytes(b'other')
        os.utime(self.path, ns=(self.old, self.old))
        with self.assertRaisesRegex(ValueError, 'already exists'):
            tapes.handle(self.path.name, 'restore')
        with self.assertRaisesRegex(ValueError, 'Content mismatch'):
            tapes.handle(self.path.name, 'pack')
        self.assertEqual(self.path.read_bytes(), b'other')

    def test_damaged_archive_never_retires_original(self):
        os.utime(self.path, ns=(self.old, self.old))
        with patch.object(tapes, 'expand', side_effect=ValueError('damaged')):
            with self.assertRaisesRegex(ValueError, 'damaged'):
                tapes.handle(self.path.name, 'pack')
        self.assertEqual(self.path.read_bytes(), self.data)
        self.path.with_suffix('.jsonl.zst').write_bytes(b'')
        with self.assertRaisesRegex(ValueError, 'Restored content changed'):
            tapes.handle(self.path.name, 'pack')
        self.assertEqual(self.path.read_bytes(), self.data)

    def test_scope_excludes_weights_and_subfolders(self):
        for name in ('../'+self.path.name, 'scratch.pt', 'live/'+self.path.name):
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, 'tape name'):
                tapes.handle(name, 'pack')


if __name__ == '__main__':
    unittest.main()
