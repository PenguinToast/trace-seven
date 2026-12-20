"""Authenticated two-parent sparse prefixes, retirement and training-only terminals."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import checkpoint_window as window
import circuit_window as circuit
import cloud_queue
import heads_replicates as heads
import queue_pack
import span_window
import test_span_window


class CircuitWindow(unittest.TestCase):
    def setUp(self):
        self.w = w = test_span_window.SpanWindow()
        self.addCleanup(w.doCleanups)
        w.setUp()
        w.worker('circuit-a', 'e850')
        for p in Path(str(w.root)+'-controls').rglob('*.json'):
            p.unlink()
        folder = Path('.neural/study/circuit-a')
        folder.mkdir(parents=True)
        (folder/'parent.pt').write_bytes((w.root/'scratch.pt').read_bytes())
        (folder/'lane1.pt').write_bytes(b'distinct AdamW state')
        self.parents = tuple(window.digest(folder/p) for p in ('parent.pt', 'lane1.pt'))
        for i in range(8):
            w.commit(i)
            if i % 2:
                path = w.lanes[1]/f'{i//2:04d}.ready.json'
                row = json.loads(path.read_bytes())
                row['identity']['initial'] = self.parents[1]
                path.write_text(json.dumps(row))

    def test_training_only_terminal_preserves_raw_markers_and_offline_checkpoints(self):
        w = self.w
        opts = dict(rounds=4, mid=1)
        def freeze(terminal):
            return circuit.native_snapshot(w.job, terminal, 0, vars(queue_pack), **opts)
        freeze(False)
        saved = circuit.validate(w.target, w.job, False, parents=self.parents, **opts)
        self.assertEqual(saved['markers'], circuit._committed(w.root, 8, **opts)['markers'])
        self.assertEqual(len(saved['omitted']), 4)
        (w.root/'retired.span').write_bytes(circuit.encode(saved))
        for path in saved['omitted']:
            (w.root/path).unlink()
        with self.assertRaisesRegex(ValueError, 'terminal evidence'):
            freeze(True)
        (w.root/'study.json').write_bytes(b'{"panels":[],"changes":{}}')
        sha = freeze(True)['sha256']
        terminal = circuit.validate(w.target, w.job, True, parents=self.parents, **opts)
        self.assertEqual(terminal, dict(saved, terminal=True))
        files, hashes = heads.read_archive(w.target, w.job, sha, extended=True, curve=True)
        self.assertEqual(files['window.json'], circuit.encode(terminal))
        self.assertEqual({k for k in hashes if k.endswith('.pt')}, circuit.retention(8, **opts))
        with self.assertRaisesRegex(ValueError, 'lane1'):
            circuit.validate(w.target, w.job, parents=(self.parents[0], 'f'*64), **opts)
        (w.root/'direct').mkdir()
        (w.root/'direct/report.json').write_bytes(b'{}')
        with self.assertRaisesRegex(ValueError, 'evaluation'):
            freeze(True)

    def test_isolated_loader_and_retirement_across_unequal_tips(self):
        w = self.w
        self.assertIs(cloud_queue.window_validator(w.job), circuit)
        for name in ('checkpoint_window', 'window_archive', 'span_window', 'circuit_window', 'queue_pack'):
            shutil.copyfile(HERE/(name+'.py'), name+'.py')
        code = cloud_queue.window_loader(w.job) + f"""
print(json.dumps(native_snapshot({w.job!r},False,0,runpy.run_path('queue_pack.py'))))
"""
        data = subprocess.check_output([sys.executable, '-IBc', code])
        self.assertEqual(json.loads(data)['sha256'], window.digest(w.target))
        saved = circuit.validate(w.target, w.job, False, parents=self.parents)
        retired = set(saved['omitted'])
        self.assertEqual(len(retired), 6)
        with circuit.scope():
            self.assertEqual(window.retention(8, rounds=240, mid=120), circuit.retention(8))
        self.assertEqual(span_window.NAMES, ('span-a', 'span-b'))
        self.assertEqual(circuit.retention(479), {'scratch.pt', 'lane0/0119.pt', 'lane1/0119.pt',
                                                  'lane0/0239.pt', 'lane1/0238.pt'})
        if sys.platform.startswith('linux'):
            import span_retire
            retired = span_retire.retire(w.job, 8, False, sha256(circuit.encode(saved)).hexdigest())
            self.assertEqual(retired['files'], 6)
            self.assertTrue(all(not (w.root/k).exists() for k in saved['omitted']))


if __name__ == '__main__':
    unittest.main()
