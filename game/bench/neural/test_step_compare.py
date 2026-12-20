"""Guard comparisons across credit methods, parents and training streams."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import step_compare as compare


class StepCompareTests(unittest.TestCase):
    def test_credit_arms_require_the_same_ordered_captures_within_each_parent(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            sources = {'a': ['1'*64, '2'*64], 'b': ['3'*64, '4'*64]}

            def save(method, arm, pins):
                name = 'fit' if method == 'terminal' else 'gae'
                report = dict(method=method, arm=arm, capture_sha256=pins, groups=429, budget=.12,
                              temperatures=[1., .6], parent=compare.query_panel.PARENTS['span-'+arm]['checkpoint'])
                np.savez(folder/f'{name}-{arm}.npz', report=json.dumps(report), method=method)

            for method in ('terminal', 'gae'):
                for arm in 'ab':
                    save(method, arm, sources[arm])
            inputs, pins = compare.bindings(folder)
            self.assertEqual(pins, sources)
            for files in inputs.values():
                for path, pin in files.values():
                    self.assertEqual(pin, sha256(path.read_bytes()).hexdigest())
            for different in [sources['b'], sources['a'][::-1]]:
                save('gae', 'a', different)
                with self.assertRaisesRegex(ValueError, 'Different training captures'):
                    compare.bindings(folder)
            save('terminal', 'a', sources['b'])
            save('gae', 'a', sources['b'])
            with self.assertRaisesRegex(ValueError, 'Reused capture'):
                compare.bindings(folder)
            (folder/'gae-a.npz').write_bytes((folder/'fit-a.npz').read_bytes())
            with self.assertRaisesRegex(ValueError, 'Wrong credit method'):
                compare.bindings(folder)

    def test_neither_method_can_reuse_the_other_stage(self):
        with self.assertRaisesRegex(ValueError, 'distinct stage'):
            compare.compare(None, None, 'e'*64, 'e'*64)


if __name__ == '__main__':
    unittest.main()
