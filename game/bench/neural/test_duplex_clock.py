"""Check the scheduling reader against the launcher's actual clock format."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duplex_clock
import duplex_worker


def fixture():
    start, unix = 1000., 1_800_000_000.
    info = dict(starts=[0, 0], rounds=4, serial=False, start=start, unix_start=unix)
    files, runs, children = {}, {}, []
    for slot in range(2):
        lane = f'lane{slot}'
        events = []
        for i in range(4):
            index = 2*i + slot
            # Eight seconds per phase, launched every ten seconds. Each learner
            # overlaps its successor's rollout by seven seconds.
            r = start + 3 + 10*index
            for phase, dt, wait in zip(duplex_worker.PHASES, (0, 8, 9, 17), (.5, 0, .1, 0), strict=True):
                events.append(dict(event=phase, index=index, clock=r+dt, reserved=2 << 30,
                                   wait_s=wait if index else 0.))
            timer = dict(total_s=15.5, rollout_s=8., credit_s=.5, staging_s=2., epochs_s=[2., 2.], save_s=1.)
            wall = r + 16.75 - start
            files[f'{lane}/{i:04d}.ready.json'] = json.dumps(dict(segment=start, wall_s=wall, log=[timer])).encode()
        runs[lane] = dict(games=1728, decisions=20000+500*slot, updates=4, segments=1, epochs=2, wall_s=wall)
        children.append(dict(events=events, spawn=start+.1*slot, finished=events[-1]['clock']+.7))
    clock = duplex_worker._timing(info, children, start+92, unix+92)
    return clock, files, runs


class DuplexClock(unittest.TestCase):
    def test_full_concurrent_wall_and_unique_counts(self):
        data = fixture()
        self.assertEqual(duplex_clock.verify(*data), dict(
            seconds=92., overlap_s=49., learning_s=64., rollout_s=64., outside_s=13.,
            games=3456, games_h=3456*3600/92., voluntary_s=40500/92.))

    def test_reject_restored_stale_or_smoke(self):
        for edit in (lambda c, s: c.update(mode='serial'),
                     lambda c, s: c['runs'][0].update(start_iteration=1),
                     lambda c, s: c['runs'][1]['events'].pop(),
                     lambda c, s: c['runs'][1]['events'][4].update(index=1),
                     lambda c, s: c['runs'][0]['events'][2].update(event='collected'),
                     lambda c, s: c['runs'][1].update(slot=0),
                     lambda c, s: s.update(segments=2),
                     lambda c, s: s.update(games=4),
                     lambda c, s: s.update(epochs=1),
                     lambda c, s: s.update(wall_s=90.)):
            clock, files, runs = fixture()
            edit(clock, runs['lane0'])
            with self.assertRaises(ValueError):
                duplex_clock.verify(clock, files, runs)

    def test_reject_concurrent_actors_or_concurrent_learners(self):
        for which in ('actors', 'learners'):
            clock, files, runs = fixture()
            if which == 'actors':
                for e in clock['runs'][1]['events'][:4]:
                    e['clock'] -= 3.
                clock['runs'][1]['startup_s'] -= 3.
                marker = json.loads(files['lane1/0000.ready.json'])
                marker['wall_s'] -= 3.
                files['lane1/0000.ready.json'] = json.dumps(marker).encode()
            else:
                clock['runs'][0]['events'][3]['clock'] += 2.25
            with self.assertRaisesRegex(ValueError, 'concurrent'):
                duplex_clock.verify(clock, files, runs)

    def test_learner_and_commit_fit_between_gates(self):
        path = 'lane0/0001.ready.json'
        for edit in (lambda m: m.update(segment=999.),
                     lambda m: m.update(wall_s=41.),
                     lambda m: m.update(wall_s=32.25),
                     lambda m: m['log'][-1].update(staging_s=.25, save_s=2.75)):
            clock, files, runs = fixture()
            marker = json.loads(files[path])
            edit(marker)
            files[path] = json.dumps(marker).encode()
            with self.assertRaisesRegex(ValueError, 'marker|gate clocks'):
                duplex_clock.verify(clock, files, runs)

    def test_reject_bad_reservations_or_waits(self):
        for overrides in (dict(reserved=n) for n in (True, -1, 0, 3.5, 7 << 30)):
            clock, files, runs = fixture()
            clock['runs'][0]['events'][2].update(overrides)
            with self.assertRaisesRegex(ValueError, 'reservation'):
                duplex_clock.verify(clock, files, runs)
        for offset, seconds in ((0, .1), (1, .1), (6, 1.5), (4, -1.)):
            clock, files, runs = fixture()
            child = clock['runs'][0]
            child['events'][offset]['wait_s'] = seconds
            child['wait_s'] = sum(e['wait_s'] for e in child['events'])
            with self.assertRaises(ValueError):
                duplex_clock.verify(clock, files, runs)

    def test_reject_misreported_totals_launch_or_finish(self):
        for name in ('seconds', 'overlap_s', 'outside_s', 'rollout_s', 'learning_s', 'unix_end'):
            clock, files, runs = fixture()
            clock[name] += .5
            with self.assertRaises(ValueError):
                duplex_clock.verify(clock, files, runs)
        for name in ('wait_s', 'startup_s', 'finish_s'):
            clock, files, runs = fixture()
            clock['runs'][1][name] += 3.
            with self.assertRaises(ValueError):
                duplex_clock.verify(clock, files, runs)


if __name__ == '__main__':
    unittest.main()
