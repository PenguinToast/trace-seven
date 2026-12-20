"""CPU checks of the provisional / accepted boundary for E695."""
from copy import deepcopy
import os
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import audit_staging
import encoder_live
import resident
from encoder_overlap import same
from learning import epoch
from native import arguments, native_optimizer
from test_encoder_pack import fixture


class AuditStagingTest(unittest.TestCase):
    def setUp(self):
        self.net, self.seqs, self.blocks = fixture()
        self.spec = self.net.spec
        self.stager = audit_staging.Stager(resident.Resident)
        self.args = arguments(['games', 'target', '--current-links', '--forced-passes',
                               '--audit-workers', '1', '--epochs', '2', '--resident',
                               '--catalogue-padding', '--queued-ppo', '--length', '16',
                               '--batch', '1024', '--lr', '3e-6', '--shared-encoder'])

    def test_invalid_early_credit_or_layout_leaves_ordinary_repair_path(self):
        with patch.object(resident, 'Resident', wraps=self.stager) as gate:
            with patch.object(self.seqs[0], 'returns', None):
                self.assertIsNone(self.stager.prepare(self.seqs, self.spec, 'planner'))
            with patch.object(audit_staging, 'Layout', side_effect=ValueError('illegal link')):
                self.assertIsNone(self.stager.prepare(self.seqs, self.spec, 'planner'))
            gate.assert_not_called()
            # Independent replay repaired a whole seat. No stale host or
            # partial layout may be reused for the new PPO return targets.
            repaired = deepcopy(self.seqs)
            repaired[0].returns[0] = -3.
            host = resident.Resident(repaired, self.spec, 16, 'cpu', beliefs=False)
            gate.assert_called_once()
            self.assertEqual(host.targets[0, 0], -3.)

    def test_replaced_or_reordered_seats_and_refused_gate_never_upload(self):
        def layout(host, cache, library):
            return SimpleNamespace(cache=cache)
        with (patch.object(audit_staging, 'Layout', layout), patch.object(audit_staging, 'upload') as upload,
              patch.object(resident, 'Resident', side_effect=TimeoutError) as gate):
            for change in ('replace', 'reorder', 'unchanged'):
                seats = self.seqs.copy()
                draft = self.stager.prepare(seats, self.spec, 'planner')
                if change == 'replace':
                    seats[0] = deepcopy(seats[0])
                elif change == 'reorder':
                    seats.reverse()
                with self.assertRaises(TimeoutError if change == 'unchanged' else ValueError):
                    draft.stage(seats, self.spec, 'cpu', self.args, 'planner')
                self.assertIsNone(draft.layout)
            gate.assert_called_once()
            upload.assert_not_called()

    @unittest.skipUnless(os.getenv('TRACE7_ENCODER_LIBRARY'), 'Requires the pinned E627 CPU planner')
    def test_no_rebuild_and_identical_tables_two_pass_adam_and_rng(self):
        args, net, seqs = self.args, self.net, self.seqs
        library = encoder_live.check(args, net, True)
        host = resident.Resident(seqs, self.spec, 16, 'cpu', beliefs=False)
        baseline, ordinary = encoder_live.stage(host, 'cpu', args, library)
        before = torch.get_rng_state()
        with (patch.object(resident, 'Resident', wraps=self.stager) as gate,
              patch.object(audit_staging, 'upload', wraps=encoder_live.upload) as upload):
            draft = self.stager.prepare(seqs, self.spec, library)
            gate.assert_not_called()
            upload.assert_not_called()
            with (patch.object(self.stager, 'factory', side_effect=AssertionError('rebuilt resident')),
                  patch.object(audit_staging, 'Layout', side_effect=AssertionError('rebuilt layout'))):
                cache, plan = draft.stage(seqs, self.spec, 'cpu', args, library)
            with self.assertRaisesRegex(ValueError, 'consumed'):
                draft.stage(seqs, self.spec, 'cpu', args, library)
            gate.assert_called_once()
            upload.assert_called_once()
        same(before, torch.get_rng_state())
        self.assertIs(cache, plan.layout.cache)
        self.assertIs(cache.sequences, seqs)
        for left, right in ((baseline, cache), (ordinary.layout, plan.layout)):
            self.assertEqual(vars(left).keys(), vars(right).keys())
            for key, value in vars(left).items():
                if torch.is_tensor(value) or key == 'tables':
                    torch.testing.assert_close(value, getattr(right, key), rtol=0, atol=0, check_stride=True)
        layout = ordinary.layout
        np.testing.assert_array_equal(layout.widths, plan.layout.widths)
        self.assertEqual(layout.counts, plan.layout.counts)
        torch.testing.assert_close(layout.gather(self.blocks, len(host.apos)),
                                   plan.layout.gather(self.blocks, len(host.apos)), rtol=0, atol=0)

        results = []
        for model, data, encoder in ((deepcopy(net), baseline, ordinary), (net, cache, plan)):
            rng = np.random.default_rng(695)
            model.configure_indexing('padding')
            opt = native_optimizer(model, args.lr)
            passes = [epoch(model, opt, seqs, args, rng, rl=True, resident=data, encoder=encoder)
                      for _ in range(2)]
            encoder_live.finish(encoder, opt, sum(len(s.rows) for s in seqs),
                                sum(r[1] > 1 for s in seqs for r in s.rows), passes)
            results.append((model.state_dict(), opt.state_dict(), rng.bit_generator.state, torch.get_rng_state()))
        same(*results)


if __name__ == '__main__':
    unittest.main()
