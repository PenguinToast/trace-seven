"""Exercise E546 accounting with two real-format duplex coordinator clocks."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duplex_worker
import switch_clock


def fixture(offset=2, phases=(0, 4, 8, 14), saved_shifts=None):
    studies, decisions = [], []
    for gpu in range(2):
        start, unix = 1000.+offset*gpu, 1_800_000_000.+offset*gpu
        info = dict(starts=[0, 0], rounds=40, serial=False, start=start, unix_start=unix)
        children, performance, counts = [], {}, []
        for lane in range(2):
            events, choices = [], []
            for i in range(40):
                index = 2*i+lane
                choices.append(1+index+100*gpu)
                for phase, dt in zip(duplex_worker.PHASES, phases, strict=True):
                    if phase == 'saved' and saved_shifts:
                        dt += saved_shifts.get(index, 0.)
                    events.append(dict(event=phase, index=index, clock=start+3+10*index+dt,
                                       reserved=2 << 30, wait_s=0.))
            children.append(dict(events=events, spawn=start+.1*lane, finished=events[-1]['clock']+.7))
            performance[f'lane{lane}'] = dict(games=17280, decisions=sum(choices), timing_segments=1,
                                             epoch2=[dict(iteration=i, choices=x) for i, x in enumerate(choices)])
            counts.append(choices)
        clock = duplex_worker._timing(info, children, start+810, unix+810)
        studies.append(dict(clock=clock, performance=performance, resumed=False))
        decisions.append(counts)
    return studies, decisions


class SwitchClock(unittest.TestCase):
    def test_opposite_orders_edges_and_whole_wall(self):
        studies, decisions = fixture()
        report = switch_clock.compare(studies, decisions)
        self.assertEqual(report, switch_clock.compare(studies))
        a, b = report['devices']
        self.assertEqual([p['mode'] for p in a['periods']],
                         ['stock', 'combo', 'combo', 'stock', 'combo', 'stock', 'stock', 'combo'])
        self.assertTrue(all(p['mode'] != q['mode'] for p, q in zip(a['periods'], b['periods'], strict=True)))
        self.assertEqual(a['periods'][0]['first_s'], 17)
        self.assertEqual(a['periods'][-1]['last_s'], 13)
        self.assertEqual(a['periods'][0]['interior']['decisions'], sum(range(3, 9)))
        self.assertEqual(b['periods'][2]['interior']['decisions'], sum(range(123, 129)))
        self.assertEqual(a['full']['stock']['seconds'], 407)
        self.assertEqual(a['full']['combo']['seconds'], 403)
        self.assertEqual(b['full']['combo']['seconds'], 407)
        self.assertEqual(a['training']['games'], 80*432)
        pooled = report['pooled']
        for arm in ('stock', 'combo'):
            self.assertEqual(pooled['interior'][arm]['updates'], 48)
            self.assertEqual(pooled['edges'][arm]['updates'], 32)
            self.assertEqual(pooled['full'][arm]['games_h'], 80*432*3600/810)
            for field in ('seconds', 'decisions', 'games', 'rollout_s', 'learning_s'):
                self.assertEqual(pooled['full'][arm][field],
                                 pooled['interior'][arm][field]+pooled['edges'][arm][field])
        self.assertEqual(pooled['interior']['combo_over_stock']['games_h'], 1.)

    def test_second_learner_capture_ends_before_timing_begins(self):
        # Delay lane 1's first save by 3 seconds and advance its fourth by 1.
        # The left and right cuts must follow these actual gates, even when
        # lane 0 has already started collecting its next rollout.
        report = switch_clock.compare(*fixture(saved_shifts={1: 3., 7: -1.}))
        first = report['devices'][0]['periods'][0]
        self.assertEqual(first['leading_s'], 30.)
        self.assertEqual(first['trailing_s'], 21.)
        self.assertEqual(first['interior']['seconds'], 56.)
        self.assertEqual(first['interior']['updates'], 6)
        self.assertEqual(first['full']['seconds'], 107.)
        self.assertEqual(report['simultaneous'][0]['shared_wall_s'], 54.)

    def test_active_overlap_counts_each_second_once_and_excludes_idle(self):
        report = switch_clock.compare(*fixture())
        # Each ten seconds includes six active seconds (two simultaneously
        # collecting and learning). A two-second offset leaves four in common.
        self.assertEqual(report['simultaneous'], [dict(shared_active_s=24., shared_wall_s=58.,
                                                       share_of_interior=[.4, .4])]*8)
        # At 61 seconds the full periods overlap, but the interiors do not.
        for args in (dict(offset=61), dict(offset=4, phases=(0, 1, 9, 11))):
            with self.assertRaisesRegex(ValueError, 'no simultaneous'):
                switch_clock.compare(*fixture(**args))

    def test_reject_unverified_counts_restart_wrong_gate_or_changed_clocks(self):
        for edit in (lambda s, d: d[0][1].reverse(),
                     lambda s, d: s[1].update(resumed=True),
                     lambda s, d: s[1]['performance']['lane0'].update(timing_segments=2),
                     lambda s, d: s[0]['performance']['lane1']['epoch2'].reverse(),
                     lambda s, d: s[1]['clock']['runs'][0]['events'][12].update(index=1),
                     lambda s, d: s[0]['clock']['runs'][0]['events'][4].update(clock=1012.),
                     lambda s, d: s[0]['clock'].update(overlap_s=0.),
                     lambda s, d: s[0]['clock'].update(unix_start=1., unix_end=811.)):
            studies, decisions = fixture()
            edit(studies, decisions)
            with self.assertRaises(ValueError):
                switch_clock.compare(studies, decisions)


if __name__ == '__main__':
    unittest.main()
