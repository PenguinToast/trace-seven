"""E1201. Compare the frozen worker and all four Grow commands with Sustain.

To also exercise both TS verifiers and dispute recovery from operator game/,
use --actor WINDOWS_EXE --sha256 WINDOWS_PIN with pinned Bun on PATH.
"""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import grow_referee as referee
import grow_rule as rule
import grow_window as window
import queue_grow as worker
import queue_sustain as previous


class GrowCourse(unittest.TestCase):
    def test_sustain_commands_and_rate_order_except_job_and_seed(self):
        self.assertEqual(worker.CROSSOVER.jobs, window.NAMES)
        self.assertEqual((worker.SIM, worker.STAGING, worker.FROZEN),
                         (previous.SIM, previous.STAGING, previous.FROZEN))
        self.assertEqual(worker.REFEREE, referee.SCRIPTS)
        self.assertEqual(worker._fixed()['native.py'], worker.grow_parents.WORKER)
        for job, seeds in worker.SEEDS.items():
            old = 'sustain-'+job[-1]
            root = Path('.neural')/job
            args = ['.neural/bounded-ab-source/bench/neural/native_trial.py', root.as_posix(),
                    '--window-curve', '240', '--scratch',
                    f'.neural/study/{job}/parent.pt', '--past', worker.PAST, '--exe', worker.EXE]
            spec = worker.job(args)
            window._scope(spec, 240)
            with self.assertRaises(ValueError):
                window._scope(dict(spec, name=old), 240)
            for slot, seed in enumerate(seeds):
                for smoke in (False, True):
                    original = previous.command(Path('.neural')/old, slot, previous.SEEDS[old][slot],
                                                previous.EXE, smoke)
                    expected = [arg.replace(old, job) for arg in original]
                    expected[expected.index('--seed')+1] = str(seed)
                    self.assertEqual(worker.command(root, slot, seed, worker.EXE, smoke), expected)
                with self.assertRaises(ValueError):
                    worker.command(root, slot, seeds[1-slot], worker.EXE, False)

    def test_no_reused_workload_switched_rate_or_synthetic_live_manifest(self):
        starts = {job: {lane: dict(seed=seed, workload=f'old-{job}-{i}', rate=rule.rate(job, i))
                        for i, (lane, seed) in enumerate(zip(rule.LANES, previous.SEEDS['sustain-'+job[-1]],
                                                            strict=True))} for job in rule.SEEDS}
        raw = b'local synthetic'
        pin = rule.digest(raw)
        with patch.object(worker.grow_parents, 'decode', return_value=starts):
            course = rule.Course(raw, pin)
            with patch.dict(starts['grow-b']['lane0'], rate=3e-6), self.assertRaisesRegex(ValueError, 'rate'):
                rule.Course(raw, pin)
            self.assertIn(b'from grow_parents import restore', rule.binding(raw))
        with self.assertRaisesRegex(ValueError, 'manifest'):
            course.admit(SimpleNamespace(device='cuda'), {}, b'', [])
        for job, seeds in rule.SEEDS.items():
            for slot, lane in enumerate(rule.LANES):
                record = course.assignment(seeds[slot], lane, rule.WORKLOADS[f'{job}-{slot}'])
                self.assertEqual(record['parent'], starts[job][lane])
                with self.assertRaisesRegex(ValueError, 'Repeated parent workload'):
                    course.assignment(seeds[slot], lane, starts[job][lane]['workload'])


if __name__ == '__main__':
    if '--actor' in sys.argv:
        import argparse
        from test_sweep_referee import run
        cli = argparse.ArgumentParser(description=__doc__)
        cli.add_argument('--actor', type=Path, required=True)
        cli.add_argument('--sha256', required=True)
        args = cli.parse_args()
        with TemporaryDirectory() as temp:
            run(Path(temp).resolve()/'overlay', group='grow', trial=referee,
                registration=worker.grow_registration, actor=args.actor, pin=args.sha256)
    else:
        unittest.main()
