"""Keep evaluation-only policy steps tied to their authenticated parent and seat."""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import step_panel as panel
from test_belief_loss import SPEC


class StepPanelTests(unittest.TestCase):
    def test_fit_requires_own_parent_and_valid_seat_deltas(self):
        delta = np.ones((2, 192))
        row = dict(arm='a', parent='own', delta=delta, budget=.12)
        for change in [dict(parent='other'), dict(arm='b'), dict(budget=.24), dict(arm=['a']),
                       dict(delta=delta.T), dict(delta=delta.astype('f')), dict(delta=delta*np.nan)]:
            stream = BytesIO()
            np.savez(stream, **(row | change))
            blob = stream.getvalue()
            with self.assertRaises(ValueError):
                panel.fit(blob, sha256(blob).hexdigest(), 'a', 'own')

    def test_single_rounding_changes_only_two_final_rows_and_receipt_binds_bytes(self):
        with TemporaryDirectory() as tmp, patch.object(panel.query_panel, 'check_base'), \
                patch.object(panel.query_panel, 'PARENTS', {}) as parents:
            root = Path(tmp)
            folder = root/'out'
            paths, pins = [], []
            spec = dict(SPEC, profile='manual-compact-9-pass')
            net = panel.model.Policy(spec, width=192, depth=3, mechanics=True)
            original = net.state_dict()
            original[panel.WEIGHT].fill_(1.)
            # Rounding the delta to FP32 before addition loses the Corp step.
            delta = np.zeros((2, 192))
            delta[0, 0], delta[1, 1] = 2**-24 + 2**-48, -.125
            for i, arm in enumerate('ab'):
                path = root/(arm+'.pt')
                torch.save(dict(model=original, optimizer={}, config=net.config, step=i,
                                catalog_hash=net.catalog_hash, schema=spec,
                                metadata=dict(teacher_free=True)), path)
                parent = sha256(path.read_bytes()).hexdigest()
                parents['span-'+arm] = dict(checkpoint=parent)
                paths.append(root/(arm+'.npz'))
                np.savez(paths[-1], arm=arm, parent=parent, delta=delta, budget=.12)
                pins.append(sha256(paths[-1].read_bytes()).hexdigest())
            info, blobs = panel.checkpoints(root, folder, paths, pins)
            # Verify independently from torch.save's binary representation.
            with patch.object(torch, 'save', side_effect=AssertionError('reserialized')):
                checked = panel.checkpoints(root, folder, paths, pins, info['stage'])
            self.assertEqual((info, blobs), checked)
            for arm in 'ab':
                state = torch.load(BytesIO(blobs[arm]), weights_only=True, map_location='cpu')
                self.assertNotIn('optimizer', state)
                self.assertTrue(state['metadata']['policy_step']['evaluation_only'])
                for key, weight in original.items():
                    expected = weight.clone()
                    if key == panel.WEIGHT:
                        expected[0, 0], expected[1, 1] = 1.+2**-23, .875
                    self.assertTrue(torch.equal(state['model'][key], expected), key)
            with self.assertRaisesRegex(ValueError, 'Changed step file'):
                panel.checkpoints(root, folder, paths, pins[::-1], info['stage'])
            with self.assertRaisesRegex(ValueError, 'stage receipt'):
                panel.checkpoints(root, folder, paths, pins, '0'*64)
            # Trailing data is invisible to a normal torch.load.
            (folder/'a.pt').write_bytes(blobs['a']+b'changed')
            with self.assertRaisesRegex(ValueError, 'fitted checkpoint'):
                panel.checkpoints(root, folder, paths, pins, info['stage'])


if __name__ == '__main__':
    unittest.main()
