"""E1442. Keep the Advance scoring population separate from its Traverse parents."""
from contextlib import redirect_stderr
from dataclasses import replace
from io import StringIO
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_panels as panels
import pooled_growth as pooled


class AdvancePanels(unittest.TestCase):
    def test_traverse_and_prior_courses_do_not_import_the_new_launch(self):
        absent = dict.fromkeys(('advance_plan', 'advance_results', 'advance_rule'))
        with patch.dict(sys.modules, absent):
            prior = panels.study(traverse=True)
            self.assertEqual(prior.receipt, 'traverse.verified.json')
            for name in ('relay', 'stride', 'credit', 'cache', 'sweep', 'sustain', 'grow', 'reach', 'ascent', 'summit', 'traverse'):
                with self.assertRaisesRegex(ValueError, 'single course'):
                    panels.study(advance=True, **{name: True})

    def test_unchanged_protocol_and_lane_rates_on_new_deals(self):
        field = panels.study(advance=True)
        parent = panels.study(traverse=True)
        self.assertEqual(field.root, Path('.neural/advance-field-e1442'))
        self.assertEqual(field.plan.TARGET, Path('.neural/cloud-advance-e1442'))
        self.assertEqual(field.receipt, 'advance.verified.json')
        self.assertEqual(field.results.__name__, 'advance_results')
        self.assertEqual(field.source, parent.source)
        self.assertEqual(field.initial_weights, parent.root/'weights')
        self.assertEqual(field.rule.SEEDS, {'advance-a': (2069, 2081), 'advance-b': (2083, 2087)})
        for current, old in zip(field.rule.SEEDS, parent.rule.SEEDS, strict=True):
            for i in (0, 1):
                self.assertEqual(field.rule.rate(current, i), parent.rule.rate(old, i))
            folder = field.root/current
            args = panels.command(folder/'lane0-0', Path('player.pt'), current, folder/'controls', field=field)
            previous = panels.command(folder/'lane0-0', Path('player.pt'), old, folder/'controls', field=parent)
            expected = previous.copy()
            expected[expected.index('--deals')+1] = current+'-dev'
            self.assertEqual(args, expected)
            self.assertNotIn('--confirm', args)
        deals, caches = set(), set()
        for name in ('relay', 'stride', 'credit', 'cache', 'sweep', 'sustain', 'grow', 'reach', 'ascent', 'summit', 'traverse', 'advance'):
            course = panels.study(**{name: True})
            for job in course.rule.SEEDS:
                root = course.root/job
                args = panels.command(root/'lane0-0', Path('player.pt'), job, root/'controls', field=course)
                deals.add(args[args.index('--deals')+1])
                caches.add(args[args.index('--control-cache')+1])
        self.assertEqual((len(deals), len(caches)), (24, 24))

    def test_reject_crossed_launch_or_controls(self):
        field = panels.study(advance=True)
        prior = panels.study(traverse=True)
        for module, key, value in ((field.plan, 'TARGET', prior.plan.TARGET),
                                   (field.plan, 'SEEDS', prior.rule.SEEDS),
                                   (field.rule, 'TREATMENT', {'advance-a': 0, 'advance-b': 1})):
            with patch.object(module, key, value), self.assertRaisesRegex(ValueError, 'Advance assignment'):
                panels.study(advance=True)
        field = replace(field, reference=lambda: 'reference')
        shared = {r: 'repeated-'+r for r in pooled.FINAL}
        with patch.object(panels, 'weights', return_value=({}, None)), \
                patch.object(panels, 'grid', return_value=(shared, {})), \
                self.assertRaisesRegex(ValueError, 'share references'):
            panels.run(None, 0, False, field)

    def test_need_two_own_publications_and_scope_each_score(self):
        field = panels.study(advance=True)
        journal = [f'{job} backed up 11 480 ' + 'a'*64 + ' 1234' for job in ('traverse-a', 'traverse-b', 'advance-a')]
        self.assertFalse(panels.ready(journal, 120, field.rule.SEEDS))
        journal.append('advance-b backed up 11 240 ' + 'b'*64 + ' 1235')
        self.assertTrue(panels.ready(journal, 120, field.rule.SEEDS))
        self.assertFalse(panels.ready(journal, 240, field.rule.SEEDS))
        pin = 'a'*64
        for mode, age in (('midpoint', 120), ('trend', 240)):
            args = ['--advance', '--through', str(age), '--'+mode, pin]
            with patch.object(pooled, mode) as reader, redirect_stderr(StringIO()):
                pooled.main(args)
                for other in ('--traverse', '--confirm'):
                    with self.assertRaises(SystemExit):
                        pooled.main([*args, other])
            reader.assert_called_once()
            self.assertIs(reader.call_args.args[0].rule, field.rule)
            self.assertEqual(reader.call_args.args[1:], (age, pin))


if __name__ == '__main__':
    unittest.main()
