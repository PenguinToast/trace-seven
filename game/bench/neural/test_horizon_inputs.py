"""E367 keeps the original compact weights separate from full evaluation copies."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import horizon_inputs as h
from model import CURRENT_PROFILE, STRUCTURED_PROFILE


class ReferenceTests(unittest.TestCase):
    def setUp(self):
        self.state = dict(model={'state.weight': torch.ones(2, 48),
                                 'option.weight': torch.ones(3, 24),
                                 'board.weight': torch.ones(3, 30)}, step=245760)
        self.base = dict(version=2)
        self.profile = CURRENT_PROFILE + '-pass'

    def test_evaluation_only_resets_changed_direct_features(self):
        for name in h.ORIGINS:
            data = h.evaluation(self.state, name, self.base)
            meta = data['metadata']
            self.assertTrue(meta['evaluation_only'])
            self.assertIs(meta['teacher_free'], name == h.SCRATCH)
            self.assertEqual(meta['transfer_from'], h.ORIGINS[name])
            for key, original in self.state['model'].items():
                self.assertTrue(torch.all(original == 1))
                expected = original.clone()
                if key == 'state.weight':
                    expected[:, 44:46] = 0
                if key == 'option.weight':
                    expected[:, [14, 18, 19]] = 0
                self.assertTrue(torch.equal(data['model'][key], expected))

    def test_only_original_scratch_reaches_training(self):
        src = Path(h.REFERENCES[h.SCRATCH])
        dst = Path('compact.pt')
        with (patch.object(h, 'origin', return_value=self.state) as origin,
              patch.object(h, 'verify') as verify, patch.object(h, 'write') as write):
            for name, profile, free in ((h.REFERENCES[h.PAST], self.profile, True),
                                        (h.SCRATCH, self.profile, True),
                                        (src, 'v6-pass', True), (src, self.profile, False)):
                with self.assertRaises(ValueError):
                    h.transfer(Path(name), dst, self.base, profile, free)
            origin.assert_not_called()
            write.assert_not_called()
            h.transfer(src, dst, self.base, self.profile, True)
            origin.assert_called_once_with(Path.cwd(), h.SCRATCH, self.base)
            self.assertTrue(verify.call_args.args[2]['metadata']['evaluation_only'])
            path, data = write.call_args.args
            self.assertEqual(path, dst)
            self.assertEqual(data['schema']['profile'], self.profile)
            self.assertNotIn('evaluation_only', data['metadata'])
            self.assertEqual(data['metadata']['transfer_from'], h.ORIGINS[h.SCRATCH])
            for key, original in self.state['model'].items():
                self.assertTrue(torch.equal(data['model'][key], original))
            write.reset_mock()
            verify.side_effect = ValueError('Changed reference')
            with self.assertRaisesRegex(ValueError, 'Changed reference'):
                h.transfer(src, dst, self.base, self.profile, True)
            write.assert_not_called()

    def test_run_forks_verify_both_references_and_take_only_original_scratch(self):
        src, rival = (Path(h.REFERENCES[k]) for k in (h.SCRATCH, h.PAST))
        past = dict(self.state, model={k: -v for k, v in self.state['model'].items()})
        with (patch.object(h, 'origin', side_effect=lambda _, k, __: past if k == h.PAST else self.state),
              patch.object(h, 'verify') as verify, patch.object(h, 'write') as write):
            for profile in (self.profile, STRUCTURED_PROFILE + '-pass'):
                h.transfer_runs(src, rival, Path('new.pt'), self.base, profile)
                data = write.call_args.args[1]
                self.assertIs(data['model'], self.state['model'])
                self.assertEqual(data['schema']['profile'], profile)
                self.assertEqual(data['metadata'], dict(teacher_free=True, profile=profile,
                                                        transfer_from=h.ORIGINS[h.SCRATCH]))
                self.assertEqual([c.args[0] for c in verify.call_args_list[-2:]], [src, rival])
            write.reset_mock()
            for source, other, profile in ((src, rival, STRUCTURED_PROFILE), (rival, src, self.profile)):
                with self.assertRaises(ValueError):
                    h.transfer_runs(source, other, Path('new.pt'), self.base, profile)
            verify.side_effect = [None, ValueError('Changed opponent')]
            with self.assertRaisesRegex(ValueError, 'Changed opponent'):
                h.transfer_runs(src, rival, Path('new.pt'), self.base, self.profile)
            write.assert_not_called()


if __name__ == '__main__':
    unittest.main()
