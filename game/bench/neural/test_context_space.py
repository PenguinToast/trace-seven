"""E1047. Offline checks for the E1027 lease and the two E991 optimizers."""
from contextlib import chdir
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_plan as prior
import cache_results
import closed_generations
import context_plan as plan
import stream_space as space


class ContextSpace(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.enterContext(patch.multiple(plan, PLAN='1'*64, LAUNCH='2'*64))
        self.folder = plan.TARGET.absolute()/('attempt-'+'c'*32)
        self.after = prior.TARGET.absolute()/closed_generations.CACHE_ATTEMPT
        self.folder.mkdir(parents=True)
        self.after.mkdir(parents=True)
        self.lease = dict(id=space.shared_failed.INSTANCE, gpus=2)
        self.receipt = self.after/'lease.json'
        self.receipt.write_text(json.dumps(self.lease))
        self.enterContext(patch.object(space.shared_failed, 'LEASE', space.d.digest(self.receipt)))
        self.assertEqual(space.CACHE_SELECTION, closed_generations.CACHE_SELECTION)
        self.selection = self.after/'selection.json'
        self.selection.write_text(json.dumps(dict(plan=prior.LAUNCH, attempt=self.after.name)))
        self.enterContext(patch.object(space, 'CACHE_SELECTION', space.d.digest(self.selection)))
        self.origins = {job: {f'lane{i}': dict(job='credit-'+job[-1], lane=i, checkpoint=str(2*j+i)*64,
                                              adam_steps=500_000+i, rate=prior.adapter.rate(job, i))
                              for i in (0, 1)} for j, job in enumerate(prior.SEEDS)}
        (self.after.parent/'origins.json').write_bytes(b'sealed E991 endpoints')
        self.decode = self.enterContext(patch.object(prior.parents, 'decode', return_value=self.origins))
        self.parents = deepcopy({'context-a': self.origins['cache-a']['lane0'],
                                 'context-b': self.origins['cache-b']['lane1']})
        self.sealed = self.enterContext(patch.object(plan, '_sealed', return_value=(
            None, SimpleNamespace(parents=self.parents), None)))
        self.result = dict(devices=[dict(job=job, endpoints={'lane0': 'a'*64, 'lane1': 'b'*64},
                                         training={k: dict(parent=p['checkpoint']) for k, p in pair.items()})
                                    for job, pair in self.origins.items()])
        self.proof = self.after/'cache.verified.json'
        self.proof.write_text(json.dumps(self.result))
        self.report = self.enterContext(patch.object(cache_results, 'report', return_value=self.result))
        self.enterContext(patch.object(space.d, 'credentials', side_effect=AssertionError('unexpected retirement')))

    def prepare(self):
        space.prepare(None, self.folder, plan.LAUNCH, self.after, self.receipt, self.lease,
                      ['left', 'right'], None, lambda: None, None)

    def test_no_retirement_or_early_archive_read_and_full_disk_reserve(self):
        self.assertEqual(space.LIVE_BYTES + space.upload_limit(plan.TARGET.name), 9_000_000_000)
        result = space.scope(self.folder, plan.LAUNCH, self.after, self.receipt, self.lease['id'],
                             verify_archive=False)
        self.assertEqual(result, (prior, self.proof.name))
        self.report.assert_not_called()
        self.prepare()
        self.decode.assert_called_once_with(b'sealed E991 endpoints', prior.adapter.PARENTS)
        (self.folder/'deployed.json').touch()
        self.prepare()
        self.assertEqual(self.report.call_count, 2)
        self.assertEqual(list(self.folder.iterdir()), [self.folder/'deployed.json'])

    def test_intermediate_cleanup_needs_space_pressure_and_matched_claim(self):
        import anchor_plan
        import anchor_results
        from unittest.mock import Mock
        previous = anchor_plan.TARGET.absolute()/space.ANCHOR_ATTEMPT
        previous.mkdir(parents=True)
        old = previous/'anchor.verified.json'
        claim = self.folder/'claimed.json'
        old.write_bytes(b'e1010')
        claim.write_bytes(b'claim')
        devices = ['A', 'B']
        handoff = dict(claim=space.d.digest(claim), devices=closed_generations._hash(
            closed_generations._encode(devices)))
        budget, guard = Mock(), Mock()
        args = object(), self.folder, self.after, devices, object(), guard, budget
        with patch.object(space.d, 'execute', return_value='9000000000'):
            space.context_space(*args)
            budget.reserve.assert_not_called()
        self.assertIs(space.retire_rounds.window_reader(space.ANCHOR), anchor_results)
        digest = space.d.digest
        def get_hash(path):
            if path == old:
                return '133d8960af61744bdedf743459d31457a8eee135b043b0507fe71545896fc4b7'
            return digest(path)

        with (patch.object(space.d, 'execute', return_value='8999999999'),
              patch.object(closed_generations, '_handoff', return_value=handoff),
              patch.object(space.d, 'credentials', return_value=('fake',)),
              patch.object(space.d, 'archives', return_value={'scratch': SimpleNamespace(bucket=closed_generations.BUCKET)}),
              patch.object(space.retire_rounds, 'handoff', return_value=4600000000) as remove):
            with self.assertRaisesRegex(RuntimeError, 'Changed E1010'):
                space.context_space(*args)
            remove.assert_not_called()
            with patch.object(space.d, 'digest', side_effect=get_hash):
                space.context_space(*args)
                remove.assert_called_once()
                self.assertEqual(remove.call_args.args[1:3], (previous, anchor_results.protocol()))
                # Reject claim replacement between full backup readback and deletion.
                claim.write_bytes(b'other')
                with self.assertRaisesRegex(RuntimeError, 'Changed E1010'):
                    remove.call_args.args[-1]()
                (previous/'retire-window.intent.json').write_text('{}')
                with self.assertRaisesRegex(ValueError, 'Unsafe local handoff'):
                    space.context_space(*args)
                remove.assert_called_once()

    def test_only_the_original_lower_rate_E991_streams_can_restart(self):
        for slot, name in enumerate(('context-a', 'context-b')):
            row = self.result['devices'][slot]
            start = self.parents[name]
            self.assertEqual(start['rate'], plan.parents.BASE)
            lane = f'lane{slot}'
            for edit in (dict(adam_steps=start['adam_steps']+1), dict(checkpoint=row['endpoints'][lane]),
                         self.origins[row['job']][f'lane{1-slot}']):
                with patch.dict(start, edit), self.assertRaisesRegex(RuntimeError, 'E991 context'):
                    self.prepare()
            with patch.dict(row['training'][lane], parent='f'*64):
                self.proof.write_text(json.dumps(self.result))
                with self.assertRaisesRegex(RuntimeError, 'E1027 terminal parent'):
                    self.prepare()
            self.proof.write_text(json.dumps(self.result))
        self.result['devices'].reverse()
        self.proof.write_text(json.dumps(self.result))
        with self.assertRaisesRegex(RuntimeError, 'E1027 terminal parent'):
            self.prepare()

    def test_unfinished_changed_or_retired_predecessor_cannot_stage(self):
        marker = self.after/'retire-window.intent.json'
        marker.touch()
        with self.assertRaisesRegex(RuntimeError, 'Expected sealed E1047'):
            self.prepare()
        marker.unlink()
        self.proof.unlink()
        with self.assertRaises(FileNotFoundError):
            self.prepare()
        self.proof.write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'Changed streaming predecessor'):
            self.prepare()
        self.selection.write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'Wrong stream handoff'):
            self.prepare()
        self.sealed.assert_not_called()


if __name__ == '__main__':
    unittest.main()
