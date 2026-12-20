"""Offline checks for the E832 late Scratch transfer."""
from hashlib import sha256
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import late_origins as late


class LateOrigins(unittest.TestCase):
    def setUp(self):
        self.name = 'horizon-e'
        self.pin = late.PARENTS[self.name]
        old = dict(version=2, encoder=late.early.OLD, cardIds=['a', 'b'])
        self.schema = dict(old, profile=late.PROFILE,
                           encoder='a00f4fce899a9c4e336bfe57ac31a0ac1f0113bb19271949da79613b5275ff9e')
        meta = dict(teacher_free=True, games=278528, used_past_style=False, used_past_ice_style=False,
                    belief_mode='shared', progress_schedule=dict(initial=0., fade=253952, start=245760),
                    used_progress=False, used_handicap=False)
        weights = {str(i): torch.ones(2) for i in range(103)}
        weights['state.weight'] = torch.ones(2, 48)
        slots = {i: dict(step=torch.tensor(self.pin['source_adam_steps'])) for i in range(104)}
        self.state = dict(model=weights, optimizer=dict(state=slots), step=self.pin['step'],
                          schema=old, config=dict(width=192, depth=3, mechanics=True),
                          metadata=meta, catalog_hash='catalog')

    def test_only_full_weights_and_transfer_metadata(self):
        result = late.transfer(self.name, self.state, self.schema)
        self.assertEqual(set(result), {'schema', 'catalog_hash', 'config', 'model', 'step', 'metadata'})
        self.assertEqual(result['metadata'], dict(teacher_free=True, transfer_from=self.pin['source'],
                                                 profile=late.PROFILE))
        self.assertIs(result['model'], self.state['model'])
        self.assertTrue(torch.all(result['model']['state.weight'] == 1))

    def test_rejects_wrong_origin_age_and_inputs(self):
        for field, bad in [('teacher_free', False), ('games', 245760), ('used_past_style', True),
                           ('evaluation_only', True)]:
            with patch.dict(self.state['metadata'], {field: bad}), self.assertRaises(ValueError):
                late.transfer(self.name, self.state, self.schema)
        for bad in [dict(profile='manual-compact-10-pass'), dict(cardIds=['b', 'a']), dict(encoder='other')]:
            with self.assertRaises(ValueError):
                late.transfer(self.name, self.state, dict(self.schema, **bad))
        with self.assertRaises(ValueError):
            late.transfer('horizon-f', self.state, self.schema)
        self.state['optimizer']['state'][0]['step'] -= 1
        with self.assertRaisesRegex(ValueError, 'AdamW'):
            late.transfer(self.name, self.state, self.schema)

    def test_packaging_rechecks_both_receipt_and_bytes(self):
        with patch.dict(self.pin, checkpoint=sha256(b'correct').hexdigest()), patch.object(late, 'regular') as file:
            read = file.return_value.read_bytes
            read.side_effect = [late.record(self.name), b'correct', late.record(self.name), b'other',
                                late.record('horizon-f')]
            self.assertEqual(late.parent_bytes(self.name), b'correct')
            with self.assertRaisesRegex(ValueError, 'parent'):
                late.parent_bytes(self.name)
            with self.assertRaisesRegex(ValueError, 'provenance'):
                late.parent_bytes(self.name)

    def test_build_rejects_existing_directory_before_replay(self):
        with patch.object(late, 'ROOT', Path.cwd()), patch.object(late, 'verify_campaign') as verify:
            with self.assertRaisesRegex(ValueError, 'already exists'):
                late.run(build=True)
            verify.assert_not_called()


if __name__ == '__main__':
    unittest.main()
