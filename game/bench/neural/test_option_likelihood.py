"""E1313. Ground truth by summing over all independent code paths."""
from copy import deepcopy
from itertools import product
from math import log
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from option_execution import Execution, RESET
from option_field import Redraw
from option_likelihood import likelihoods
from option_play import Seats
from option_policy import Options


PRIOR = [.1, .2, .3, .4]
FIXED = [.4, .3, .2, .1]
A = [[.2, .5, .3], [.8, .1, .1], [.4, .4, .2], [.1, .2, .7]]
B = [[.75, .25], [.3, .7], [.1, .9], [.6, .4]]


@torch.no_grad()
def history(arm):
    head = Options(4)
    head.action[1:].copy_(torch.eye(4))
    head.preference[:, 0] = torch.tensor(PRIOR).log()
    fixed = deepcopy(head)
    fixed.preference.zero_()
    fixed.bias.copy_(torch.tensor(FIXED).log())
    models = dict(hold=head, redraw=head, fixed=fixed)
    actor = Seats(RESET if arm == 'redraw' else 2, models[arm], 'paired', 3)
    if arm == 'redraw':
        actor.clocks = [Redraw(f'paired/plan/{i}') for i in range(3)]
    # Game 0 spans a second turn, then skips to a short window. Game 1
    # has no Runner main. A later manager reevaluation would reverse
    # the preferences even though the redraw still uses the opener.
    for i, t, first, law, a in [(0, 1, True, A, 0), (2, 4, True, B, 1), (0, 1, False, B, 1),
                                (0, 2, False, A, 2), (0, 2, False, B, 0), (0, 5, True, A, 1)]:
        n = len(law[0])
        features = dict(context=torch.tensor([[1. if first else -1., 0., 0., 0.]]),
                        moves=torch.tensor(law).log().T[None], logits=torch.zeros(1, n),
                        base_value=torch.zeros(1))
        z, data = actor.decide([i], [t], features)
        actor.append([i], [a], [n], data, z.log_softmax(1))
    actor.credited([dict(winner='runner')]*3)
    return actor, models


def enumerate_paths(policy):
    prior = FIXED if policy == 'fixed' else PRIOR
    total = 0.
    for i, j, k in product(range(4), repeat=3):
        weight = prior[i]*prior[k]*(prior[j] if policy == 'redraw' else int(i == j))
        total += weight*A[i][0]*B[i][1]*A[j][2]*B[j][0]*A[k][1]
    return [log(total), 0., log(sum(prior[i]*B[i][1] for i in range(4)))]


class LikelihoodTest(unittest.TestCase):
    def test_observable_paths_ignore_the_source_and_the_drawn_codes(self):
        for arm in ('hold', 'redraw', 'fixed'):
            actor, models = history(arm)
            before = deepcopy(actor.records)
            state = [clock.clock.rng.getstate() for clock in actor.clocks]
            result = likelihoods(actor, models)
            self.assertEqual(len(result), 3)
            for policy in models:
                for row, expected in zip(result, enumerate_paths(policy), strict=True):
                    self.assertAlmostEqual(row[policy], expected, delta=3e-7)
            self.assertEqual(result[1], dict(hold=0., redraw=0., fixed=0.))
            self.assertEqual(state, [clock.clock.rng.getstate() for clock in actor.clocks])
            torch.testing.assert_close(before, actor.records, rtol=0, atol=0)

    def test_invalid_continuations_and_stale_scores(self):
        for arm in ('hold', 'redraw', 'fixed'):
            for row, key, reason in [(0, 'old_manager_logp', 'probability'), (2, 'old_logp', 'probability'),
                                     (2, 'boundary', 'window'), (3, 'option', 'continuation'),
                                     (2, 'plan', 'continuation')]:
                actor, models = history(arm)
                record = actor.records[0][row]
                record[key] = ~record[key] if key == 'boundary' else (record[key]+1)%4
                with self.assertRaisesRegex(ValueError, reason):
                    likelihoods(actor, models)

    def test_reject_uniform_reset_or_unrelated_fixed_executor(self):
        actor, models = history('redraw')
        actor.clocks[0] = Execution(RESET, 'wrong')
        with self.assertRaisesRegex(ValueError, 'source'):
            likelihoods(actor, models)
        actor, models = history('hold')
        with torch.no_grad():
            models['fixed'].action[1].zero_()
        with self.assertRaisesRegex(ValueError, 'heads'):
            likelihoods(actor, models)


if __name__ == '__main__':
    unittest.main()
