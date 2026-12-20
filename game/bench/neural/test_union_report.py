"""CPU checks for E606 matched learner work, clocks and power attribution."""
from copy import deepcopy
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import union_report as report


def tape(folder, tag):
    n = 150000+int(tag == 'a0')
    graphs = dict(replays=1200, dynamic=6, graphs=17)
    rollout = dict(rollout_sha256='roll-'+tag, behavior_sha256='behavior-'+tag, games=432, decisions=n-500)
    padding = dict(board=dict(live=n*80), actions=dict(live=n*5))
    coverage = dict(observations=n, maxima=[150, 81], passes=[
        dict(forward=k, backward=k, board=18000000, actions=3000000) for k in (154, 155)])
    ppo = [dict(ppo=dict(padding=deepcopy(padding), steps=n, choices=n-500, entropy=.7,
                         value_mse=.05, clip_fraction=.01, policy_loss=-i*.01)) for i in range(2)]
    marker = dict(log=[{}, graphs, rollout, *ppo, dict(ordered_ppo=coverage)], shuffle=dict(state=tag),
                  files={'.choices.json': 'choices-'+tag})
    return SimpleNamespace(read_bytes=lambda: b'{"parallel":384}'), 601, marker


def example():
    header = dict(devices=['A', 'B'], start_unix=10000.)
    ticks = [dict(t=t, gpu={uid: dict(util_pct=0, power_w=30., memory_mib=100.)
                            for uid in header['devices']}) for t in range(0, 360, 2)]
    records = {}
    for slot, tag in enumerate(('a0', 'b0')):
        _, actor, saved = report._reference(tag)
        n = actor['rows']
        source = dict(**actor, verified=432, start=15., end=25., wall_s=10., verification_s=.5,
                      pack_s=1., inference_s=8., sample_record_s=.5, guard_s=.25, overlap_work_s=.5,
                      upload_bytes=2*n*(52+32*100+36*10), readback_bytes=4*n*(193+10))
        trial = dict(tag=tag, gpu=True, simulator=report.queue_streams.SIM, library=report.queue_union.LIB_SHA,
                     device=report.RUNTIME[0], torch=report.RUNTIME[1], cuda=report.RUNTIME[2],
                     peak_bytes=2**30, input=source, results=[])
        cursor = 30
        sizes = (16, 8, 0) if slot else (0, 8, 16)
        for i, size in enumerate(sizes+sizes[::-1]+sizes):
            # Include a cold penalty and vary both clocks across devices so
            # an average of ratios disagrees with a ratio of summed clocks.
            ppo = (14+size if i < 3 else {0: 26+slot*4, 8: 20-slot*4, 16: 22-slot*4}[size])
            layout = 2. if size else 0.
            wall = ppo+layout
            row = dict(deepcopy(saved), size=size, dense=42000000, projected=42000000 if not size else 8000000,
                       max_parameter_error=0., layout_s=layout, ppo_s=[ppo/2, ppo/2],
                       unix_start=10000.+cursor, unix_end=10000.+cursor+wall)
            if size:
                row['stores_sha256'] = str(size//8)*64
                row['max_parameter_error'] = 1e-5
                row['ppo'][1]['policy_loss'] -= .00001
            trial['results'].append(row)
            if i >= 3:
                for tick in ticks:
                    if cursor+1 <= tick['t'] < cursor+wall-1:
                        tick['gpu'][header['devices'][slot]].update(util_pct=40+size+slot,
                                                                  power_w=150., memory_mib=12000.)
            cursor += wall+4
        records[slot] = [dict(slot=slot, trial=trial, start=10., end=cursor,
                              unix_start=10010., unix_end=10000.+cursor)]
    return records, header, ticks


class UnionReport(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.object(report.fixture, 'tape', tape))
        self.records, self.header, self.ticks = example()

    def test_pool_only_warm_repeats_including_layout_cost(self):
        before = deepcopy(self.records)
        data = report.analyze(self.records, self.header, self.ticks)
        self.assertEqual(before, self.records)
        json.dumps(data, allow_nan=False)
        combined = data['combined']
        self.assertEqual((combined['games'], combined['decisions']), (864, 299001))
        self.assertEqual(combined['arms']['8']['ratio'], 112/80)
        self.assertEqual(combined['arms']['16']['ratio'], 112/88)
        self.assertEqual(combined['arms']['8']['layout_s'], 8.)
        self.assertEqual(combined['arms']['0']['ppo_s'], [56., 56.])
        self.assertEqual(combined['arms']['16']['max_parameter_error'], 1e-5)
        for i, device in enumerate(data['devices']):
            arms = device['combined']['arms']
            self.assertEqual(arms['8']['ratio'], (26+i*4)/(22-i*4))
            self.assertEqual(arms['16']['activity_pct'], 56+i)
            self.assertEqual(arms['0']['watts'], 150.)

    def test_reject_unauthenticated_or_nondeterministic_work(self):
        for path, value in (
                (('tag',), 'b0'), (('simulator',), '1'*64), (('library',), '2'*64),
                (('device',), 'cpu'), (('gpu',), 1), (('peak_bytes',), 25 << 30),
                (('input', 'verified'), 431), (('input', 'behavior_sha256'), 'fake'),
                (('input', 'rows'), 0), (('input', 'frames', 1), 1),
                (('results', 0, 'stores_sha256'), '0'*64),
                (('results', 0, 'ppo', 0, 'entropy'), .3),
                (('results', 5, 'max_parameter_error'), 1e-6),
                (('results', 1, 'coverage', 'passes', 0, 'forward'), 153),
                (('results', 1, 'checks', 1, 'norm_groups', 0), 127),
                (('results', 1, 'shuffle', 'state'), 'b0'),
                (('results', 2, 'projected'), 1000), (('results', 3, 'dense'), 12345),
                (('results', 3, 'ppo', 1, 'steps'), 140000),
                (('results', 4, 'ppo', 1, 'entropy'), float('nan')),
                (('results', 8, 'max_parameter_error'), float('inf')),
                (('results', 7, 'stores_sha256'), '3'*64),
                (('results', 8, 'ppo', 0, 'policy_loss'), -.01)):
            with self.subTest(path=path), self.assertRaises(ValueError):
                changed = deepcopy(self.records)
                at = changed[0][0]['trial']
                for key in path[:-1]:
                    at = at[key]
                at[path[-1]] = value
                report.analyze(changed, self.header, self.ticks)

    def test_reject_misordered_missing_or_misattributed_repeats(self):
        for modify in (lambda r: r.pop(), lambda r: r.reverse() or r[0].update(size=8),
                       lambda r: r[5].update(unix_start=r[4]['unix_start']),
                       lambda r: r[4].update(layout_s=0.), lambda r: r[4].update(ppo_s=[1., 1.]),
                       lambda r: r[2].update(ppo_s=[True, 29.]), lambda r: r[8].update(unix_end=11000.)):
            changed = deepcopy(self.records)
            modify(changed[1][0]['trial']['results'])
            with self.assertRaises(ValueError):
                report.analyze(changed, self.header, self.ticks)
        with self.assertRaisesRegex(ValueError, 'Missing warm'):
            report.analyze(self.records, self.header, [self.ticks[0], self.ticks[-1]])
        self.records[1].append(self.records[1][0])
        with self.assertRaises(ValueError):
            report.analyze(self.records, self.header, self.ticks)


if __name__ == '__main__':
    unittest.main()
