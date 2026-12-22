"""E1268. From operator game/ add --audit to verify the full physical pairing history."""
import json
from pathlib import Path
import shutil
import sys
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import ascent_registration as field
import fresh_registration
import reach_registration
from span_window import _bind
import stitch_registration
import test_reach_registration as reach
import test_sustain_registration as sustain


def check_suffix(played, courses):
    """Extend the through-Grow pairing check over all later reserved slices."""
    cursor, seen = reach_registration.START, set()
    for course in courses:
        if cursor != course.START:
            raise ValueError('Discontinuous training history')
        pairs = sustain.physical(json.loads(course.table()))
        if len(pairs) != course.ROUNDS*430 or pairs & played or pairs & seen:
            raise ValueError('Repeated registration')
        seen.update(pairs)
        cursor += course.ROUNDS
    if cursor != field.START:
        raise ValueError('Missing predecessor')
    return len(seen)


def audit():
    raw = field.table(generate=True)
    doc = json.loads(raw)
    early = _bind(sustain.early_history, field=field)()
    # E1239's check takes any 240-round proposal and compares it against
    # the pre-Reach registrations including the additional Context slice.
    history = reach.recent_history(doc)
    played = sustain.physical(doc)
    later = check_suffix(played, (reach_registration, stitch_registration))
    expanded = _bind(sustain.expansion, field=field)(raw, doc)
    return dict(early=early, recent=history['recent']+later, context=history['additional'],
                distinct=len(played), expanded=expanded)


class Ascent(unittest.TestCase):
    def test_skip_no_rounds_after_stitch(self):
        with patch.object(fresh_registration, 'table', return_value=b'bad') as sample:
            with patch.object(stitch_registration, 'ROUNDS', 41), self.assertRaisesRegex(ValueError, 'E1259'):
                field.table()
            sample.assert_not_called()
            with self.assertRaisesRegex(ValueError, 'E1268'):
                field.table(generate=True)
            sample.assert_called_once_with(3392, 240, generate=True)
        with self.assertRaisesRegex(ValueError, 'Discontinuous'):
            check_suffix(set(), (stitch_registration,))
        with self.assertRaisesRegex(ValueError, 'Missing'):
            check_suffix(set(), ())

    def test_physical_overlap_fails_even_if_table_indices_differ(self):
        keys = [set(range(430*240)), set(range(430*240, 430*280))]
        with patch.object(reach_registration, 'table', return_value='{}'), \
                patch.object(stitch_registration, 'table', return_value='{}'), \
                patch.object(sustain, 'physical', side_effect=keys[:1]+keys*2):
            for conflict in (0, 430*280-1):
                with self.assertRaisesRegex(ValueError, 'Repeated'):
                    check_suffix({conflict}, (reach_registration, stitch_registration))
            self.assertEqual(check_suffix({-1}, (reach_registration, stitch_registration)), 430*280)

    @unittest.skipUnless(shutil.which('bun'), 'Requires Bun')
    def test_all_printings_both_lists_each_round(self):
        raw = field.table(generate=True)
        doc = json.loads(raw)
        self.assertEqual(len(sustain.physical(doc)), 103_200)
        self.assertEqual((field.SEEDS, field.MID, len(doc['registrations'])),
                         ({'ascent-a': (1847, 1861), 'ascent-b': (1867, 1871)}, 120, 240))
        with patch.object(field, 'table', return_value=raw):
            self.assertEqual(field.fingerprint(), field.REGISTRATIONS)
        pool = {c['id'] for c in json.loads((HERE.parents[1]/'data/cards.json').read_bytes())}
        self.assertEqual(len(pool), 613)
        formats = ['standard']*161 + ['open']*269 + ['starter', 'boosted']
        for row in doc['registrations']:
            pairs = [(doc['decks'][a], doc['decks'][b]) for a, b in row]
            self.assertEqual([(a['side'], b['side'], a['format'], b['format']) for a,b in pairs],
                             [('corp', 'runner', f, f) for f in formats])
            self.assertEqual({k for pair in pairs for d in pair for k in (d['identity'], *d['cards'])}, pool)


if __name__ == '__main__':
    if sys.argv[1:] == ['--audit']:
        print(json.dumps(audit()))
    else:
        unittest.main()
