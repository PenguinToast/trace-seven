"""E1156. Require the archived pair order and weight the actual voluntary rows."""
from hashlib import sha256
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import matchup_forward as check


class Forward(unittest.TestCase):
    def test_nominal_game_balance_is_separate_from_choice_exposure(self):
        table = np.ones((40, 432), dtype='<f4')
        table[:, 0], table[:, 1] = 1.5, .5
        counts = np.ones((2, 40, 432), dtype=int)
        counts[:, :, 0] = 20
        losses = np.zeros((2, 40, 430))
        losses[:, :, 0] = 1
        result = check.summarize(table, losses, counts)
        self.assertAlmostEqual(result['loss_pp'], 50/430)
        self.assertAlmostEqual(result['mean_choice_weight'], 1+9.5/451)
        self.assertAlmostEqual(result['choice_efficiency'], 460.5**2/(451*475.25))
        self.assertFalse(result['passes'])

    def test_integrity_and_game_order(self):
        pairs = [[i, i+1] for i in range(432)]
        config = dict(mode='policy', pairs=pairs, games=432, seed='age-a-0/0/0')
        audit = dict(streamed=True, checked=[dict(deal=i, winner='corp' if i < 430 else 'runner')
                                            for i in range(432)])

        def read():
            values = {'.json': json.dumps(config).encode(), '.audit.json': json.dumps(audit).encode()}
            raw = json.dumps(dict(age={'counts': [5]*432}, log=[],
                                  files={s: sha256(v).hexdigest() for s, v in values.items()})).encode()
            files = {'lane0/0000'+s: v for s, v in {**values, '.ready.json': raw}.items()}
            window = dict(markers={'lane0/0000': sha256(raw).hexdigest()})
            with patch.object(check.age.age_gate, 'verify'):
                return check.row(files, window, 'age-a', 0, 0, 0, pairs)

        self.assertEqual(read(), ([True]*430, [5]*432))
        config['pairs'] = pairs[::-1]
        with self.assertRaisesRegex(ValueError, 'ordered'):
            read()
        config['pairs'] = pairs
        audit['checked'][430]['deal'] = 0
        with self.assertRaisesRegex(ValueError, 'ordered'):
            read()


if __name__ == '__main__':
    unittest.main()
