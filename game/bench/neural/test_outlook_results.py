"""Check Outlook matched results, label receipts and compute attribution."""
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates
from dual_report import digest
import outlook_results as reader
from outlook_results import plan, worker
from span_window import _bind
import test_tempo_results as prior


def receipt(job, lane, i, record):
    row = prior.receipt(job, lane, i, record)
    device = tuple(plan.SEEDS).index(job)
    slot = plan.LANES.index(lane)
    enabled = slot != device
    data = dict(rollout_sha256=digest(f'{job}/{i}'.encode()),
                behavior_sha256=digest(f'{job}/b{i}'.encode()))
    row['log'][-4].update(data)
    row['log'][-2]['ppo']['behavior_kl'] = .002 if i < 16 else .007
    row['outlook'] = dict(device=device, slot=slot, iteration=i, enabled=enabled, games=432,
                          blocks=65, roots=480, terminals=410, changed=391 if enabled else 0,
                          live_sha256='a'*64, blend_sha256='b'*64, applied_sha256=('b' if enabled else 'a')*64,
                          passes=['c'*64, 'd'*64], **data)
    return row


class Outlook(unittest.TestCase):
    # E983's matched fixture uses a 12 by 12 grid. Reverse its synthetic
    # win counts so the treatment helps Runner and Corp losses stay visible.
    fixtures = _bind(prior.MatchedRates.fixtures, plan=plan, Course=plan.adapter.Course,
                     receipt=receipt, panel=lambda n: prior.panel(144-n))
    pair = _bind(prior.MatchedRates.pair, plan=plan,
                 reader=SimpleNamespace(detail=reader.detail, heads=reader.paired.heads))

    def test_equal_budget_two_devices_and_correlated_transfer_outcomes(self):
        result = reader.summarize(*self.pair())
        self.assertNotIn('fast', json.dumps(result, allow_nan=False))
        self.assertEqual(result['games'], 69120)
        self.assertAlmostEqual(result['pooled']['mean_gpu_hours_per_learner'], .25)
        for i, d in enumerate(result['devices']):
            self.assertEqual(d['pace']['games_h'], 69120)
            self.assertAlmostEqual(d['pace']['voluntary_s'], 2*40*610/1800)
            self.assertEqual(d['pace']['through_panels_games_h'], 62208)
            base, blend = (d['detail']['training'][k] for k in reader.ARMS)
            self.assertEqual((base['lane'], blend['lane']), (plan.LANES[i], plan.LANES[1-i]))
            self.assertAlmostEqual(blend['epoch2_behavior_kl'], .005)
            self.assertEqual(base['credit']['changed'], 0)
            self.assertEqual(blend['credit']['changed'], 391*40)
            self.assertEqual(blend['credit']['roots'], 480*40)
            self.assertEqual(blend['adam_steps'], base['adam_steps'])
        rows = {r['opponent']: r for r in result['summary'] if r['update'] == 40 and r['seat'] == 'runner'}
        rivals = rows['transfer']
        self.assertEqual(rivals['games'], 864)
        self.assertEqual(rivals['wins'], dict(parent=58*3, hard_control=864, base=80*3, outlook=130*3))
        gap = rivals['outlook_minus_base']
        self.assertEqual(gap['net_by_grid'], [90, 60])
        for x, y in zip(gap['paired95_pp'], rows['hard']['outlook_minus_base']['paired95_pp'], strict=True):
            self.assertAlmostEqual(x, y)
        self.assertAlmostEqual(gap['pp_per_1000_games'], gap['pp']/17.28)
        self.assertAlmostEqual(gap['pp_per_mean_gpu_hour'], 4*gap['pp'])
        self.assertTrue(result['replication']['passes'])
        self.assertTrue(result['replication']['corp_transfer_loss'])

    def test_no_reused_controls_restarted_timing_or_inconsistent_exposure(self):
        devices, parents = self.pair(resumed=True)
        with patch.dict(devices[0]['controls'], past=devices[1]['controls']['past']):
            with self.assertRaisesRegex(ValueError, 'reused grid'):
                reader.summarize(devices, parents)
        result = reader.summarize(devices, parents)
        self.assertIsNone(result['pooled'])
        self.assertNotIn('pp_per_mean_gpu_hour', json.dumps(result['summary']))
        self.assertTrue(all(d['pace'] is None for d in result['devices']))
        with patch.dict(devices[0]['training']['lane1'], decisions=1), self.assertRaisesRegex(ValueError, 'PPO'):
            reader.device_cost(devices[0])

    def test_reject_changed_pretraining_evidence_and_late_label_substitution(self):
        _, files, panels, course = self.fixtures(0)
        for i, field, value in ((0, 'passes', ['d'*64, 'c'*64]), (0, 'live_sha256', '0'*64),
                                (33, 'enabled', False), (39, 'applied_sha256', 'a'*64)):
            with self.subTest(i=i, field=field):
                key = f'lane1/{i:04d}.ready.json'
                row = json.loads(files[key])
                row['outlook'][field] = value
                with self.assertRaises(ValueError):
                    reader.detail(files | {key: json.dumps(row)}, panels, slot=0, course=course)
        with self.assertRaisesRegex(ValueError, 'opening inputs'):
            reader.detail(files | {'lane1/0000.choices.json': b'[]'}, panels, slot=0, course=course)
        counts = reader._coverage(files, dict.fromkeys(plan.LANES, dict(decisions=610*40)))
        self.assertEqual(counts['lane0']['backward'], 160)

    def test_hard_and_a_single_rival_cannot_select_the_next_run(self):
        rows = reader.summarize(*self.pair())['summary']
        by_rival = {r['opponent']: r['outlook_minus_base'] for r in rows
                    if r['update'] == 40 and r['seat'] == 'runner'}
        by_rival['hard']['pp'] = -100
        self.assertTrue(reader.replication(rows)['passes'])
        with patch.dict(by_rival['transfer'], paired95_pp=[0., 2.]):
            self.assertFalse(reader.replication(rows)['passes'])
        by_rival['hard']['pp'] = 100
        for k in ('guarded', 'past'):
            by_rival[k].update(net_by_grid=[0, 0], pp=0)
        by_rival['transfer'].update(by_rival['medium'])
        self.assertFalse(reader.replication(rows)['passes'])
        with self.assertRaisesRegex(ValueError, 'Missing or repeated'):
            reader.replication(rows[1:])

    def test_sealed_plan_rate_and_development_assignment(self):
        with patch.object(plan, 'PLAN', 'a'*64), patch.object(plan, 'LAUNCH', 'b'*64):
            study = reader.protocol()
            with patch.dict(plan.TREATMENT, {'outlook-a': 0}), self.assertRaises(ValueError):
                reader.protocol()
        for job, streams in plan.SEEDS.items():
            queue = dict(args=['.neural/'+job], worker='native', torch='test')
            for i, lane in enumerate(plan.LANES):
                file = lane+'-workload.json'
                hashes = {file: plan.WORKLOADS[f'{job}-{i}'], 'experiment.json': 'test', 'scratch.pt': job}
                identity, settings = bounded_replicates.worker(queue, hashes, lane, streams[i],
                                                              protocol=study, workload=file)
                expected = worker.command(Path('.neural')/job, i, streams[i], study.exe, False)
                self.assertEqual(identity['args'], [v.replace('\\', '/') for v in expected])
                self.assertEqual(settings['lr'], 3e-6)


