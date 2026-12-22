"""E1165. Only the signed Sustain run may hand off to the matched Sweep fork."""
from contextlib import chdir
from dataclasses import replace
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lag_plan as plan
import lag_results
import async_cloud
import sweep_plan
import circuit_delta
import cloud_queue
import group_clock
import peer_follow
import stream_follow
import stream_space as space
import sustain_parents
import sustain_plan as prior
import sustain_results
import routed_handoff


class LagOperator(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.folder = plan.TARGET.absolute()/('attempt-'+'a'*32)
        self.after = prior.TARGET.absolute()/space.SUSTAIN_ATTEMPT
        self.folder.mkdir(parents=True)
        self.after.mkdir(parents=True)
        selection = self.after/'selection.json'
        selection.write_bytes(self.after.name.encode())
        self.enterContext(patch.object(space, 'SUSTAIN_SELECTION', space.d.digest(selection)))
        self.receipt = self.after/'lease.json'
        self.receipt.write_bytes(b'fixture')
        self.enterContext(patch.object(space.shared_failed, 'LEASE', space.d.digest(self.receipt)))

    def test_lease_depends_on_sustain_but_weights_must_match_its_starting_state(self):
        proof = self.after/'sustain.verified.json'
        self.assertEqual(peer_follow.predecessor('lag'), (prior.TARGET, prior.LAUNCH, proof.name))
        origins, parents, devices = {}, {}, []
        for slot, name in enumerate(plan.SEEDS):
            key, job = f'lane{slot}', 'sustain-'+name[-1]
            start = dict(checkpoint=str(slot)*64, lane=slot, adam_steps=800000)
            origins[job] = {key: start}
            parents[name] = dict(start)
            devices.append(dict(job=job, slot=slot, training={key: dict(parent=start['checkpoint'])}))
        result = dict(games=414720, devices=devices)
        proof.write_text(json.dumps(result))
        (self.after.parent/'origins.json').write_bytes(b'origins')
        read = self.enterContext(patch.object(sustain_results, 'report', return_value=result))
        decode = self.enterContext(patch.object(sustain_parents, 'decode', return_value=origins))
        self.enterContext(patch.object(plan, '_sealed', return_value=({}, SimpleNamespace(parents=parents), {})))

        def verify(full=True):
            return space.scope(self.folder, plan.LAUNCH, self.after, self.receipt,
                               space.shared_failed.INSTANCE, verify_archive=full)

        self.assertEqual(verify(False), (prior, proof.name))
        read.assert_not_called()
        self.assertTrue(peer_follow.signed_off('lag', self.after, proof.name))
        self.assertEqual(verify(), (prior, proof.name))
        decode.assert_called_once_with(b'origins', prior.adapter.PARENTS)
        for slot, name in enumerate(plan.SEEDS):
            with patch.dict(parents[name], adam_steps=1), self.assertRaisesRegex(RuntimeError, 'E1100 Runner'):
                verify()
            with (patch.dict(devices[slot]['training'][f'lane{slot}'], parent='f'*64),
                  patch.object(space.owner, '_read', return_value=result),
                  self.assertRaisesRegex(RuntimeError, 'E1148 terminal parent')):
                verify()
        proof.write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'predecessor result'):
            verify()
        (self.after/'selection.json').write_bytes(b'wrong')
        with self.assertRaisesRegex(RuntimeError, 'Wrong stream handoff'):
            verify(False)

    def test_timing_trial_cannot_repeat_or_reduce_training_reserve(self):
        def allowed():
            return routed_handoff.eligible(self.folder, self.receipt, {})
        with (patch('time.time', return_value=100),
              patch.object(space.d.v, 'watching', return_value=True) as watch,
              patch.object(space.d.v, 'project_deadline', return_value=4250) as deadline):
            self.assertFalse(allowed())
            deadline.return_value += 1
            self.assertTrue(allowed())
            self.assertFalse(routed_handoff.eligible(self.after, self.receipt, {}))
            watch.return_value = False
            self.assertFalse(allowed())
            watch.return_value = True
            for path in (self.folder/'staging.json', self.folder/'deployed.json', routed_handoff.DIR):
                path.touch()
                self.assertFalse(allowed())
                path.unlink()

    def test_retirement_requires_same_claim_and_device_order_before_storage(self):
        for path in (self.after, self.folder):
            (path/'claimed.json').write_bytes(b'claim')
        self.enterContext(patch.dict(space.shared_failed.PINS,
                                     {'claimed.json': space.d.digest(self.after/'claimed.json')}))
        devices = ['a', 'b']
        self.receipt.with_suffix('.stream').write_text('{}')
        deployed = self.after/'deployed.json'
        deployed.write_text(json.dumps(dict(key=prior.LAUNCH, devices=devices, attempt=self.after.name)))

        def prepare(order):
            space.prepare(None, self.folder, plan.LAUNCH, self.after, self.receipt,
                          {'id': space.shared_failed.INSTANCE}, order, None, lambda: None, None)
        with (patch.object(space, 'scope', return_value=(prior, 'sustain.verified.json')),
              patch.object(space.d, 'credentials') as creds):
            with self.assertRaisesRegex(RuntimeError, 'Changed predecessor lease or deployment'):
                prepare(devices[::-1])
            (self.after/'claimed.json').write_bytes(b'other')
            with self.assertRaisesRegex(RuntimeError, 'Changed predecessor lease or deployment'):
                prepare(devices)
            creds.assert_not_called()

    def test_retirement_excludes_staged_parents_and_already_rotated_weights(self):
        with self.assertRaisesRegex(RuntimeError, 'already retires'):
            stream_follow.retirement_plan(self.after, (), prior.LAUNCH)
        batch = space.retire_tapes.BATCH
        files = 2*batch*len(space.retire_tapes.SUFFIXES)
        rows = [dict(launch=prior.LAUNCH, committed=False, seed=False, total_bytes=2000,
                     slots={s: dict(files=files, bytes=1000, missing=0) for s in '01'})
                for _ in range(prior.ROUNDS//batch)]
        tapes = dict(launch=prior.LAUNCH, committed=False, batches=rows,
                     files=2*len(rows)*files, total_bytes=2000*len(rows))
        inputs = dict(launch=prior.LAUNCH, committed=False, seed=False, total_bytes=732_391_994,
                      slots={s: dict(files=665, bytes=366_195_997, missing=0) for s in '01'})
        preview = dict(inputs=inputs, tapes=tapes)
        space.inventory(preview, prior)
        for row, changes in [(inputs, dict(seed=True)), (inputs['slots']['0'], dict(files=666)),
                             (tapes, dict(batches=rows[:-1])), (rows[-1]['slots']['1'], dict(missing=1))]:
            with patch.dict(row, changes), self.assertRaises(RuntimeError):
                space.inventory(preview, prior)

    def test_snapshot_limit_replay_and_staging_route(self):
        self.assertIs(space.retire_rounds.window_reader(plan.TARGET.name), lag_results)
        self.assertIs(group_clock.pilot(plan.TARGET.name), plan.adapter)
        self.assertEqual(space.LIVE_BYTES+space.upload_limit(plan.TARGET.name), 9_000_000_000)
        fork = circuit_delta.FORKS[plan.TARGET.name]
        launch, base, sources = circuit_delta._route(False, False, fork)
        self.assertEqual((launch, base), (sweep_plan.LAUNCH, sustain_parents.INPUTS))
        self.assertEqual(len(sources), 2)
        for slot, spec in enumerate(plan.jobs()):
            name, args = spec['name'], spec['args']
            self.assertTrue(cloud_queue.window_job(spec))
            self.assertEqual(cloud_queue.harness_for(spec), 'queue_lag.py')
            self.assertEqual(sources[args[args.index('--scratch')+1]],
                             f'{circuit_delta.directory(slot, launch)}/.neural/sweep-{name[-1]}/lane{slot}/0239.pt')
            scope = dict(job=name, plan_sha256=plan.LAUNCH, version=1, run=plan.TARGET.name)
            job = async_cloud.Job(plan.LAUNCH, slot, slot, spec, self.folder, SimpleNamespace(scope=scope))
            self.assertEqual(async_cloud.freeze_bound(job), 512 << 20)
            with self.assertRaises(ValueError):
                async_cloud.freeze_bound(replace(job, key=prior.LAUNCH))
        with patch.object(lag_results, 'report', return_value=dict(games=69120)):
            self.assertEqual(stream_follow.terminal_reporter(self.folder)(), dict(games=69120))
        self.assertEqual(json.loads((self.folder/'lag.verified.json').read_bytes()), dict(games=69120))


if __name__ == '__main__':
    unittest.main()
