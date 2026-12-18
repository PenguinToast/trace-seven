"""Synthetic frozen evaluation logs. No models or games are needed."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import access_trial_report as reader
from test_scorecard import fixtures


def lines(path, records):
    path.write_text(''.join(json.dumps(r) + '\n' for r in records), encoding='utf8')


class AccessReportTests(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.extra = self.root / 'continue'
        self.links = self.root / 'access-continue'
        self.cache = self.root / 'controls'
        (self.cache / 'dev').mkdir(parents=True)
        args = dict(directory=str(self.root), scratch=str(reader.SOURCE), past=str(reader.PAST),
                    games=4, workers=2, parallel=4, runtime='bun', deals='example', access_links=True)
        self.plan = dict(arguments=args, arms=reader.PROFILES, pairs=reader.PAIRS,
                         frozen=dict(scratch=reader.ARCHIVES['full'], past=reader.ARCHIVES['past']))
        (self.root / 'experiment.json').write_text(json.dumps(self.plan))
        extensions = {'v6': self.extra, 'v8': self.links}
        profiles = dict(reader.PROFILES, v6='manual-compact-6', v8='manual-compact-8')
        for arm, path in extensions.items():
            path.mkdir()
            (path / 'experiment.json').write_text(json.dumps(dict(
                source=self.plan, arm=arm, expected=profiles[arm], cache=str(self.cache))))
        self.enterContext(patch.object(reader, 'verify_archive'))
        self.enterContext(patch.object(reader, 'plan_check'))
        for arm, profile in profiles.items():
            panel = extensions.get(arm, self.root) / ('scratch-' + arm)
            panel.mkdir()
            (panel / 'plan.json').touch()
            for opponent in reader.FINAL:
                rows = list(fixtures(4, [opponent], transfer_loss=arm == 'v8-pass', cached=True))
                for r in rows:
                    r.update(seed=17, checkpoint=reader.ARCHIVES[arm], binary=True,
                             past=reader.ARCHIVES['past'] if opponent == 'past' else None,
                             workers=2, parallel=4, runtime='bun', headless=True, manual=True,
                             sample=True, temperature=.6, deterministic=True, max_steps=6000)
                    if profile:
                        r['profiles'] = dict(net=profile)
                controls = [r['outcome'] for r in rows if 'net' not in (r['corp'], r['runner'])]
                ref = rows[0]['control_reference']
                (self.cache / 'dev' / (rows[0]['control_key'] + '.json')).write_text(
                    json.dumps(dict(controls=controls, checksum=ref)))
                lines(panel / f'{opponent}.jsonl', rows)
                neural = 800 if opponent == 'past' else 400
                arena = dict(games=8, seconds=2, steps=800, neural_steps=neural - 70 * arm.endswith('-pass'),
                             pack_s=.5, read_s=.5, inference_s=.5, sample_record_s=.25)
                cold = arm == 'full'
                wins = 0 if arm == 'v8-pass' and opponent != 'hard' else 2
                counts = [dict(side=side, opponent=opponent, pairs=4, wins=wins,
                               finishes={'points': wins} if wins else {}, excluded=0, neural_stalls=0)
                          for side in reader.SIDES]
                lines(panel / f'{opponent}.log', ([dict(arena=dict(seconds=1000))] if cold else []) + [
                    dict(arena=arena), dict(control_cache_hits=0 if cold else len(controls),
                    challenger_games=8, control_games=len(controls), control_reference=ref), *counts, dict(seconds=4)])

    def test_timing_excludes_cold_controls_and_does_not_credit_past_rows_to_candidate(self):
        result = reader.report(self.root, self.extra)
        self.assertNotIn('interaction', result)
        self.assertEqual(len(result['comparisons']), 5)
        self.assertEqual(result['arms']['full']['total']['seconds'], 8)
        self.assertEqual(result['arms']['full']['total']['scripted_candidate_rows_per_s'], 200)
        times = result['arms']['v6-pass']['by_opponent']
        self.assertIsNone(times['past']['candidate_rows'])
        self.assertEqual(times['past']['omitted_continues'], 70)
        self.assertIsNone(times['medium']['omitted_continues'])
        self.assertEqual(result['comparisons'][-1]['timing_delta']['past_omitted_continues'], 70)

    def test_four_cell_interaction_clusters_three_opponents_in_each_of_four_deals(self):
        result = reader.report(self.root, self.extra, access_continue_arm=self.links)
        self.assertEqual(len(result['comparisons']), 8)
        self.assertEqual(len(result['interaction']), 4)
        for row in result['interaction']:
            if row['opponent'] == 'hard':
                self.assertEqual(row['delta'], 0)
                self.assertIsNone(row['paired95'])
                continue
            # The three rivals on each opening repeat the same four contrasts
            # [0, 1, 1, 0]. Treating them as 12 samples shrinks the interval.
            self.assertEqual((row['games_per_arm'], row['deals']), (12, 4))
            self.assertEqual((row['v8_all_minus_bypass'], row['v6_all_minus_bypass']), (.5, 0))
            self.assertEqual(row['delta'], .5)
            self.assertAlmostEqual(row['paired95'][0], .5 - reader.Z / 12**.5)
            self.assertAlmostEqual(row['paired95'][1], .5 + reader.Z / 12**.5)

    def test_shared_all_prompt_effect_cancels_within_deal_including_variance(self):
        ordinary, loss = [reader.load(fixtures(4, reader.FINAL, transfer_loss=lose), 0, 4, False)[1]
                          for lose in (False, True)]
        rows = list(reader.interaction({'v6': ordinary, 'v6-pass': loss, 'v8': ordinary, 'v8-pass': loss}))
        self.assertEqual(rows[0]['v6_all_minus_bypass'], .5)
        self.assertTrue(all(row['delta'] == 0 and row['paired95'] is None for row in rows))

    def test_v8_requires_matching_v6_and_complete_requested_panels(self):
        with self.assertRaisesRegex(ValueError, 'requires --continue-arm'):
            reader.report(self.root, access_continue_arm=self.links)
        with self.assertRaisesRegex(ValueError, 'Unmatched Continue'):
            reader.report(self.root, self.extra, access_continue_arm=self.extra)
        (self.links / 'scratch-v8' / 'hard.log').write_text('')
        with self.assertRaisesRegex(ValueError, 'Incomplete v8/hard'):
            reader.report(self.root, self.extra, access_continue_arm=self.links)
        partial = reader.report(self.root, self.extra, partial=True, access_continue_arm=self.links)
        self.assertEqual(partial['arms']['v8']['missing'], ['hard'])
        self.assertEqual((partial['comparisons'], partial['interaction']), ([], []))

    def test_transfer_clusters_repeated_opponents_and_separates_hard(self):
        result = reader.report(self.root)
        self.assertEqual(len(result['comparisons']), 3)
        rows = result['comparisons'][1]['rows']
        transfer, = (r for r in rows if r['seat'] == 'runner' and r['opponent'] == 'transfer')
        self.assertEqual((transfer['games'], transfer['deals'], transfer['delta']), (12, 4, -.5))
        self.assertEqual(transfer['paired95'], rows[5]['paired95'])
        self.assertEqual(rows[-1]['delta'], 0)

    def test_explicit_continue_arm_cannot_disappear_or_publish_early_comparisons(self):
        (self.extra / 'scratch-v6' / 'medium.log').write_text('')
        with self.assertRaisesRegex(ValueError, 'Incomplete v6/medium'):
            reader.report(self.root, self.extra)
        result = reader.report(self.root, self.extra, partial=True)
        self.assertEqual(result['comparisons'], [])
        self.assertEqual(result['arms']['v6']['missing'], ['medium'])

    def test_changed_controls_or_decks_fail_even_in_progress_mode(self):
        path = self.root / 'scratch-v8-pass' / 'medium.jsonl'
        rows = list(reader.read_rows([path]))
        rows[0]['outcome']['reason'] = 'flatline'
        lines(path, rows)
        with self.assertRaisesRegex(ValueError, 'reference'):
            reader.report(self.root, partial=True)
        rows[0]['outcome']['reason'] = 'points'
        rows[-1]['outcome']['lists'][0] = '9' * 16
        lines(path, rows)
        with self.assertRaisesRegex(ValueError, 'list|deck'):
            reader.report(self.root)

    def test_rejects_candidate_result_disagreeing_with_logged_count(self):
        path = self.root / 'scratch-full' / 'hard.jsonl'
        rows = list(reader.read_rows([path]))
        rows[1]['outcome']['winner'] = 'corp'
        lines(path, rows)
        with self.assertRaisesRegex(ValueError, 'outcomes'):
            reader.report(self.root)


if __name__ == '__main__':
    unittest.main()