class Families(unittest.TestCase):
    def test_shared_deck_family_effect_cancels_despite_reordered_grid(self):
        pairs = [(c, r) for c in range(12) for r in range(12)]
        key = (40, 'runner', 'transfer')
        grids = []
        for i, order in enumerate((pairs, pairs[::-1])):
            active = [3*int(c == 0) for c, _ in order]
            empty = [0]*len(order)
            scores = dict(parent=empty, hard_control=empty, base=active if i else empty,
                          outlook=empty if i else active)
            grids.append(dict(key=f'outlook-{"ab"[i]}-dev', families=order, scores={key: scores}))
        row = dict(update=40, seat='runner', opponent='transfer', games=864,
                   wins=dict(parent=0, hard_control=0, base=36, outlook=36),
                   outlook_minus_base=dict(pp=0., net_by_grid=[36, -36]))
        result, = reader.crossed([row], grids)
        self.assertEqual(result['estimates']['outlook_minus_base']['crossed95'], [0., 0.])
        self.assertAlmostEqual(result['estimates']['outlook_minus_parent']['pp'], 100/24)
        grids[1]['key'] = grids[0]['key']
        with self.assertRaisesRegex(ValueError, 'streams'):
            reader.crossed([row], grids)


if __name__ == '__main__':
    unittest.main()
