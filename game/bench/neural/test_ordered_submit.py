"""Check the ordered submission receipts without importing torch or reading models."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ordered_submit as submit


def marker(batches, groups):
    # One short block and one partial final minibatch in each pass.
    allocated = 1024*batches-16
    steps = allocated-6
    ordered = dict(observations=steps, maxima=[4, 3], peaks=[2, 1], fallback='none', passes=[])
    proof = dict(queued=groups is not None, passes=[])
    log = [dict(verified=432), dict(iteration=0, decisions=steps-1)]
    for _ in range(2):
        padding = {name: dict(live=width*steps, allocated=width*allocated)
                   for name, width in [('steps', 1), ('board', 4), ('actions', 3)]}
        ordered['passes'].append(dict(forward=batches, backward=batches, board=4*allocated, actions=3*allocated))
        if groups is not None:
            proof['passes'].append(dict(gathers=batches, norm_groups=groups.copy(),
                                        model_tensors=104, optimizer_tensors=300))
        log.append(dict(ppo=dict(steps=steps, choices=steps-1, padding=padding)))
    return log+[dict(total_s=10., ppo_no_prefill=True, ordered_ppo=ordered, ordered_submit=proof)]


class OrderedSubmission(unittest.TestCase):
    def test_exact_multiple_and_short_final_group(self):
        for batches, groups in ((1, [1]), (128, [128]), (129, [128, 1]), (256, [128, 128])):
            with self.subTest(batches=batches):
                log = marker(batches, groups)
                log.insert(1, dict(graphs=8))
                self.assertEqual(submit.verify(log, True), log[-1]['ordered_submit'])
                with self.assertRaises(ValueError):
                    submit.verify(log, False)

    def test_refuse_missing_or_mislabeled_checks(self):
        for change in (dict(gathers=128), dict(norm_groups=[129]), dict(norm_groups=[1, 128]),
                       dict(norm_groups=[128, True]), dict(model_tensors=103), dict(optimizer_tensors=297)):
            with self.subTest(change=change):
                log = marker(129, [128, 1])
                log[-1]['ordered_submit']['passes'][1].update(change)
                with self.assertRaises(ValueError):
                    submit.verify(log, True)
        log = marker(1, [1])
        log[-1]['ordered_ppo']['passes'][0]['backward'] = 2
        with self.assertRaises(ValueError):
            submit.verify(log, True)

    def test_control_requires_positive_record_of_ordinary_dispatch(self):
        log = marker(2, None)
        self.assertEqual(submit.verify(log, False), dict(queued=False, passes=[]))
        with self.assertRaises(ValueError):
            submit.verify(log, True)
        log[-1]['ordered_submit']['passes'].append({})
        with self.assertRaises(ValueError):
            submit.verify(log, False)
        del log[-1]['ordered_submit']
        with self.assertRaises(ValueError):
            submit.verify(log, False)

    def test_refuse_unknown_or_modified_package(self):
        for name in (*submit.ORIGINAL, 'resident.py'):
            with self.assertRaises(ValueError):
                submit.inject(name, b'not the frozen source')


if __name__ == '__main__':
    unittest.main()
