"""Local-only retirement transactions and dependency checks for E1343."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import summit_reclaim as reclaim


class SummitCopies(unittest.TestCase):
    def setUp(self):
        self.names = [['summit-a'], ['summit-b']]
        self.parents = {f'.neural/study/summit-{arm}/{key}.pt': 'a'*64
                        for arm in 'ab' for key in ('parent', 'lane1')}
        self.referee = {f'.neural/referee-source/code/{i}.ts': 'b'*64 for i in range(508)}
        self.ordinary = {'bun': 'c'*64}
        self.files = self.parents | self.referee | self.ordinary | {'.neural/libcompact_stream.so': 'd'*64}

    def test_use_only_recognized_staged_paths(self):
        actual = reclaim._copies(reclaim.space.SUMMIT, self.names, self.files, self.ordinary)
        self.assertEqual(actual, self.parents | self.referee | self.ordinary)
        for bad in ('.neural/summit-a/lane1/0239.pt', '.neural/study/unknown.pt',
                    '.neural/referee-source/../escape', '.neural/summit-b/lane0/0021.ready.json'):
            extra = {bad: 'e'*64}
            with self.assertRaises(RuntimeError):
                reclaim._copies(reclaim.space.SUMMIT, self.names, self.files | extra, self.ordinary | extra)
        with self.assertRaises(RuntimeError):
            reclaim._copies(reclaim.space.SUMMIT, self.names[::-1], self.files, self.ordinary)
        with self.assertRaises(RuntimeError):
            reclaim._copies(reclaim.space.SUMMIT, self.names, self.files, self.ordinary | self.referee)

    def test_earlier_retired_inputs_and_tapes_are_never_included(self):
        names = [['grow-a'], ['grow-b']]
        parents = {p.replace('summit', 'grow'): v for p, v in self.parents.items()}
        actual = reclaim._copies(reclaim.space.GROW, names, self.referee | self.ordinary | parents, self.ordinary)
        self.assertEqual(actual, parents | self.referee)
        markers = {str(slot): {'ready': 'f'*64} for slot in range(2)}
        with patch.object(reclaim, '_private', return_value=['private']):
            batches = reclaim._batches(Path(reclaim.space.GROW), 'a'*64, names, [({}, markers, {})], {})
            self.assertEqual(list(batches), ['private'])

    def test_all_summit_scopes_protect_the_new_optimizers(self):
        report = dict(devices=[dict(job=j, endpoints={'lane0': 'a'*64, 'lane1': 'b'*64}) for j, in self.names])
        markers = {str(slot): {'ready': 'f'*64} for slot in range(2)}
        with patch.object(reclaim, '_private', side_effect=lambda *args: [({}, args[-1], {})]):
            batches = list(reclaim._batches(Path(reclaim.space.SUMMIT), 'a'*64, self.names,
                                             [({}, markers, {})], report))
        self.assertEqual(len(batches), 2)
        for _, protected, _ in batches:
            for slot, (job,) in enumerate(self.names):
                self.assertEqual(protected[str(slot)], {'ready': 'f'*64,
                                 f'.neural/{job}/lane0/0239.pt': 'a'*64,
                                 f'.neural/{job}/lane1/0239.pt': 'b'*64})

    def test_all_four_shared_seeds_must_be_intact(self):
        bases = [(p.TARGET.absolute(), p.LAUNCH) for p in reclaim.BASES]
        with patch.object(reclaim, '_regular', side_effect=lambda p: p), \
                patch.object(reclaim.d, 'digest', return_value='a'*64), \
                patch.object(reclaim.d, 'execute', side_effect=['verified']*3+['']) as execute:
            with self.assertRaisesRegex(RuntimeError, 'shared staging base'):
                reclaim._seeds(None, bases, Mock())
            self.assertEqual(execute.call_count, 4)
            for (_, key), command in zip(bases, execute.call_args_list):
                self.assertIn(reclaim.d.directory_for(key, 'inputs'), command.args[1])
            with self.assertRaises(RuntimeError):
                reclaim.check_bases(bases[::-1])


class WorkerTransaction(unittest.TestCase):
    def setUp(self):
        self.evidence = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.targets = {k: {'inputs.tar.gz': 'a'*64} for k in '01'}
        self.protected = {k: {'marker': 'b'*64} for k in '01'}
        self.batch = (self.targets, self.protected, {'0': 4, '1': 4})
        self.claim = {'selection.json': 'c'*64}
        self.guard = Mock()
        self.names = [['summit-a'], ['summit-b']]
        self.launch = 'd'*64
        self.live = True
        self.commits = 0
        self.token = 'f'*64
        self.enterContext(patch.object(reclaim.retire_inputs, '_command', side_effect=lambda p: p))
        self.calls = self.enterContext(patch.object(reclaim.retire_inputs, '_execute', side_effect=self.worker))

    def worker(self, ssh, command, launch, seed, commit):
        self.assertIsNone(ssh)
        self.assertIs(seed, False)
        self.assertEqual(command[:6], [self.launch, self.names, self.targets, None, False, commit])
        if len(command) > 6:
            self.assertEqual(command[6], self.protected)
        live = self.live
        if commit is not None:
            self.assertEqual(len(command), 7)
            self.assertEqual(commit, self.token)
            self.commits += 1
            self.live = False
        slot = dict(files=int(live), missing=int(not live), bytes=4 if live else 0)
        return dict(launch=launch, token=self.token, committed=commit is not None, seed=False,
                    slots={'0': slot, '1': slot}, total_bytes=8 if live else 0)

    def run_one(self):
        return reclaim._transaction(None, self.launch, self.names, self.batch, self.claim,
                                    self.guard, self.evidence/'summit-00')

    def test_worker_readback_and_idempotent_receipt(self):
        paths = self.run_one()
        self.assertEqual(self.commits, 1)
        self.assertEqual(self.run_one(), paths)
        self.assertEqual(self.commits, 1)
        self.assertEqual(reclaim._record(self.evidence, {}, paths, 9_000_000_000)['bytes'], 8)
        with self.assertRaises(RuntimeError):
            reclaim._record(self.evidence, {}, paths, 8_999_999_999)
        self.live = True
        with self.assertRaisesRegex(RuntimeError, 'returned'):
            self.run_one()
        self.assertEqual(self.commits, 1)

    def test_any_evidence_drift_blocks_resumption(self):
        self.run_one()
        self.calls.reset_mock()
        self.targets['0']['inputs.tar.gz'] = '0'*64
        with self.assertRaisesRegex(RuntimeError, 'preview'):
            self.run_one()
        self.calls.assert_not_called()

    def test_revoked_before_commit_then_changed_preview(self):
        self.guard.side_effect = [None, None, None, RuntimeError('lease changed')]
        with self.assertRaisesRegex(RuntimeError, 'lease changed'):
            self.run_one()
        self.assertEqual(self.commits, 0)
        self.guard.side_effect = None
        self.token = '0'*64
        with self.assertRaisesRegex((RuntimeError, ValueError), 'Stale tape preview'):
            self.run_one()
        self.assertEqual(self.commits, 0)


if __name__ == '__main__':
    unittest.main()
