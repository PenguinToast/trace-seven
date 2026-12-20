"""Check the E859 launch boundary, completion evidence and recovery envelope."""
from contextlib import chdir
import json
import os
import subprocess
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud
import circuit_plan as prior
import cloud_queue as q
import completed_gate
import curve_results
import dual_queue
import input_delta
import peer_follow
import relay_plan as plan
import relay_results
import relay_window
import stream_space


class Relay(unittest.TestCase):
    def test_only_the_explicit_primary_checkout_can_host_a_linked_operator(self):
        base = Path(self.enterContext(TemporaryDirectory())).resolve()
        main, linked, other = [base/name/'game' for name in ('main', 'linked', 'other')]
        for game in (main, other):
            game.mkdir(parents=True)
            subprocess.run(['git', 'init', '-q', str(game.parent)], check=True)
        git = ['git', '-C', str(main.parent)]
        subprocess.run(git + ['-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.invalid',
                              'commit', '-qm', 'fixture', '--allow-empty'], check=True)
        subprocess.run(git + ['worktree', 'add', '-q', '--detach', str(linked.parent)], check=True)
        linked.mkdir()
        self.assertTrue(plan.operator_directory(linked, linked))
        with patch.dict(os.environ, TRACE7_OPERATOR_GAME=''):
            self.assertFalse(plan.operator_directory(linked, main))
        with patch.dict(os.environ, TRACE7_OPERATOR_GAME=str(main)):
            self.assertTrue(plan.operator_directory(linked, main))
            self.assertFalse(plan.operator_directory(linked, other))
        with patch.dict(os.environ, TRACE7_OPERATOR_GAME=str(other), GIT_DIR=str(other.parent/'.git')):
            self.assertFalse(plan.operator_directory(linked, other))

    def test_ordered_pair_and_authenticated_recovery(self):
        root = Path(self.enterContext(TemporaryDirectory())) / plan.TARGET.name
        root.mkdir()
        archive = root/'inputs.tar.gz'
        archive.write_bytes(b'fixture')
        package = dict(version=1, image=q.IMAGE, inputs=q.digest(archive))
        a, b = plan.jobs()

        def stage(*jobs, reverse=False):
            lanes = [[j['name']] for j in jobs]
            (root/'lanes.json').write_text(json.dumps(lanes[::-1] if reverse else lanes))
            (root/'jobs.json').write_text(json.dumps(dict(package, jobs=jobs)))
            return dual_queue.plan(root)

        _, key, payload = stage(a, b)
        self.assertEqual(tuple(p.name for p in payload[2:]), plan.WORKERS)
        for pair in [(b, a), (a,), (a, prior.jobs()[1]), tuple(prior.jobs())]:
            with self.assertRaises(ValueError):
                stage(*pair)
        with self.assertRaises(ValueError):
            stage(a, b, reverse=True)
        for index, replacement in [(3, '40'), (5, b['args'][5]), (9, prior.EXE), (9, '.neural/progress-e860')]:
            args = a['args'].copy()
            args[index] = replacement
            with self.assertRaises(ValueError):
                stage(dict(a, args=args), b)
        self.assertIs(q.window_validator(a), relay_window)
        self.assertIn(q.digest(Path(relay_window.__file__)), q.window_loader(b))
        self.assertNotIn('relay_window', q.window_loader(prior.jobs()[0]))
        self.assertEqual(peer_follow.predecessor('relay'),
                         (prior.TARGET, prior.LAUNCH, 'circuit.verified.json'))
        job = SimpleNamespace(spec=a, key=key, name=a['name'])
        with patch.object(plan, 'LAUNCH', None), self.assertRaises(ValueError):
            curve_results.study_for(plan.TARGET)
        with patch.object(plan, 'LAUNCH', key), patch.object(plan, 'PLAN', 'f'*64):
            self.assertEqual(relay_results.protocol().launch, key)
            self.assertEqual(curve_results.study_for(plan.TARGET), relay_results.protocol())
            self.assertEqual(curve_results.study_for(prior.TARGET).launch, prior.LAUNCH)
            self.assertEqual(async_cloud.freeze_bound(job), 768 << 20)
            self.assertLess(2*async_cloud.freeze_bound(job), stream_space.upload_limit(root.name))
            job.key = prior.LAUNCH
            self.assertEqual(async_cloud.freeze_bound(job), async_cloud.MAX_BYTES)

    def test_panels_require_their_own_grid_and_generations(self):
        import circuit_panels as panels
        selected = panels.study(relay=True)
        first = panels.study()
        self.assertEqual(selected.receipt, 'relay.verified.json')
        self.assertNotEqual(first.root, selected.root)
        prior_lines = [f'{name} completed 1 480 abc 10' for name in first.rule.SEEDS]
        self.assertFalse(panels.ready(prior_lines, 120, selected.rule.SEEDS))
        half = ['relay-a backed up 9 240 abc 12', 'relay-b backed up 9 239 def 13']
        self.assertFalse(panels.ready(half, 120, selected.rule.SEEDS))
        self.assertTrue(panels.ready(half+['relay-b backed up 10 240 fed 14'], 120, selected.rule.SEEDS))
        args = panels.command(Path('out'), Path('actor.pt'), 'relay-a', Path('cache'), field=selected)
        self.assertEqual(args[args.index('--deals')+1], 'relay-a-dev')
        self.assertEqual(Path(args[args.index('--past')+1]), (selected.root/plan.PAST).resolve())

    def test_library_is_scoped_to_relay_and_survives_delta(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        Path('bun').write_bytes(b'\x7fELFfixture')
        side = completed_gate.LIBRARY.as_posix()

        def build(key, jobs, files):
            root = Path(key)
            script = jobs[0]['args'][0]
            for name, data in {script: b'pass', **files}.items():
                path = root/'overlay'/name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
            q.build(root, [dict(j, inputs=[script]) for j in jobs], files, Path('bun'))
            return root/'inputs.tar.gz'

        library = {side: b'\x7fELFcompleted'}
        base = build('base', prior.jobs(), {})
        target = build('target', plan.jobs(), library)
        with self.assertRaisesRegex(ValueError, 'Disallowed file'):
            build('wrong', prior.jobs(), library)
        with self.assertRaises(ValueError):
            input_delta._member(side+'.other', 4, 'bun')
        wire, out = Path('delta'), Path('rebuilt')
        proof = input_delta.prepare(target, [base], wire)
        self.assertEqual(input_delta.apply(wire, [base], out), proof)
        self.assertEqual(out.read_bytes(), target.read_bytes())

    def test_packing_comparison_counts_repairs_and_rejects_unpaired_devices(self):
        groups = []
        for device in (0, 1):
            rows = []
            for i in range(16, 240, 8):
                on = completed_gate.overlap(device, i)
                rows.append(dict(start=i, overlap=on, ready=400 if on else None, repairs=int(i == 16),
                                 seconds=8 if on else 10, unix_start=10*i, interior_s=6 if on else 7,
                                 decisions=300, interior_decisions=225))
            groups.append(rows)
        scores = relay_results.compare(groups)
        self.assertEqual(scores['overlap_faster_pairs'], 14)
        self.assertEqual(scores['games_h_ratio'], 1.25)
        self.assertEqual(scores['overlap']['games_ready_at_rollout_end'], 28*400)
        self.assertEqual(scores['carry']['repaired_updates'], 1)
        self.assertEqual(scores['overlap']['repaired_updates'], 1)
        with self.assertRaises(ValueError):
            relay_results.compare([groups[0], groups[0]])


if __name__ == '__main__':
    unittest.main()
