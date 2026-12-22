"""E1505. Run from operator game/ with --audit for full history and frozen Bun expansion."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import advance_registration as advance
import fresh_registration
from span_window import _bind
import test_advance_registration as previous
import voyage_registration as field


def _suffix(played, courses):
    # Preserve the E1442 physical-history checks and reserve both complete
    # E1466 rows, including the pairs filtered out of its actual control.
    check = _bind(previous.ascent.check_suffix, field=field)
    return check(played, (*courses, advance, field.Catalog))


audit = _bind(previous.audit, field=field, ascent=SimpleNamespace(check_suffix=_suffix))


class VoyageRegistration(unittest.TestCase):
    def test_reserve_advance_and_both_catalog_rows_before_sampling(self):
        with patch.object(fresh_registration, 'table', return_value=b'changed') as sample:
            for course in (advance, field.Catalog):
                with patch.object(course, 'ROUNDS', 1), self.assertRaisesRegex(ValueError, 'boundary'):
                    field.table()
            for start in (4512, 4513):
                with patch.object(field, 'START', start), self.assertRaisesRegex(ValueError, 'boundary'):
                    field.table()
            for seed in (2017, 2087, 2099):
                with patch.dict(field.SEEDS, {'voyage-b': (seed, 2113)}), self.assertRaisesRegex(ValueError, 'seed'):
                    field.table()
            sample.assert_not_called()
            with self.assertRaisesRegex(ValueError, 'E1466'):
                field.Catalog.table()
            sample.assert_called_once_with(4512, 2, generate=False)
            sample.reset_mock()
            with self.assertRaisesRegex(ValueError, 'E1505'):
                field.table(generate=True)
            sample.assert_called_once_with(4514, 240, generate=True)

    @unittest.skipUnless(shutil.which('bun'), 'Requires Bun for the ordinary rotation')
    def test_signed_field_excludes_the_entire_catalog_control(self):
        self.assertEqual(field.SEEDS, {'voyage-a': (2089, 2099), 'voyage-b': (2111, 2113)})
        raw = field.table(generate=True)
        self.assertEqual(sha256(raw).hexdigest(), '26258cad73a1c94c2fc757916bbc699cc75fb3d96919dab2e5dc7b968a704acd')
        with patch.object(field, 'table', return_value=raw):
            self.assertEqual(field.fingerprint(), field.REGISTRATIONS)
        doc = json.loads(raw)
        played = previous.sustain.physical(doc)
        reserved = previous.sustain.physical(json.loads(field.Catalog.table(generate=True)))
        self.assertEqual((field.MID, len(doc['registrations']), len(played), len(reserved)), (120, 240, 103_200, 860))
        self.assertTrue(played.isdisjoint(reserved))


if __name__ == '__main__':
    if sys.argv[1:] == ['--audit']:
        print(json.dumps(audit()))
    else:
        unittest.main()
