"""E907. Matched learner commands, mode assignment and optimizer accounting."""
from functools import partial
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_forecast as worker
import stream_epoch
from test_shared_epoch import marker


def commit(name, lane, iteration, record, *, smoke=False):
    log = marker()
    games = 2 if smoke else 432
    log[0] = dict(verified=games, replayed=[], streamed=True)
    log[1].update(iteration=iteration, teacher_free=True, games=games)
    log[-1].update(warm_rate=record, future_labels=dict(
        weights=[125, 100, 80, 64], rows=1030, lessons=0 if smoke else 2, games=games,
        menus_sha256='7'*64, corp=dict(voluntary=300, eligible=292),
        runner=dict(voluntary=310, eligible=302)))
    for epoch, n in zip(log[-3:-1], (2, 4)):
        epoch['ppo']['forecast'] = dict(mode=record['forecast'], eligible=594, squared_error=2.,
                                        zero_error=3., steps=4*iteration+n)
    stats = None
    shared = log[-1]['shared']
    if smoke:
        shared.update(device='cpu', captures=0, capture_host_s=0.)
    else:
        stats = dict(frames=2, rows=432, cold=0, dynamic=0, indexed=432, indexed_bytes=432, upload_bytes=432)
    shared['library'] = stream_epoch.LIBRARIES[shared['device']]
    return dict(identity=dict(worker=worker.OVERLAY['native.py'], workload=record['workload'],
                              initial=record['parent']['checkpoint']),
                log=log, stage=dict(carry=not smoke, fallback=False, frames=0 if smoke else 2,
                                    rows=0 if smoke else 432),
                upload=dict(job=name, lane=lane, iteration=iteration, indexed=not smoke, primary=stats,
                            arena=dict(games=games, batches=2, neural_steps=games, upload_bytes=432)))


class ForecastQueue(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(self.enterContext(TemporaryDirectory()))
        self.start = b'synthetic weights and moments'
        parent = dict(checkpoint=worker.digest(self.start), adam_steps=400000)
        course = SimpleNamespace(parents=dict.fromkeys(worker.SEEDS, parent), previous=set())
        assignment = partial(worker.forecast_rule.Course.assignment, course)
        self.adapter = SimpleNamespace(assignment=assignment)

    def test_matched_commands_and_reversed_arms(self):
        for name, seeds in worker.SEEDS.items():
            root = Path('.neural')/name
            args = ['.neural/bounded-ab-source/bench/neural/native_trial.py', root.as_posix(),
                    '--window-curve', '40', '--scratch', f'.neural/study/{name}/parent.pt',
                    '--past', worker.PAST, '--exe', worker.EXE]
            self.assertEqual(worker.job(args)['name'], name)
            with self.assertRaises(ValueError):
                worker.job(args[:-1]+['.neural/progress-e599'])
            self.assertEqual(seeds[0], seeds[1])
            self.assertEqual(worker.WORKLOADS[name+'-0'], worker.WORKLOADS[name+'-1'])
            for smoke in (False, True):
                left, right = [worker.command(root, i, seed, worker.EXE, smoke) for i, seed in enumerate(seeds)]
                self.assertEqual(left[2:], right[2:])
                self.assertEqual(Path(left[3]), root/'scratch.pt')
                self.assertEqual(int(left[left.index('--iterations')+1]), 4 if smoke else 40)
            for slot, lane in enumerate(worker.LANES):
                r = self.adapter.assignment(seeds[slot], lane, worker.WORKLOADS[name+'-0'])
                shared = 1 if name == 'forecast-a' else 0
                self.assertEqual(r['forecast'], 'shared' if slot == shared else 'probe')
                row = commit(name, lane, 39, r)
                worker.CROSSOVER.verify_marker(row, name, lane, 39)
                r['forecast'] = 'probe' if r['forecast'] == 'shared' else 'shared'
                with self.assertRaisesRegex(ValueError, 'assignment'):
                    worker.CROSSOVER.verify_marker(row, name, lane, 39)

    def test_terminal_rechecks_full_assignment_and_seeded_opening(self):
        name = 'forecast-b'
        files = {}
        for slot, lane in enumerate(worker.LANES):
            r = self.adapter.assignment(worker.SEEDS[name][slot], lane, worker.WORKLOADS[name+'-0'])
            for i in range(worker.ROUNDS):
                key = f'{lane}/{i:04d}'
                files[key+'.ready.json'] = json.dumps(commit(name, lane, i, r)).encode()
                files[key+'.choices.json'] = json.dumps([[1]]*432).encode()
        gate = worker.CROSSOVER
        self.assertEqual(gate.verify_archive(name, files)[79]['steps'], 160)
        key = 'lane1/0000.ready.json'
        row = json.loads(files[key])
        row['log'][-1]['future_labels']['menus_sha256'] = 'c'*64
        with self.assertRaisesRegex(ValueError, 'opening'):
            gate.verify_archive(name, files | {key: json.dumps(row).encode()})
        key = 'lane0/0039.ready.json'
        row = json.loads(files[key])
        for epoch in row['log'][-3:-1]:
            epoch['ppo']['forecast']['steps'] -= 2
        with self.assertRaisesRegex(ValueError, 'optimizer age'):
            gate.verify_archive(name, files | {key: json.dumps(row).encode()})

    def test_restored_prefix_checks_schedule_labels_and_cumulative_head_age(self):
        name = 'forecast-a'
        root = self.tmp/name
        root.mkdir()
        (root/'scratch.pt').write_bytes(self.start)
        deals = b'paired deals'
        for lane in worker.LANES:
            (root/lane).mkdir()
            (root/(lane+'-workload.json')).write_bytes(deals)
            r = self.adapter.assignment(worker.SEEDS[name][0], lane, worker.digest(deals))
            for i in range(2):
                row = commit(name, lane, i, r, smoke=True)
                (root/lane/f'{i:04d}.ready.json').write_text(json.dumps(row))

        def age():
            return worker.prefix(self.adapter, root/'lane0', 2, True)

        self.assertEqual(age(), 400008)
        second = root/'lane0/0001.ready.json'
        original = second.read_bytes()
        row = json.loads(original)
        for epoch in row['log'][-3:-1]:
            epoch['ppo']['forecast']['steps'] += 1
        second.write_text(json.dumps(row))
        with self.assertRaisesRegex(ValueError, 'optimizer age'):
            age()
        second.write_bytes(original)
        peer = root/'lane1/0000.ready.json'
        other = json.loads(peer.read_bytes())
        other['log'][-1]['future_labels']['menus_sha256'] = 'b'*64
        peer.write_text(json.dumps(other))
        with self.assertRaisesRegex(ValueError, 'opening'):
            age()
        (root/'lane1-workload.json').write_bytes(b'different')
        with self.assertRaisesRegex(ValueError, 'schedule'):
            age()


if __name__ == '__main__':
    unittest.main()
