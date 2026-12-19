"""Offline E348 lane receipts, including one restored prefix and both repairs."""
import json
from pathlib import Path, PurePosixPath
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from duplex_evidence import PROTOCOL, bounded, digest, verify_lane
from queue_duplex import command


def fixture(slot=0, *, recovery=False):
    arm, seed = f'lane{slot}', (457, 461)[slot]
    name = f'duplex-a-{slot}'
    workload = arm+'-workload.json'
    queue = dict(args=['.neural/duplex-a'], worker='a'*64, torch='2.9.1', parent='e'*64)
    files, hashes = {}, {'scratch.pt': 'f'*64}

    def save(path, data):
        files[path] = json.dumps(data).encode()
        hashes[path] = digest(files[path])

    pairs = [[dict(identity='c', cards={str(j): 1}),
              dict(identity='r', cards={str(432+j % 179): 1})] for j in range(432)]
    for j in range(2):
        save(f'lane{j}-workload.json', dict(rounds=[
            dict(seed=f'duplex-a-{j}/{i}/0', games=432, parallel=128, pairs=pairs) for i in range(4)]))
    save('experiment.json', dict(parent=queue['parent'], initial=hashes['scratch.pt'],
                                 workloads={f'duplex-a-{j}': hashes[f'lane{j}-workload.json'] for j in range(2)},
                                 seeds=[457, 461], profile='v9-pass', teacher_free=True, simultaneous=True))
    rounds = bounded.heads.workload(files[workload], name, PROTOCOL, links='current')
    identity, settings = bounded.worker(queue, hashes, arm, seed, protocol=PROTOCOL, workload=workload)
    # Exercise the Linux launch order independently of the reader's expected argv.
    identity['args'] = command(PurePosixPath(queue['args'][0]), slot, seed, PROTOCOL.exe, False)
    save(arm+'/args.json', settings)
    checked = [dict(deal=j, winner='corp', steps=3, passes=1, digest='d'*64) for j in range(432)]
    logs = []
    for i, spec in enumerate(rounds):
        key = f'{arm}/{i:04d}'
        save(key+'.json', spec)
        hashes[key+'.pt'] = digest(key.encode())
        retry = recovery and i == 0
        verified = dict(streamed=True, replayed=[3, 6] if retry else [], disputed=[6] if retry else [],
                        native_s=1., recovery_s=.25, audit_s=.5)
        save(key+'.audit.json', dict(verified, checked=checked))
        choices = [[0, 1]]*432
        save(key+'.choices.json', choices)
        if retry:
            choices[6] = [1, 0]
            save(key+'.disputed.json', choices)
            choices[3] = [0]
            save(key+'.provisional.json', choices)
            save(key+'.disputes.json', {'6': dict(native=dict(i=6, winner='runner', steps=3,
                                                              forced_passes=1), digest='e'*64,
                                                  referee=dict(deal=6, mismatch=2))})
            for tag, j in (('retry', 3), ('referee', 6)):
                save(f'{key}.{tag}.json', dict(spec, games=1, parallel=1, ordinals=[j], pairs=[pairs[j]]))
        update = dict(iteration=i, teacher_free=True, rollout_sha256='a'*64, behavior_sha256='b'*64,
                      games=432, corp_wins=432, forced_passes=432, decisions=800, decisions_per_second=200.)
        ppo = dict(behavior_kl=.001, clip_fraction=.1, choices=800, entropy=.5, steps=864,
                   policy_loss=-.03, value_mse=.3, change_loss=.2)
        clock = dict(total_s=10., games_s=43.2, decisions_s=80., rollout_s=4., credit_s=1.,
                     staging_s=1., epochs_s=[1., 2.], save_s=1., early_credit_s=0. if retry else .3,
                     reused_credit=not retry, effective_lr=3e-6, ppo_no_prefill=True)
        log = [dict(verified, verified=432), dict(graphs=2), update, dict(ppo=ppo), dict(ppo=ppo), clock]
        logs.extend(log)
        committed = {ext: hashes[key+ext] for ext in ('.pt', '.json', '.audit.json', '.choices.json',
                     '.provisional.json', '.disputed.json', '.disputes.json') if key+ext in hashes}
        if retry:
            committed.update({f'0000.{tag}.json': hashes[f'{key}.{tag}.json'] for tag in ('referee', 'retry')})
        committed['args.json'] = hashes[arm+'/args.json']
        save(key+'.ready.json', dict(identity=identity, files=committed, log=log, cpu=[1], cuda=[2],
                                     segment=5. if i < 2 else 4., wall_s=11.*(i+1),
                                     shuffle=dict(bit_generator='PCG64', has_uint32=0, uinteger=0,
                                                  state=dict(inc=1, state=1))))
    files[arm+'.log'] = '\n'.join(map(json.dumps, logs)).encode()
    hashes[arm+'.log'] = digest(files[arm+'.log'])
    perf = dict(games=1728, steps=5184, decisions=3200, wall_s=44., iterations_s=40., games_s=1728/44,
                decisions_s=3200/44, timing_segments=2, native_s=4., recovery_s=1., audit_s=2.,
                epoch2=[dict(iteration=i, choices=800, behavior_kl=.001, clip_fraction=.1, entropy=.5)
                        for i in range(4)],
                disputed=int(recovery), replayed=2*int(recovery))
    return dict(files=files, hashes=hashes, queue=queue, slot=slot, rounds=rounds, seed=seed, perf=perf)


