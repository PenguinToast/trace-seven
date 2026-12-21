"""The response study must reject changes before candidate scoring."""
from copy import deepcopy
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import response_field as field
from response_plan import canonical, digest
from response_trial import commitment
import response_worker as worker


class History(unittest.TestCase):
    def test_late_header_cannot_hide_an_earlier_edit(self):
        def chain(prefix, first):
            mid = commitment(prefix, 'parent', 0, {}, {}, {}, first)
            return commitment(mid, 'later', 1, {}, {}, {}, [[0, 1]])
        initial = chain('parent', [[0, 1], [0, 2]])
        self.assertNotEqual(initial, chain('parent', [[0, 2], [0, 2]]))
        self.assertNotEqual(initial, chain('changed', [[0, 1], [0, 2]]))

    def test_restore_requires_verified_pair_and_matching_runner(self):
        with TemporaryDirectory() as temp:
            folder = Path(temp)
            spec = {'runner':'runner-one', 'updates':40}
            data = b'test'
            file = folder/'0010.response.json'
            raw = canonical(dict(index=10, binding=spec, checkpoint=digest(data)))
            file.write_bytes(raw)
            checkpoint = folder/'0010.pt'
            checkpoint.write_bytes(data)
            def read():
                return worker.resume(folder, {}, 'a0','a1', file, digest(raw))
            with patch.object(worker.trial, 'assignment', return_value=spec):
                self.assertEqual(read(), (checkpoint,digest(data)))
                checkpoint.write_bytes(b'changed')
                with self.assertRaisesRegex(ValueError, 'checkpoint'):
                    read()
                checkpoint.write_bytes(data)
                file.write_bytes(raw+b' ')
                with self.assertRaisesRegex(ValueError, 'publication'):
                    read()
                file.write_bytes(raw)
                spec['runner'] = 'runner-two'
                with self.assertRaisesRegex(ValueError, 'segment'):
                    read()

    def test_no_candidate_scheduling_with_an_unapproved_control(self):
        spec = dict(pins={'parent':'a'})
        baseline = dict(spec=deepcopy(spec), cells={f'parent-vs-r{i}': 'x' for i in (1,2,3)})
        baseline['spec']['pins']['parent'] = 'b'
        with patch.object(field.controls,'inputs',return_value=spec), patch.object(field,'verify') as check:
            with self.assertRaisesRegex(ValueError, 'control'):
                field.admit(None,None,None,'a0',baseline,None)
            check.assert_not_called()
