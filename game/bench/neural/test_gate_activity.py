"""Check the boundaries of the sampled GPU crossover against known clocks."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gate_activity as gate
import peer_tail
from test_circuit_activity import crossover


class Activity(unittest.TestCase):
    def test_peer_finish_matching(self):
        def sample(index, arm=False, compact=False):
            return dict(index=index, start=index, end=index+1, arm=arm, compact=compact)

        rows = [sample(1), sample(17), sample(33, True), sample(49, compact=True),
                sample(50), sample(65), sample(81)]
        pairs = peer_tail.match(rows, 50.5)
        self.assertEqual([(a['index'], b['index']) for a, b in pairs], [(17, 65), (1, 81)])
        # No reuse, no crossing intervals and no pooling different compact modes.
        with self.assertRaisesRegex(ValueError, 'No earlier'):
            peer_tail.match(rows+[sample(97)], 50.5)
        self.assertEqual(peer_tail.match([sample(0), sample(1)], 1), [])
        # E1100 position 17 is a different round than position 1.
        pairs = peer_tail.match([sample(1), sample(17), sample(33)], 20, updates=32)
        self.assertEqual(pairs, [(sample(1), sample(33))])

    def test_whole_child_span_must_clear_the_other_job(self):
        timing = dict(native_ex_wait=7, recovery=0, audit_tail=2, credit=.1,
                      staging_ex_wait=1, ppo=4, save=.3)
        base = dict(index=40, start=10, end=20, previous=0, choices=1500,
                    polls=5, active=5, metrics=timing, both=True)
        tail = dict(base, index=72, previous=29, start=40, end=50, solo=True)
        pairs = [(base, tail), (base, dict(tail, previous=31)),
                 (base, dict(tail, previous=31, solo=False))]
        result = peer_tail.phases(pairs, 30)
        self.assertEqual(result['count'], 1)
        self.assertEqual(result['tail']['per_update'], timing)

    def test_cache_verifier_cells_follow_progress_and_charge_boundary_polls_once(self):
        from test_cache_factorial import series
        groups = series(lambda slot, period, cache, compact, pos: (1, 100))
        for slot, blocks in enumerate(groups):
            runs = [dict(events=[dict(event='saved', index=i, clock=32000+i-31 if i >= 32 else (i+1)*1000)
                                 for i in range(j, 480, 2)]) for j in (0, 1)]
            clock = dict(start=0, end=32448, runs=runs)
            ticks = []
            for i in range(448):
                b = blocks[i//16]
                util = 10 + 20*b['cache'] + 40*b['compact']
                ticks.append((i, dict(t=32000+i, gpu=dict(d=dict(util_pct=util)))))
            polls = gate.activity.Polls(ticks, 'd', 0, 1)
            readings = [dict(memory_util_pct=20, memory_mib=5000, power_w=155)]*448
            parts = [(32000, 32242, 'wide'), (32242, 32448, 'ppo')]
            for trim in (False, True):
                spans = gate.windows(clock, blocks, 'cache', ('control', 'cache'), trim)
                totals = {k: gate.profile(polls, readings, parts, v) for k, v in spans.items()}
                cells = gate.cache_profiles(slot, blocks, spans, totals, polls, readings, parts)
                for name, frac in dict(control=.1, cache=.3, compact=.5, both=.7).items():
                    self.assertEqual(cells[name]['total']['samples'], 84 if trim else 112)
                    self.assertEqual(cells[name]['total']['busy_fraction'], frac)
                totals['cache']['total']['samples'] += 1
                with self.assertRaisesRegex(ValueError, 'Lost save interval'):
                    gate.cache_profiles(slot, blocks, spans, totals, polls, readings, parts)

    def test_sweep_pairs_keep_both_lanes_and_trim_only_outer_rounds(self):
        from test_sweep_results import clocks
        reader, group, arms = gate.course('cloud-sweep-e1100')
        self.assertEqual((reader.__name__, group, arms), ('sweep_results', 'sweep', ('standard', 'compact')))
        clock = dict(start=0, end=480,
                     runs=[dict(events=[dict(event='saved', index=i, clock=i+1)
                                        for i in range(j, 480, 2)]) for j in (0, 1)])
        for slot, blocks in enumerate(clocks()):
            for i, block in enumerate(blocks):
                block.update(unix_start=32+32*i, seconds=32, interior_s=28)
            ticks = [(t, dict(t=t, gpu=dict(d=dict(util_pct=80 if b['compact'] else 20))))
                     for b in blocks for t in range(2*b['start'], 2*b['start']+32)]
            ticks.append((480, dict(t=480, gpu=dict(d=dict(util_pct=0)))))
            readings = [dict(memory_util_pct=20, memory_mib=5000, power_w=155)]*len(ticks)
            polls = gate.activity.Polls(ticks, 'd', 0, 1)
            parts = [(32, 48, 'wide'), (48, 480, 'ppo+wide')]
            for trim, width in ((False, 32), (True, 28)):
                spans = gate.windows(clock, blocks, 'compact', arms, trim)
                totals = {k: gate.profile(polls, readings, parts, v) for k, v in spans.items()}
                pairs = gate.sweep_profiles(slot, blocks, spans, totals, polls, readings, parts)
                self.assertEqual([p['start'] for p in pairs], list(range(16, 240, 32)))
                first = 'standard' if slot else 'compact'
                self.assertEqual(pairs[0][first]['phases']['play']['samples'], width//2)
                for p in pairs:
                    self.assertAlmostEqual(p['busy_delta_pp'], 60.)
                    for name in arms:
                        self.assertEqual(p[name]['total']['samples'], width)
                        self.assertEqual(p[name]['total']['seconds'], width)
                        self.assertEqual(blocks[p[name]['start']//16-1]['compact'], name == 'compact')
                with self.assertRaisesRegex(ValueError, 'Unexpected verifier'):
                    gate.sweep_profiles(1-slot, blocks, spans, totals, polls, readings, parts)
            # A monitoring gap covering a whole verifier block cannot be
            # interpreted as zero activity or as an observed difference.
            gap = gate.activity.Polls(ticks[32:], 'd', 0, 1)
            totals = {k: gate.profile(gap, readings[32:], parts, v) for k, v in spans.items()}
            pairs = gate.sweep_profiles(slot, blocks, spans, totals, gap, readings[32:], parts)
            self.assertIsNone(pairs[0]['busy_delta_pp'])
            self.assertEqual(pairs[0][first]['total']['unbracketed_s'], 28)
            blocks[0]['interior_s'] = 24
            with self.assertRaisesRegex(ValueError, 'Clock'):
                gate.windows(clock, blocks, 'compact', arms, True)

    def test_save_windows(self):
        for slot in range(2):
            files, clock = crossover(slot)
            clock['end'] = clock['runs'][1]['events'][-1]['clock']
            blocks = gate.activity.pipe(files, slot, 480, clock)['blocks']
            for interior, size in ((False, 16), (True, 12)):
                spans = gate.windows(clock, blocks, 'large', ('standard', 'large'), interior)
                for key, width in (('large', size), ('standard', 2*size)):
                    self.assertEqual([b-a for a, b in spans[key]], [width]*14)
                self.assertEqual(min(a for v in spans.values() for a, _ in v),
                                 5+64+int(interior)*(2 if slot else 4))
            blocks[0]['seconds'] += .5
            with self.assertRaisesRegex(ValueError, 'Clock'):
                gate.windows(clock, blocks, 'large', ('standard', 'large'), False)

    def test_boundary_polls_and_gap(self):
        readings = [dict(util_pct=u, memory_util_pct=u/2, memory_mib=200+u, power_w=100+u)
                    for u in (0, 50, 100, 0, 10)]
        ticks = [(t//2, dict(t=t, gpu={'d': g})) for t, g in zip((0, 2, 6, 8, 10), readings)]
        polls = gate.activity.Polls(ticks, 'd', 0, 2)
        parts = [(0, 2, 'wide+tail'), (2, 3, 'ppo+tail'), (3, 6, 'verify_credit'),
                 (6, 8, 'ppo'), (8, 9, 'wide+uncertain'), (9, 11, 'finish')]
        profile = gate.profile(polls, readings, parts, [(0, 4), (5, 10)])
        self.assertEqual(profile['total']['samples'], 4)
        self.assertEqual(profile['total']['zero_util_samples'], 2)
        self.assertEqual(profile['total']['unbracketed_s'], 3)
        self.assertEqual(profile['total']['busy_fraction'], .375)
        rows = profile['phases']
        self.assertEqual(rows['play']['samples'], 1)
        self.assertEqual(rows['ppo+play']['memory_util_pct'], 25)
        self.assertEqual(rows['ppo']['power_w'], 200)
        self.assertEqual(rows['uncertain']['memory_mib'], 200)
        self.assertIsNone(rows['verify_credit']['busy_fraction'])
        self.assertIsNone(rows['other']['power_w'])
        readings[1]['memory_util_pct'] = 101
        with self.assertRaisesRegex(ValueError, 'Invalid GPU reading'):
            gate.profile(polls, readings, parts, [(0, 10)])

    def test_reject_unaccounted_time(self):
        for parts, spans in (([(0, 4, 'wide')], [(0, 5)]),
                             ([(0, 5, 'wide')], [(0, 3), (2, 5)]),
                             ([(0, 2, 'ppo'), (3, 5, 'stage')], [(0, 5)])):
            with self.assertRaises(ValueError):
                gate.intersect(parts, spans)


if __name__ == '__main__':
    unittest.main()
