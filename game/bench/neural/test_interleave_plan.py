"""Small offline E310 -> E312 package and drift checks."""
from contextlib import chdir
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import interleave_plan as plan


class InterleavePlanTest(unittest.TestCase):
    def setUp(self):
        game = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.enterContext(chdir(game))
        here = game / 'bench/neural'
        here.mkdir(parents=True)
        self.worker = here / 'native_interleave.py'
        self.phase = here / 'phase_bench.py'
        self.worker.write_bytes(b'import phase_bench\r\n')
        self.phase.write_bytes(b'# frozen driver\r\n')
        # Use the real archiver and launcher fingerprint on a disposable
        # two-job queue. Neither the binary nor any job is executed.
        overlay = plan.SOURCE / 'overlay'
        original = plan.PREFIX + 'submission_bench.py'
        (overlay / original).parent.mkdir(parents=True)
        (overlay / original).write_bytes(b'# retained\r\n')
        (overlay / 'bun').write_bytes(b'\x7fELFfixture')
        queue = [dict(name='old-'+s, args=[original, s], inputs=[original], outputs=[]) for s in 'ab']
        plan.cloud_queue.build(plan.SOURCE, queue, {}, overlay / 'bun')
        (plan.SOURCE / 'lanes.json').write_bytes(plan.windows_json([['old-a'], ['old-b']]))
        self.base = plan.read_plan(plan.SOURCE)
        self.enterContext(patch.multiple(plan, HERE=here, SOURCE_PLAN=plan.fingerprint(self.base),
                                         SOURCE_LAUNCH=plan.dual_queue.plan(plan.SOURCE)[1],
                                         PHASE_SHA=sha256(b'# frozen driver\n').hexdigest()))

    def freeze(self):
        # An unreviewed build must leave no publishable directory.
        with self.assertRaisesRegex(ValueError, 'Unexpected E312 pins') as failure:
            plan.build()
        self.assertFalse(plan.TARGET.exists())
        result = json.loads(str(failure.exception).split('pins ', 1)[1])
        self.enterContext(patch.multiple(plan, PLAN=result['plan'], LAUNCH=result['launch']))
        self.assertEqual(plan.build(), result)
        self.assertEqual(plan.build(check=True), result)
        return result

    def test_adds_only_two_lf_drivers_and_reverses_order_without_publishing(self):
        result = self.freeze()
        self.assertEqual(result['worker'], sha256(b'import phase_bench\n').hexdigest())
        jobs, lanes, files = plan.read_plan(plan.TARGET)
        self.assertEqual(files, self.base[2] | {plan.MODULE: result['worker'], plan.PHASE: plan.PHASE_SHA})
        self.assertEqual(lanes, [['interleave-a-0'], ['interleave-a-1']])
        self.assertEqual(jobs['jobs'], [
            dict(name=f'interleave-a-{i}', outputs=[],
                 args=['.neural/actor-a-source/bench/neural/native_interleave.py', '--order', order])
            for i, order in enumerate(('serial-first', 'overlap-first'))])
        with self.assertRaises(FileExistsError):
            plan.build()
        self.assertFalse((plan.TARGET / 'overlay').exists())

    def test_refuses_changed_driver_source_or_source_launch(self):
        with patch.object(plan, 'SOURCE_LAUNCH', '1'*64), self.assertRaisesRegex(ValueError, 'E310'):
            plan.build()
        self.phase.write_bytes(b'# altered\n')
        with self.assertRaisesRegex(ValueError, 'E309'):
            plan.build()
        self.phase.write_bytes(b'# frozen driver\n')
        with (plan.SOURCE / 'inputs.tar.gz').open('ab') as f:
            f.write(b'invalid')
        with self.assertRaisesRegex(ValueError, 'inputs have changed'):
            plan.build()
        self.assertFalse(plan.TARGET.exists())

    def test_check_rejects_changed_assignment_and_member_or_worker_bytes(self):
        self.freeze()
        path = plan.TARGET / 'jobs.json'
        raw = path.read_bytes()
        change = json.loads(raw)
        change['jobs'][1]['args'][-1] = 'serial-first'
        path.write_bytes(plan.windows_json(change))
        with self.assertRaisesRegex(ValueError, 'commands'):
            plan.build(check=True)
        path.write_bytes(raw)
        self.worker.write_bytes(b'# changed\n')
        with self.assertRaisesRegex(ValueError, 'manifest'):
            plan.build(check=True)
        self.worker.write_bytes(b'import phase_bench\n')
        with (plan.TARGET / 'inputs.tar.gz').open('ab') as f:
            f.write(b'invalid')
        with self.assertRaisesRegex(ValueError, 'compressed package'):
            plan.build(check=True)


if __name__ == '__main__':
    unittest.main()
