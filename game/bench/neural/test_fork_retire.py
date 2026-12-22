"""Scope checks for the completed wave's private deployment copies."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fork_retire as retire


class PrivateWave(unittest.TestCase):
    def test_rejects_results_other_wave_and_path_escapes_even_at_same_count(self):
        root = retire.fork_plan.ROOTS[0]
        names = [['traverse-a'], ['traverse-b']]
        parents = {f'.neural/study/{job}/{p}.pt': 'a'*64 for job, in names for p in ('lane1','parent')}
        referee = {f'.neural/referee-source/{i}.ts': 'b'*64 for i in range(508)}
        ordinary = {f'.neural/bounded-ab-source/{i}.py': 'c'*64 for i in range(676)}
        private = parents | referee | ordinary | {'bun': 'd'*64}
        files = private | {'.neural/libunion_pack.so': 'e'*64}
        accept = ordinary | {'bun': 'd'*64}
        self.assertEqual(retire.copies(root, names, files, accept), private)
        for project, order in [(retire.fork_plan.ROOTS[1], names), (root, names[::-1])]:
            with self.assertRaises(RuntimeError):
                retire.copies(project, order, files, accept)
        for path in ('.neural/traverse-a/lane0/0239.pt', '.neural/bounded-ab-source/../other',
                     'inputs.tar.gz', 'reports/traverse-a.exit', '.neural/libunion_pack.so'):
            extra = {path: 'e'*64}
            with self.assertRaises(RuntimeError):
                retire.copies(root, names, files | extra, ordinary | extra)

    def test_never_resends_retired_round_files_and_keeps_evaluation_checkpoints(self):
        names = [['traverse-a'], ['traverse-b']]
        def scores(k):
            return {f'lane{i}': k*64 for i in range(2)}
        report = dict(devices=[dict(job=j, midpoints=scores('a'), endpoints=scores('b')) for j, in names])
        ready = {str(i): {'ready': 'c'*64} for i in range(2)}
        with patch.object(retire, 'private_inputs', return_value=['staging']) as collect:
            rows = [({'0': {f'old{k}': 'd'*64 for k in range(n)}}, ready, {'0': size})
                    for n,size in [(288, 150000000)]*9+[(296,162815273)]]
            root = retire.fork_plan.TARGETS[0].absolute()
            wave = retire.fork_plan.PINS[0][1]
            self.assertEqual(list(retire.private_batches(root, wave, names, rows, report)), ['staging'])
            for i,(job,) in enumerate(names):
                self.assertEqual(collect.call_args.args[-1][str(i)], ready[str(i)] | {
                    f'.neural/{job}/lane{lane}/{step}.pt': k*64
                    for lane in (0,1) for step,k in [('0119','a'), ('0239','b')]})
            with self.assertRaises(RuntimeError):
                list(retire.private_batches(root, retire.fork_plan.PINS[1][1], names, rows, report))

    def test_second_inventory_rejects_repeated_paths_and_protects_evaluated_weights(self):
        names = [['traverse-a'], ['traverse-b']]
        def scores(k):
            return {f'lane{i}': k*64 for i in range(2)}
        report = dict(devices=[dict(job=j, midpoints=scores('a'), endpoints=scores('b')) for j, in names])
        rows = []
        for i in range(10):
            targets = {s: {f'tape-{i}-{k}': 'f'*64 for k in range(144 + 4*(i == 0))} for s in '01'}
            protected = {s: {f'marker-{i}-{k}': 'c'*64 for k in range(48)} for s in '01'}
            rows.append((targets, protected, {'0': 1506193269 if i == 0 else 0, '1': 0}))
        root = retire.fork_plan.TARGETS[1].absolute()
        launch = retire.fork_plan.PINS[1][1]
        def inventory(path):
            staged = [({s: {path: 'd'*64} for s in '01'}, {}, {})]
            with patch.object(retire, 'private_inputs', return_value=staged):
                return list(retire.second_batches(root, launch, names, rows, report))

        self.assertEqual(len(inventory('bun')), 11)
        for path in ['tape-8-9', 'marker-9-12', '.neural/traverse-b/lane0/0119.pt',
                     '.neural/traverse-a/lane1/0239.pt']:
            with self.assertRaises(RuntimeError):
                inventory(path)
        with self.assertRaises(RuntimeError):
            list(retire.second_batches(root, retire.fork_plan.PINS[0][1], names, rows, report))
