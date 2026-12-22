"""E1239. Keep the same opponents on two fresh development grids."""
from contextlib import redirect_stderr
from io import StringIO
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_panels as panels
import pooled_growth as pooled


class ReachPanels(unittest.TestCase):
    def test_reach_does_not_reuse_deals_or_control_directories(self):
        field = panels.study(reach=True)
        self.assertEqual(field.root, Path('.neural/reach-field-e1239'))
        self.assertEqual(field.plan.TARGET, Path('.neural/cloud-reach-e1239'))
        self.assertEqual(field.receipt, 'reach.verified.json')
        self.assertEqual(field.results.__name__, 'reach_results')
        self.assertEqual(field.rule.__name__, 'reach_rule')
        deals, caches = set(), set()
        for name in ('relay', 'stride', 'credit', 'cache', 'sweep', 'sustain', 'grow', 'reach'):
            course = panels.study(**{name: True})
            self.assertEqual(course.source, field.source)
            for job in course.rule.SEEDS:
                root = course.root/job
                args = panels.command(root/'lane0-0', Path('player.pt'), job, root/'controls', field=course)
                self.assertEqual(args[args.index('--past')+1], str((field.source/field.plan.PAST).resolve()))
                self.assertNotIn('--confirm', args)
                deals.add(args[args.index('--deals')+1])
                caches.add(args[args.index('--control-cache')+1])
        self.assertEqual((len(deals), len(caches)), (16, 16))
        self.assertTrue({'reach-a-dev', 'reach-b-dev'} <= deals)

    def test_midpoint_requires_its_own_pinned_report(self):
        field = panels.study(reach=True)
        with self.assertRaisesRegex(ValueError, 'pinned midpoint'):
            pooled.read(field, 240, 'a'*64, midpoint=True)
        with self.assertRaisesRegex(ValueError, 'pinned midpoint'):
            pooled.read(field, 120, None, midpoint=True)
        args = ['--reach', '--through', '120', '--midpoint', 'a'*64]
        with patch.object(pooled, 'midpoint') as checked, redirect_stderr(StringIO()):
            pooled.main(args)
            with self.assertRaises(SystemExit):
                pooled.main([*args, '--trend', 'b'*64])
        checked.assert_called_once()
        self.assertIs(checked.call_args.args[0].rule, field.rule)
        self.assertEqual(checked.call_args.args[1:], (120, 'a'*64))

    def test_publications_and_scores_are_bound_to_reach(self):
        field = panels.study(reach=True)
        journal = [f'{job} backed up 1 480 ' + 'a'*64 + ' 1234' for job in ('grow-a', 'grow-b', 'reach-a')]
        self.assertFalse(panels.ready(journal, 120, field.rule.SEEDS))
        journal.append('reach-b backed up 2 240 ' + 'b'*64 + ' 1235')
        self.assertTrue(panels.ready(journal, 120, field.rule.SEEDS))
        self.assertFalse(panels.ready(journal, 240, field.rule.SEEDS))

        pin = 'c'*64
        with patch.object(pooled, 'trend') as trend, redirect_stderr(StringIO()):
            pooled.main(['--through', '240', '--reach', '--trend', pin])
            for option in ('--grow', '--confirm'):
                with self.assertRaises(SystemExit):
                    pooled.main(['--reach', option, '--through', '240', '--trend', pin])
        trend.assert_called_once()
        selected, age, digest = trend.call_args.args
        self.assertIs(selected.rule, field.rule)
        self.assertEqual((age, digest), (240, pin))
        with self.assertRaisesRegex(ValueError, 'single course'):
            panels.study(grow=True, reach=True)


if __name__ == '__main__':
    unittest.main()
