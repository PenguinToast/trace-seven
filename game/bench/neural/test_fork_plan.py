"""Exercise the separation of three courses with identical deck and chance identities."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud as backups
import cloud_queue as queue
import fork_follow
import fork_plan
import gate_activity
import stream_follow
import stream_space
from window_archive import encode


class PlanningCourseTest(unittest.TestCase):
    def test_wave_cannot_masquerade_as_other_wave_or_baseline(self):
        courses = [fork_plan.original, fork_plan.course(0), fork_plan.course(1)]
        self.assertEqual(len({c.LAUNCH for c in courses}), 3)
        for slot, name in enumerate(queue.TRAVERSE):
            jobs = [c.jobs()[slot] for c in courses]
            self.assertEqual(len(set(map(encode, jobs))), 3)
            for index, job in enumerate(jobs):
                self.assertEqual(job['name'], name)
                self.assertEqual(job['args'][:-1], jobs[0]['args'][:-1])
                self.assertEqual(queue.window_harness(job), 'queue_fork.py' if index else 'queue_traverse.py')
                self.assertTrue(queue.span_job(job))
                self.assertIs(queue.window_validator(job), fork_plan.traverse_window)
                for other, course in enumerate(courses):
                    entry = SimpleNamespace(name=name, spec=job, key=course.LAUNCH)
                    if other == index:
                        self.assertEqual(backups.freeze_bound(entry), 768 << 20)
                    else:
                        with self.assertRaises(ValueError):
                            backups.freeze_bound(entry)

    def test_terminal_reports_and_storage_follow_the_launch_not_the_deal_name(self):
        self.assertEqual(fork_plan.ROOTS, stream_space.PLANNING)
        for wave, root in enumerate(fork_plan.ROOTS):
            reader, group, _ = gate_activity.course(root)
            self.assertEqual(group, fork_plan.GROUPS[wave])
            self.assertEqual(reader.protocol().launch, fork_plan.PINS[wave][1])
            self.assertEqual(stream_space.upload_limit(root), stream_space.upload_limit(stream_space.TRAVERSE))
            self.assertEqual(fork_follow.predecessor(wave)[0].protocol().launch,
                             fork_plan.PINS[0][1] if wave else fork_plan.original.LAUNCH)
            with TemporaryDirectory() as tmp:
                target = Path(tmp)/root/'attempt'
                target.mkdir(parents=True)
                with patch.object(fork_plan, 'readers', return_value=reader) as factory:
                    reader.report = lambda path: dict(wave=wave)
                    publish = stream_follow.terminal_reporter(target)
                factory.assert_called_once_with(wave)
                self.assertEqual(publish(), {'wave': wave})
                self.assertEqual([p.name for p in target.iterdir()], [group+'.verified.json'])


if __name__ == '__main__':
    unittest.main()
