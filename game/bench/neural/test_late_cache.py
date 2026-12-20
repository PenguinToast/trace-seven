"""The late origin must inherit only the matching, complete control suite."""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import late_cache


class LateCache(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory()))
        self.cache = self.root/'.neural/late-a-controls/dev'
        self.cache.mkdir(parents=True)
        self.keys = [sha256(bytes(i)).hexdigest()+'.json' for i in range(1, 5)]
        data = json.dumps(dict.fromkeys(self.keys, 'archived')).encode()
        (self.root/'late-a-baseline.json').write_bytes(data)
        self.pin = sha256(data).hexdigest()

    def seed(self):
        return subprocess.run([sys.executable, '-IB', '-c', late_cache.INSTALL, 'late-a', self.pin],
                              cwd=self.root, capture_output=True, text=True)

    def test_wrong_device_is_rejected_before_transfer(self):
        import late_plan
        from dual_queue import directory_for
        with patch.object(late_cache, 'inputs') as inputs, self.assertRaisesRegex(ValueError, 'destination'):
            late_cache.deploy(None, None, directory_for(late_plan.LAUNCH, '1'), 'late-a', object())
        inputs.assert_not_called()

    def test_only_fill_missing_entries_never_overwrite(self):
        first = self.cache/self.keys[0]
        first.write_bytes(b'archived')
        original = first.stat()
        for _ in range(2):
            result = self.seed()
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout.strip(), self.pin)
            self.assertTrue(os.path.samestat(original, first.stat()))
            self.assertEqual(sorted(p.name for p in self.cache.iterdir()), sorted(self.keys))

    def test_invalid_input_rejected_before_any_publication(self):
        for key in (self.keys[0], 'extra.json'):
            (self.cache/key).write_bytes(b'changed')
            result = self.seed()
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual({p.name: p.read_bytes() for p in self.cache.iterdir()}, {key: b'changed'})
            (self.cache/key).unlink()
        self.pin = '0'*64
        self.assertNotEqual(self.seed().returncode, 0)
        self.assertFalse(list(self.cache.iterdir()))
