"""The only copy of an original must survive any failed retirement or restore."""
from hashlib import sha256
from importlib.util import find_spec
import json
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

    def traces(self):
        self.enterContext(patch.object(tapes, 'MIN_BYTES', 1024))
        self.enterContext(patch.object(tapes, 'LAST_TRACE_NS', self.old+10**9))
        header = dict(type='game', version=1, index=0, seed='a', mode='random', corp=[], runner=[], catalog=[])
        data = json.dumps(header).encode()+b'\n'+self.data
        paths = [tapes.ROOT/name for name in ('live-a-scratch.jsonl', 'catch25.jsonl')]
        for path in [*paths, tapes.ROOT/'target-c001.jsonl', self.path]:
            path.write_bytes(data)
            os.utime(path, ns=(self.old, self.old))
        (tapes.ROOT/'new.jsonl').write_bytes(data)
        spec = {p.name: tapes.stamp(p)[1:] for p in paths}
        pin = sha256(json.dumps(spec, sort_keys=True).encode()).hexdigest()
        self.enterContext(patch.object(tapes, 'RETIRED', pin))
        return *paths, data

    def test_resume_and_independent_restore_of_reviewed_group(self):
        first, other, data = self.traces()
        group, sources = tapes.trace_inventory()
        self.assertEqual(set(sources), {first.name, other.name})
        tapes.handle(first.name, 'pack', retired=True, source=sources[first.name])
        all_names, remaining = tapes.trace_inventory()
        self.assertEqual(all_names, group)
        self.assertEqual(set(remaining), {other.name})
        tapes.handle(first.name, 'check', retired=True)
        other.unlink()
        with self.assertRaisesRegex(ValueError, 'inventory'):
            tapes.trace_inventory()
        tapes.handle(first.name, 'restore', retired=True)
        self.assertEqual(first.read_bytes(), data)
        self.assertEqual(tapes.stamp(first)[1:], group[first.name])
        for name in ('target-c001.jsonl', '../catch25.jsonl', 'part/trace.jsonl', self.path.name, 'main.pt'):
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, 'tape name'):
                tapes.handle(name, 'restore', retired=True)

    def test_unreviewed_or_changed_trace_cannot_join_the_batch(self):
        first, other, data = self.traces()
        _, sources = tapes.trace_inventory()
        extra = first.with_name('unexpected.jsonl')
        extra.write_bytes(data)
        os.utime(extra, ns=(self.old, self.old))
        with self.assertRaisesRegex(ValueError, 'inventory'):
            tapes.trace_inventory()
        extra.unlink()
        first.write_bytes(data.replace(b'"game"', b'"chat"'))
        os.utime(first, ns=(self.old, self.old))
        with self.assertRaisesRegex(ValueError, 'simulator trace'):
            tapes.trace_inventory()
        other.write_bytes(data+b'new work')
        with self.assertRaisesRegex(ValueError, 'Changed trace'):
            tapes.handle(other.name, 'pack', retired=True, source=sources[other.name])
        self.assertEqual(other.read_bytes(), data+b'new work')


if __name__ == '__main__':
    unittest.main()
