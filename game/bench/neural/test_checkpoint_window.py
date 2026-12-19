"""Deliberate omissions must be distinguishable from failed transfers."""
from hashlib import sha256
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import checkpoint_window as window
import queue_native as queue


class RestartTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        (self.root/'scratch.pt').write_bytes(b'initial')
        for slot in range(2):
            lane = self.root/f'lane{slot}'
            lane.mkdir()
            (lane/'args.json').write_bytes(b'{}')
            for i in range(3-slot):
                base = lane/f'{i:04d}'
                for ext in ('.json', '.audit.json', '.choices.json', '.pt', '.provisional.json', '.retry.json'):
                    base.with_suffix(ext).write_text(f'{slot} {i} {ext}')
                files = queue.artifacts(lane, i)
                files['args.json'] = window.digest(lane/'args.json')
                files[f'{i:04d}.retry.json'] = window.digest(base.with_suffix('.retry.json'))
                marker = dict(identity=slot, files=files, log=[dict(iteration=i), dict(total_s=1)])
                queue.receipt(base.with_suffix('.ready.json'), marker)
        self.saved = window.committed(self.root, 5, rounds=4, mid=1)
        self.assertEqual(list(self.saved['omitted']), ['lane0/0001.pt'])
        (self.root/'lane0/0001.pt').unlink()
        self.pin = self.write(self.saved)

    def write(self, contents):
        data = json.dumps(contents).encode()
        (self.root/'window.json').write_bytes(data)
        return sha256(data).hexdigest()

    def validate(self):
        return window.checked(self.root, self.pin, rounds=4, mid=1)

    def prefix(self, slot):
        original = queue.artifacts

        def artifacts(folder, i):
            return {**original(folder, i), 'args.json': window.digest(folder/'args.json'),
                    f'{i:04d}.retry.json': window.digest(folder/f'{i:04d}.retry.json')}
        with patch.object(queue, 'artifacts', artifacts):
            return window.prefix(self.root/f'lane{slot}', slot, 4, pin=self.pin, mid=1)

    def test_uneven_prefix_can_restore_both_lanes(self):
        self.assertEqual(self.validate(), self.saved)
        self.assertEqual([len(self.prefix(i)) for i in (0, 1)], [3, 2])
        with self.assertRaises(FileNotFoundError):
            queue.artifacts(self.root/'lane0', 1)

    def test_omitted_file_must_not_reappear(self):
        (self.root/'lane0/0001.pt').write_bytes(b'old')
        with self.assertRaisesRegex(ValueError, 'Unexpected omitted'):
            self.validate()

    def test_damage_to_any_required_commitment(self):
        for key in ('lane0/0000.pt', 'lane1/0001.pt', 'lane0/0002.pt', 'lane0/0001.ready.json',
                    'lane1/0000.ready.json', 'window.json', 'scratch.pt'):
            with self.subTest(key=key):
                path = self.root/key
                saved = path.read_bytes()
                path.write_bytes(saved+b' ')
                with self.assertRaises(ValueError):
                    self.validate()
                path.write_bytes(saved)

    def test_evidence_required_even_for_retired_weight(self):
        for suffix in ('.choices.json', '.audit.json', '.provisional.json', '.retry.json'):
            with self.subTest(suffix=suffix):
                path = self.root/('lane0/0001'+suffix)
                saved = path.read_bytes()
                path.write_bytes(b'wrong')
                with self.assertRaisesRegex(ValueError, 'iteration evidence'):
                    self.prefix(0)
                path.write_bytes(saved)

    def test_manifest_cannot_authorize_omitting_tip(self):
        self.pin = self.write(dict(self.saved, omitted={'lane0/0002.pt': 'a'*64}))
        with self.assertRaisesRegex(ValueError, 'Changed restore prefix'):
            self.validate()


if __name__ == '__main__':
    unittest.main()
