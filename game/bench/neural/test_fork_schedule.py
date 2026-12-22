"""Alternating GPU schedule, parallelism bounds and skew sensitivity."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parent))
import fork_schedule as schedule


class Scheduling(unittest.TestCase):
    def test_overlapping_phases_share_both_gates(self):
        # Left collector 0..2, release-to-learn 2..12, training 12..16.
        # Right collector 2..5, ready at 6, must wait for left training.
        left = schedule.Phase(0,2,10,4,0,0)
        right = schedule.Phase(0,3,1,5,0,0)
        self.assertEqual(schedule.replay([left],[right]),21)
        # Next left collector starts at 16, and can overlap right training.
        self.assertEqual(schedule.replay([left]*2,[right]*2),37)
        with self.assertRaises(ValueError):
            schedule.replay([left]*2,[right])

    def test_two_waves_can_remove_barrier_but_mixing_can_still_wait(self):
        p = [schedule.Phase(0,1,8,1,0,0)]*10
        s = [schedule.Phase(0,1,1,1,0,0)]*10
        self.assertEqual(schedule.estimate((s,s),(s,s))['two_wave_no_barrier_pct'],0)
        result = schedule.estimate((p,p),(s,s))
        self.assertEqual(len(result['layouts']),8)
        self.assertGreater(result['two_wave_no_barrier_pct'],0)
        self.assertGreaterEqual(result['mixed_s'][0],result['paired_s'])

    def test_reconstruction_and_iteration_guard(self):
        runs = []
        for slot in (0,1):
            events = []
            for i in range(240):
                start = i*10 + 2*slot
                for k,name in enumerate(schedule.PHASES):
                    tick = start+[0,2,4,6][k]
                    item = dict(index=2*i+slot,clock=tick,event=name,wait_s=0)
                    if name=='collected':
                        item['early'] = dict(released_at=1,tail_rows=1,tail_frames=1,
                                             primary_end=tick+1,verified=tick+2)
                    events.append(item)
            runs.append(dict(slot=slot,start_iteration=0,end_iteration=240,events=events))
        tracks = schedule.extract(dict(runs=runs),40,240)
        self.assertEqual(schedule.replay(*tracks),1998)
        runs[0]['events'][200]['index'] = 1000
        with self.assertRaisesRegex(ValueError,'order'):
            schedule.extract(dict(runs=runs),40,240)
