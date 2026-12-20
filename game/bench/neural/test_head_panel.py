"""Embedding compact cross reads into the fixed E570 CPU evaluator."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
import head_panel
from model import Block


class HeadPanelTests(unittest.TestCase):
    @torch.inference_mode()
    def test_preserve_mask_bias_and_each_head(self):
        torch.manual_seed(605)
        block = Block(192).eval()
        small = deepcopy(block)
        small.query = nn.Linear(192, 128)
        small.kv = nn.Linear(192, 256)
        small.out = nn.Linear(128, 192)
        small.query.bias.uniform_(-2, 2)
        small.kv.bias.uniform_(-2, 2)
        small.out.bias.uniform_(-2, 2)
        latent = torch.randn(7, 8, 192)
        source = torch.randn(7, 50, 192)
        valid = torch.arange(50)[None] < torch.tensor([1, 7, 9, 11, 24, 37, 50])[:, None]
        source.masked_fill_(~valid[..., None], 500.)
        expected = small(latent, source, valid)
        head_panel.pad_read(small, block)
        torch.testing.assert_close(block(latent, source, valid), expected, rtol=1e-5, atol=3e-6)
        for matrix in (block.query.weight, block.query.bias, block.kv.weight, block.kv.bias):
            self.assertFalse(matrix.view(-1, 24, *matrix.shape[1:])[:, 16:].any())
        self.assertFalse(block.out.weight.view(192, 8, 24)[:, :, 16:].any())
        with self.assertRaises(ValueError):
            head_panel.pad_read(block, small)

    def test_challenger_must_match_authenticated_stage_and_parent(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(head_panel.query_panel, 'PARENTS', {
                'span-'+arm: dict(checkpoint=sha256(arm.encode()).hexdigest()) for arm in 'ab'}):
            root = Path(tmp)
            folder = root/'new'
            folder.mkdir()
            rows = {}
            for arm in 'ab':
                (root/(arm+'.pt')).write_bytes(arm.encode())
                blob = ('padded-'+arm).encode()
                (folder/(arm+'.pt')).write_bytes(blob)
                rows[arm] = dict(**head_panel.provenance(arm), checkpoint=sha256(blob).hexdigest())
            raw = json.dumps(rows).encode()
            (folder/'stage.json').write_bytes(raw)
            digest = sha256(raw).hexdigest()
            get = head_panel.candidates(folder, digest)
            self.assertEqual(get(root, 'a'), b'padded-a')
            (folder/'a.pt').write_bytes(b'padded-b')
            with self.assertRaises(ValueError):
                get(root, 'a')
            (root/'b.pt').write_bytes(b'a')
            with self.assertRaises(ValueError):
                get(root, 'b')
            (folder/'stage.json').write_bytes(raw+b' ')
            with self.assertRaises(ValueError):
                head_panel.candidates(folder, digest)


if __name__ == '__main__':
    unittest.main()
