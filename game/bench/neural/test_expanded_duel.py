"""Coverage, paired wins and receipt isolation for E1244."""

import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import expanded_duel as duel


def games():
    return [dict(deal=i, steps=50, passes=20, winner=duel.SIDES[i % 2], digest=f'{i:064x}')
            for i in range(24)]


class ExpandedDuel(unittest.TestCase):
    def test_physical_overlap_ignores_edited_names_and_edition(self):
        pairs = [{s: dict(identity=s, cards={str(i): 2}) for s in duel.SIDES} for i in range(24)]
        previous = [dict(corp=dict(identity='corp', cards={'7': 2}, name='edited', format='old'),
                         runner=dict(identity='runner', cards={'30': 3}))]
        with patch.object(duel, 'SCHEDULE', duel.game.hash_json(pairs)):
            duel.verify_pairs(pairs, [])
            with self.assertRaisesRegex(ValueError, 'overlap'):
                duel.verify_pairs(pairs, [previous])
            with self.assertRaisesRegex(ValueError, 'registration'):
                duel.verify_pairs(pairs[::-1], [])

    def test_mirror_uses_separate_recurrent_batches_and_swaps_only_one_role(self):
        parent = dict(weights=[1])
        child = dict(weights=[2])
        a, b = duel.policies('mirror', parent, None)
        self.assertEqual(a, b)
        self.assertIsNot(a, b)
        self.assertEqual(duel.policies('corp', parent, child), (child, parent))
        self.assertEqual(duel.policies('runner', parent, child), (parent, child))
        with self.assertRaisesRegex(ValueError, 'candidate'):
            duel.policies('corp', parent, parent)

    def test_paired_changes_grouped_by_seat_and_edition(self):
        rows = {arm: games() for arm in ('mirror', 'corp', 'runner')}
        rows['corp'][1]['winner'] = 'corp'
        rows['corp'][2]['winner'] = 'runner'
        rows['runner'][14]['winner'] = 'runner'
        rows['runner'][17]['winner'] = 'corp'
        report = duel.score(rows)
        self.assertEqual(report['standard']['corp'],
                         dict(games=8, parent=4, child=4, gained=1, lost=1, net=0, pp=0.))
        self.assertEqual(report['historical']['runner']['pp'], 12.5)
        self.assertEqual(report['reboot']['runner']['pp'], -12.5)
        self.assertEqual(report['all']['runner']['games'], 24)
        self.assertEqual(report['all']['runner']['parent'], 12)

    def test_excludes_partial_or_reordered_arms(self):
        table = {arm: games() for arm in ('mirror', 'corp', 'runner')}
        for changed in (games()[:-1], games()[::-1], [dict(games()[0], winner=None), *games()[1:]]):
            with self.assertRaisesRegex(ValueError, 'Incomplete'):
                duel.score(dict(table, runner=changed))
        del table['runner']
        with self.assertRaisesRegex(ValueError, 'All three'):
            duel.score(table)

    def test_shared_mirror_reused_but_cannot_cross_suites(self):
        simulate = Mock(return_value=games())
        with TemporaryDirectory() as folder:
            path = Path(folder).resolve()/'mirror.json'
            for pin in ('1'*64, '2'*64):
                self.assertEqual(duel.collect(path, 'mirror', dict(seed=4), pin, simulate), games())
            with self.assertRaisesRegex(ValueError, 'Changed'):
                duel.collect(path, 'mirror', dict(seed=5), pin, simulate)
            with self.assertRaisesRegex(ValueError, 'Changed'):
                duel.collect(path, 'corp', dict(seed=4), pin, simulate)
            with self.assertRaises(FileExistsError):
                duel.publish(path, dict(different=True))
            self.assertEqual(duel.collect(path, 'mirror', dict(seed=4), pin, simulate), games())
            simulate.assert_called_once()
            edited = json.loads(path.read_bytes())
            edited['rows'][0]['winner'] = 'runner'
            path.write_text(json.dumps(edited))
            with self.assertRaisesRegex(ValueError, 'Changed'):
                duel.collect(path, 'mirror', dict(seed=4), pin, simulate)
            simulate.assert_called_once()

    def test_child_requires_exact_midpoint_and_adam_continuity(self):
        with TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            first = dict(sha256='1'*64, receipt=dict(adam=[12, 14], previous=None))
            last = dict(sha256='2'*64, receipt=dict(adam=[15, 19], previous=first['sha256']))
            for index, record in enumerate((first, last)):
                dest = root/f'round-{index}'
                dest.mkdir()
                (dest/'verified.json').write_text(json.dumps(record))
            with self.assertRaisesRegex(ValueError, 'Different child'):
                duel.reload_child(dest, '3'*64, None, None, None)
            with patch.object(duel.course, 'resume', side_effect=[first['receipt'], last['receipt']]):
                with self.assertRaisesRegex(ValueError, 'evidence'):
                    duel.reload_child(dest, last['sha256'], None, None, None)


if __name__ == '__main__':
    unittest.main()
