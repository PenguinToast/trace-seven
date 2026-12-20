"""A shared baseline and paired sibling gains do not create extra openings."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controls import ControlCache, control_checksum
from span_cross import ENDPOINTS, PARENTS, MIDPOINTS, OPENINGS, REFERENCE, digest, schedule, settings
from span_cross_report import contrasts, growth, read


class CrossTests(unittest.TestCase):
    def test_second_half_is_paired_with_each_siblings_own_midpoint(self):
        # One sibling wins and the other loses every deal. Only the
        # individual contrasts change when they trade places at the end.
        table = {(arm, 'past', 'corp'): [(0, 1, 0, 1, 0, 1)]*OPENINGS for arm in 'ab'}
        stats = growth(table, 'past', 'corp')
        self.assertEqual(stats['openings'], 2*OPENINGS)
        self.assertEqual(stats['child_games'], 4*OPENINGS)
        self.assertEqual(stats['late']['pp'], 0)
        self.assertEqual(stats['full']['pp'], 50)
        self.assertEqual(stats['vs_hard_control']['pp'], -50)
        self.assertEqual(stats['by_seed']['b0']['late']['pp'], -100)
        self.assertEqual(stats['by_seed']['a1']['late']['pp'], 100)

    def test_cluster_siblings_before_estimating_uncertainty(self):
        rows = [(0, 1, 0, 1), (1, 0, 1, 1), (1, 0, 0, 0)]
        stats = contrasts(rows)
        self.assertEqual(stats['openings'], 3)
        self.assertEqual(stats['wins'], [2, 1, 1, 2])
        self.assertAlmostEqual(stats['average']['delta'], -1/3)
        self.assertEqual(stats['average']['delta'], stats['vs_hard_control']['delta'])
        self.assertNotEqual(stats['average']['paired95'], stats['vs_hard_control']['paired95'])
        same = contrasts([(b, a, a, h) for b, a, _, h in rows])
        self.assertEqual(same['average'], stats['first'])
        self.assertIsNone(contrasts([(0, 1, 0, 1), (0, 0, 1, 1)])['average']['paired95'])

    @patch('controls.runtime_identity', return_value={'binary': 'dummy'})
    def test_controls_cannot_change_between_siblings_or_borrow_another_lineup(self, _):
        ids = {**MIDPOINTS, 'a': PARENTS['span-a'], 'b': PARENTS['span-b']}
        source = json.dumps(dict(weights=ids)).encode()
        inference = dict(profile='manual-compact-9-pass')
        jobs = schedule('past')
        cfg = settings('a')
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            cache = ControlCache(root/'cache', cfg, jobs, REFERENCE, 17, True, ids['b'], inference)
            rows = [dict(i=i, steps=55, winner='runner', reason='points', corp='C', runner='R',
                         lists=['a'*16, 'b'*16], schedule=['dev-corp-1-a','dev-runner-2-b'])
                    for i in range(len(jobs))]
            control = control_checksum(cache.key, (dict(jobs[i], outcome=rows[i]) for i in cache.controls))
            for key in ('a','a0','a1'):
                record = dict(source=digest(source), config=cfg, reference=REFERENCE, pilot=ids[key],
                              rival=ids['b'], inference=inference, cache=cache.key, control=control,
                              hits=0 if key == 'a' else len(cache.controls), results=rows)
                path = root/(key+'-past.json')
                path.write_text(json.dumps(record))
            read(root, 'a', 'past', source, inference, {})
            end = root/'end'
            end.mkdir()
            proof = b'terminal'
            for key in ('a0', 'a1'):
                record.update(source=digest(proof), pilot=ENDPOINTS[key])
                (end/(key+'-past.json')).write_text(json.dumps(record))
            read(root, 'a', 'past', source, inference, {}, endpoint=(end, proof))
            (end/'a1-past.json').write_text(json.dumps(dict(record, pilot=MIDPOINTS['a1'])))
            with self.assertRaisesRegex(ValueError, 'candidate'):
                read(root, 'a', 'past', source, inference, {}, endpoint=(end, proof))
            record.update(source=digest(source), pilot=MIDPOINTS['a1'])
            rows[cache.controls[0]]['winner'] = 'corp'
            path.write_text(json.dumps(record))
            with self.assertRaisesRegex(ValueError, 'controls'):
                read(root, 'a', 'past', source, inference, {})
            rows[cache.controls[0]]['winner'] = 'runner'
            rows[cache.live[0]]['lists'][0] = 'f'*16
            path.write_text(json.dumps(record))
            with self.assertRaisesRegex(ValueError, 'deal'):
                read(root, 'a', 'past', source, inference, {})


if __name__ == '__main__':
    unittest.main()
