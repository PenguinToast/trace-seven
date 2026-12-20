"""E851 operator checks for independent optimizer histories and audited tapes."""
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_results as reader
from circuit_window import encode
import test_panel_pair_proof
from test_queue_circuit import receipt


class Results(unittest.TestCase):
    def prefix(self):
        job = reader.plan.jobs()[0]
        name = job['name']
        seeds = reader.SEEDS[name]
        scripts = dict(zip(('native.py', 'native_trial.py'), ('worker', 'trial')))
        workloads = {f'{name}-{i}': reader.digest(lane.encode()) for i, lane in enumerate(reader.LANES)}
        self.enterContext(patch.dict(reader.WORKLOADS, workloads))
        anchors = {lane: dict(adam_steps=200+i, checkpoint=name+lane) for i, lane in enumerate(reader.LANES)}
        initial = anchors['lane0']['checkpoint']
        manifest = dict(initial=initial, count=3, terminal=False)
        queue = dict(parent=initial, args=job['args'][1:], simulator=reader.plan.SIM, worker='worker',
                     trial='trial', torch='torch', past=reader.plan.PAST_SHA, device='NVIDIA RTX 4090')
        experiment = dict(parent=initial, initial=initial, workloads=workloads, seeds=list(seeds),
                          profile='v9-pass', teacher_free=True, simultaneous=True)
        files = {'queue.json': encode(queue), 'experiment.json': encode(experiment)}
        expected = {}
        for j in range(3):
            slot, i = j % 2, j // 2
            lane, seed = reader.LANES[slot], seeds[slot]
            marker = receipt(name, slot, i)
            marker['segment'], marker['wall_s'] = 2., 100.+j
            marker['log'][0]['disputed'] = []
            expected[lane] = marker['log'][-1]['warm_rate']
            args = reader.worker.command(Path(job['outputs'][0]), slot, seed, reader.plan.EXE, False)
            args = [arg.replace('\\', '/') for arg in args]
            marker['identity'].update(torch='torch', args=args, worker='worker',
                                      experiment=reader.digest(files['experiment.json']))
            files[f'{lane}/{i:04d}.ready.json'] = encode(marker)
            files[lane+'-workload.json'] = lane.encode()
            files[lane+'/args.json'] = encode(dict(checkpoint=args[3], checkpoint_sha256=name+lane,
                output=args[1], workload=args[0], workload_sha256=workloads[f'{name}-{slot}'], seed=seed,
                lr=reader.worker.rate(name, slot), epochs=2, iterations=240, device='cuda',
                ppo_no_prefill=True, transfer=False, belief_mode='none'))
        course = SimpleNamespace(parents={name: anchors}, assignment=lambda s, k, w: expected[k])
        return files, lambda: reader._review(files, manifest, job, course, scripts)

    def test_prefix_counts_each_update_once_and_excludes_a_resumed_clock(self):
        files, review = self.prefix()
        status = review()
        self.assertEqual((status['games'], status['pace']['wall_s']), (1296, 102.))
        self.assertEqual([r['steps'] for r in status['training'].values()], [208, 205])
        k = 'lane0/0001.ready.json'
        row = json.loads(files[k])
        row['segment'] = 900.
        files[k] = encode(row)
        self.assertIsNone(review()['pace'])
        row['identity']['initial'] = 'circuit-alane1'
        files[k] = encode(row)
        with self.assertRaisesRegex(ValueError, 'receipt'):
            review()

    def test_terminal_must_be_training_only(self):
        children = [dict(slot=i, start_iteration=120, end_iteration=240) for i in (0, 1)]
        study = dict(clock=dict(mode='overlap', runs=children), performance=dict.fromkeys(reader.LANES),
                     panels=[], changes={}, resumed=True)
        self.assertIsNone(reader._clock({}, {}, study))
        for altered in (dict(panels=[{}]), dict(changes={'direct': {}}), dict(resumed=False)):
            with self.assertRaises(ValueError):
                reader._clock({}, {}, study | altered)

    def test_in_memory_proof_rejects_a_resealed_repair(self):
        fixture = test_panel_pair_proof.PanelProof()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        fixture.audit['replayed'] = [1]
        subset = dict(fixture.snapshot, games=1, parallel=1, ordinals=[1], pairs=fixture.spec['pairs'][1:])
        fixture.write('.retry.json', subset)
        fixture.write('.provisional.json', [[0, 1], []])
        for changed in (False, True):
            if changed:
                fixture.write('.retry.json', dict(subset, ordinals=[0]))
            marker = fixture.commit()
            files = {'lane0/'+p.name: p.read_bytes() for p in fixture.root.iterdir()}
            hashes = {k: reader.digest(v) for k, v in files.items()}
            del files['lane0/0000.pt']
            check = reader._proof(files, hashes)
            if changed:
                with self.assertRaisesRegex(ValueError, 'repair schedule'):
                    check('lane0', 0, fixture.spec, marker)
            else:
                self.assertEqual(check('lane0', 0, fixture.spec, marker), fixture.proof(marker))


if __name__ == '__main__':
    unittest.main()
