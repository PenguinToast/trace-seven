"""Collector overlap must never widen the learner gate or bypass a referee."""
from contextlib import contextmanager, redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import time
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duplex_clock
import duplex_worker
import early_duplex


class Simulator:
    def __init__(self, sizes, repair=False):
        self.sizes = sizes
        self.remaining = [432]
        self.shadow, self.reference = not repair, repair
        self.retry = [6] if repair else None

    @contextmanager
    def __call__(self):
        yield self

    def receive(self, worker):
        self.remaining[0] = self.sizes.pop(0)
        return self.remaining[0]


class ReleaseTest(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory()))
        self.cuda = Mock()
        self.cuda.memory_reserved.return_value = 22
        self.cuda.get_device_properties.return_value.total_memory = 100
        self.gate = early_duplex.EarlyGate(self.root, 1, [1, 0], False, time.monotonic()+10, self.cuda)
        self.gate.event('rollout')

    def test_first_decoded_tail_releases_once_and_repairs_cannot_enter_ppo(self):
        release = self.root/'collected-1'

        def collect(*, simulator):
            with simulator() as driver:
                while driver.remaining[0]:
                    n = driver.receive(0)
                    self.assertEqual(release.exists(), n <= 32)
            return 'done'

        self.assertEqual(self.gate.play(collect, simulator=Simulator([50, 33, 30, 30, 5, 0])), 'done')
        self.assertEqual(self.gate.step, 2)
        for _ in range(2):
            self.gate.play(collect, simulator=Simulator([1, 0], repair=True))
        with self.assertRaisesRegex(ValueError, 'Unverified'):
            self.gate.event('learning')
        self.cuda.set_per_process_memory_fraction.assert_called_once_with(duplex_worker.ACTOR)
        self.gate.event('collected')
        self.gate.event('learning')
        self.cuda.set_per_process_memory_fraction.assert_called_with(duplex_worker.LEARNER)
        self.gate.event('saved')
        self.gate.finish()
        events = [json.loads(line) for line in self.gate.trace.read_bytes().splitlines()]
        self.assertEqual(tuple(e['event'] for e in events), duplex_worker.PHASES)
        w = events[1]['early']
        self.assertEqual((w['released_at'], w['tail_frames'], w['tail_rows']), (30, 3, 65))
        self.assertLessEqual(events[1]['clock'], w['primary_end'])
        self.assertLessEqual(w['primary_end'], w['verified'])
        self.assertLessEqual(w['verified'], events[2]['clock'])

    def test_rejected_frame_and_failed_primary_do_not_handoff(self):
        def rejected(*, simulator):
            with simulator() as driver:
                driver.receive(0)

        def invalid(worker):
            bad.remaining[:] = [2]
            raise ValueError('Bad frame')

        bad = Simulator([])
        bad.receive = invalid
        with self.assertRaisesRegex(ValueError, 'Bad frame'):
            self.gate.play(rejected, simulator=bad)
        self.assertFalse((self.root/'collected-1').exists())
        with self.assertRaisesRegex(ValueError, 'Missing primary'):
            self.gate.event('collected')

    def test_worker_fallback_preserves_audit_adam_and_both_ppo_passes(self):
        import native
        import native_audit
        import queue_native
        import test_duplex_worker
        import test_queue_native

        fixture = test_queue_native.QueueNativeTest()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        self.enterContext(patch.object(sys, 'path', sys.path.copy()))
        self.enterContext(redirect_stdout(StringIO()))
        audit = self.enterContext(patch.object(native_audit, 'StreamAudit'))
        commands = test_duplex_worker.commands(fixture.root)
        work = queue_native.read(fixture.root/'workload.json')
        Path(commands[0][0]).write_text(json.dumps(dict(rounds=work['rounds'][:2])))
        home = Path(commands[0][1])

        def run(name):
            folder = self.root/name
            folder.mkdir()
            info = dict(commands=commands, script=native.__file__, smoke=True, serial=False, rounds=2,
                        starts=[0, 0], start=time.monotonic(), deadline=time.monotonic()+30)
            (folder/'run.json').write_text(json.dumps(info))
            for signal in ('checked-1', 'collected-1', 'saved-1'):
                (folder/signal).touch()
            finished = []

            def verified(*args, **kwargs):
                i = 2*len(finished)
                self.assertEqual((folder/f'collected-{i}').exists(), name == 'early')
                self.assertFalse((folder/f'saved-{i}').exists())
                finished.append(i)
                return [dict(deal=j, winner='corp', steps=10, passes=0, digest='a'*64) for j in range(2)]

            audit.return_value.__enter__.return_value.finish.side_effect = verified
            duplex_worker._child(folder, 0)
            self.assertEqual(finished, [0, 2])

        run('baseline')
        prior = home.rename(fixture.root/'control')
        with early_duplex.install():
            run('early')
        self.assertEqual(fixture.seen[:2], fixture.seen[2:])
        events = [json.loads(line) for line in (self.root/'early/0.jsonl').read_bytes().splitlines()]
        for i in range(2):
            a, b = (queue_native.read(folder/f'{i:04d}.ready.json') for folder in (prior, home))
            for key in ('.pt', '.json', '.choices.json', 'args.json'):
                self.assertEqual(a['files'][key], b['files'][key])
            self.assertEqual(a['shuffle'], b['shuffle'])
            self.assertEqual([r['ppo'] for r in a['log'] if 'ppo' in r],
                             [r['ppo'] for r in b['log'] if 'ppo' in r])
            e = events[4*i+1]
            self.assertEqual(e['early']['released_at'], 0)
            self.assertLessEqual(e['early']['primary_end'], e['clock'])


