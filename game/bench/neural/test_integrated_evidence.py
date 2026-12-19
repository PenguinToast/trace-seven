"""E470 paired evidence. Tiny stored archives, no learner or device imports."""
from hashlib import sha256
import json
from pathlib import Path
import sys
import tempfile
import unittest
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from integrated_evidence import evidence
from test_ordered_submit import marker


def write(path, data):
    path.write_text(json.dumps(data), encoding='utf8')
    return sha256(path.read_bytes()).hexdigest()


def fixture(root, mode, *, changed=None, stores=None):
    """Same accepted actions under different flags, output paths, timings and pickle metadata."""
    actor, queued = mode in ('actor', 'both'), mode in ('submit', 'both')
    if stores is None:
        stores = 401 if actor else 404  # this fixture runs the two actor cases on CUDA
    folder = root/mode/'lane1'
    root = folder.parent
    folder.mkdir(parents=True, exist_ok=True)
    spec = dict(seed='lane1/0', games=2, parallel=2, pairs=[[{}, {}], [{}, {}]])
    workload = write(root/'lane1-workload.json', dict(rounds=[spec]))
    initial = write(root/'scratch.pt', 'same parent')
    experiment = write(root/'experiment.json', dict(mode=mode))
    flags = (['--ordered-actor'] if actor else []) + (['--queued-ppo'] if queued else [])
    identity = dict(workload=workload, initial=initial, experiment=experiment, args=flags)
    args = dict(iterations=1, parallel=2, profile='manual-compact-9-pass', batch=1024,
                epochs=2, bf16=actor, compact_graphs=actor, cuda_graphs=actor,
                device='cuda' if actor else 'cpu', ordered_actor=actor, queued_ppo=queued,
                checkpoint_sha256=initial, workload_sha256=workload, output=str(folder))
    files = {'args.json': write(folder/'args.json', args)}
    full = dict(spec, forced_passes=True, live_ice=True, subroutines=True, captions=True,
                access_links=True, current_links=True, run_history=True, mode='policy', warmup=0)
    files['.json'] = write(folder/'0000.json', full)
    log = marker(1, [1] if queued else None)
    steps = log[-2]['ppo']['steps']
    choices = [[1]*(steps-2), [0, 1]]
    files['.choices.json'] = write(folder/'0000.choices.json', choices)
    checked = [dict(deal=i, steps=len(c)+5, winner='corp', passes=5, digest=str(i)*64)
               for i, c in enumerate(choices)]
    audit = dict(replayed=[], disputed=[], streamed=True, native_s=1., recovery_s=0., audit_s=.5)
    files['.audit.json'] = write(folder/'0000.audit.json', dict(audit, checked=checked))
    log[0] = dict(audit, verified=2)
    log[1].update(games=2, teacher_free=True, behavior_sha256='a'*64, rollout_sha256='b'*64,
                  corp_wins=2, forced_passes=10)
    for row in log[-3:-1]:
        row['ppo'].update(policy_loss=.01, value_mse=.03, entropy=.2, change_loss=.01,
                          behavior_kl=.002, clip_fraction=.1)
    proof = None
    if actor:
        log.insert(1, dict(replays=6, dynamic=1, oom=0))
        proof = dict(before=[0, 0, 0], frames=[5, 1, 1], ordered=[steps-4, steps-5],
                     wide=[2, 2], dynamic=[2, 2], discarded=[0, 0], guard_s=.001)
    log[-1].update(ordered_actor=proof, rollout_s=2., credit_s=1., staging_s=1.,
                   epochs_s=[2., 3.], save_s=1.)
    # A deliberately unreadable pickle. Verify only the numbered tensor bytes.
    path = folder/'0000.pt'
    with ZipFile(path, 'w') as z:
        z.writestr(mode+'/data.pkl', 'opaque '+mode)
        z.writestr(mode+'/byteorder', 'little')
        for i in reversed(range(stores)):
            z.writestr(f'{mode}/data/{i}', 'changed' if i == changed else str(i))
    files['.pt'] = sha256(path.read_bytes()).hexdigest()
    write(folder/'0000.ready.json', dict(log=log, files=files, identity=identity, cpu=[5],
                                        cuda=[7] if actor else None, shuffle={'position': 3},
                                        segment=1., wall_s=17. if queued else 18.))
    return folder


class IntegratedTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def test_control_and_treatment_use_actual_routes_without_hashing_timing_or_pickle(self):
        for a, b in [('stock', 'submit'), ('actor', 'both')]:
            first, second = [evidence(fixture(self.root, m), 1, 1, m)['updates'][0] for m in (a, b)]
            self.assertEqual(first['match'], second['match'])
            self.assertNotEqual(first['timing'], second['timing'])
            self.assertNotEqual(first['checkpoint_sha256'], second['checkpoint_sha256'])
            self.assertFalse(first['routes']['ordered_submit']['queued'])
            self.assertTrue(second['routes']['ordered_submit']['queued'])
            self.assertEqual(bool(first['routes']['ordered_actor']), a == 'actor')

    def test_report_model_and_last_adam_slot_drift_and_refuse_missing_tensor(self):
        def digest(**kw):
            folder = fixture(self.root, 'stock', **kw)
            return evidence(folder, 1, 1, 'stock')['updates'][0]['match']['tensors']
        self.assertEqual(len({digest(), digest(changed=0), digest(changed=403)}), 3)
        with self.assertRaisesRegex(ValueError, 'tensor stores'):
            digest(stores=403)
        with self.assertRaisesRegex(ValueError, 'tensor stores'):
            digest(stores=401)
        for count in (400, 404):
            with self.assertRaisesRegex(ValueError, 'tensor stores'):
                evidence(fixture(self.root, 'both', stores=count), 1, 1, 'both')

    def test_bind_to_schedule_and_accepted_tapes(self):
        folder = fixture(self.root, 'stock')
        file = folder/'0000.choices.json'
        write(file, [[], []])
        with self.assertRaisesRegex(ValueError, 'committed'):
            evidence(folder, 1, 1, 'stock')
        folder = fixture(self.root, 'stock')
        ready = folder/'0000.ready.json'
        saved = json.loads(ready.read_bytes())
        file = folder/'0000.audit.json'
        audit = json.loads(file.read_bytes())
        audit['checked'][1]['deal'] = 0
        saved['files']['.audit.json'] = write(file, audit)
        write(ready, saved)
        with self.assertRaisesRegex(ValueError, 'transcript'):
            evidence(folder, 1, 1, 'stock')
        write(folder.parent/'lane1-workload.json', {'rounds': [{}]})
        with self.assertRaises(ValueError):
            evidence(folder, 1, 1, 'stock')

    def test_route_proofs_and_marker_sequence_are_required(self):
        folder = fixture(self.root, 'both')
        for call in [(0, 1, 'both'), (1, 2, 'both'), (1, 1, 'actor')]:
            with self.assertRaises(ValueError):
                evidence(folder, *call)
        ready = folder/'0000.ready.json'
        for key in ('ordered_actor', 'ordered_submit'):
            saved = json.loads(ready.read_bytes())
            saved['log'][-1][key] = None
            write(ready, saved)
            with self.assertRaises(ValueError):
                evidence(folder, 1, 1, 'both')
            fixture(self.root, 'both')


if __name__ == '__main__':
    unittest.main()
