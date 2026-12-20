"""Reuse only complete, unchanged local simulator checks."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_sample as sample


class ReleaseSample(unittest.TestCase):
    def test_resume_only_after_a_matching_success(self):
        with TemporaryDirectory() as d:
            root = Path(d)
            exe, cache = root/'sim', root/'receipts'
            exe.write_bytes(b'build')
            pin = sample.digest(exe)
            paths = [root/f'{i:04d}.json' for i in range(2)]
            for i, path in enumerate(paths):
                path.write_bytes(b'work')
                path.with_suffix('.pt').write_bytes(b'weights')
                path.with_suffix('.choices.json').write_bytes(b'choices')
                checked = [dict(deal=j, digest=f'{i*432+j:064x}', winner='runner', steps=3, passes=1)
                           for j in range(432)]
                path.with_suffix('.audit.json').write_text(json.dumps(
                    dict(replayed=[], disputed=[], checked=checked)))
            calls = []

            def replay(path, binary):
                self.assertEqual(binary, exe)
                calls.append(path)
                return dict(workload=str(path), games=432, complete=432, recovered=0, steps=1296,
                            rows=864, seconds=1., unsupported=[], mismatched=[], regressions=[])

            def interrupted(path, binary):
                row = replay(path, binary)
                if path == paths[1]:
                    row['mismatched'] = [0]
                return row

            with self.assertRaisesRegex(ValueError, 'incorrect replay'):
                sample.check(paths, exe, pin, cache, replay=interrupted)
            actual = sample.check(paths, exe, pin, cache, replay=replay)
            self.assertEqual(calls, [*paths, paths[1]])
            self.assertEqual((actual['distinct'], actual['replayed_updates']), (864, 1))
            self.assertEqual(sample.check(paths, exe, pin, cache), dict(actual, replayed_updates=0))
            paths[0].with_suffix('.choices.json').write_bytes(b'new choices')
            with self.assertRaisesRegex(ValueError, 'No matching receipt'):
                sample.check(paths, exe, pin, cache)
            again = sample.check(paths, exe, pin, cache, replay=replay)
            self.assertEqual(calls, [*paths, paths[1], paths[0]])
            self.assertNotEqual(again['evidence'], actual['evidence'])
            exe.write_bytes(b'changed build')
            with self.assertRaisesRegex(ValueError, 'Unexpected executable'):
                sample.check(paths, exe, pin, cache, replay=replay)


if __name__ == '__main__':
    unittest.main()
