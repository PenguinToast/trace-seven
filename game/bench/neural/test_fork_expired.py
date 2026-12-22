"""A closed predecessor can only release a redundant shared input archive."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fork_expired import validate


class Expired(unittest.TestCase):
    def test_single_shared_archive_and_empty_private_slots(self):
        slots = {k: dict(files=0, missing=679, bytes=0) for k in ('0','1')}
        slots['inputs'] = dict(files=1, missing=0, bytes=456)
        row = dict(committed=False, seed=True, launch='a'*64, slots=slots, total_bytes=456)
        validate(row, 'a'*64, 678, 456)
        private = slots | {'0': dict(files=1, missing=678, bytes=1),
                           'inputs': dict(files=1, missing=0, bytes=455)}
        for edit in (dict(slots=private), dict(seed=False), dict(committed=True),
                     dict(total_bytes=455), dict(launch='b'*64)):
            with self.assertRaisesRegex(RuntimeError, 'only one shared'):
                validate(row | edit, 'a'*64, 678, 456)


if __name__ == '__main__':
    unittest.main()
