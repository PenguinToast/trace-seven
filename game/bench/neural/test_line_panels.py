"""Ensure the Line fork can borrow both grids without publishing to Voyage."""
from dataclasses import replace
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import line_panels as line
from scorecard import Deal, FINAL


class LinePanels(unittest.TestCase):
    def test_verify_starts_before_deployment_and_reject_drift(self):
        original, field = line.study()
        self.assertEqual(field.initial_weights, line.panels.study(advance=True).root/'weights')
        self.assertEqual(field.source, original.source)
        self.assertNotEqual(field.root, original.root)
        jobs = field.rule.SEEDS
        points = {(job, lane, 0): (None, job+lane) for job in jobs for lane in line.LANES}
        controls = {job: {r: job+r for r in FINAL} for job in jobs}
        zero = dict(controls=controls, reference='cpu', linux_reference=field.plan.REFERENCE)
        rows = {job: {(lane, 0): dict(sha=job+lane, seconds=2., games=[
            Deal(('c', 'r'), ('left', 'right'), ('C', 'R'), {('hard', 'net'): 'runner'})])
            for lane in line.LANES} for job in jobs}
        caches = {job: {name: b'fixed' for name in c.values()} for job, c in controls.items()}
        lineups = {job: [line.redraw.identities(data['lane0', 0]['games'][0])] for job, data in rows.items()}
        raw = json.dumps([line.fork.compact(rows), lineups], sort_keys=True, separators=(',', ':')).encode()
        original = replace(original, reference=lambda: 'cpu')
        with patch.object(line, 'study', return_value=(original, field)), \
                patch.object(line, 'STARTS', sha256(raw).hexdigest()), \
                patch.object(line.redraw, 'pinned', return_value=zero), \
                patch.object(field.plan, '_sealed', return_value=(None, 'course', 'pins')), \
                patch.object(line.panels, 'extract', return_value=(points, None)) as extract, \
                patch.object(line.fork, 'check_grid', side_effect=lambda job, *_: (rows[job], caches[job])), \
                patch.object(line, 'selected', side_effect=AssertionError('required an attempt')), \
                patch.object(line.redraw, 'warm_panel', side_effect=AssertionError('started a panel')):
            proof, starts = line.evaluate()
            self.assertEqual(starts, rows)
            self.assertEqual(proof['controls'], controls)
            extract.assert_called_once_with(field.plan.TARGET, 0, (), 'course', 'pins', field)
            with patch.dict(caches, {'voyage-b': caches['voyage-a']}):
                with self.assertRaisesRegex(ValueError, 'Changed Voyage'):
                    line.evaluate()
            rows['voyage-b']['lane0', 0]['games'][0].lists = ('left', 'different')
            with self.assertRaisesRegex(ValueError, 'Changed Voyage'):
                line.evaluate()

    def test_private_warm_copy_per_candidate_and_resume(self):
        original, field = line.study()
        with TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            original = replace(original, root=root/'voyage')
            field = replace(field, root=root/'line')
            field.root.mkdir()
            for job in field.rule.SEEDS:
                files = {job+r+'.json': r.encode() for r in FINAL}
                controls = {r: job+r for r in FINAL}
                starts = {(lane, 0): dict(sha=lane) for lane in line.LANES}
                points = {}
                for lane, age in product(line.LANES, (120, 240)):
                    weight = root/f'{job}-{lane}-{age}.pt'
                    weight.write_bytes(weight.name.encode())
                    points[job, lane, age] = weight, line.digest(weight)

                def simulate(cmd, *, cwd, **_):
                    self.assertEqual(cwd, original.source/line.panels.SOURCE)
                    self.assertEqual(cmd[cmd.index('-c')+1], line.redraw.WARM_ONLY)
                    self.assertEqual(cmd[cmd.index('--deals')+1], job+'-dev')
                    cache = Path(cmd[cmd.index('--control-cache')+1])/'dev'
                    self.assertTrue(cache.is_relative_to(field.root/job))
                    self.assertEqual({p.name: p.read_bytes() for p in cache.iterdir()}, files)
                    folder = Path(cmd[cmd.index('bench/neural/panel.py')+1])
                    folder.mkdir()
                    (folder/'report.json').write_text(line.digest(Path(cmd[cmd.index('--checkpoint')+1])))
                    return SimpleNamespace(returncode=0)

                def check(folder, baseline, sha, expected):
                    lane, age = next((lane, age) for (_, lane, age), p in points.items() if p[1] == sha)
                    self.assertEqual(baseline, original.root/job/(lane+'-0'))
                    self.assertIs(expected, controls)
                    self.assertEqual((folder/'report.json').read_text(), sha)
                    self.assertTrue(folder.name == 'candidate' or folder == field.root/job/f'{lane}-{age}')
                    return dict(sha=sha, seconds=2.)

                with patch.object(line.redraw.subprocess, 'run', side_effect=simulate) as run, \
                        patch.object(line.fork, 'candidate', side_effect=check):
                    for _ in range(2):
                        rows = line.grid(job, original, field, controls, points, (starts, files), True)
                        self.assertEqual(len(rows), 6)
                        self.assertEqual(len(starts), 2)
                        self.assertEqual(run.call_count, 4)
            self.assertFalse(original.root.exists())

    def test_wrong_launch_with_same_job_names(self):
        original, field = line.study()
        with TemporaryDirectory() as tmp:
            target = Path(tmp).resolve()/field.plan.TARGET.name
            attempt = target/'attempt-test'
            attempt.mkdir(parents=True)
            with patch.object(field.plan, 'TARGET', target):
                tag = dict(project=target.name, attempt=attempt.name, plan=original.plan.LAUNCH)
                path = attempt/'selection.json'
                path.write_text(json.dumps(tag))
                with self.assertRaisesRegex(ValueError, 'Wrong Line selection'):
                    line.selected(field)
                path.write_text(json.dumps(dict(tag, plan=field.plan.LAUNCH)))
                self.assertEqual(line.selected(field), (attempt, line.digest(path)))


if __name__ == '__main__':
    unittest.main()
