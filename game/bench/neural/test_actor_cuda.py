"""E442. Numerical rejections produce evidence, worker errors still propagate."""
from copy import deepcopy
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_cuda as trial


def result(mode):
    proof = dict(behavior='a'*64, answers='b'*64, dynamic=1, upload=1000)
    row = dict(mode=mode, wall_s=1., pack_s=.3, evidence=proof, graphs=3)
    if mode == 'links':
        row.update(ordered=383, ordinary=1, guard_s=.1)
    return row


class ActorCudaTest(unittest.TestCase):
    def test_reverse_order_and_check_every_pair_even_on_repeat(self):
        rows = []
        for i in range(trial.REPEATS+1):
            a, b = (trial.order(slot, i) for slot in (0, 1))
            self.assertEqual(a, b[::-1])
            self.assertEqual(a[0], ('stock', 'links')[i % 2])
            rows.extend(map(result, b))
        self.assertEqual(trial.parity(rows, 'b'*64), [])
        self.assertEqual(trial.parity(rows, 'c'*64), ['archived_answers'])
        rows[-2]['evidence']['behavior'] = 'd'*64
        self.assertEqual(trial.parity(rows, 'b'*64), ['behavior'])
        rows[0]['evidence']['answers'] = 'e'*64
        self.assertEqual(set(trial.parity(rows, 'b'*64)), {'answers', 'behavior'})

    def test_partial_or_inconsistent_evidence_is_a_failure(self):
        rows = [result('links'), result('stock')]
        for incomplete in ([], rows[:1], rows[:1]*2):
            with self.assertRaises(ValueError):
                trial.parity(incomplete, None)
        for invalid in (dict(upload=1234), dict(dynamic=2), dict(behavior='missing')):
            changed = deepcopy(rows)
            changed[1]['evidence'].update(invalid)
            with self.assertRaises(ValueError):
                trial.parity(changed, None)
        timed = dict(observations=384, dynamic=1, upload=1000, graphs=3)
        trial.check_trial(rows[0], timed, 383)
        for change in (dict(ordered=382, ordinary=2), dict(ordinary=0), dict(graphs=2),
                       dict(guard_s=0.), dict(guard_s=.4), dict(wall_s=float('nan'))):
            with self.assertRaises(ValueError):
                trial.check_trial(dict(rows[0], **change), timed, 383)

    def test_only_explicit_numerical_guard_mismatch_is_recoverable(self):
        mismatch = ('cuda torch.bfloat16 slots=11 fan=3 forward: '
                    '1 unequal, 0 sign differences, max error 0.001')
        fake = SimpleNamespace(prove=Mock(side_effect=AssertionError(mismatch)))
        with patch.dict(sys.modules, link_reduce=fake):
            self.assertEqual(trial.guard('cuda'), mismatch)
            for failure in (RuntimeError('launch'), AssertionError('wrong route'), MemoryError()):
                fake.prove.side_effect = failure
                with self.assertRaises(type(failure)):
                    trial.guard('cuda')
            fake.prove.side_effect = None
            fake.prove.return_value = dict(ordered=7, fallback=5)
            with self.assertRaises(ValueError):
                trial.guard('cuda')


if __name__ == '__main__':
    unittest.main()
