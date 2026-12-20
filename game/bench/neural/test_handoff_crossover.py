"""Primary handoff changes must preserve restart evidence and the audited learner gate."""
from contextlib import contextmanager
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import time
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duplex_clock
import duplex_worker
import early_duplex
from handoff_crossover import Crossover, LANES, schedule


PLAN = Crossover(('test-a', 'test-b'))


def marker(job, lane, i):
    threshold = schedule(PLAN.jobs.index(job))[i]
    # 384 initially active. 350 retire immediately and the 48 queued
    # jobs enter, leaving frames of 82 and 20, then no active games.
    counts = (82, 2, 102) if threshold == 96 else (20, 1, 20)
    handoff = dict(job=job, lane=lane, iteration=i, threshold=threshold,
                   released_at=counts[0], tail_frames=counts[1], tail_rows=counts[2])
    return dict(handoff=handoff, identity=dict(args=['workload', f'.neural/{job}/{lane}']),
                log=[dict(verified=432, streamed=True, native_s=7.5),
                     dict(iteration=i, teacher_free=True, games=432),
                     dict(total_s=15.5, rollout_s=8., credit_s=.5, staging_s=2.,
                          epochs_s=[2., 2.], save_s=1.)])


def archive(job):
    start, unix = 1000., 1_800_000_000.
    info = dict(starts=[0, 0], rounds=40, serial=False, start=start, unix_start=unix)
    files, runs, children = {}, {}, []
    tape = json.dumps([[0]]*350 + [[0, 0]]*14 + [[0, 0, 0]]*20 + [[0]]*48).encode()
    for slot, lane in enumerate(LANES):
        events = []
        for i in range(40):
            j = 2*i+slot
            r = start+3+10*j
            for phase, dt in zip(duplex_worker.PHASES, (0, 6, 9, 17), strict=True):
                events.append(dict(event=phase, index=j, clock=r+dt, reserved=2 << 30, wait_s=0.))
            row = marker(job, lane, i)
            row.update(segment=start, wall_s=r+16.75-start)
            window = {k: row['handoff'][k] for k in ('released_at', 'tail_frames', 'tail_rows')}
            events[-3]['early'] = dict(window, primary_end=r+7, verified=r+8.5)
            files[f'{lane}/{i:04d}.ready.json'] = json.dumps(row).encode()
            files[f'{lane}/{i:04d}.choices.json'] = tape
        runs[lane] = dict(games=40*432, decisions=400000, updates=40, segments=1, epochs=2,
                          wall_s=row['wall_s'])
        children.append(dict(events=events, spawn=start+.1*slot, finished=events[-1]['clock']+.7))
    clock = duplex_worker._timing(info, children, start+812, unix+812)
    return clock, files, runs


class Handoff(unittest.TestCase):
    def test_mirrored_blocks_after_common_warmup_and_scoped_clock(self):
        for device, job in enumerate(PLAN.jobs):
            self.assertEqual(schedule(device)[:8], (32,)*8)
            clock, files, runs = archive(job)
            with PLAN.clock_check():
                counts = duplex_clock.verify(clock, files, runs, rounds=40, early=True)
            self.assertEqual(counts['handoff']['early'], 80)
            with self.assertRaisesRegex(ValueError, 'tail release'):
                duplex_clock.verify(clock, files, runs, rounds=40, early=True)
            blocks = PLAN.blocks(job, files, clock)
            order = [32, 96, 96, 32, 96, 32, 32, 96]
            self.assertEqual([r['threshold'] for r in blocks], order[::-1] if device else order)
            self.assertTrue(all((r['games'], r['seconds'], r['interior_games'], r['interior_s'])
                                == (3456, 80., 2592, 60.) for r in blocks))
            clock['runs'][0]['start_iteration'] = 1
            with self.assertRaisesRegex(ValueError, 'Restarted'):
                PLAN.blocks(job, files, clock)

    def test_clock_rejects_wrong_release_or_timing_and_keeps_memory_cap(self):
        for field, change in [('early', dict(released_at=81)), ('early', dict(verified=1)),
                              ('reserved', 7 << 30)]:
            clock, files, runs = archive('test-b')
            event = clock['runs'][0]['events'][4*8+1]
            if field == 'early':
                event[field].update(change)
            else:
                event[field] = change
            with PLAN.clock_check(), self.assertRaises(ValueError):
                duplex_clock.verify(clock, files, runs, rounds=40, early=True)

    def test_verify_provisional_tape_and_omit_repaired_actions(self):
        _, files, _ = archive('test-b')
        stem = 'lane1/0008'
        corrected = json.dumps([[0]]*432).encode()
        files[stem+'.provisional.json'] = files[stem+'.choices.json']
        files[stem+'.choices.json'] = corrected
        self.assertEqual(PLAN.verify_archive('test-b', files)[17]['released_at'], 82)
        files[stem+'.provisional.json'] = corrected
        with self.assertRaisesRegex(ValueError, 'dispatch'):
            PLAN.verify_archive('test-b', files)

    def test_restored_worker_uses_absolute_index_and_requires_verified_audit(self):
        class Driver:
            shadow, retry = True, None
            remaining = [432]

            @contextmanager
            def __call__(self):
                yield self

            def receive(self, _):
                self.remaining[0] = next(sizes)

        def collect(*, simulator):
            with simulator() as driver:
                for expected in (False, True, True, True):
                    driver.receive(0)
                    self.assertEqual((folder/'collected-16').exists(), expected)

        folder = Path(self.enterContext(TemporaryDirectory()))
        lane = folder/'test-b'/'lane0'
        info = dict(commands=[['workload', str(lane)]], smoke=False, serial=False, rounds=40, starts=[8, 8])
        queue = SimpleNamespace(read=lambda path: info if path.name == 'run.json' else
                                marker('test-b', 'lane0', int(path.name[:4])), receipt=Mock())
        arena = SimpleNamespace(play=collect)
        cuda = Mock()
        cuda.memory_reserved.return_value = 22
        cuda.get_device_properties.return_value.total_memory = 100
        sizes = iter((432, 82, 20, 0))
        gate_type = early_duplex.EarlyGate
        path = lane/'0008.ready.json'
        data = marker('test-b', 'lane0', 8)
        original = data.pop('handoff')
        with patch.dict(sys.modules, arena=arena), PLAN.install(folder, 0, queue):
            gate = duplex_worker._Gate(folder, 0, [8, 8], False, time.monotonic()+10, cuda)
            gate.event('rollout')
            arena.play(simulator=Driver())
            with self.assertRaisesRegex(ValueError, 'Unverified'):
                gate.event('learning')
            with self.assertRaisesRegex(ValueError, 'verified'):
                queue.receipt(path, data)
            cuda.set_per_process_memory_fraction.assert_called_once_with(duplex_worker.ACTOR)
            gate.event('collected')
            gate.event('learning')
            cuda.set_per_process_memory_fraction.assert_called_with(duplex_worker.LEARNER)
            queue.receipt(path, data)
            gate.event('saved')
        self.assertIs(early_duplex.EarlyGate, gate_type)
        queue.receipt.assert_called_once_with(path, dict(data, handoff=original))
        original['threshold'] = 32
        with self.assertRaisesRegex(ValueError, 'assignment'):
            PLAN.verify_receipt(path, dict(data, handoff=original))


if __name__ == '__main__':
    unittest.main()
