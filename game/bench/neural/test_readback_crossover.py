"""Two named jobs share one learner overlay, with independently verifiable readback."""
import ast
from dataclasses import FrozenInstanceError
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from readback_crossover import Crossover, LANES, schedule, source


JOBS = ('first-a', 'second-b')
PLAN = Crossover(JOBS)


def log(device, lane, i, *, smoke=False, adjust=False):
    update = dict(iteration=i, teacher_free=True, games=2 if smoke else 432,
                  rollout_sha256='ab'*32, behavior_sha256='cd'*32)
    timer = dict(primary_pinned=schedule(device, lane)[i], readback_behavior=update['behavior_sha256'],
                 readback_job=JOBS[device], readback_lane=LANES[lane])
    if adjust:
        update['baseline_behavior_sha256'] = update['behavior_sha256']
        if lane:
            update['behavior_sha256'] = 'ea'*32
    return [update, timer]


class CrossoverTest(unittest.TestCase):
    def test_collectors_share_a_mode_per_gpu_after_opening(self):
        for device in range(2):
            a, b = [schedule(device, lane) for lane in range(2)]
            self.assertNotEqual(a[0], b[0])
            self.assertEqual(a[1:], b[1:])
            self.assertFalse(any(a[1:8]))
            steady = a[8:]
            self.assertEqual(len(steady), 32)
            self.assertEqual(sum(steady), 16)
            self.assertEqual(sum(i for i, x in enumerate(steady) if x), sum(range(32))//2)
            self.assertEqual(steady, tuple(not x for x in schedule(1-device, 0)[8:]))

    def test_closed_assignment_cannot_follow_a_renamed_job_or_lane(self):
        for jobs in ([*JOBS], ('x', 'x'), ('x', '../y'), ('x',)):
            with self.assertRaises(ValueError):
                Crossover(jobs)
        with self.assertRaises(FrozenInstanceError):
            PLAN.jobs = JOBS[::-1]
        # During warmup both modes are blocking. Still bind the job and lane.
        for job, lane in (('other', 'lane0'), (JOBS[1], 'lane0'), (JOBS[0], 'lane1')):
            with self.assertRaises(ValueError):
                PLAN.verify_marker(log(0, 0, 1), job, lane, 1)
        wrong = log(1, 1, 8)
        wrong[-1]['primary_pinned'] = not wrong[-1]['primary_pinned']
        with self.assertRaises(ValueError):
            PLAN.verify_marker(wrong, JOBS[1], 'lane1', 8)

    def test_opening_receipts_allow_only_declared_post_audit_credit_differences(self):
        adjusted = Crossover(JOBS, baseline_credit=True)
        with TemporaryDirectory() as temp:
            for device, job in enumerate(JOBS):
                path, other = [Path(temp)/job/lane/'0000.ready.json' for lane in LANES]
                path.parent.mkdir(parents=True)
                for smoke in (False, True):
                    a, b = [dict(log=log(device, lane, 0, smoke=smoke, adjust=True)) for lane in range(2)]
                    path.write_text(json.dumps(a))
                    adjusted.verify_receipt(other, b, smoke=smoke)
                    with self.assertRaises(ValueError):
                        PLAN.verify_receipt(other, b, smoke=smoke)
                    with self.assertRaises(ValueError):
                        adjusted.verify_receipt(other, b, smoke=not smoke)
                    for key in ('rollout_sha256', 'baseline_behavior_sha256'):
                        x, y = b['log']
                        changed = dict(log=[dict(x, **{key: 'aa'*32}), dict(y)])
                        if key == 'baseline_behavior_sha256':
                            changed['log'][-1]['readback_behavior'] = 'aa'*32
                        with self.assertRaises(ValueError):
                            adjusted.verify_receipt(other, changed, smoke=smoke)

    def test_save_windows_include_repair_time_once_and_bind_logs_to_receipts(self):
        files, events = {}, []
        for lane in (0, 1):
            rows = []
            for i, pinned in enumerate(schedule(0, lane)):
                primary = dict(games=432, readback_bytes=32)
                if pinned:
                    primary['readback_wait_s'] = .2
                marker = log(0, lane, i)
                files[f'lane{lane}/{i:04d}.ready.json'] = json.dumps(dict(log=marker))
                rows.append(dict(arena=primary))
                if i == 10:
                    rows.append(dict(arena=dict(games=1)))
                rows.extend(marker)
                j = 2*i+lane
                events.append(dict(event='saved', index=j, clock=j+int(j >= 20)))
            files[f'lane{lane}.log'] = '\n'.join(map(json.dumps, rows))
        clock = dict(runs=[dict(events=events[:40]), dict(events=events[40:])])
        actual = PLAN.blocks(JOBS[0], files, clock)
        self.assertEqual([x['seconds'] for x in actual], [9]+[8]*7)
        self.assertEqual(sum(x['games'] for x in actual if x['pinned']), 32*432)
        for path, old, new in [('lane1.log', '"readback_wait_s"', '"other"'),
                               ('lane0.log', '"games": 1', '"games": 1, "readback_wait_s": 0')]:
            with self.assertRaises(ValueError):
                PLAN.blocks(JOBS[0], files | {path: files[path].replace(old, new, 1)}, clock)
        files['lane1/0021.ready.json'] = files['lane1/0022.ready.json']
        with self.assertRaises(ValueError):
            PLAN.blocks(JOBS[0], files, clock)

    @unittest.skipUnless(Path('.neural/cloud-shared-e763/inputs.tar.gz').is_file(), 'Requires frozen E763 input')
    def test_one_worker_routes_all_jobs_and_only_the_primary_collector(self):
        native, arena = source()
        old = '        del prepared, trajectories'
        edit = (old, old+"\n        clock_info['baseline_behavior_sha256'] = behavior.hexdigest()")
        worker = Crossover(JOBS, baseline_credit=True).inject(native, arena, edits=(edit,))
        tree = ast.parse(worker)
        assignment, = [node.value for node in ast.walk(tree) if isinstance(node, ast.Assign)
                       and getattr(node.targets[0], 'id', None) == 'primary_pinned']
        self.assertEqual(ast.literal_eval(assignment.value.value), {
            (job, lane): schedule(d, k) for d, job in enumerate(JOBS) for k, lane in enumerate(LANES)})
        self.assertEqual(ast.unparse(assignment.slice), 'i')
        self.assertEqual(ast.unparse(assignment.value.slice), '(readback_job, readback_lane)')
        self.assertIn(b'readback_job = args.output.parent.name', worker)
        self.assertIn(b'readback_lane = args.output.name', worker)
        self.assertIn(b'pinned_readback=primary_pinned, pipeline=pipeline', worker)
        self.assertEqual(native.split(b'def replay(ids, tag, stream):')[1].split(b'del prepared, trajectories')[0],
                         worker.split(b'def replay(ids, tag, stream):')[1].split(b'readback_behavior =')[0])
        self.assertIn(edit[1].encode(), worker)
        for args, edits in [((native+b' ', arena), ()), ((native, arena+b' '), ()),
                            ((native, arena), (('pinned_readback=primary_pinned', 'pinned_readback=True'),))]:
            with self.assertRaises(ValueError):
                PLAN.inject(*args, edits=edits)


if __name__ == '__main__':
    unittest.main()
