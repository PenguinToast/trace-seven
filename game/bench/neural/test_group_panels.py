"""Exercise E549's actual isolated processes with a small CPU-only panel fixture."""
from contextlib import chdir
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import group_panels as groups


# The child uses the ordinary queue_compact_recent.panel checks. Substitute
# only the costly game producer in a private source tree, never a live job.
PROFILE = """
import json, os, time
from types import SimpleNamespace
from queue_native import digest

torch = SimpleNamespace(set_num_threads=lambda n: None, cuda=SimpleNamespace(device_count=lambda: 1))
FINAL = ('hard', 'medium', 'guarded', 'past')

def read_rows(files):
    return [json.loads(p.read_bytes()) for p in files]

def checked(rows, games, arm, sha):
    assert len(rows) == 4 and arm == 'v9-pass' and all(r['checkpoint'] == sha for r in rows)
    # The Windows CPU pilot's wall clock can tick only every 16 ms.
    time.sleep(.03)
    return rows[0], rows[0]['name']

def evaluate_candidate(args, name, checkpoint, arm):
    out = args.directory/name
    out.mkdir()
    plan = dict(checkpoint=digest(checkpoint), past=digest(args.past), common=[
        '--checkpoint', str(checkpoint), '--control-cache', str(args.control_cache),
        '--games', str(args.games), '--workers', str(args.workers), '--parallel', str(args.parallel),
        '--deals', args.deals, '--runtime', args.runtime])
    (out/'plan.json').write_text(json.dumps(plan))
    settings = dict(name=name, pid=os.getpid(), deals=args.deals, checkpoint=plan['checkpoint'], past=plan['past'])
    if name == 'direct':
        args.control_cache.mkdir()
    else:
        assert (args.directory/'direct'/'report.json').is_file() and args.control_cache.is_dir()
    for rival in FINAL:
        n = args.games*(1 if rival == 'hard' else 2)
        hits = 0 if name == 'direct' else n
        rows = [dict(arena=dict(games=g)) for g in ([] if hits else [n])+[2*args.games]]
        rows.append(dict(control_games=n, control_cache_hits=hits, challenger_games=2*args.games))
        (out/(rival+'.log')).write_text(chr(10).join(map(json.dumps, rows)))
        (out/(rival+'.jsonl')).write_text(json.dumps(settings))
    time.sleep(.1)
    (out/'report.json').write_text(json.dumps(dict(settings=settings)))
    return settings, name
"""


def fixture(end):
    root = Path('.neural/group-a')
    root.mkdir(parents=True)
    groups.PAST.parent.mkdir()
    groups.PAST.write_bytes(b'past')
    groups.SOURCE.mkdir(parents=True)
    script = groups.SOURCE/'native_trial.py'
    script.write_text('pass')
    (groups.SOURCE/'profile_trial.py').write_text(PROFILE)
    (root/'scratch.pt').write_bytes(b'initial')
    initial = groups.queue.digest(root/'scratch.pt')
    groups.queue.receipt(root/'experiment.json', dict(initial=initial))
    cmd = [root.as_posix(), '--window-curve', str(end)] if end != 4 else [
        root.as_posix(), '--window-curve', '40', '--smoke']
    groups.queue.receipt(root/'queue.json', dict(args=cmd, past=groups.queue.digest(groups.PAST),
                                               trial=groups.queue.digest(script)))
    for lane in groups.LANES:
        (root/lane).mkdir()
        for i in (end, groups.MID[end]):
            path = root/lane/f'{i-1:04d}.pt'
            path.write_bytes(str(path).encode())
            groups.queue.receipt(path.with_suffix('.ready.json'), dict(files={'.pt': groups.queue.digest(path)}))
    profile = {}
    exec(PROFILE, profile)
    return groups._args(root.name, end), initial, SimpleNamespace(**profile)


