"""E1442. Only ordinary Traverse endpoints can seed Advance on the retained worker."""
from contextlib import chdir
from pathlib import Path
import random
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import advance_parents as parents
import circuit_delta as delta
import dual_queue as dual
import input_delta


class AdvanceDelta(unittest.TestCase):
    def test_same_named_planning_outputs_are_never_the_source(self):
        target = Path('cloud-advance-e1442')/'inputs.tar.gz'
        self.assertIn(target.parent.name, delta.ENDPOINT_RUNS)
        launch, base, paths = delta._route(False, False, delta.FORKS[target.parent.name])
        self.assertEqual((launch, base), (parents.LAUNCH, parents.INPUTS))
        expected = {}
        for i, job in enumerate(parents.ORIGINS):
            root = dual.directory_for(parents.LAUNCH, str(i))
            for lane, filename in enumerate(('parent', 'lane1')):
                expected[f'.neural/study/{job}/{filename}.pt'] = (
                    f'{root}/.neural/traverse-{job[-1]}/lane{lane}/0239.pt')
        self.assertEqual(paths, expected)
        self.assertEqual(len(expected), 4)
        with patch.object(dual, 'execute') as inspect:
            # Both waves use traverse-a/b, but neither launch owns the four ordinary parents.
            bases = [(Path('cloud-forksecond-e1367'), 'a'*64), (Path('cloud-forkfirst-e1367'), 'b'*64)]
            args = (None, 'ssh', dual.directory_for('c'*64, 'inputs'), target, 'd'*64, bases, object())
            self.assertEqual(delta.stage_delta(*args), ('ssh', None))
            inspect.assert_not_called()

    def test_authenticated_rebuild_rejects_swaps_and_allows_missing_cache(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.enterContext(chdir(root))
        original = root/'cloud-traverse-e1343'/'inputs.tar.gz'
        target = root/'cloud-advance-e1442'/'inputs.tar.gz'
        original.parent.mkdir()
        target.parent.mkdir()
        delta._base(original, dict.fromkeys(delta.FORK_SOURCES['traverse'], b'earlier'), fork='traverse')
        body = random.Random(1442).randbytes
        weights = {name: body(32768) for name in delta.FORK_SOURCES['advance']}
        delta._base(target, weights, fork='advance')
        sha = dual.digest(target)
        folder = dual.directory_for('c'*64, 'inputs')
        budget = object()
        bases = [(root/'cloud-forksecond-e1367', 'a'*64), (root/'cloud-forkfirst-e1367', 'b'*64),
                 (original.parent, parents.LAUNCH)]
        args = (None, 'ssh', folder, target, sha, bases, budget)

        def stage(connect, ssh, directory, files, **kwargs):
            self.assertIs(kwargs['budget'], budget)
            self.assertEqual(directory, folder)
            self.assertEqual([name for _, name in files], ['input_delta.py', 'circuit_delta.py', 'members.delta'])
            wire = files[-1][0].read_bytes()
            self.assertLess(len(wire), target.stat().st_size//10)
            Path('members.delta').write_bytes(wire)
            return ssh, [dual.digest(p)+'  '+name for p, name in files]

        lookup = self.enterContext(patch.object(dual, 'plan', return_value=(None, parents.LAUNCH)))
        upload = self.enterContext(patch.object(dual, 'stage', side_effect=stage))
        with self.assertRaisesRegex(ValueError, 'Changed predecessor'):
            delta.stage_delta(*args)
        self.enterContext(patch.object(delta, 'TRAVERSE_BASE', dual.digest(original)))
        with patch.object(dual, 'execute', return_value=''):
            self.assertEqual(delta.stage_delta(*args), ('ssh', None))
        upload.assert_not_called()
        with patch.object(dual, 'execute', side_effect=['', 'cached', '']) as execute:
            self.assertEqual(dual.stage_delta(*args), ('ssh', [sha+'  inputs.tar.gz']))
        lookup.assert_called_with(original.parent)
        argv = execute.call_args.args[1].split('python -I -B circuit_delta.py ')[1].split()
        self.assertEqual(argv[0], '--advance')
        self.assertEqual(len(argv), 5)
        sources = {name: root/f'{i}.pt' for i, name in enumerate(weights)}
        for name, path in sources.items():
            path.write_bytes(weights[name])
        self.enterContext(patch.dict(delta.FORK_SOURCES, advance=sources))
        self.enterContext(patch.object(delta, 'directory', return_value=str(original.parent)))
        swapped = sources['.neural/study/advance-b/lane1.pt']
        swapped.write_bytes(weights['.neural/study/advance-b/parent.pt'])
        with self.assertRaisesRegex(ValueError, 'Changed circuit parent'):
            delta.main(argv)
        self.assertFalse(Path('inputs.tar.gz').exists())
        swapped.write_bytes(weights['.neural/study/advance-b/lane1.pt'])
        delta.main(argv)
        info = input_delta.prepare(target, [original], Path('generic.delta'))
        self.assertEqual(input_delta.apply(Path('generic.delta'), [original], Path('generic.tar.gz')), info)
        for path in ('inputs.tar.gz', 'generic.tar.gz'):
            self.assertEqual(Path(path).read_bytes(), target.read_bytes())


if __name__ == '__main__':
    unittest.main()