def clock_fixture():
    info = dict(starts=[0, 0], rounds=4, serial=False, start=1000., unix_start=1_800_000_000.)
    files, runs, children = {}, {}, []
    for slot in range(2):
        lane = f'lane{slot}'
        events = []
        for i in range(4):
            index = 2*i+slot
            r = 1003.+8*index
            fallback = index == 7
            for name, dt in zip(duplex_worker.PHASES, (0, 9.1 if fallback else 4, 11, 15.5)):
                event = dict(event=name, index=index, clock=r+dt, reserved=2 << 30,
                             wait_s=.1 if index and name in ('rollout', 'learning') else 0.)
                if name == 'collected':
                    event['early'] = dict(primary_end=r+9, verified=r+10, released_at=0 if fallback else 30,
                                          tail_frames=0 if fallback else 3, tail_rows=0 if fallback else 65)
                events.append(event)
            timer = dict(total_s=14.5, rollout_s=9.5, credit_s=.5, staging_s=1.25,
                         epochs_s=[.75, 1.5], save_s=1.)
            wall = r+15-info['start']
            log = [dict(verified=432, streamed=True, native_s=9.35), timer]
            files[f'{lane}/{i:04d}.ready.json'] = json.dumps(dict(segment=info['start'], wall_s=wall, log=log))
        runs[lane] = dict(games=1728, decisions=30000, updates=4, segments=1, epochs=2, wall_s=wall)
        children.append(dict(events=events, spawn=1000.+.1*slot, finished=events[-1]['clock']+.7))
    return duplex_worker._timing(info, children, 1080., info['unix_start']+80), files, runs


class EarlyClock(unittest.TestCase):
    def test_opt_in_reports_actual_concurrency_separately_from_available_time(self):
        data = clock_fixture()
        with self.assertRaisesRegex(ValueError, 'handoff mode'):
            duplex_clock.verify(*data)
        stats = duplex_clock.verify(*data, early=True)
        self.assertEqual(stats['games_h'], 3456*3600/80)
        observed = stats['handoff']
        self.assertAlmostEqual(observed.pop('remaining_s'), 42.9)
        self.assertEqual(observed, dict(updates=8, early=7, tail_frames=21, tail_rows=455,
                                        tail_s=35., overlap_s=14., tail_overlap_s=7.))

    def test_reject_unverified_misdated_or_unattested_handoffs(self):
        for changes in (dict(released_at=33), dict(released_at=0), dict(released_at=True),
                        dict(tail_rows=31), dict(tail_frames=0), dict(primary_end=1004.),
                        dict(primary_end=1012.45), dict(verified=1012.), dict(verified=1014.1)):
            data = clock_fixture()
            data[0]['runs'][0]['events'][1]['early'].update(changes)
            with self.subTest(changes), self.assertRaises(ValueError):
                duplex_clock.verify(*data, early=True)
        for change in (dict(verified=431), dict(streamed=False), dict(native_s=4.)):
            clock, files, runs = clock_fixture()
            path = 'lane0/0000.ready.json'
            marker = json.loads(files[path])
            marker['log'][0].update(change)
            files[path] = json.dumps(marker)
            with self.subTest(change), self.assertRaises(ValueError):
                duplex_clock.verify(clock, files, runs, early=True)


if __name__ == '__main__':
    unittest.main()
