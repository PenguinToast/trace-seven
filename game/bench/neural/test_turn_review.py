"""Full-position inference and separate authentication of an interrupted cohort."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_turn_exact import Actor, fork
from turn_aligned import Aligned
from turn_review import aligned, paired_restart
from turn_exact import game
import turn_aligned


class Review(unittest.TestCase):
    def test_maintain_positions_while_using_first_output_for_exact_matches(self):
        actor = Aligned(Actor())
        for j in range(4):
            z = [torch.zeros(4,2) for k in range(4)]
            z[j][2,0] = 7.
            logits, values, _, h = actor(*z[:3], hidden=z[3], compute_belief=False)
            self.assertEqual(values.tolist(), [0,0,2,0])
            self.assertTrue(torch.equal(values, logits[:,0]))
            h[0,0] = 12.
            self.assertEqual(h[3,0], 0.)
        self.assertEqual((actor.seen,actor.unique), (16,8))

    def test_reuse_the_first_complete_replay_only_when_verified(self):
        old = []
        for i, rival in [(141, 'medium'), (141, 'guarded'), (143, 'medium')]:
            r = dict(fork(), index=i, corp=rival)
            c = r['coin']['roots'][0]
            c['chosen'] = c['moves'][game.coin('turn-course-e1282-b', r, 0)]
            old.append(r)
        small, large = deepcopy(old), deepcopy(old)
        for r in old:
            r['coin']['roots'][0]['probability'][0] += 1e-8
        for rejected in [large[0], small[1], small[2]]:
            for arm in game.ARMS:
                rejected[arm]['roots'][0]['probability'][0] += .00001
        with patch('turn_review.read', return_value=dict(rows=small)):
            result = paired_restart(Path('.'), old, dict(rows=large))
            self.assertIs(result[0], small[0])
            self.assertIs(result[1], large[1])
            self.assertIs(result[2], large[2])
            with self.assertRaisesRegex(ValueError, 'No verified replay'):
                paired_restart(Path('.'), old, dict(rows=small))
            # A valid near-tie change in one arm still cannot change
            # the winner across these two independently recorded layouts.
            y = large[1]['two']
            x = y['roots'][0]
            x['paths'][1][1] += 1e-8
            x['chosen'], x['values'] = game.decision(x)
            y['winner'] = 'runner'
            with self.assertRaisesRegex(ValueError, 'Layout-dependent outcome'):
                paired_restart(Path('.'), old, dict(rows=large))

    def test_cross_check_entire_cohort_return_only_originally_flagged_groups(self):
        original = [fork() for i in range(game.BATCH*len(game.FIELD))]
        batch = dict(rows=deepcopy(original), seen=len(original)*6, unique=3, pin='source',
                     evidence=dict(worker='worker', aligned=turn_aligned.digest()), elapsed=7., offset=80)
        original[7]['turn']['roots'][0]['probability'][0] += 1e-8
        result = aligned(original, batch, 'source', 'worker', 80)
        self.assertEqual(result['rows'], [batch['rows'][7]])
        with self.assertRaisesRegex(ValueError, 'Wrong aligned replay'):
            aligned(original, batch, 'other', 'worker', 80)
        with self.assertRaisesRegex(ValueError, 'Partial cohort'):
            aligned(original[:-1], batch, 'source', 'worker', 80)
        with self.assertRaisesRegex(ValueError, 'row budget'):
            aligned(original, dict(batch,seen=1), 'source', 'worker', 80)
        # Every unaffected position control must still match the original.
        for arm in game.ARMS:
            batch['rows'][4][arm]['digest'] = 'b'*64
        with self.assertRaisesRegex(ValueError, 'Divergence'):
            aligned(original, batch, 'source', 'worker', 80)


if __name__ == '__main__':
    unittest.main()
