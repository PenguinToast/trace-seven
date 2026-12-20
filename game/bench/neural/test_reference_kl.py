"""E848. Fixed histories, rolling reference, live shuffled indices and PPO gradients."""
from contextlib import nullcontext
from copy import deepcopy
from hashlib import sha256
import os
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from anchor_learner import Anchor
import encoder_live
from learning import epoch
from native import native_optimizer
from reference_kl import Reference, divergence, fingerprint, gather, stage
import reference_trial as trial
from resident import Resident
from test_belief_loss import SPEC, seat
from test_encoder_live import recipe
from test_encoder_pack import fixture
from test_paired_actor import sample


def attach(seqs):
    for i, s in enumerate(seqs):
        s.reference_logp = np.concatenate([
            torch.arange(r[1], dtype=torch.float32).mul(1 if i else -1).log_softmax(0).numpy() for r in s.rows])


class DirectKL(unittest.TestCase):
    def test_restart_keeps_the_remaining_crossover_and_honors_checkpoint_hash(self):
        import scatter_crossover
        args = SimpleNamespace(reference_kl=True, resume=Path('b/0005.pt'), resume_sha256=trial.HASHES[1])
        with patch.object(trial, 'checkpoint', side_effect=lambda slot: Path('ab'[slot])/'0005.pt'):
            schedule = trial.crossover(args)
            self.assertEqual(schedule['start'], 6)
            self.assertEqual([scatter_crossover.enabled(i) for i in range(6, 24)],
                             [scatter_crossover.enabled(i, order=schedule['order'], block=schedule['block'])
                              for i in range(18)])
            args.resume_sha256 = trial.HASHES[0]
            with self.assertRaises(ValueError):
                trial.crossover(args)

    def test_gradient_matches_dense_menus_without_padding_or_forced_rows(self):
        logits = torch.tensor([[1., 2., -torch.inf], [-2., 2., 1.], [1., -torch.inf, -torch.inf],
                               [1., 5., -torch.inf]], requires_grad=True)
        fixed = torch.tensor([[.1, .9, 1.], [.1, .4, .5], [1., 1., 1.], [1., 1., 1.]]).log()
        active = torch.tensor([1., 1., 0., 0.])
        total = divergence(logits.log_softmax(1), fixed, active)
        expected = torch.zeros_like(logits)
        value = 0.
        for i, n in enumerate((2, 3)):
            p = logits[i, :n].detach().softmax(0)
            d = p.log()-fixed[i, :n]
            value += p @ d
            expected[i, :n] = p * (d - p @ d)
        total.backward()
        torch.testing.assert_close(total, value)
        torch.testing.assert_close(logits.grad, expected)
        with self.assertRaises(ValueError):
            divergence(logits.log_softmax(1), fixed.requires_grad_(), active)

    def test_padding_and_reused_graph_ids_follow_current_minibatch(self):
        seqs = [seat(0), seat(1)]
        attach(seqs)
        cache = Resident(seqs, SPEC, 3, 'cpu', beliefs=False)
        with self.assertRaises(ValueError):
            stage(cache, seqs[::-1])
        stage(cache, seqs)
        batch = SimpleNamespace(cache=cache, ids=torch.tensor([0, 3]))
        first = gather(batch, 3)
        torch.testing.assert_close(first[0, :2], torch.from_numpy(seqs[0].reference_logp[:2]))
        torch.testing.assert_close(first[4], torch.from_numpy(seqs[1].reference_logp[-3:]))
        self.assertTrue((first[5] == 0).all() and first[0, 2] == 0)
        batch.ids.copy_(torch.tensor([3, 0]))
        torch.testing.assert_close(gather(batch, 3), first.roll(3, 0))

    def test_resume_inside_block_and_refresh_once_after_eight_updates(self):
        model = torch.nn.Linear(2, 2)
        ref = Reference(model, 'initial')
        initial = fingerprint(model.state_dict())
        with patch.object(Anchor, 'apply', return_value={}):
            for i in range(8):
                ref.apply(None, None, None, i, None, None)
                self.assertEqual(ref.sha, initial)
                with torch.no_grad():
                    model.bias.add_(.1)
                if i == 3:
                    saved = deepcopy(ref.snapshot())
                    ref = Reference(model, 'initial', 4, saved)
                    self.assertEqual(ref.sha, initial)
                    saved['weights']['bias'][0].add_(1.)
                    with self.assertRaises(ValueError):
                        Reference(model, 'initial', 4, saved)
            self.assertIsNone(ref.snapshot())
            with self.assertRaises(ValueError):
                ref.apply(None, None, None, 7, None, None)
            ref.apply(None, None, None, 8, None, None)
            self.assertEqual(ref.sha, fingerprint(model.state_dict()))
            self.assertNotEqual(ref.sha, initial)

    def test_reset_requires_exact_menu_even_if_picked_action_agrees(self):
        logits = torch.tensor([[0., 2., -1.]])
        ref = Reference(torch.nn.Linear(2, 2), 'initial')
        ref.actor = SimpleNamespace(_history=torch.ones(1), step=lambda *a, **k: (logits,))
        row = np.array([1, 3, 0, 1, 0], np.int16)
        menu = logits.log_softmax(1)[0].numpy()
        with patch('local_delivery.ordered', nullcontext):
            list(ref.comparisons([[(row, menu)]], sha256(), True))
            with self.assertRaisesRegex(ValueError, 'reference replay'):
                list(ref.comparisons([[(row, menu[[0, 2, 1]])]], sha256(), True))

    def test_accepted_interleaving_populates_each_seat_including_forced_rows(self):
        class Tape(list):
            pass

        pair, order, trace, hashes = sample()
        tapes = []
        for seq, counts in zip(pair, order):
            tape = Tape()
            tape.prior_counts = counts.prior_counts
            for row in seq.rows:
                p = torch.arange(row[1], dtype=torch.float32).log_softmax(0).numpy()
                tape.append((row, p[0], None, None, p))
            tapes.append(tape)
        sim = SimpleNamespace(trace=trace*432, digests=hashes*432)
        ref = Reference(torch.nn.Linear(2, 2), 'initial')

        def step(batch, *, bf16):
            count = int(np.frombuffer(batch[0]['row'], '<i2')[1])
            return (torch.arange(count, dtype=torch.float32).expand(len(batch), -1),)

        ref.actor = SimpleNamespace(_history=torch.ones(1), step=step)
        before = deepcopy(pair)
        with patch('local_delivery.ordered', nullcontext):
            proof = ref._apply(pair*432, tapes*432, sim, 8, 5*432)
        self.assertTrue(proof['reset'])
        self.assertEqual(proof['runner']['choices'], 432)
        for seq, old, tape in zip(pair, before, tapes):
            np.testing.assert_array_equal(seq.reference_logp, np.concatenate([x[-1] for x in tape]))
            np.testing.assert_array_equal(seq.advantages, old.advantages)
            np.testing.assert_array_equal(seq.returns, old.returns)

    def test_reject_other_credit_or_dispatch_settings(self):
        self.assertEqual(trial.training.schedule(trial.CONFIG), trial.controls.plan())
        for change in (dict(reference_kl=1), dict(dispatch=True), dict(anchor_credit=True), dict(two_step=True)):
            with self.assertRaises(ValueError):
                trial.training.schedule(dict(trial.CONFIG, **change))

    @unittest.skipUnless(os.getenv('TRACE7_ENCODER_LIBRARY'), 'Set TRACE7_ENCODER_LIBRARY for resident PPO')
    def test_regularizer_changes_both_actor_heads_and_neither_value_gradient_nor_targets(self):
        net, seqs, _ = fixture()
        net.configure_indexing('padding')
        attach(seqs)
        host = Resident(seqs, net.spec, 16, 'cpu', beliefs=False)
        targets = host.targets.clone()
        gradients = []
        for enabled in (False, True):
            args = recipe('--reference-kl') if enabled else recipe()
            if enabled:
                stage(host, seqs)
            cache, plan = encoder_live.stage(host, 'cpu', args, encoder_live.check(args, net, True))
            opt = native_optimizer(net, args.lr)
            actor, critic = [], []
            with (patch.object(opt, 'step'),
                  net.policy[-1].weight.register_hook(lambda g: actor.append(g.clone())),
                  net.value[-2].weight.register_hook(lambda g: critic.append(g.clone()))):
                p = epoch(net, opt, seqs, args, np.random.default_rng(848), rl=True, resident=cache, encoder=plan)
            self.assertEqual(p.get('reference_kl', 0.) > 0, enabled)
            self.assertTrue(torch.equal(targets, cache.targets))
            gradients.append((actor[0], critic[0]))
        (old, before), (new, after) = gradients
        self.assertTrue(torch.equal(before, after))
        for i in (0, 1):
            self.assertFalse(torch.allclose(old[i], new[i]))


if __name__ == '__main__':
    unittest.main()