class DuplexEvidence(unittest.TestCase):
    def test_both_children_and_overlapping_clocks(self):
        for slot in (0, 1):
            data = fixture(slot, recovery=bool(slot))
            stats, opening = verify_lane(**data)
            self.assertEqual((stats['games'], stats['decisions'], stats['updates'], stats['epochs']),
                             (1728, 3200, 4, 2))
            self.assertEqual(stats['games_per_hour'], 1728*3600/44)
            self.assertEqual(stats['seconds']['outside_iterations_s'], 4)
            self.assertEqual(stats['seconds']['epochs_s'], 12)
            self.assertEqual((stats['segments'], stats['reused_credit_rounds']), (2, 4-slot))
            self.assertEqual(opening['schedule'], data['hashes'][f'lane{slot}/0000.json'])
            self.assertEqual(opening['behavior'], 'b'*64)
            self.assertEqual(opening['replayed'], [3, 6] if slot else [])
            self.assertEqual(stats['epoch2'], data['perf']['epoch2'])

    def test_original_command_and_schedule_are_bound_to_child(self):
        data = fixture()
        marker = json.loads(data['files']['lane0/0000.ready.json'])
        self.assertEqual(marker['identity']['args'][:2], ['.neural/duplex-a/lane0-workload.json',
                                                          '.neural/duplex-a/lane0'])
        with self.assertRaisesRegex(ValueError, 'duplex child'):
            verify_lane(**dict(data, seed=461))
        with self.assertRaisesRegex(ValueError, 'workload'):
            verify_lane(**dict(data, rounds=fixture(1)['rounds']))
        marker['identity']['args'][0] = '.neural/duplex-a/workload.json'
        data['files']['lane0/0000.ready.json'] = json.dumps(marker).encode()
        with self.assertRaisesRegex(ValueError, 'commit mismatch'):
            verify_lane(**data)

    def test_experiment_requires_both_independent_inputs(self):
        data = fixture()
        experiment = json.loads(data['files']['experiment.json'])
        experiment['simultaneous'] = False
        raw = data['files']['experiment.json'] = json.dumps(experiment).encode()
        data['hashes']['experiment.json'] = digest(raw)
        with self.assertRaisesRegex(ValueError, 'experiment'):
            verify_lane(**data)

    def test_repair_cannot_replace_other_games_or_change_openings(self):
        for suffix, edit, reason in (
            ('provisional', lambda x: x[6].reverse(), 'unrelated deal'),
            ('disputed', lambda x: x[3].reverse(), 'unrelated deal'),
            ('retry', lambda x: x.update(ordinals=[6]), 'recovery workload'),
            ('referee', lambda x: x['pairs'][0].reverse(), 'recovery workload'),
            ('disputes', lambda x: x['6']['referee'].update(mismatch=-1), 'original discrepancy'),
        ):
            with self.subTest(suffix=suffix):
                data = fixture(recovery=True)
                path = 'lane0/0000.'+suffix+'.json'
                obj = json.loads(data['files'][path])
                edit(obj)
                data['files'][path] = json.dumps(obj).encode()
                with self.assertRaisesRegex(ValueError, reason):
                    verify_lane(**data)

    def test_reject_bad_time_prefix_and_learner_evidence(self):
        for edit, reason in (
            (lambda m: m.update(segment=5.), 'noncontiguous'),
            (lambda m: m.update(wall_s=42.), 'clock'),
            (lambda m: m['log'][-1].update(decisions_s=160.), 'clock'),
            (lambda m: m['log'][3]['ppo'].update(choices=799), 'training evidence'),
            (lambda m: m['log'][4]['ppo'].update(block_sample={}), 'training evidence'),
            (lambda m: m['log'][2].update(baseline_behavior_sha256='f'*64), 'Contaminated'),
            (lambda m: m['log'][2].update(teacher_free=False), 'round'),
        ):
            with self.subTest(reason=reason):
                data = fixture()
                path = 'lane0/0003.ready.json'
                marker = json.loads(data['files'][path])
                edit(marker)
                data['files'][path] = json.dumps(marker).encode()
                with self.assertRaisesRegex(ValueError, reason):
                    verify_lane(**data)

    def test_reject_stale_receipts_or_wrong_wall_denominator(self):
        data = fixture()
        with self.assertRaisesRegex(ValueError, 'stale'):
            verify_lane(**dict(data, hashes={**data['hashes'], 'lane0/0004.ready.json': 'd'*64}))
        with self.assertRaisesRegex(ValueError, 'metrics'):
            verify_lane(**dict(data, perf=dict(data['perf'], games_s=1728/40)))
        with self.assertRaisesRegex(ValueError, 'endpoint clock'):
            verify_lane(**dict(data, perf=dict(data['perf'], wall_s=45., games_s=1728/45, decisions_s=3200/45)))
        data['hashes']['lane0/0002.pt'] = '3'*64
        with self.assertRaisesRegex(ValueError, 'commit mismatch'):
            verify_lane(**data)


if __name__ == '__main__':
    unittest.main()
