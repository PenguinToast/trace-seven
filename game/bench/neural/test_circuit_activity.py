"""Early handoff phases, missing monitor coverage, and pinned clock-only readback."""
from hashlib import sha256
import io
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_activity as activity
from test_actor_overlap import lane


def tick(t, busy):
    return dict(t=t, gpu={'a': dict(util_pct=busy), 'b': dict(util_pct=100-busy)})


def crossover(slot):
    files = {}
    clock = dict(start=5., unix_start=500., runs=[dict(events=[]), dict(events=[])])
    stamp = clock['start']
    for j in range(480):
        i, learner = divmod(j, 2)
        large = i >= 16 and ((i-16)//8 % 4 in (1, 2)) != bool(slot)
        stamp += 1 if large else 2
        clock['runs'][learner]['events'].append(dict(event='saved', clock=stamp, index=j))
        lane = f'lane{learner}'
        upload = dict(job=('circuit-a', 'circuit-b')[slot], lane=lane, iteration=i,
                      arena=dict(games=432, batches=10, read_s=.1))
        pipe = dict(before=65536, after=2**20 if large else 65536, request=2**20 if large else 0, error=0)
        record = dict(upload=upload, pipe_capacity=pipe, log=[dict(decisions=100), {}, {}, {}])
        if i % 8 == 0:
            part = dict(calls=11, wall_ns=100000, cpu_ns=0)
            record['receive_clock'] = dict(bytes=3000, header=part, body=part, _requests=part)
        files[f'{lane}/{i:04d}.ready.json'] = json.dumps(record)
    return files, clock


class Activity(unittest.TestCase):
    def test_complementary_blocks_score_only_after_warmup_and_both_saves(self):
        devices = {}
        for slot, job in enumerate(('circuit-a', 'circuit-b')):
            files, clock = crossover(slot)
            result = activity.pipe(files, slot, 480, clock)
            devices[job] = dict(pipe=result)
            self.assertEqual([row['large'] for row in result['blocks'][:4]],
                             [bool(slot), not slot, not slot, bool(slot)])
            self.assertEqual(result['by_request']['warmup']['sampled']['updates'], 4)
            self.assertEqual(result['contrast']['standard']['games'], 224*432)
            self.assertEqual(result['contrast']['large']['seconds'], 224)
            self.assertEqual(result['contrast']['large']['interior_s'], 168)
            self.assertEqual(result['contrast']['large_faster_pairs'], 14)
        result = activity.pooled_pipe(devices)
        self.assertEqual(result['contrast']['games_h_ratio'], 2.)
        self.assertEqual(result['contrast']['interior_games_h_ratio'], 2.)
        self.assertEqual(result['contrast']['large']['games'], 448*432)
        self.assertAlmostEqual(result['contrast']['same_block_gpu_time_fraction'], 2/3)
        self.assertEqual(result['sampled']['large']['batches'], 560)
        self.assertAlmostEqual(result['sampled']['large']['body_us_per_batch'], 10.)

    def test_no_comparison_after_resize_failure_unchanged_capacity_or_restart(self):
        files, clock = crossover(1)
        prefix = activity.pipe(files, 1, 33)
        self.assertNotIn('contrast', prefix)
        self.assertEqual(prefix['by_request']['large']['sampled']['updates'], 1)
        self.assertIsNone(activity.pipe(files, 1, 480, clock, resumed=True)['contrast'])
        key = 'lane0/0016.ready.json'
        row = json.loads(files[key])
        for start, error in ((65536, 1), (2**20, 0)):
            row['pipe_capacity'].update(before=start, after=start, error=error)
            files[key] = json.dumps(row)
            fallback = activity.pipe(files, 1, 480, clock)
            self.assertIsNone(fallback['contrast'])
            self.assertIsNone(activity.pooled_pipe({'circuit-a': dict(pipe=fallback),
                                                    'circuit-b': dict(pipe=fallback)})['contrast'])
        row['pipe_capacity']['request'] = 0
        files[key] = json.dumps(row)
        with self.assertRaisesRegex(ValueError, 'pipe assignment'):
            activity.pipe(files, 1, 480, clock)

    def test_receive_components_exclude_deferred_hashes_and_unsampled_updates(self):
        def row(n):
            return dict(wall_ns=n*10**9, cpu_ns=n*10**8, calls=10)
        times = dict(header=row(2), body=row(3), _requests=row(4), on_complete=row(1),
                     drain_hashes=row(7), bytes=2048)
        current = dict(upload=dict(iteration=8, arena=dict(batches=9, read_s=11)), receive_clock=times)
        files = {'lane1/0008.ready.json': json.dumps(current),
                 'lane0/0007.ready.json': json.dumps(dict(upload=dict(iteration=7)))}
        observation = activity.receive(files)
        self.assertEqual(observation['updates'], 1)
        self.assertEqual(observation['other_read_s'], 1.)
        self.assertEqual(observation['parts']['drain_hashes']['wall_s'], 7.)
        times['body']['calls'] -= 1
        with self.assertRaises(ValueError):
            activity.receive({'lane1/0008.ready.json': json.dumps(current)})

    def test_disjoint_wall_with_concurrent_rollouts_and_transition_uncertainty(self):
        clock = dict(start=0, end=31, runs=[
            lane(1, 4, 7, 9, 10, 16), lane(5, 15, 16, 19, 20, 28)])
        rows = [dict(after_gate_low=1, after_gate_high=1.5, ppo=3,
                     rollout_ex_wait=3, native_ex_wait=2, recovery=0, audit_tail=1, credit=.2,
                     staging_ex_wait=1.5, rollout_wait=.1, learner_wait=.2, save=.3)]*2
        totals = dict(seconds=31, handoff=dict(tail_overlap_s=2))
        ticks = list(enumerate(tick(t, 90 if t != 12 else 0) for t in range(0, 33, 2)))
        polls = activity.Polls(ticks, 'a', 0, 2)
        result = activity.phases(clock, rows, polls, totals)
        wall, tasks = result['exclusive'], result['tasks']
        self.assertEqual(sum(p['seconds'] for p in wall.values()), 31)
        self.assertEqual(sum(p['samples'] for p in wall.values()), 16)
        self.assertEqual(wall['tail+wide']['seconds'], 2)
        self.assertEqual(tasks['primary']['seconds'], 15)
        self.assertEqual(tasks['outside']['seconds'], 4)
        self.assertEqual(tasks['ppo']['seconds'], 5)
        self.assertEqual(tasks['uncertain']['seconds'], 2)
        self.assertEqual(result['learner_seconds']['ppo'], 6)
        self.assertEqual(wall['ppo+wide']['zero_util_samples'], 1)
        self.assertEqual(result['training']['unbracketed_s'], 0)
        with self.assertRaisesRegex(ValueError, 'tail overlap'):
            activity.phases(clock, rows, polls, dict(totals, handoff=dict(tail_overlap_s=0)))

    def test_missing_counters_are_unknown_and_polls_at_boundaries_are_counted_once(self):
        deploy = dict(attempt='run', key='launch', devices=['a', 'b'])
        rows = [dict(devices=deploy['devices'], start_unix=123., interval=2),
                dict(identity={'a': dict(uuid='gpu1'), 'b': dict(uuid='gpu2')}),
                tick(0, 0), tick(2, 60), dict(t=4, error='unavailable'), tick(6, 80), tick(8, 20),
                dict(t=9, end='stop')]
        def read():
            return activity.monitor(b'\n'.join(json.dumps(r).encode() for r in rows), deploy, 'launch', 'run')
        header, ticks, end = read()
        self.assertEqual(end, 9)
        polls = activity.Polls(ticks, 'a', 10, header['interval'])
        self.assertEqual(polls.measure([(10, 19)])['unbracketed_s'], 5)
        self.assertEqual(polls.measure([(10, 12)])['zero_util_samples'], 1)
        partial = polls.measure([(12, 16)])
        self.assertEqual((partial['samples'], partial['busy_fraction'], partial['unbracketed_s']), (1, .6, 4))
        self.assertIsNone(polls.measure([(13, 16)])['busy_fraction'])
        self.assertEqual(polls.measure([(16, 18)])['busy_fraction'], .8)
        rows[2]['gpu']['b']['util_pct'] = 101
        with self.assertRaisesRegex(ValueError, 'utilization'):
            read()
        rows[2] = tick(0, 0)
        deploy['devices'] = ['b', 'a']
        with self.assertRaisesRegex(ValueError, 'deployment'):
            read()

    def test_stream_only_authenticated_clock_members(self):
        root = '.neural/circuit-a'
        path = Path(self.enterContext(TemporaryDirectory()))/'circuit-a.tar.gz'
        job = dict(outputs=[root])
        wanted = {'study.json', 'lane0/0000.ready.json', 'lane1/0000.ready.json'}
        with tarfile.open(path, 'w:gz') as tar:
            for name in sorted(wanted | {'lane1/0000.pt', 'lane0-workload.json'}):
                member = tarfile.TarInfo(root+'/'+name)
                member.size = 2
                tar.addfile(member, io.BytesIO(b'{}'))
        expected = sha256(path.read_bytes()).hexdigest()
        self.assertEqual(set(activity._markers(path, expected, job, 1)), wanted)
        with self.assertRaisesRegex(ValueError, 'Missing clock'):
            activity._markers(path, expected, job, 2)
        with self.assertRaisesRegex(ValueError, 'Changed terminal'):
            activity._markers(path, '0'*64, job, 1)


if __name__ == '__main__':
    unittest.main()
