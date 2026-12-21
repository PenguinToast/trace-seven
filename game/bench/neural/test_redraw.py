"""Check paired opening effects, reproduction criteria and the no-simulation guard."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import redraw
from scorecard import Deal


def example():
    def game(i, end):
        who = ('corp', 'runner')
        families = ('corp-'+str(i//12), 'runner-'+str(i%12))
        g = Deal(families, (), ())
        for rival in redraw.FINAL:
            g.winners['net', rival] = 'corp'
            g.winners[rival, 'net'] = who[int(not end or i % 2 or rival == 'hard')]
            g.winners['hard', rival] = 'corp'
            g.winners[rival, 'hard'] = 'corp'
        return g

    jobs = ('sweep-a', 'sweep-b')
    rows = {job: {(lane, age): dict(games=[game(i, age) for i in range(144)])
                  for lane in redraw.LANES for age in (0, 240)} for job in jobs}
    return rows


class Redraw(unittest.TestCase):
    def test_siblings_and_opponents_share_opening_and_control(self):
        import sweep_rule
        result = redraw.summarize(example(), sweep_rule)
        self.assertTrue(result['diagnostic']['replicated'])
        runner = result['results']['runner']
        transfer = runner['transfer']
        self.assertEqual((transfer['games'], transfer['control_games']), (1728, 864))
        self.assertEqual((transfer['start'], transfer['end']), (1728, 864))
        self.assertEqual(transfer['gain']['net_by_grid'], [-432, -432])
        # Cloning the same outcomes across three rivals should not narrow the interval.
        for a, b in zip(transfer['gain']['paired95_pp'], runner['past']['gain']['paired95_pp'], strict=True):
            self.assertAlmostEqual(a, b, places=12)
        self.assertAlmostEqual(runner['hard_minus_transfer']['pp'], 50, places=12)
        self.assertEqual(transfer['families']['own']['declined'], 6)
        self.assertEqual(transfer['families']['opposing']['declined'], 12)

    def test_reproduction_requires_both_grids_and_strict_interval(self):
        gain = dict(pp=-2, paired95_pp=[-3, -1], net_by_grid=[-3, -7])
        gap = dict(pp=3)
        sample = dict(hard_minus_transfer=gap, transfer=dict(gain=gain))
        for key, value in [('pp', 0), ('net_by_grid', [0, -10]), ('paired95_pp', [-4, 0]),
                           ('paired95_pp', None)]:
            with patch.dict(gain, {key: value}):
                self.assertFalse(redraw.screen(sample)['replicated'])
        with patch.dict(gap, pp=0):
            self.assertFalse(redraw.screen(sample)['replicated'])

    def test_guard_rejects_cache_miss_and_any_live_baseline(self):
        class Fake:
            pool = 'dev'

            def run(self, play):
                return play(self.jobs)

        module = SimpleNamespace(ControlCache=Fake)
        with patch.dict(sys.modules, controls=module), patch.object(sys, 'path', list(sys.path)), \
                patch.object(sys, 'argv', ['-c', 'panel.py']), patch('runpy.run_path'):
            exec(redraw.WARM_ONLY, {})
        cache = Fake()
        play = Mock()
        with TemporaryDirectory() as tmp:
            cache.path = Path(tmp)/'controls'
            cache.jobs = [dict(corp='net', runner='hard')]
            with self.assertRaisesRegex(ValueError, 'Missing frozen'):
                cache.run(play)
            cache.path.touch()
            cache.jobs.append(dict(corp='past', runner='hard'))
            with self.assertRaisesRegex(ValueError, 'Refusing'):
                cache.run(play)
            play.assert_not_called()
            cache.jobs.pop()
            cache.run(play)
            play.assert_called_once_with(cache.jobs)


if __name__ == '__main__':
    unittest.main()
