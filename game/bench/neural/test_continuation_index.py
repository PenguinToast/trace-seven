"""A folder rename cannot turn the same warm start into a new experiment."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import continuation_index as index


class ContinuationIndex(unittest.TestCase):
    def test_moved_checkpoint_and_workload_match_but_new_learning_and_streams_do_not(self):
        recipe = dict(terminal_mix=True, two_step=False)
        opts = dict(workload='original/a.json', output='original/a', checkpoint='initial.pt', seed=1013,
                    checkpoint_sha256='a'*64, initial_sha256='a'*64, start_iteration=0, workload_sha256='1'*64)
        key = index.identity(recipe, opts)
        self.assertEqual(key, index.identity(recipe, dict(opts, workload='new/a.json', output='other',
                                                         checkpoint='copied.pt')))
        self.assertNotEqual(key, index.identity(dict(recipe, terminal_mix=False), opts))
        for change in [dict(seed=1014), dict(workload_sha256='2'*64),
                       dict(initial_sha256='b'*64, checkpoint_sha256='b'*64),
                       dict(start_iteration=8, checkpoint_sha256=None, resume_sha256='c'*64)]:
            self.assertNotEqual(key, index.identity(recipe, dict(opts, **change)))

    def test_recognize_interruption_and_complete_run_even_if_only_one_learner_repeats(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in ('one', 'nested/two'):
                graph = root/name/'graph'
                folder = graph/'a-graph'
                folder.mkdir(parents=True)
                (graph/'clock.json').write_text(json.dumps(dict(continuation={'two_step': False})))
                (folder/'args.json').write_text(json.dumps(dict(
                    seed=len(name), output=str(folder), start_iteration=0, initial_sha256='a'*64,
                    checkpoint_sha256='a'*64, workload_sha256='b'*64)))
                if name == 'one':
                    (graph/'finish.json').write_text('{}')
            rows = list(index.attempts(root))
            self.assertEqual({r['exited'] for r in rows}, {False, True})
            for record in rows:
                with self.assertRaisesRegex(FileExistsError, 'existing' if record['exited'] else 'interrupted'):
                    index.check_fresh(['fresh', record['key']], rows)
            index.check_fresh(['fresh', 'distinct'], rows)


if __name__ == '__main__':
    unittest.main()
