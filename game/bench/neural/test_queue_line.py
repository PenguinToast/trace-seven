"""The Line and Voyage workers share deals but must reject each other's receipts."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import completed_gate
import queue_line as line
import queue_voyage as voyage
import stream_epoch
import sweep_gate
from test_shared_epoch import marker


def smoke_marker(device, slot, i):
    job, lane = line.CROSSOVER.jobs[device], voyage.LANES[slot]
    seed, rate = voyage.SEEDS[job][slot], voyage.rate(job, slot)
    parent = dict(checkpoint=job+lane, adam_steps=200+slot)
    log = marker()
    log[0] = dict(verified=2, replayed=[], streamed=True)
    log[1].update(iteration=i, games=2, teacher_free=True, rollout_sha256='0'*64, behavior_sha256='1'*64)
    timer = log[-1]
    timer['effective_lr'] = rate
    timer['warm_rate'].update(seed=seed, rate=rate, parent=parent, workload='2'*64)
    timer['shared'].update(device='cpu', captures=0, capture_host_s=0., library=stream_epoch.LIBRARIES['cpu'])
    proof = dict(arm='line', learner=seed, update=i, games=2, blocks=timer['shared']['blocks'], roots=2,
                 terminals=1, later=8, following=3, changed=10, passes=['3'*64, '4'*64],
                 ordinary_sha256='5'*64, opening_sha256='6'*64, line_sha256='7'*64, applied_sha256='7'*64,
                 rollout_sha256=log[1]['rollout_sha256'], behavior_sha256=log[1]['behavior_sha256'])
    return dict(log=log, line=proof, identity=dict(worker=voyage.parents.WORKER, initial=parent['checkpoint'],
                                                 workload=timer['warm_rate']['workload']),
                upload=dict(job=job, lane=lane, iteration=i, indexed=False, primary=None,
                            arena=dict(games=2, batches=1, neural_steps=2)),
                stage=dict(carry=False, fallback=False, frames=0, rows=0), completed=None, credit_stage=None,
                compact_referee=sweep_gate.compact(device, i),
                referee=dict(direct=True, workers=2, seed=f'{job}-{slot}/{i}/0'))


class LineQueue(unittest.TestCase):
    def test_keep_the_exact_voyage_commands_under_a_distinct_dispatch(self):
        self.assertEqual(line.CROSSOVER.jobs, ('voyage-a', 'voyage-b'))
        self.assertEqual(line.SIM, voyage.SIM)
        for job in line.CROSSOVER.jobs:
            root = Path('.neural')/job
            args = ['native_trial.py', root.as_posix(), '--window-curve', '240', '--scratch',
                    f'.neural/study/{job}/parent.pt', '--past', voyage.PAST, '--exe']
            self.assertEqual(line.job(args+[line.EXE])['outputs'], voyage.job(args+[voyage.EXE])['outputs'])
            for submit, exe in ((line.job, voyage.EXE), (voyage.job, line.EXE)):
                with self.assertRaises(ValueError):
                    submit(args+[exe])
            for slot, seed in enumerate(voyage.SEEDS[job]):
                for smoke in (True, False):
                    expected = voyage.command(root, slot, seed, voyage.EXE, smoke)
                    expected[expected.index('--exe')+1] = line.EXE
                    self.assertEqual(line.command(root, slot, seed, line.EXE, smoke), expected)

    def test_worker_rejects_missing_or_stale_credit_source_before_loading_a_learner(self):
        pins = line._fixed()
        self.assertEqual(pins.keys()-voyage._fixed().keys(), {'line_credit.py', 'outlook_credit.py'})
        libraries = {sweep_gate.LIBRARY: sweep_gate.PIN, completed_gate.LIBRARY: completed_gate.PIN}
        for name in line.SOURCES:
            stale = dict(pins, **{'warm_rate.py': 'a'*64, name: '0'*64})
            with (patch.object(voyage.queue, 'digest', side_effect=libraries.__getitem__),
                  patch.object(voyage.queue, 'read', return_value=stale),
                  self.assertRaisesRegex(ValueError, 'learner pins'),
                  line.worker(Path(__file__).with_name('native.py'), True)):
                self.fail('Stale learner entered the worker')

    def test_resume_checks_each_line_proof_and_ordinary_verifier_before_counting_steps(self):
        for device, job in enumerate(line.CROSSOVER.jobs):
            for slot, lane in enumerate(voyage.LANES):
                root = Path('.neural')/job
                rows = [smoke_marker(device, slot, i) for i in range(2)]
                record = rows[0]['log'][-1]['warm_rate']
                adapter = SimpleNamespace(assignment=Mock(return_value=record))
                files = {voyage.checkpoint(root, slot): record['parent']['checkpoint'],
                         root/(lane+'-workload.json'): record['workload']}
                with (patch.object(voyage.queue, 'digest', side_effect=files.__getitem__),
                      patch.object(voyage.queue, 'read', side_effect=lambda path: rows[int(path.name[:4])])):
                    self.assertEqual(line.prefix(adapter, root/lane, 2, True), 208+slot)
                    adapter.assignment.assert_called_once_with(voyage.SEEDS[job][slot], lane, record['workload'])
                    proof = rows[0].pop('line')
                    self.assertEqual(voyage.prefix(adapter, root/lane, 2, True), 208+slot)
                    with self.assertRaisesRegex(ValueError, 'line assignment'):
                        line.prefix(adapter, root/lane, 2, True)
                    rows[0]['line'] = proof
                    rows[1]['referee']['seed'] = f'{job}-{1-slot}/1/0'
                    with self.assertRaisesRegex(ValueError, 'verifier'):
                        line.prefix(adapter, root/lane, 2, True)


if __name__ == '__main__':
    unittest.main()
