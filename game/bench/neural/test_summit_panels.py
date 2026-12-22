"""E1293. Keep the Summit scoring population separate from its Ascent parents."""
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


class SummitPanels(unittest.TestCase):
    def test_ascent_and_prior_courses_do_not_import_the_new_launch(self):
        absent = dict.fromkeys(('summit_plan', 'summit_results', 'summit_rule'))
        with patch.dict(sys.modules, absent):
            prior = panels.study(ascent=True)
            self.assertEqual(prior.receipt, 'ascent.verified.json')
            for name in ('relay', 'stride', 'credit', 'cache', 'sweep', 'sustain', 'grow', 'reach', 'ascent'):
                with self.assertRaisesRegex(ValueError, 'single course'):
                    panels.study(summit=True, **{name: True})

    def test_unchanged_protocol_and_lane_rates_on_new_deals(self):
        field = panels.study(summit=True)
        parent = panels.study(ascent=True)
        self.assertEqual(field.root, Path('.neural/summit-field-e1293'))
        self.assertEqual(field.plan.TARGET, Path('.neural/cloud-summit-e1293'))
        self.assertEqual(field.receipt, 'summit.verified.json')
        self.assertEqual(field.results.__name__, 'summit_results')
        self.assertEqual(field.source, parent.source)
        self.assertEqual(field.rule.SEEDS, {'summit-a': (1907, 1913), 'summit-b': (1931, 1933)})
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
        for name in ('relay', 'stride', 'credit', 'cache', 'sweep', 'sustain', 'grow', 'reach', 'ascent', 'summit'):
            course = panels.study(**{name: True})
            for job in course.rule.SEEDS:
                root = course.root/job
                args = panels.command(root/'lane0-0', Path('player.pt'), job, root/'controls', field=course)
                deals.add(args[args.index('--deals')+1])
                caches.add(args[args.index('--control-cache')+1])
        self.assertEqual((len(deals), len(caches)), (20, 20))

    def test_reject_crossed_launch_or_controls(self):
        field = panels.study(summit=True)
        prior = panels.study(ascent=True)
        for module, key, value in ((field.plan, 'TARGET', prior.plan.TARGET),
                                   (field.plan, 'SEEDS', prior.rule.SEEDS),
                                   (field.rule, 'TREATMENT', {'summit-a': 0, 'summit-b': 1})):
            with patch.object(module, key, value), self.assertRaisesRegex(ValueError, 'Summit assignment'):
                panels.study(summit=True)
        field = replace(field, reference=lambda: 'reference')
        shared = {r: 'repeated-'+r for r in pooled.FINAL}
        with patch.object(panels, 'weights', return_value=({}, None)), \
                patch.object(panels, 'grid', return_value=(shared, {})), \
                self.assertRaisesRegex(ValueError, 'share references'):
            panels.run(None, 0, False, field)

    def test_need_two_own_publications_and_scope_each_score(self):
        field = panels.study(summit=True)
        journal = [f'{job} backed up 11 480 ' + 'a'*64 + ' 1234' for job in ('ascent-a', 'ascent-b', 'summit-a')]
        self.assertFalse(panels.ready(journal, 120, field.rule.SEEDS))
        journal.append('summit-b backed up 11 240 ' + 'b'*64 + ' 1235')
        self.assertTrue(panels.ready(journal, 120, field.rule.SEEDS))
        self.assertFalse(panels.ready(journal, 240, field.rule.SEEDS))
        pin = 'a'*64
        for mode, age in (('midpoint', 120), ('trend', 240)):
            args = ['--summit', '--through', str(age), '--'+mode, pin]
            with patch.object(pooled, mode) as reader, redirect_stderr(StringIO()):
                pooled.main(args)
                for other in ('--ascent', '--confirm'):
                    with self.assertRaises(SystemExit):
                        pooled.main([*args, other])
            reader.assert_called_once()
            self.assertIs(reader.call_args.args[0].rule, field.rule)
            self.assertEqual(reader.call_args.args[1:], (age, pin))


if __name__ == '__main__':
    unittest.main()
