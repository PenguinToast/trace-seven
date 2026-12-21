"""Verify overlap accounting and the offline GPU trial decision."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_ceiling as ceiling


def replay():
    # Four routed calls in one bucket, a cold singleton in a second,
    # one untimed dynamic call and three dense-only control calls.
    pairs = {'((384, 160, 32), True)': dict(warm=3, dense_ms=36, candidate_ms=21),
             '((96, 160, 32), True)': dict(warm=0, dense_ms=0, candidate_ms=0),
             '((16, 160, 32), False)': dict(warm=2, dense_ms=3, candidate_ms=2)}
    proof = dict(games=432, sha256='a'*64, rows=1200, route_bytes=500000,
                 calls={'384x160x32': 4, '96x160x32': 1, 'dynamic': 1, 'narrow': 3},
                 sizes={'384x160x32': 1030, '96x160x32': 82, 'dynamic': 70, 'narrow': 18})
    groups = {k: v['warm']+1 for k, v in pairs.items()}
    raw = json.dumps(dict(proof, groups=groups), sort_keys=True, separators=(',', ':')).encode()
    proof.update(route_s=.004, decode_s=.003, elapsed_s=1.)
    record = dict(device='RTX 4090', frames=9, warm_pairs=pairs, proof=proof, exact=True,
                  drift_frames={}, max_logit_value_memory_belief=[0.]*4, sampling=dict(changed={}))
    return record, sha256(raw).hexdigest()


class ActorCeiling(unittest.TestCase):
    def setUp(self):
        self.lanes = [Counter(updates=1, wide_calls=6, wide_rows=1182, read=8.,
                              pack=1., inference_residual=5.) for _ in range(2)]
        self.ends = [35., 36.]
        self.record, pin = replay()
        stubs = [patch.dict(ceiling.MIX, {'sweep-a': pin}),
                 patch.object(ceiling.handoff, 'SCHEDULE', {'sweep-a': (9, 'a'*64)})]
        for stub in stubs:
            stub.start()
            self.addCleanup(stub.stop)

    def price(self):
        return ceiling.price('sweep-a', self.record, self.lanes, self.ends)

    def test_use_last_save_not_sum_and_keep_each_lane_wait(self):
        out = ceiling.budget(self.lanes, self.ends)
        self.assertEqual(out['wall_s'], 36.)
        self.assertEqual(out['games_h'], 864*100)
        gap = 36.-2*15.552
        stage = out['stage_cut_for_target']
        self.assertAlmostEqual(stage['read']['full_propagation_pct'], 100*gap/16)
        self.assertAlmostEqual(stage['read']['fixed_waits_pct'], 100*gap/8)
        self.assertIsNone(stage['pack']['full_propagation_pct'])
        prices = ceiling.scenario(self.lanes, self.ends, 'wide_calls', 6, 8., .4)
        # The hypothetical event saving (8 s) is capped at residual 5 s.
        self.assertAlmostEqual(prices['net_s_per_update'], 4.6)
        self.assertEqual(prices['additional_read_pack_cut_pct'], 0.)
        self.assertAlmostEqual(prices['fixed_waits_games_h'], 864*3600/(36.-4.6))
        self.assertAlmostEqual(prices['full_propagation_games_h'], 864*3600/(36.-9.2))

    def test_warm_mix_pays_full_route_and_never_credits_dense_controls(self):
        out = self.price()
        self.assertEqual((out['wide_calls'], out['warm_packed_calls']), (6, 3))
        self.assertAlmostEqual(out['saved_gpu_s'], .015)
        self.assertAlmostEqual(out['dense_control_abs_delta_s'], .001)
        self.assertAlmostEqual(out['net_s'], .011)
        self.assertEqual(out['verdict'], 'test_integrated')
        followup = out['conditional']['wide_calls']
        self.assertEqual(followup['additional_read_pack_cut_pct'], round((36-2*15.552-.022)/18*100, 3))
        self.record['proof']['route_s'] = .0145
        self.assertEqual(self.price()['verdict'], 'within_fallback_variation')
        self.record['proof']['route_s'] = .016
        self.assertEqual(self.price()['verdict'], 'no_route_payback')

    def test_drift_or_changed_sampling_blocks_even_a_fast_replay(self):
        self.record['sampling']['changed'] = {'candidate_vs_dense': 2}
        with self.assertRaisesRegex(ValueError, 'parity'):
            self.price()
        self.record['exact'] = False
        self.assertEqual(self.price()['verdict'], 'reject_drift')
        self.record['sampling']['changed'] = {}
        self.record['drift_frames'] = {'dynamic': 1}
        self.record['max_logit_value_memory_belief'][2] = .015625
        self.assertEqual(self.price()['verdict'], 'reject_drift')

    def test_reject_changed_counts_cold_credit_and_nonfinite_times(self):
        pairs = self.record['warm_pairs']
        cold = pairs['((96, 160, 32), True)']
        for change in (dict(warm=1, dense_ms=2., candidate_ms=1.), dict(dense_ms=.1),
                       dict(candidate_ms=float('nan'))):
            with self.subTest(change=change), patch.dict(cold, change), self.assertRaises(ValueError):
                self.price()
        self.record['proof']['sizes']['narrow'] += 1
        with self.assertRaisesRegex(ValueError, 'shape'):
            self.price()

    def test_incomplete_replay_cannot_price_a_single_device(self):
        handoff = ceiling.handoff
        self.assertIsNone(ceiling.decode(dict(package=handoff.PIN, results=dict(skipped='device still busy'))))
        self.assertIsNone(ceiling.decode(dict(package=handoff.PIN, results={'sweep-a': dict(skipped='timeout')})))
        data = {'sweep-a': self.record}
        packet = dict(package=handoff.PIN, results=data, summary=handoff.summary(data))
        self.assertEqual(ceiling.decode(packet), data)
        packet['summary']['sweep-a']['dense_ms'] += 1
        with self.assertRaisesRegex(ValueError, 'summary'):
            ceiling.decode(packet)

    def test_prefix_binds_game_lengths_and_reserves_host_work_inside_inference(self):
        files = {}
        choices = json.dumps([[0, 1]]*432).encode()
        markers = sha256()
        for i in range(4):
            key = f'lane{i%2}/{i//2:04d}'
            arena = dict(games=432, parallel=384, workers=1, neural_steps=864,
                         batches=4, max_batch=384, read_s=4., pack_s=1., sample_record_s=.8,
                         inference_s=8., overlap_work_s=2.)
            log = [dict(replayed=[], disputed=[]), dict(decisions=864), {}, {}, dict(epochs_s=[4., 5.])]
            m = dict(segment=10, wall_s=20.*(i+1), upload=dict(arena=arena), log=log,
                     files={'.choices.json': sha256(choices).hexdigest()})
            raw = json.dumps(m).encode()
            files[key+'.ready.json'] = raw
            files[key+'.choices.json'] = choices
            markers.update(sha256(raw).digest())
        with patch.object(ceiling, 'START', 2), patch.object(ceiling, 'END', 4), \
                patch.dict(ceiling.MARKERS, {'sweep-a': markers.hexdigest()}):
            lanes, ends = ceiling.prefix(files, 'sweep-a')
            self.assertEqual(ends, [20., 40.])
            self.assertEqual(lanes[0]['inference_residual'], 6.)
            files['lane0/0001.choices.json'] += b' '
            with self.assertRaisesRegex(ValueError, 'choices'):
                ceiling.prefix(files, 'sweep-a')


if __name__ == '__main__':
    unittest.main()
