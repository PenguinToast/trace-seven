"""Assignment, pairing and integrity checks for the two fits crossed by two grids."""
import sys
from pathlib import Path
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import option_repeat as r


class Repeat(unittest.TestCase):
    def test_separate_training_identity_and_deal_pairing(self):
        pins = dict(hold='1'*64, plain='2'*64, grouped='3'*64)
        paths = set()
        with patch.object(r.study, 'manifest', return_value={'code':{},'seed': r.study.SEED}):
            for grid in r.SEEDS:
                for fit in ('repeat','original'):
                    training = pins if fit == 'repeat' else None
                    manifest, frozen, where = r.assignment(fit, grid, training)
                    self.assertEqual(manifest()['seed'], r.SEEDS[grid])
                    self.assertEqual(frozen is r.study.frozen, fit == 'original')
                    if training:
                        self.assertEqual(manifest()['heads'], pins)
                    paths.add(where(Path('root'), 0))
        self.assertEqual(len(paths),4)
        self.assertNotEqual(*r.SEEDS.values())
        with self.assertRaisesRegex(ValueError, 'existing'):
            r.run('original','a',0)
        for args in [('original','b',pins), ('repeat','a',None)]:
            with self.assertRaisesRegex(ValueError,'training'):
                r.assignment(*args)

    def test_count_replayed_parents_once_and_check_terminal(self):
        rows = [dict(index=i, corp=c, arm='parent', trace='a', winner='corp', steps=532)
                for i in range(144) for c in r.study.FIELD]
        compare = r.results.parent_replays
        self.assertFalse(any(compare(rows, rows[::-1]).values()))
        other = [dict(rows[0], trace='b'), *rows[1:]]
        self.assertEqual(compare(rows, other), dict(trace=[[0, 'medium']], steps=[], winner=[]))
        with self.assertRaisesRegex(ValueError, 'outcome'):
            compare(rows, [dict(rows[0], winner='runner'), *rows[1:]])
        with self.assertRaisesRegex(ValueError, 'parent'):
            compare(rows, [rows[-1], *rows[1:]])

    def test_old_learning_receipt_rejected(self):
        for pin in [r.study.GROUPED,'1'*64, 'wrong']:
            with self.assertRaisesRegex(ValueError,'independent training'):
                r.models(Path('root'),dict(hold='1'*64, plain='2'*64, grouped=pin))


if __name__ == '__main__':
    unittest.main()
