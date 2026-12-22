"""E1351. Check one inherited optimizer per pair, including the reversed B device."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import outlook_rule as rule
import summit_rule
import traverse_parents as source


ROOT = Path('.neural/cloud-summit-e1293')


class OutlookRule(unittest.TestCase):
    def test_review_does_not_authorize_a_manifest_or_a_different_parent(self):
        attempt = ROOT/source.ATTEMPT
        with patch.object(source, 'PARENTS', ''), self.assertRaisesRegex(ValueError, 'Traverse optimizer'):
            rule.review(attempt)
        with patch.object(rule, 'PARENTS', ''), patch.object(source, 'seal') as seal:
            with self.assertRaisesRegex(ValueError, 'reviewed Outlook'):
                rule.seal(attempt)
            seal.assert_not_called()
        with patch.object(rule, 'PARENTS', rule.digest(b'reviewed')), patch.object(
                rule, '_select', return_value=(b'changed', {})), self.assertRaisesRegex(ValueError, 'reviewed Outlook'):
            rule.seal(attempt)

    def test_original_workloads_and_fixture_must_match_both_slots(self):
        for name in rule.SEEDS:
            for small in (True, False):
                with self.assertRaisesRegex(ValueError, 'Unmatched'):
                    rule.check_workloads(name, 'lane1', b'first', b'second', small)
                with self.assertRaisesRegex(ValueError, 'Changed'):
                    rule.check_workloads(name, 'lane0', b'earlier', b'earlier', small)

    @unittest.skipUnless((ROOT/'origins.json').is_file(), 'Requires signed Summit origins')
    def test_four_summit_assignments_give_exactly_two_shared_base_rate_histories(self):
        # Use actual starting identities and synthetic terminal bytes. Never load a weight.
        base = summit_rule.Course((ROOT/'origins.json').read_bytes(), source.MANIFEST)
        stamp = rule.digest(b'CPU fixture')
        origin = source._continuation(stamp)
        parents, payloads = {}, {}
        for key in source.ORIGINS:
            parents[key], payloads[key] = {}, {}
            for lane in rule.LANES:
                record = origin.lineage(base, summit_rule, key, lane)
                data = payloads[key][lane] = (key+lane).encode()
                parents[key][lane] = dict(record, archive=rule.digest(key.encode()), checkpoint=rule.digest(data),
                                          adam_steps=record['initial_steps'] + 480)
        full = rule.canonical(dict(version=1, updates=240, plan=source.PLAN, launch=source.LAUNCH,
                                   report=stamp, parents=parents))
        attempt = ROOT/source.ATTEMPT
        with patch.multiple(source, source=origin, REPORT=stamp, PARENTS=rule.digest(full)), \
                patch.object(source, 'seal', return_value=(full, payloads)):
            reviewed = rule.review(attempt)
            with patch.object(rule, 'PARENTS', reviewed['PARENTS']):
                raw, weights = rule.seal(attempt)
                course = rule.Course(raw, rule.PARENTS)
                self.assertEqual(course.parents, reviewed['parents'])
                for index, job in enumerate(('outlook-a', 'outlook-b')):
                    key, old = 'traverse-'+job[-1], rule.LANES[index]
                    self.assertEqual(weights[job], payloads[key][old])
                    self.assertEqual(course.parents[job], parents[key][old])
                    self.assertEqual(rule._source('summit-'+job[-1], 'lane0'),
                                     rule.prior._source('summit-'+job[-1], old))
                    with self.assertRaises(ValueError):
                        rule.admit(course.parents[job], job, payloads[key][rule.LANES[1-index]])
                    arms = []
                    for slot, lane in enumerate(rule.LANES):
                        seed = rule.SEEDS[job][slot]
                        record = course.assignment(seed, lane, rule.WORKLOADS[f'{job}-{slot}'])
                        arms.append(record)
                        self.assertEqual((record['rate'], record['parent']['rate']), (3e-6, 3e-6))
                        args = SimpleNamespace(output=Path('.neural')/job/lane, seed=seed, lr=3e-6,
                                               epochs=2, entropy=rule.ENTROPY)
                        self.assertEqual(args, course.ppo_args(args, record))
                        args.epochs = 1
                        with self.assertRaises(ValueError):
                            course.ppo_args(args, record)
                    self.assertEqual(arms[0], arms[1])


if __name__ == '__main__':
    unittest.main()
