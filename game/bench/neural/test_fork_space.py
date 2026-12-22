"""The new planning claim may retire only private copies of two closed courses."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fork_space as f
from span_window import _bind


class PlanningSpace(unittest.TestCase):
    def test_shared_staging_chain_is_complete_and_ordered(self):
        bases = [(p.TARGET.absolute(), p.LAUNCH) for p in f.BASES]
        f.check_bases(bases)
        for changed in (bases[::-1], bases[:-1], bases[1:]+bases[:1], bases+[(Path('old'), '0'*64)]):
            with self.assertRaises(RuntimeError):
                f.check_bases(changed)

    def test_output_checkpoints_and_active_planning_paths_are_ineligible(self):
        for project, label, count in [(f.space.TRAVERSE, 'traverse', 508), (f.space.OUTLOOK, 'outlook', 507)]:
            names = [[label+'-'+s] for s in 'ab']
            fields = ['parent', 'lane1'] if count == 508 else ['parent']
            files = {f'.neural/study/{j}/{k}.pt': 'a'*64 for j, in names for k in fields}
            files.update({f'.neural/referee-source/code/{i}.ts': 'b'*64 for i in range(count)})
            ordinary = {'bun': 'c'*64}
            files.update(ordinary)
            self.assertEqual(f.copies(project, names, files, ordinary), files)
            for bad in (f'.neural/{label}-a/lane0/0239.pt', f'.neural/{label}-b/lane1/0000.ready.json'):
                other = {bad: 'd'*64}
                with self.assertRaises(RuntimeError):
                    f.copies(project, names, files | other, ordinary | other)
            with self.assertRaises(RuntimeError):
                f.copies(f.fork_plan.ROOTS[0], names, files, ordinary)

    def test_traverse_preserves_all_four_endpoints_in_every_transaction(self):
        names = [['traverse-a'], ['traverse-b']]
        report = dict(devices=[dict(job=j, endpoints={'lane0': 'a'*64, 'lane1': 'b'*64}) for j, in names])
        markers = {s: {'ready': 'f'*64} for s in '01'}
        emit = _bind(f.batches, _private=lambda *args: [({}, args[-1], {})])
        groups = list(emit(Path(f.space.TRAVERSE), 'e'*64, names, [({}, markers, {})], report))
        self.assertEqual(len(groups), 2)
        for _, protected, _ in groups:
            for slot, (job,) in enumerate(names):
                self.assertEqual(protected[str(slot)], {'ready': 'f'*64,
                    f'.neural/{job}/lane0/0239.pt': 'a'*64, f'.neural/{job}/lane1/0239.pt': 'b'*64})


if __name__ == '__main__':
    unittest.main()
