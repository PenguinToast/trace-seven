"""Matched coverage, clocks and failure conditions for the E498 comparison."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import guard_results as results


def update(arm, i):
    padding = dict(steps=dict(live=6, allocated=16), board=dict(live=18, allocated=48),
                   actions=dict(live=11, allocated=32))
    epoch = dict(steps=6, choices=4, padding=padding, policy_loss=0., value_mse=.1,
                 entropy=.8, change_loss=.1, behavior_kl=.01, clip_fraction=.02)
    match = dict.fromkeys(results.base.HASHES, 'b'*64)
    match.update(initial=results.base.trial.PARENT, games=2, steps=6, decisions=4,
                 forced_passes=1, corp_wins=1, ppo=[epoch, epoch])
    ppo = dict(observations=6, peaks=[2, 3], maxima=[3, 2], fallback='none',
               passes=[dict(forward=1, backward=1, board=48, actions=32)]*2)
    submit = dict(queued=True, passes=[dict(gathers=1, norm_groups=[1], model_tensors=104,
                                           optimizer_tensors=300)]*2)
    guard = dict(guard=arm, signature='a'*64, frames=4, rows=6, peak=3, sends=6)
    routes = dict(ordered_actor=None, host_guard=guard, ordered_submit=submit, ordered_ppo=ppo,
                  replayed=[], disputed=[], graphs=None)
    timing = dict(segment=1, wall_s=6*(i+1), native_s=2., rollout_s=2.1, recovery_s=0.,
                  audit_s=.1, staging_s=.5, credit_s=.1, save_s=.05, effective_lr=3e-6,
                  total_s=4.75, epochs_s=[1., 1.], peak_MiB=0, ppo_no_prefill=True)
    return dict(iteration=i, routes=routes, timing=timing, match=match,
                checkpoint_sha256='c'*64, receipt_sha256='d'*64)


class GuardEvidence(unittest.TestCase):
    def test_every_frame_and_resident_observation_must_be_covered(self):
        row = update('rust', 0)
        row['routes']['ordered_actor'] = dict(frames=[2, 1, 1], discarded=[0, 0], guard_s=.1)
        self.assertEqual(results.coverage(row, 'rust', False)['frames'], 4)
        for key, value in (('frames', 3), ('rows', 5), ('signature', 'X'*64), ('peak', 2),
                           ('peak', 32768), ('sends', True), ('sends', 1), ('sends', 37),
                           ('guard', 'python')):
            with self.subTest(key=key, value=value), self.assertRaises(ValueError):
                changed = deepcopy(row)
                changed['routes']['host_guard'][key] = value
                results.coverage(changed, 'rust', False)
        row['routes']['replayed'].append(1)
        with self.assertRaisesRegex(ValueError, 'no repairs'):
            results.coverage(row, 'rust', False)

    @patch.object(results.base, 'expected', return_value=dict(workload='b'*64, inputs=['b'*64]*2))
    def test_smoke_checks_reverse_order_and_per_update_signature(self, _):
        records = []
        for i, arm in enumerate(('rust', 'python')):
            lanes = [dict(slot=j, mode='submit', updates=[update(arm, k) for k in range(2)])
                     for j in range(2)]
            clock = dict(start=1, mode='overlap', seconds=15, unix_start=i*20+1, unix_end=i*20+16)
            records.append(dict(slot=1, guard=arm, library=results.trial.WINDOWS, mode='submit',
                                clock=clock, lanes=lanes))
        checked = results.check_report(1, records)
        self.assertEqual(checked['metrics']['rust']['guard_rows'], 24)
        self.assertEqual(checked['metrics']['python']['guard_frames'], 16)
        self.assertIsNone(checked['rust_vs_e470'])
        with self.assertRaisesRegex(ValueError, 'order'):
            results.check_report(1, records[::-1])
        with self.assertRaisesRegex(ValueError, 'library'):
            results.check_report(1, [records[0], dict(records[1], library=results.trial.LINUX)])
        records[1]['lanes'][1]['updates'][0]['routes']['host_guard']['signature'] = 'f'*64
        self.assertEqual(results.verify(1, records, cpu=True)['drift'],
                         [dict(lane=1, update=0, fields=['host_guard'])])
        with self.assertRaisesRegex(ValueError, 'parity'):
            results.check_report(1, records)

    def test_guard_time_excludes_waiting_for_the_other_collector(self):
        row = update('rust', 0)
        row['routes']['ordered_actor'] = dict(guard_s=.25)
        clock = dict(runs=[dict(events=[dict(event='rollout', wait_s=1.5)])])
        metrics = dict(guard_s=.25, guard_frames=4, ppo_s=2., learning_s=2.5)
        results.add_costs(metrics, clock, [row])
        self.assertEqual(metrics['native_s'], .5)
        self.assertEqual(metrics['guard_per_frame_us'], 62500)
        row['routes']['ordered_actor']['guard_s'] = .51
        with self.assertRaisesRegex(ValueError, 'active native'):
            results.add_costs(metrics, clock, [row])

    def test_either_device_or_external_reference_drift_suppresses_all_ratios(self):
        devices = [dict(slot=i, start=i, end=400, drift=[], python_vs_e470=[], rust_vs_e470=[],
                        metrics=dict(python=dict.fromkeys(results.CLOCKS, 100+i*10),
                                     rust=dict.fromkeys(results.CLOCKS, 80+i*10))) for i in range(2)]
        summary = results.summarize(devices)
        self.assertTrue(summary['exact'])
        self.assertEqual(summary['comparisons']['seconds']['ratio'], 210/170)
        self.assertEqual(summary['comparisons']['guard_s']['by_gpu'], [100/80, 110/90])
        for key in ('drift', 'python_vs_e470', 'rust_vs_e470'):
            changed = deepcopy(devices)
            changed[1][key].append(dict(lane=1, update=2, fields=['actions']))
            rejected = results.summarize(changed)
            self.assertFalse(rejected['exact'])
            for comparison in rejected['comparisons'].values():
                self.assertEqual(comparison, dict(ratio=None, by_gpu=None))
        devices[1]['start'] = 400
        with self.assertRaisesRegex(ValueError, 'disjoint'):
            results.summarize(devices)


if __name__ == '__main__':
    unittest.main()
