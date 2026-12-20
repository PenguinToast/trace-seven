"""Reply labels respect the acting seat's information boundary and complete games."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reply_forecast as probe


class ReplyForecast(unittest.TestCase):
    def test_soft_targets_sum_physical_choices_of_the_same_kind(self):
        kinds = np.array([[1, 1, 3], [2, 3, 0]])
        logits = np.array([[0., 0., np.log(2.)], [0., np.log(3.), -np.inf]])
        mass, p = probe.distribution(logits, kinds, width=4)
        np.testing.assert_allclose(p, [[.25, .25, .5], [.25, .75, 0.]])
        np.testing.assert_allclose(mass, [[0., .5, 0., .5], [0., 0., .25, .75]])
        logits[1, 2] = 0.
        with self.assertRaisesRegex(ValueError, 'padding'):
            probe.distribution(logits, kinds, width=4)

    def test_reply_requires_change_of_seat_without_skipping_voluntary_choices(self):
        # In game 2, two Corp choices precede the first Runner choice.
        # In game 9, the Runner gets two choices before the game ends.
        kinds = np.array([1, 2, 1, 3, 2, 3, 1])
        data = dict(game=np.array([2, 9, 2, 9, 2, 9, 2]),
                    seat=np.array([0, 0, 0, 1, 1, 1, 0]),
                    z=np.array([1, -1, 1, 1, -1, 1, 1]),
                    count=np.full(7, 2), mass=np.eye(4)[kinds])
        data['mass'][4] = [0., .4, .6, 0.]
        expect = np.eye(4)[[0, 3, 2, 0, 1, 0, 0]]
        expect[2] = [0., .4, .6, 0.]
        np.testing.assert_array_equal(probe.labels(data), expect)
        with self.assertRaisesRegex(ValueError, 'outcome'):
            probe.labels(dict(data, z=np.ones(7)))
        data['count'][3] = 1
        with self.assertRaisesRegex(ValueError, 'voluntary'):
            probe.labels(data)

    def test_held_out_reply_and_outcome_never_enter_value_predictions(self):
        import torch
        torch.set_num_threads(1)

        def sample(offset):
            signal = np.tile([-1., -1., 1., 1.], 50)
            null = np.tile([-1., 1.], 100)
            return dict(game=np.arange(200)+offset, context=np.zeros((200, 2)),
                        v=np.zeros(200), mean=np.zeros((200, 1)), chosen=signal[:, None],
                        draw=null[:, None], z=signal, live=np.ones(200, bool),
                        target=np.eye(4)[np.where(signal > 0, 2, 1)])

        train, test = sample(0), sample(200)
        with self.assertRaisesRegex(ValueError, 'Repeated'):
            probe.losses(train, train)
        losses = probe.losses(train, test)
        for control in ('menu', 'draw'):
            for name in ('kind', 'brier'):
                self.assertTrue(np.all(losses['chosen_minus_'+control+'_'+name] < 0.))
        np.testing.assert_array_equal(losses['menu_centered'], losses['current_brier'])
        np.testing.assert_allclose(losses['chosen_other_kind'], losses['chosen_kind'])
        # Map one class to Continue. Only one non-Continue class then
        # remains represented, with a little mass reserved for unseen kinds.
        def include_continue(rows):
            kind = np.where(rows['z'] > 0, probe.CONTINUE, 1)
            return dict(rows, target=np.eye(probe.CONTINUE+1)[kind])

        split = probe.losses(include_continue(train), include_continue(test))
        self.assertTrue((split['chosen_other_kind'][test['z'] > 0] == 0).all())
        self.assertTrue((split['chosen_kind'][test['z'] > 0] > 0).all())
        # Make all the test targets previously unseen. Only the test loss,
        # never the fitted terminal forecast, can depend on these labels.
        unseen = np.eye(4)[np.full(200, 3)]
        changed = probe.losses(train, dict(test, target=unseen))
        np.testing.assert_array_equal(changed['chosen_brier'], losses['chosen_brier'])
        self.assertGreater(changed['chosen_nll'].mean(), losses['chosen_nll'].mean())
        flipped = probe.losses(train, dict(test, z=-test['z']))
        np.testing.assert_array_equal(flipped['chosen_nll'], losses['chosen_nll'])
        np.testing.assert_allclose(np.sqrt(flipped['chosen_brier'])+np.sqrt(losses['chosen_brier']), 1.)


if __name__ == '__main__':
    unittest.main()
