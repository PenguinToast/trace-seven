"""E901. Check assignment and persistent replay using four archived relay updates."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stride_referee as trial


class Assignment(unittest.TestCase):
    def test_paired_assignment_is_independent_of_lane_and_restart(self):
        for course in ('relay', 'stride'):
            for device in ('a', 'b'):
                modes = [trial.projection(f'{course}-{device}-0/{i}/0') for i in range(240)]
                self.assertEqual(modes, [trial.projection(f'{course}-{device}-1/{i}/0') for i in range(240)])
                self.assertEqual(sum(modes[:16]), 8)
                for i in range(16, 240, 32):
                    forward = device == 'a'
                    self.assertEqual(modes[i:i+32],
                                     [not forward]*8 + [forward]*16 + [not forward]*8)

    def test_reject_ambiguous_seeds_and_incomplete_packages(self):
        for seed in ('other-a-0/0/0', 'stride-b-1/240/0', 'relay-c-0/0/0', 'relay-a-0/01/0',
                     'stride-a-0/0/0\n', 'stride-a-0/1/1', 'stride-a-2/0/0'):
            with self.assertRaises(ValueError):
                trial.projection(seed)
        with self.assertRaises(ValueError):
            trial.verify({})


def compare(attempt, index):
    # Retain the same E893 receipt protocol with the new client and tree
    # identities. This stays outside both the staging and the rollout path.
    import relay_referee as check
    root = trial.base.GAME/'.neural/qualification-e901'
    run = check.verify_batch

    def wrapped(module, *args):
        # The deployed dispatcher replaces the global class name with
        # a factory before native.py runs. Exercise that binding here.
        audit = module.StreamAudit

        def begin(*pos, **kw):
            return audit(*pos, **kw)

        with patch.object(module, 'StreamAudit', begin):
            return run(module, *args)

    with patch.multiple(check, ref=trial, ROOT=root, verify_batch=wrapped):
        check.run(attempt, index, 6)


if __name__ == '__main__':
    if len(sys.argv) == 3:
        compare(Path(sys.argv[1]).absolute(), int(sys.argv[2]))
    else:
        unittest.main()
