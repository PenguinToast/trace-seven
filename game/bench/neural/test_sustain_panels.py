"""E1148. Isolate each development grid and its controls without running a panel."""
from contextlib import redirect_stderr
from dataclasses import replace
from io import StringIO
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_panels as panels
import pooled_growth as pooled
import sustain_rule
from test_sweep_growth import games


class SustainPanels(unittest.TestCase):
    def test_fresh_grids_share_the_frozen_scorer_only(self):
        field = panels.study(sustain=True)
        relay = panels.study(relay=True)
        sweep = panels.study(sweep=True)
        self.assertEqual(field.source, relay.source)
        self.assertEqual(field.root, Path('.neural/sustain-field-e1148'))
        self.assertEqual(field.receipt, 'sustain.verified.json')
        self.assertEqual(field.results.__name__, 'sustain_results')
        self.assertEqual(field.plan.TARGET, Path('.neural/cloud-sustain-e1148'))
        self.assertIs(field.rule, sustain_rule)
        deals, caches = set(), set()
        for course in (relay, sweep, field):
            for name in course.rule.SEEDS:
                parent = course.root/name
                cmd = panels.command(parent/'lane0-0', Path('player.pt'), name, parent/'controls', field=course)
                self.assertEqual(cmd[cmd.index('--deals')+1], name+'-dev')
                self.assertEqual(cmd[cmd.index('--control-cache')+1], str((parent/'controls').resolve()))
                self.assertEqual(cmd[cmd.index('--past')+1], str((relay.source/relay.plan.PAST).resolve()))
                self.assertEqual(cmd[cmd.index('--temperature')+1], '.6')
                self.assertEqual(cmd[cmd.index('--games')+1], '144')
                self.assertNotIn('--confirm', cmd)
                deals.add(cmd[cmd.index('--deals')+1])
                caches.add(cmd[cmd.index('--control-cache')+1])
        self.assertEqual((len(deals), len(caches)), (6, 6))

    def test_wait_for_both_matching_publications(self):
        def published(job, count):
            return f'{job} backed up 11 {count} ' + 'a'*64 + ' 123456'

        seeds = sustain_rule.SEEDS
        log = [published('sustain-a', 240), published('sustain-b', 239), published('sweep-b', 480)]
        self.assertFalse(panels.ready(log, 120, seeds))
        log.append(published('sustain-b', 240))
        self.assertTrue(panels.ready(log, 120, seeds))
        self.assertFalse(panels.ready(log, 240, seeds))

    def test_reject_cross_grid_controls(self):
        field = replace(panels.study(sustain=True), reference=lambda: 'reference')
        controls = {r: 'repeated-'+r for r in pooled.FINAL}
        with patch.object(panels, 'weights', return_value=({}, None)), \
                patch.object(panels, 'grid', return_value=(controls, {})), \
                self.assertRaisesRegex(ValueError, 'share references'):
            panels.run(None, 0, False, field)

    def test_pooled_midpoint_and_signed_terminal_trend(self):
        ages = (0, 120, 240)
        rows = {name: {(lane, t): games(t) for lane in pooled.LANES for t in ages}
                for name in sustain_rule.SEEDS}
        prior = dict(growth=json.loads(json.dumps(pooled.growth(rows, ages, None, rule=sustain_rule))),
                     mean_gpu_hours_per_learner=None)
        pin = 'b'*64
        with patch.object(pooled, 'read', return_value=(prior, rows)) as read:
            mid = pooled.main(['--sustain', '--through', '120'])
            end = pooled.main(['--through', '240', '--sustain', '--trend', pin])
        for call, args in zip(read.call_args_list, [(120,), (240, pin)], strict=True):
            field, *rest = call.args
            self.assertIs(field.rule, sustain_rule)
            self.assertEqual(tuple(rest), args)
        self.assertEqual(mid['runner']['transfer']['end'], 4*3*72)
        self.assertEqual(end['published'], pin)
        for seat in ('corp', 'runner'):
            row = end['results'][seat]['transfer']
            self.assertEqual((row['games'], row['end'], row['control']), (1728, 1008, 864))
            self.assertEqual(row['end_minus_control']['net_by_grid'], [72, 72])

    def test_ambiguous_or_unrecognized_course_rejected(self):
        for other in ('relay', 'stride', 'credit', 'cache', 'sweep'):
            with self.assertRaisesRegex(ValueError, 'single course'):
                panels.study(sustain=True, **{other: True})
        with patch.object(pooled, 'read') as read, redirect_stderr(StringIO()):
            for other in ('--relay', '--stride', '--sweep', '--confirm'):
                with self.assertRaises(SystemExit):
                    pooled.main(['--sustain', other, '--through', '120'])
            read.assert_not_called()


if __name__ == '__main__':
    unittest.main()
