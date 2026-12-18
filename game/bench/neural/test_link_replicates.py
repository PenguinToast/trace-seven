"""Offline E208 checks. No worker imports, device access or model decoding."""
from copy import deepcopy
from dataclasses import replace
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import heads_replicates as heads
import link_replicates as links
from scorecard import Deal
import test_heads_replicates as fixtures
from test_scorecard import fixtures as panel_rows


class EvidenceTest(unittest.TestCase):
    def test_terminal_pair_and_launch_pin(self):
        with tempfile.TemporaryDirectory() as folder:
            attempt = Path(folder) / links.LINKS.root / 'attempt-recovered'
            controller = Path(folder) / 'local.log'
            log = (f'dual plan {links.LINKS.root} {links.LINKS.launch}\nattempt {attempt}\n'
                   f'links-b completed 7 0 {"b"*64} 9\nlinks-a completed 11 32 {"a"*64} 1\n')
            controller.write_text(log)
            self.assertEqual(heads.receipts(controller, attempt, study=links.LINKS),
                             {'links-b': 'b'*64, 'links-a': 'a'*64})
            for old, new in [('11 32', '11 31'), ('links-b completed', 'links-b pending'),
                             (links.LINKS.launch, heads.RATE.launch)]:
                controller.write_text(log.replace(old, new))
                with self.assertRaises(ValueError):
                    heads.receipts(controller, attempt, study=links.LINKS)

    def test_native_flags_and_ordered_schedule_are_arm_specific(self):
        cards = {str(i): 1 for i in range(611)}
        pairs = [[dict(identity='c', cards=cards), dict(identity='r', cards={})]] * 432
        spec = dict(seed='links-a/0/0', games=432, parallel=128, pairs=pairs)
        pin = heads.digest(json.dumps([pairs], separators=(',', ':')).encode())

        def schedule(arm):
            return links.schedule(json.dumps(dict(rounds=[spec])), 'links-a', arm)[0]

        with patch.object(links, 'REGISTRATIONS', pin), patch.object(links, 'LINKS', replace(links.LINKS, rounds=1)):
            a, b = schedule('access'), schedule('current')
            self.assertTrue(a['access_links'] and a['run_history'] and b.pop('current_links'))
            self.assertEqual(a, b)
            cards['0'] = cards.pop('0')  # Same counts, different physical order.
            with self.assertRaisesRegex(ValueError, 'ordered registration'):
                schedule('access')

    def test_each_receipt_binds_its_own_transfer_and_profile(self):
        for arm in links.PROFILES:
            receipt, _, check = fixtures.TrainingTest().evidence(
                arm, 'links-b', 281, protocol=links.LINKS, profile=links.profile(arm))
            self.assertEqual(check(receipt)[0]['games'], 432)
            for changed in [dict(seed=277), dict(lr=1e-5), dict(current_links=arm != 'current'),
                            dict(run_history=True), dict(access_links=False), dict(profile=heads.PROFILE),
                            dict(overlap_credit=False), dict(catalogue_padding=False),
                            dict(checkpoint='.neural/links-b/scratch.pt')]:
                with self.subTest(arm=arm, changed=changed), self.assertRaisesRegex(ValueError, 'Changed'):
                    check(deepcopy(receipt), **changed)
            receipt['identity']['args'][-1] = '--run-history'
            with self.assertRaisesRegex(ValueError, 'commit mismatch'):
                check(receipt)

    def test_cache_bytes_and_runner_profile_are_independently_verified(self):
        rows = list(panel_rows(12, heads.FINAL, cached=True))
        for row in rows:
            row.update(reference=links.LINKS.reference, seed=17, deals='links-b-dev', manual=True,
                       binary=True, headless=True, runtime='bun', temperature=.6, max_steps=6000,
                       workers=12, parallel=144, deterministic=True, profiles={'net': links.profile('current')})
        files = {'current-before/report.json': json.dumps(heads.evaluate(rows, games=12, details=True))}
        cache = {}
        for rival in heads.FINAL:
            group = [r for r in rows if next((r[k] for k in heads.SIDES if r[k] not in ('net', 'hard')), 'hard') == rival]
            files[f'current-before/{rival}.jsonl'] = '\n'.join(map(json.dumps, group))
            entry = dict(controls=[r['outcome'] for r in group if 'net' not in (r['corp'], r['runner'])],
                         checksum=group[0]['control_reference'])
            cache['dev/' + group[0]['control_key'] + '.json'] = heads.digest(
                json.dumps(entry, separators=(',', ':')).encode())

        def read(arm):
            return heads.panel(files, 'current-before', '2'*64, '3'*64, 'links-b-dev', links.LINKS,
                               profile=links.profile(arm), cache_hashes=cache)
        with patch.object(heads, 'GAMES', 12):
            self.assertEqual(len(read('current')[1]), 12)
            with self.assertRaisesRegex(ValueError, 'development protocol'):
                read('access')
            cache.popitem()
            with self.assertRaisesRegex(ValueError, 'cached'):
                read('current')

    def test_replications_share_both_initial_policies_but_reverse_order_and_change_seeds(self):
        def arm(name, order, gap):
            row = dict(seat='runner', opponent='hard', initial=dict(pp=2.),
                       endpoint=dict(pp=gap), gain_difference=dict(pp=gap-2.))
            return dict(workload=name, order=order, controls={k: name + k for k in heads.FINAL},
                        checkpoints={'full': 'f', 'current-before': 'c', 'access-before': 'a'}, rows=[row])

        a = arm('links-a', ['access', 'current'], 4.)
        b = arm('links-b', ['current', 'access'], -2.)
        jobs = [dict(name=k) for k in links.LINKS.seeds]
        with (patch.object(heads, 'plan', return_value=(jobs, {})),
              patch.object(heads, 'receipts', return_value=links.LINKS.seeds),
              patch.object(links, 'trial') as trial):
            trial.side_effect = [a, b]
            summary, = links.report(Path('attempt'), None)['summary']
            self.assertEqual(summary['gain_difference'], dict(mean_pp=-1., range_pp=[-4., 2.]))
            for changes in [dict(workload=a['workload']), dict(controls=a['controls']), dict(order=a['order']),
                            dict(checkpoints={**a['checkpoints'], 'current-before': 'x'})]:
                trial.side_effect = [a, dict(b, **changes)]
                with self.assertRaisesRegex(ValueError, 'shared anchors'):
                    links.report(Path('attempt'), None)


