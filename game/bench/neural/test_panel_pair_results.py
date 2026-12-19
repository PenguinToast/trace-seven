"""Evidence checks independent of training, model weights and the controller."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import panel_pair_results as reader
from test_panel_overlap_clock import pair


def schedule(order=('serial', 'overlap')):
    runs, _ = pair(order)
    for run in runs:
        for k in ('start', 'end'):
            run[k] += 10
        for k in ('panel', 'train'):
            run[k] = [x+10 for x in run[k]]
        for update in run['updates']:
            for k in ('start', 'end'):
                update[k] += 10
    study = dict(runs=runs, clock=reader.measure(runs, order), resumed=False,
                 performance={m: dict(timing_segments=1) for m in order},
                 full=dict(mode='full', start=1, end=9, panel=[2, 8], panel_seconds=5),
                 after=dict(mode='after', start=230, end=240, panel=[231, 239], panel_seconds=6))
    files = {name+'/timer.json': json.dumps(dict(seconds=sec))
             for name, sec in [('full', 5), ('after', 6), ('serial-direct', 28), ('overlap-direct', 28)]}
    return study, files, order


class PanelPairResults(unittest.TestCase):
    def test_clock_excludes_restored_or_misreported_schedules(self):
        study, files, order = schedule(('overlap', 'serial'))
        self.assertEqual(reader._clock(study, files, order)['speedup'], 120/90)
        with self.assertRaises(ValueError):
            reader._clock(study, dict(files, **{'serial-direct/timer.json': '{"seconds":27}'}), order)
        study['performance']['serial']['timing_segments'] = 2
        with self.assertRaises(ValueError):
            reader._clock(study, files, order)
        study['resumed'] = True
        with self.assertRaises(ValueError):
            reader._clock(study, files, order)
        study['clock'] = None
        self.assertIsNone(reader._clock(study, files, order))
        self.assertIsNone(reader.pooled([study, schedule()[0]]))

    def test_timing_removed_only_after_commit_and_audit_binding(self):
        timing = pair()[0][0]['updates'][0]
        audit = dict(replayed=[], disputed=[], checked=['outcome'], native_s=5, audit_s=1, recovery_s=0)
        update = dict(iteration=0, games=432, decisions=100, decisions_per_second=14,
                      behavior_sha256='credit')
        timer = dict(total_s=18, epochs_s=[4, 4], rollout_s=7, credit_s=1, staging_s=1,
                     save_s=1, reused_credit=True)
        marker = dict(segment=2, wall_s=timing['end']-2, shuffle='rng', cpu='a', cuda='b',
                      files={'.pt': 'weights', 'args.json': 'serial', '.audit.json': 'raw'},
                      log=[dict(audit, verified=432), update, {'ppo': 1}, {'ppo': 2}, timer])

        def proof():
            files = {'serial/0000.ready.json': json.dumps(marker), 'serial/0000.audit.json': json.dumps(audit)}
            return reader._commit(files, 'serial/0000', {}, timing)

        old = proof()
        marker['files']['args.json'] = 'overlap'
        audit['native_s'] = 4
        update['decisions_per_second'] = 15
        self.assertEqual(old, proof())
        for obj, key, value in ((audit, 'checked', ['changed']), (marker, 'shuffle', 'different'),
                                (marker['files'], '.pt', 'other'), (update, 'behavior_sha256', 'changed'),
                                (marker['log'][3], 'ppo', 3)):
            with patch.dict(obj, {key: value}):
                self.assertNotEqual(old, proof())
        marker['wall_s'] += 1
        with self.assertRaises(ValueError):
            proof()

    def test_timed_panels_must_consume_warm_controls_and_run_all_games(self):
        files = {}
        for rival in reader.FINAL:
            n = 144 if rival == 'hard' else 288
            receipt = dict(control_games=n, control_cache_hits=n, challenger_games=288)
            files['after/'+rival+'.log'] = json.dumps(receipt)+'\n{"arena":{"games":288}}'
        self.assertEqual(reader._hits(files, 'after'), 1008)
        files['after/hard.log'] += '\n{"arena":{"games":144}}'
        with self.assertRaises(ValueError):
            reader._hits(files, 'after')

    def test_activity_and_rates_weight_their_actual_denominators(self):
        devices = [schedule()[0], schedule(('overlap', 'serial'))[0]]
        for i, device in enumerate(devices):
            sample = dict(samples=1+2*i, sampled_s=30, gpu=dict(util_pct=dict(mean=20+40*i)))
            device['samples'] = {k: sample for k in reader.PROTOCOL.arms}
        devices[1]['clock']['modes']['serial']['seconds'] = 180
        total = reader.pooled(devices)
        self.assertEqual(total['speedup'], 300/180)
        self.assertEqual(total['modes']['serial']['games_h'], 2*4*432*3600/300)
        self.assertEqual(total['modes']['overlap']['activity']['util_pct'], 50)
        with patch.object(reader, 'slot_load', return_value={'sampled_s': 70}):
            with self.assertRaises(ValueError):
                reader._load(None, 1, devices[0]['runs'][0])


if __name__ == '__main__':
    unittest.main()
