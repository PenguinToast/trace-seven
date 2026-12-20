"""CPU-only phase and clock checks for the E709 crossed collector pilot."""
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cross_gate import CrossGate, timing
from duplex_worker import PHASES, _timing


class CrossGateTest(unittest.TestCase):
    def gates(self, start):
        root = Path(self.enterContext(TemporaryDirectory()))
        # Expired deadlines make a missing dependency observable immediately.
        return [CrossGate(root, slot, [start, start], False, 0, None) for slot in range(2)]

    def test_frozen_pair_can_start_b_first_but_still_saves_a_first(self):
        a, b = self.gates(1)
        b.event('rollout')
        a.event('rollout')
        b.event('collected')
        a.event('collected')
        with self.assertRaises(TimeoutError):
            a.wait('offer-1-1')
        with self.assertRaises(TimeoutError):
            b.wait('paired-1-0')
        a.event('learning')
        with self.assertRaises(TimeoutError):
            b.event('learning')
        a.event('saved')
        b.event('learning')
        b.event('saved')
        for gate in (a, b):
            events = list(map(json.loads, gate.trace.read_bytes().splitlines()))
            self.assertEqual([(e['index'], e['event']) for e in events],
                             [(2+gate.slot, name) for name in PHASES])
            self.assertEqual(events[0]['wait_s'], 0)
        # The next ordinary pair must still use the collector's tail gate.
        a.event('rollout')
        with self.assertRaises(TimeoutError):
            b.event('rollout')
        a.event('collected')
        b.event('rollout')

    def test_later_crossed_pair_requires_both_previous_saves_on_both_lanes(self):
        for first, second in ((6, 7), (7, 6)):
            with self.subTest(missing=second):
                a, b = self.gates(4)
                a.signal(f'saved-{first}')
                for gate in (a, b):
                    with self.assertRaises(TimeoutError):
                        gate.event('rollout')
                b.signal(f'saved-{second}')
                a.event('rollout')
                b.event('rollout')
                self.assertFalse((a.folder/'collected-8').exists())


def sample():
    info = dict(start=5., unix_start=100., serial=False, delivery=True, fresh='graph',
                starts=[1, 1], rounds=2, cross_pilot=True, tail_release=True, early_release=True)
    runs, windows = [], []
    for index, times in ((2, (10, 21, 33, 45)), (3, (12, 25, 46, 57))):
        events = [dict(index=index, event=name, clock=t, reserved=128,
                       wait_s=11 if index == 3 and name == 'learning' else 0)
                  for name, t in zip(PHASES, times, strict=True)]
        runs.append(dict(spawn=6, finished=59, events=events,
                         streams=dict(actor=[30, 1], ppo=[3, 1])))
        # Lane B reaches its verified marker just after lane A starts PPO.
        windows.append([dict(index=index, released_at=31, tail_frames=3, tail_rows=55,
                             primary_end=times[1]+1, verified=32 if index == 2 else 34)])
    return dict(info=info, runs=runs, windows=windows, end=60, unix_end=155)


class CrossClockTest(unittest.TestCase):
    def test_exact_pair_makes_progress_before_tail_and_preserves_evidence(self):
        data = sample()
        original = deepcopy(data)
        self.assertEqual(timing(**data), dict(seconds=55, simultaneous_s=9,
                         rollout_to_second_save_s=47, launch_to_second_save_s=52))
        self.assertEqual(data, original)
        # Ordinary verification must not start accepting simultaneous actors.
        data.pop('windows')
        with self.assertRaisesRegex(ValueError, 'Concurrent collectors'):
            _timing(**data)

    def test_reject_missing_capture_wrong_visits_and_impossible_windows(self):
        def changes(data):
            a, b = data['runs']
            tail = data['windows'][1][0]
            return {
                'ordinary': lambda: data['info'].pop('cross_pilot'),
                'wrong opening': lambda: data['info'].update(starts=[0, 0]),
                'extra update': lambda: data['info'].update(rounds=3),
                'missing save': lambda: a['events'].pop(),
                'wrong lane': lambda: b['events'][1].update(index=2),
                'no actor': lambda: a['streams'].pop('actor'),
                'multiple streams': lambda: b['streams'].update(ppo=[3, 2]),
                'false count': lambda: b['streams'].update(actor=[31, True]),
                'nonfinite': lambda: a['events'][1].update(clock=float('nan')),
                'wait before start': lambda: b['events'][0].update(wait_s=.5),
                'wait before verification': lambda: b['events'][2].update(wait_s=13),
                'only tail overlap': lambda: b['events'][0].update(clock=21),
                'no primary': lambda: data['windows'][0].clear(),
                'wrong handoff': lambda: tail.update(index=2),
                'impossible tail': lambda: tail.update(tail_rows=32),
                'handoff before collection': lambda: tail.update(primary_end=24),
                'unverified': lambda: tail.update(verified=24),
                'premature learner': lambda: tail.update(primary_end=33.5),
                'concurrent learners': lambda: a['events'][3].update(clock=46.5),
                'early exit': lambda: b.update(finished=56),
            }

        for key in changes(sample()):
            with self.subTest(case=key):
                data = sample()
                changes(data)[key]()
                with self.assertRaises(ValueError):
                    timing(**data)


if __name__ == '__main__':
    unittest.main()