class ComparisonTest(unittest.TestCase):
    @staticmethod
    def panel(won):
        grid = []
        for i in range(144):
            winners = {}
            for opponent in heads.FINAL:
                winners['hard', opponent] = winners[opponent, 'hard'] = 'runner'
                winners['net', opponent] = 'corp'
                winners[opponent, 'net'] = 'runner' if i in won and opponent != 'hard' else 'corp'
            grid.append(Deal((), (), (f'c{i//12}-a', f'r{i%12}-a'), winners))
        return {}, grid

    def test_different_direct_transfers_pair_all_four_outcomes_by_deal(self):
        # Current finishes ahead by one deal but started ahead by two.
        panels = {key: self.panel(indices) for key, indices in (
            ('full', range(5)), ('access-before', []), ('access-after', [0]),
            ('current-before', [0, 1]), ('current-after', [0, 1]))}
        training = dict(access=dict(games=6912, wall_s=1800), current=dict(games=6912, wall_s=3600))
        groups = links.comparisons(panels)
        self.assertEqual(len(groups), 8)
        rows = {(r['seat'], r['opponent']): r for r in links.results(panels, training, groups)}
        self.assertEqual(len(rows), 10)
        t = rows['runner', 'transfer']
        self.assertEqual((t['games'], t['full'], t['hard_control']), (432, 15, 432))
        self.assertAlmostEqual(t['initial']['pp'], 200 / 144)
        self.assertAlmostEqual(t['endpoint']['pp'], 100 / 144)
        self.assertAlmostEqual(t['access']['pp_per_training_hour'], 200 / 144)
        self.assertAlmostEqual(t['gain_difference']['pp'], -100 / 144)
        self.assertIsNotNone(t['gain_difference']['paired95_pp'])
        for rival in heads.TRANSFER:
            self.assertEqual(t['gain_difference'], rows['runner', rival]['gain_difference'])
        self.assertIsNone(rows['runner', 'hard']['gain_difference']['paired95_pp'])
        self.assertEqual(rows['corp', 'transfer']['gain_difference']['pp'], 0)
        groups[-1]['rows'][0]['after'] += 1
        with self.assertRaisesRegex(ValueError, 'paired outcomes'):
            list(links.results(panels, training, groups))

    def test_paired_uncertainty_uses_same_opening_across_treatment_and_time(self):
        # Both arms gain one win. Pairing the same opening cancels exactly.
        games = {arm + stage: self.panel([0] if stage == '-after' else [])[1]
                 for arm in links.PROFILES for stage in ('-before', '-after')}
        self.assertEqual(links.gain_contrast(games, 'runner', heads.TRANSFER), dict(pp=0., paired95_pp=None))
        games['current-after'] = self.panel([1])[1]
        gap = links.gain_contrast(games, 'runner', heads.TRANSFER)
        self.assertEqual(gap['pp'], 0.)
        self.assertGreater(gap['paired95_pp'][1], 0.)


if __name__ == '__main__':
    unittest.main()
