"""Exercise E1100's two independent development grids without playing games."""
from contextlib import redirect_stderr
from io import StringIO
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pooled_growth as pooled
import sweep_rule


def games(age):
    # Hold the Hard control fixed, alternate winners by family pair and
    # improve the candidate every half. Both learners reuse the same deals.
    result = []
    for i in range(144):
        control = 'corp' if i % 2 else 'runner'
        wins = {(one, other): control for rival in pooled.FINAL
                for one, other in [('hard', rival), (rival, 'hard')]}
        for rival in pooled.FINAL:
            wins['net', rival] = 'corp' if i < 36+age//5 else 'runner'
            wins[rival, 'net'] = 'runner' if i < 60+age//10 else 'corp'
        result.append(SimpleNamespace(families=divmod(i, 12), winners=wins))
    return dict(games=result)


class SweepGrowth(unittest.TestCase):
    def test_midpoint_and_terminal_trend_with_shared_controls(self):
        ages = (0, 120, 240)
        rows = {job: {(lane, t): games(t) for lane in pooled.LANES for t in ages}
                for job in ('sweep-a', 'sweep-b')}
        growth = pooled.growth(rows, ages, None, rule=sweep_rule)
        prior = dict(growth=json.loads(json.dumps(growth)), mean_gpu_hours_per_learner=None)
        pin = 'a'*64
        with patch.object(pooled, 'read', return_value=(prior, rows)) as read:
            mid = pooled.main(['--sweep', '--through', '120'])
            end = pooled.main(['--through', '240', '--sweep', '--trend', pin])
        self.assertEqual(len(read.call_args_list), 2)
        for call, args in zip(read.call_args_list, [(120,), (240, pin)], strict=True):
            field, *rest = call.args
            self.assertIs(field.rule, sweep_rule)
            self.assertEqual(field.root, Path('.neural/sweep-field-e1100'))
            self.assertEqual(field.receipt, 'sweep.verified.json')
            self.assertEqual(tuple(rest), args)
        self.assertEqual(mid['corp']['hard']['end'], 4*60)
        self.assertEqual(mid['runner']['transfer']['end'], 4*3*72)
        self.assertEqual(end['published'], pin)
        self.assertIsNone(end['mean_gpu_hours_per_learner'])
        for seat in ('corp', 'runner'):
            for rival, n in [('hard', 1), ('transfer', 3)]:
                row = end['results'][seat][rival]
                self.assertEqual((row['games'], row['end'], row['control']), (576*n, 336*n, 288*n))
                self.assertEqual(row['end_minus_control']['net_by_grid'], [24*n, 24*n])

    def test_ambiguous_course_rejected_before_reading_any_panels(self):
        with patch.object(pooled, 'read') as read, redirect_stderr(StringIO()):
            for other in ('--relay', '--stride'):
                with self.assertRaises(SystemExit):
                    pooled.main(['--sweep', other, '--through', '120'])
            read.assert_not_called()


if __name__ == '__main__':
    unittest.main()
