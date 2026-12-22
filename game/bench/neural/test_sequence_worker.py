"""E1276. Verify equal training opportunities, label coverage and head recovery."""
from functools import partial
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_sequence as worker
from test_queue_forecast import commit


class SequenceWorker(unittest.TestCase):
    def setUp(self):
        self.start = b'parent and moments'
        parent = dict(checkpoint=worker.digest(self.start), adam_steps=400000, rate=3e-6)
        self.adapter = SimpleNamespace(parents=dict.fromkeys(worker.SEEDS, parent), previous=set())
        self.adapter.assignment = partial(worker.rule.Course.assignment, self.adapter)

    def row(self, slot, *, job='sequence-a', i=0, smoke=False, zero=False):
        lane = worker.LANES[slot]
        deals = (worker.SMOKE if smoke else worker.WORKLOADS)[f'{job}-{slot}']
        record = self.adapter.assignment(worker.SEEDS[job][slot], lane, deals)
        row = commit(job, lane, i, record, smoke=smoke)
        row['identity']['worker'] = worker.OVERLAY['native.py']
        row.update(completed=None, referee=dict(direct=True, seed=f'{job}-0/{i}/0', workers=2 if smoke else 12))
        log = row['log']
        log[-4].update(rollout_sha256='a'*64, behavior_sha256='b'*64)
        labels = log[-1]['future_labels']
        del labels['weights']
        labels['corp']['eligible'] = 0
        labels['runner']['eligible'] = 50
        labels['stats'] = dict(events=104, roots=50, multiple=21, matched=10, classes=37, sha256='c'*64,
                               varying=0 if zero else 2, nonzero=0 if zero else 5)
        for epoch in log[-3:-1]:
            epoch['ppo']['forecast'].update(eligible=50, zero_error=0. if zero else 3.)
        return row

    def test_both_slots_keep_parent_deals_and_paired_learning_settings(self):
        for job, seeds in worker.SEEDS.items():
            root = Path('.neural')/job
            for smoke in (True, False):
                left, right = [worker.command(root, j, seed, worker.EXE, smoke) for j, seed in enumerate(seeds)]
                self.assertEqual(left[2:], right[2:])
                self.assertEqual(Path(left[left.index('--checkpoint')+1]), root/'scratch.pt')
                self.assertEqual(int(left[left.index('--iterations')+1]), 4 if smoke else 40)
                for slot, lane in enumerate(worker.LANES):
                    row = self.row(slot, job=job, smoke=smoke)
                    tag = worker.CROSSOVER.verify_marker(row, job, lane, 0, smoke=smoke)
                    self.assertEqual((tag['backwards'], tag['steps']), (4, 4))
                    record = row['log'][-1]['warm_rate']
                    self.assertEqual(record['forecast'], 'shared' if slot == int(job == 'sequence-a') else 'probe')
                    record['forecast'] = 'shared' if record['forecast'] == 'probe' else 'probe'
                    with self.assertRaisesRegex(ValueError, 'assignment'):
                        worker.CROSSOVER.verify_marker(row, job, lane, 0, smoke=smoke)

    def test_all_first_menus_participate_even_when_every_label_is_zero(self):
        log = self.row(1, zero=True)['log']
        self.assertEqual(worker.verify(log)['observations'], 1030)
        labels = log[-1]['future_labels']
        for field, change in ((labels['stats'], dict(nonzero=1)), (labels['stats'], dict(classes=49)),
                              (labels['stats'], dict(events=60)), (labels['stats'], dict(matched=1)),
                              (labels['stats'], dict(sha256='wrong')), (labels['corp'], dict(eligible=1)),
                              (labels['runner'], dict(eligible=0)), (labels, dict(lessons=0)),
                              (log[-2]['ppo']['forecast'], dict(eligible=0)),
                              (log[-3]['ppo']['forecast'], dict(zero_error=.1))):
            with self.subTest(change=change), patch.dict(field, change), self.assertRaises(ValueError):
                worker.verify(log)

    def test_reject_changed_passes_rates_or_referee(self):
        row = self.row(1, i=39)
        log = row['log']
        timer = log[-1]
        for field, change in ((timer, dict(effective_lr=6e-6)), (timer, dict(effective_entropy=.002)),
                              (timer['shared'], dict(captures=0)),
                              (log[-2]['ppo']['forecast'], dict(zero_error=2.)),
                              (log[-3]['ppo']['forecast'], dict(squared_error=float('nan'))),
                              (log[-2]['ppo']['forecast'], dict(steps=159)),
                              (row['identity'], dict(worker=worker.parents.WORKER)),
                              (row['referee'], dict(seed='sequence-a-1/39/0')),
                              (row['referee'], dict(direct=False)), (row, dict(stitch={}))):
            with self.subTest(change=change), patch.dict(field, change), self.assertRaises(ValueError):
                worker.CROSSOVER.verify_marker(row, 'sequence-a', 'lane1', 39)

    def test_resumed_prefix_rechecks_both_optimizer_ages_and_paired_first_labels(self):
        root = Path(self.enterContext(TemporaryDirectory()))/'sequence-a'
        root.mkdir()
        (root/'scratch.pt').write_bytes(self.start)
        deals = b'opening pair'
        self.enterContext(patch.dict(worker.SMOKE, {f'{root.name}-{j}': worker.digest(deals) for j in (0, 1)}))
        for slot, lane in enumerate(worker.LANES):
            (root/lane).mkdir()
            (root/(lane+'-workload.json')).write_bytes(deals)
            for i in range(2):
                row = self.row(slot, i=i, smoke=True)
                (root/lane/f'{i:04d}.ready.json').write_text(json.dumps(row))

        def age():
            return worker.prefix(self.adapter, root/'lane1', 2, True)

        self.assertEqual(age(), 400008)
        current = root/'lane1/0001.ready.json'
        saved = current.read_bytes()
        for epoch in row['log'][-3:-1]:
            epoch['ppo']['forecast']['steps'] += 1
        current.write_text(json.dumps(row))
        with self.assertRaisesRegex(ValueError, 'optimizer age'):
            age()
        current.write_bytes(saved)
        sibling = root/'lane0/0000.ready.json'
        peer = json.loads(sibling.read_bytes())
        peer['log'][-1]['future_labels']['stats']['sha256'] = '5'*64
        sibling.write_text(json.dumps(peer))
        with self.assertRaisesRegex(ValueError, 'opening'):
            age()
        (root/'lane0-workload.json').write_bytes(b'different')
        with self.assertRaisesRegex(ValueError, 'schedule'):
            age()


if __name__ == '__main__':
    unittest.main()
