"""Synthetic closed attempts. All worker and object-store calls are fakes."""
from contextlib import chdir
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import retire_workloads as workloads


class Workloads(unittest.TestCase):
    def prepare(self, study):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.plan = study
        self.guard = Mock()
        self.folder = folder = study.TARGET.absolute()/('attempt-'+'f'*32)
        (folder/'outbox').mkdir(parents=True)
        for path in ('uploads.lock', 'outbox/uploads.lock', 'campaign.log', 'outbox/uploads.json'):
            (folder/path).touch()
        (folder/'load.jsonl').write_text('monitor')
        self.store = SimpleNamespace(run=study.TARGET.name, lane='scratch')
        self.devices = ['A', 'B']
        self.selection = folder/'selection.json'
        self.selection.write_text(json.dumps(dict(project=study.TARGET.name, plan=study.LAUNCH,
                                                   attempt=folder.name)))
        (folder/'deployed.json').write_text(json.dumps(dict(key=study.LAUNCH, devices=self.devices,
                                                          attempt=folder.name)))
        jobs, devices, terminal = [], [], {}
        for slot, job in enumerate(study.jobs()):
            name = job['name']
            jobs.append([SimpleNamespace(slot=slot, name=name, spec=job, archive=object())])
            (folder/(name+'.tar.gz')).write_text(name)
            terminal[name] = str(slot)*64
            training = {f'lane{i}': dict(workload=study.WORKLOADS[f'{name}-{i}']) for i in (0, 1)}
            devices.append(dict(slot=slot, job=name, archive=terminal[name], detail=dict(training=training),
                                training={k: dict(updates=240) for k in training}))
        self.report = folder/workloads.STUDIES[study.TARGET.name][1]
        self.report.write_text(json.dumps(dict(devices=devices)))
        self.enterContext(patch.dict(workloads.STUDIES, {study.TARGET.name: (
            study, self.report.name, 100, workloads.digest(self.selection.read_bytes()),
            workloads.digest(self.report.read_bytes()))}))
        self.enterContext(patch.object(workloads, 'jobs_for', return_value=jobs))
        self.enterContext(patch.object(workloads, 'drained'))
        self.enterContext(patch.object(workloads.heads, 'receipts', return_value=terminal))
        self.verify = self.enterContext(patch.object(workloads.retire_rounds, '_verified'))

        def archive(path, job, sha, device, rounds):
            self.assertEqual(rounds, 240)
            return [({}, {f".neural/{job['name']}/lane{i}/{n:04d}.ready.json": 'c'*64
                          for i in (0, 1)}, 1) for n in range(rounds)]

        self.enterContext(patch.object(workloads.tapes, '_archive', side_effect=archive))
        worker = workloads.tapes.retire_inputs
        command = self.enterContext(patch.object(worker, '_command', wraps=worker._command))
        self.committed = False

        def simulate(ssh, cmd, launch, seed, pin):
            (_, names, targets, shared, _, _, *keep), = command.call_args.args
            self.assertEqual((names, shared, seed), ([[name] for name in study.SEEDS], None, False))
            self.assertEqual(bool(keep), not self.committed)
            for slot, name in enumerate(study.SEEDS):
                self.assertEqual(targets[str(slot)], {f'.neural/{name}/lane{i}-workload.json':
                                 study.WORKLOADS[f'{name}-{i}'] for i in (0, 1)})
                if keep:
                    self.assertEqual(set(keep[0][str(slot)]), {f'.neural/{name}/lane{i}/{n}.ready.json'
                                     for i in (0, 1) for n in ('0119', '0239')})
            n = 0 if self.committed else 2
            if pin:
                self.assertEqual(pin, 'a'*64)
                self.committed = True
            return dict(launch=launch, seed=False, token='a'*64, committed=bool(pin), total_bytes=200*n,
                        slots={s: dict(files=n, missing=2-n, bytes=n*100) for s in ('0', '1')})
        self.dispatch = self.enterContext(patch.object(worker, '_execute', side_effect=simulate))

    def run_study(self, preview=None):
        return workloads.retire(None, self.folder, self.plan.LAUNCH, self.store,
                                devices=self.devices, guard=self.guard, report=self.report, preview=preview)

    def test_only_archived_schedules_with_scored_markers_and_empty_readback(self):
        for plan in (workloads.range_plan, workloads.span_plan):
            with self.subTest(study=plan.TARGET.name):
                self.prepare(plan)
                preview = self.run_study()
                self.assertEqual((preview['files'], preview['total_bytes']), (4, 400))
                self.assertEqual(self.run_study(preview), dict(preview, committed=True))
                self.assertEqual(self.dispatch.call_count, 4)
                self.assertEqual(self.verify.call_count, 4)

    def test_stale_proof_and_changed_original_selection(self):
        self.prepare(workloads.range_plan)
        preview = self.run_study()
        with self.assertRaisesRegex(ValueError, 'Stale'):
            self.run_study(dict(preview, files=3))
        self.selection.write_bytes(self.selection.read_bytes()+b' ')
        with self.assertRaisesRegex(ValueError, 'evidence'):
            self.run_study(preview)
        self.assertFalse(self.committed)

    def test_missing_r2_archive_or_reversed_device_order(self):
        self.prepare(workloads.span_plan)
        self.verify.side_effect = ValueError('Changed R2 payload')
        with self.assertRaisesRegex(ValueError, 'R2'):
            self.run_study()
        self.devices.reverse()
        with self.assertRaisesRegex(ValueError, 'evidence'):
            self.run_study()
        self.dispatch.assert_not_called()


if __name__ == '__main__':
    unittest.main()
