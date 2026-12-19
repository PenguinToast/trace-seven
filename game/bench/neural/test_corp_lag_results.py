"""E423 offline evidence over both complete synthetic 32-round schedules."""
from dataclasses import replace
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from corp_lag_results import PROTOCOL, plan, rotation
from lagged_training import training
import queue_corp_lag
from test_lagged_training import fixture


def receipts(name='corp-lag-b'):
    return fixture(name, PROTOCOL, queue_corp_lag)


class CorpLagResults(unittest.TestCase):
    def test_both_orders_verify_rival_and_current_exclusions_separately(self):
        self.assertEqual((PROTOCOL.manifest, PROTOCOL.launch), (plan.PLAN, plan.LAUNCH))
        self.assertEqual(PROTOCOL.seeds, {'corp-lag-a': 593, 'corp-lag-b': 599})
        masks = []
        for name in PROTOCOL.seeds:
            data = receipts(name)
            runs, _, _ = training(**data)
            self.assertEqual(tuple(runs), plan.PAIRS[name][1])
            assignments = rotation._roles(data['files'], PROTOCOL)
            masks.append(set(assignments['dispatch_sha256']))
            self.assertEqual(len(masks[-1]), 32)
            for arm, stats in runs.items():
                self.assertEqual(stats['rival_decisions'], 54*32)
                self.assertEqual(stats['current_excluded_decisions'], 108*32)
                self.assertEqual(stats['all_decisions'], stats['decisions'] + (54+108)*32)
                for n in (16, 32):
                    counts = assignments['cumulative'][n][arm]
                    self.assertEqual((counts['corp']['excluded'], counts['runner']['excluded']), (54*n, 108*n))
        self.assertTrue(masks[0].isdisjoint(masks[1]))

    def test_commit_must_bind_narrower_dispatch_and_exact_cli(self):
        data = receipts()
        files = data['files']
        key = 'older/0017.ready.json'
        marker = json.loads(files[key])
        info = marker['log'][2]['rotation']
        args = marker['identity']['args']
        self.assertEqual(args[-3:], ['--rival-lag', '8', '--corp-rival-only'])
        for obj, change in [(info, dict(dispatch_sha256=info['roles_sha256'])),
                            (info, dict(corp_rival_only=1)),
                            (marker['identity'], dict(args=args[:-1]))]:
            with self.subTest(change=change), patch.dict(obj, change), patch.dict(
                    files, {key: json.dumps(marker).encode()}), self.assertRaises(ValueError):
                training(**data)
        for bad in (1, False):
            saved = dict(json.loads(files['older/args.json']), corp_rival_only=bad)
            with patch.dict(files, {'older/args.json': json.dumps(saved).encode()}), self.assertRaisesRegex(
                    ValueError, 'worker arguments'):
                training(**data)
        with patch.dict(data['hashes'], {'extra/0000.ready.json': 'a'*64}), self.assertRaisesRegex(
                ValueError, 'commit set'):
            training(**data)
        with patch.dict(data['study']['opening'], rival_decisions=108), self.assertRaisesRegex(
                ValueError, 'matched opening'):
            training(**data)

    def test_symmetric_recipe_and_e403_exception_cannot_leak_into_corp_lag(self):
        data = receipts()
        with self.assertRaises(ValueError):
            training(**dict(data, protocol=replace(PROTOCOL, arms=rotation.PROTOCOL.arms)))
        with patch.dict(data['queue'], worker=rotation.plan.WORKER), self.assertRaises(ValueError):
            training(**data)
        old = data['queue']['args']
        with patch.dict(data['queue'], args=[old[0], '--rotation-order', old[2]]), self.assertRaises(ValueError):
            training(**data)
        self.assertIsNone(rotation.simulator_exception('corp-lag-b', {}, {}, True, PROTOCOL))
        with self.assertRaisesRegex(ValueError, 'simulator exception'):
            rotation.simulator_exception('corp-lag-b', {'access-repair.json': b'{}'}, {}, True, PROTOCOL)

    def test_equal_seed_summary_requires_independent_dispatch_and_no_e403_note(self):
        def repeat(key, pp):
            return dict(opening=dict(rollout=key), checkpoints=dict(direct='same'),
                        assignments=dict(roles_sha256=[key], dispatch_sha256=['mask-'+key]),
                        controls={k: key for k in rotation.FINAL},
                        rows=[dict(rounds=32, seat='runner', opponent='transfer', games=432, pp=pp)])

        a, b = repeat('a', 3.), repeat('b', -1.)
        result = rotation.summarize(a, b, PROTOCOL)
        self.assertEqual(result['summary'][0]['mean_pp'], 1.)
        self.assertNotIn('E403', result['note'])
        b['assignments']['dispatch_sha256'] = a['assignments']['dispatch_sha256']
        with self.assertRaisesRegex(ValueError, 'dispatch'):
            rotation.summarize(a, b, PROTOCOL)


if __name__ == '__main__':
    unittest.main()
