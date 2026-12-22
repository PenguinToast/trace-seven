from contextlib import contextmanager
from hashlib import sha256
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_trend_score as score


PIN = 'a'*64
KEYS = [((f'c{i}', f'r{j}'), None) for i in range(12) for j in range(12)]


def identity(origin):
    return dict(origin=origin, seed='trend-dev-e1420-'+origin[0], code={'turn_trend.py': PIN},
                chain='lineage', reference='referee', torch='torch', runtime='cpu')


@contextmanager
def synthetic():
    """No deployment, weights, live receipts or development games."""
    root, files = Path('synthetic-trend'), {}
    for origin in score.ORIGINS:
        spec = identity(origin)
        for shard in range(2):
            folder = root/f'{origin}-{shard}'
            pins = {}
            for start in score.study.offsets(shard):
                jobs = score.study.config(spec['seed'], start)['jobs']
                games = [dict(**job, tally=dict(late_rows=1, first=1), steps=2, winner='runner',
                              phases='0', changes='0', trace='0'*64) for job in jobs]
                data = dict(games=games, spec=spec, rows=len(games), seconds=.1)
                raw = json.dumps(data).encode()
                files[folder/f'{start}.json'] = raw
                pins[str(start)] = sha256(raw).hexdigest()
            files[folder/'complete.json'] = json.dumps(dict(spec=spec, batches=pins)).encode()

    def read(path):
        if path not in files:
            raise ValueError('Missing receipt')
        return SimpleNamespace(read_bytes=lambda: files[path])

    with (patch.object(score.study, 'OUTPUT', root), patch.object(score.study, 'identity', identity),
          patch.object(score, 'families', return_value=KEYS), patch.object(score, 'regular', read),
          patch.dict(score.study.checked.__globals__, regular=read),
          patch.object(Path, 'exists', autospec=True, side_effect=files.__contains__)):
        yield root, files


class TrendScore(unittest.TestCase):
    def test_main_interaction_with_matching_grid_and_opposing_hard(self):
        wins = np.zeros((144, 4, 3, 5), dtype=np.uint8)
        wins[:, :, 2, 0] = 1  # Base wins against Hard only.
        wins[:, :, :2, 1] = 1
        wins[:, :, 1:, 2] = 1
        wins[:, :, 0, 3] = 1
        wins[:, :2, 1, 4] = 1
        result = score.analyze(wins, KEYS)
        field = result['transfer']
        self.assertEqual(field['n_each'], 1152)
        self.assertEqual(field['wins'], dict(base=0, further=1152, back=576, first=576, later=288))
        self.assertEqual(field['flips']['further_minus_back'], dict(gained=576, lost=0))
        self.assertEqual(field['by_origin']['a0']['n_each'], 288)
        interaction = field['effects']['main_interaction']
        self.assertEqual(interaction['pp'], 25.)
        self.assertEqual(interaction['by_origin']['a'], 0.)
        self.assertEqual(interaction['by_origin']['b1'], 50.)
        for metric in ('paired95_pp', 'crossed95_pp'):
            np.testing.assert_allclose(interaction[metric], [25., 25.])
        self.assertEqual(result['hard']['effects']['further_minus_base']['pp'], -100.)
        self.assertEqual(result['all']['n_each'], 1728)
        self.assertAlmostEqual(result['all']['effects']['further_minus_base']['pp'], 100/3)

    def test_exposure_distinguishes_eligible_menus_and_actual_changes(self):
        tally = dict(first=1, later=3, other=8, forced=2, first_tv=.1, later_tv=.4,
                     other_different=4, changed=1)
        use = score.exposure(dict(arm='first', tally=tally))
        self.assertEqual((use['eligible'], use['changed'], use['rows'], use['eligible_tv']), (1, 1, 14, .1))
        with self.assertRaisesRegex(ValueError, 'Impossible changes'):
            score.exposure(dict(arm='base', tally=tally))

    def test_incomplete_receipts_allow_only_coverage(self):
        with synthetic() as (root, files):
            del files[root/'b1-1'/'complete.json']
            with patch.object(score.study, 'checked', side_effect=AssertionError('Scored partial games')):
                coverage = score.collect(PIN, progress=True)
                self.assertEqual((len(coverage['complete']), coverage['games']), (7, 8640))
                self.assertNotIn('panels', coverage)
                self.assertNotIn('exposure', coverage)
                with self.assertRaisesRegex(ValueError, 'Missing receipt'):
                    score.collect(PIN)

    def test_complete_receipts_bind_the_driver_and_every_batch(self):
        with synthetic() as (root, files):
            with self.assertRaisesRegex(ValueError, 'Driver changed'):
                score.collect('b'*64)
            report = score.collect(PIN)
            self.assertEqual((report['games'], report['observations'], report['batches']), (8640, 8640, 192))
            self.assertEqual(report['panels']['transfer']['effects']['further_minus_base']['pp'], 0.)
            files[root/'a0-0'/'0.json'] += b' '
            with self.assertRaisesRegex(ValueError, 'Changed batch'):
                score.collect(PIN)


if __name__ == '__main__':
    unittest.main()