class GroupedPanels(unittest.TestCase):
    def test_actual_children_return_stock_order_and_ignore_completed_work(self):
        trial = SimpleNamespace(contrast=lambda old, new: [old[1], new[1]])
        for end, mid in ((4, 1), (40, 16), (240, 120)):
            with self.subTest(end=end), tempfile.TemporaryDirectory() as tmp, chdir(tmp):
                args, initial, profile = fixture(end)
                with patch.dict(sys.modules, profile_trial=profile):
                    records, changes = groups.evaluate(trial, args, initial)
                    labels = ['direct', f'lane0-{end}', f'lane1-{end}', f'lane0-{mid}', f'lane1-{mid}']
                    self.assertEqual([r['name'] for r in records], labels)
                    for prefix in ('', 'unix_'):
                        self.assertLessEqual(records[0][prefix+'exit'], records[1][prefix+'launch'])
                        self.assertLessEqual(max(r[prefix+'exit'] for r in records[1:3]), records[3][prefix+'launch'])
                        for pair in (records[1:3], records[3:]):
                            self.assertLess(max(r[prefix+'start'] for r in pair), min(r[prefix+'end'] for r in pair))
                    for r in records:
                        self.assertEqual(set(r), {'name', 'launch', 'start', 'end', 'exit',
                                                  'unix_launch', 'unix_start', 'unix_end', 'unix_exit'})
                    self.assertEqual(changes[str(end)]['lane1'], ['direct', f'lane1-{end}'])
                    self.assertEqual(changes[f'{mid}_to_{end}']['lane0'], [f'lane0-{mid}', f'lane0-{end}'])
                    pids = {groups.queue.read(args.directory/k/'report.json')['settings']['pid'] for k in labels}
                    self.assertNotIn(os.getpid(), pids)
                    if end == 4:
                        self.assertEqual(groups.evaluate(trial, args, initial)[1], changes)
                    self.assertEqual(set(Path.cwd().iterdir()), {Path.cwd()/'.neural'})
                    log = args.directory/labels[1]/'hard.log'
                    rows = [json.loads(x) for x in log.read_bytes().splitlines()]
                    rows[-1]['control_cache_hits'] = 0
                    log.write_text('\n'.join(map(json.dumps, rows)))
                    with self.assertRaisesRegex(ValueError, 'reference or challenger'):
                        groups._report(args, labels[1], groups._checkpoint(args, labels[1])[1])

    def test_timeout_and_nonzero_exit_reap_the_sibling(self):
        names = ('lane0-4', 'lane1-4')
        args = SimpleNamespace(directory=Path('.neural/group-a'))
        for failure, limit in ((TimeoutError, .1), (RuntimeError, 10)):
            children = []

            def spawn(args, name, sha, folder):
                code = 'import time; time.sleep(60)'
                if failure is RuntimeError and name == names[1]:
                    code = 'raise SystemExit(9)'
                process = subprocess.Popen([sys.executable, '-IB', '-c', code], start_new_session=os.name == 'posix',
                                           creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
                children.append(process)
                return process

            handler = signal.getsignal(signal.SIGTERM)
            with tempfile.TemporaryDirectory() as tmp, chdir(tmp), patch.multiple(groups, _spawn=spawn, TIMEOUT=limit):
                with self.assertRaises(failure):
                    groups._group(args, names, dict.fromkeys(names, 'unused'))
                self.assertEqual(len(children), 2)
                self.assertTrue(all(p.poll() is not None for p in children))
                self.assertEqual(list(Path.cwd().iterdir()), [])
                self.assertEqual(signal.getsignal(signal.SIGTERM), handler)

    def test_reject_unbound_paths_or_changed_weights_before_launch(self):
        with tempfile.TemporaryDirectory() as tmp, chdir(tmp):
            args, initial, _ = fixture(40)
            for bad in ('../scratch', 'lane0-1', 'lane2-40', 'lane1-120'):
                with self.assertRaises(ValueError):
                    groups._checkpoint(args, bad)
            with patch.object(groups, '_spawn') as spawn:
                (args.directory/'lane1/0015.pt').write_bytes(b'other')
                with self.assertRaisesRegex(ValueError, 'changed checkpoint'):
                    groups.evaluate(None, args, initial)
                spawn.assert_not_called()


if __name__ == '__main__':
    unittest.main()
