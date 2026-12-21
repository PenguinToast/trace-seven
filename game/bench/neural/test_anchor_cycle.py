"""E1006. Test the two-pass dependency and a torn publication with the CPU learner."""
from contextlib import nullcontext
from copy import deepcopy
from pathlib import Path
import os
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest

import torch

sys.path.append(str(Path(__file__).resolve().parent))
from anchor_cycle import Cycle, digest
from test_anchor_capture import prepare, rollout
from test_anchor_memory import learner
import learning
import model


class Plan:
    """Stand-in for the shared encoder. Performs the actual eager PPO backward."""
    def update(self, net, opt, blocks, *, resident):
        resident.next += 1
        return learning.update(net, opt, blocks, 16, True, False, .003, .2,
                               beliefs=False, backward_only=True)


class CycleTests(unittest.TestCase):
    def setUp(self):
        work = TemporaryDirectory()
        self.addCleanup(work.cleanup)
        base = Path(work.name)
        self.args = SimpleNamespace(seed=172, epochs=2, checkpoint=base/'parent.pt', output=base/'lane1')
        torch.manual_seed(1006)
        net = learner().eval()
        self.spec = net.spec
        opt = torch.optim.AdamW(net.parameters(), lr=3e-6)
        model.save(self.args.checkpoint, net, opt, 400, teacher_free=True)
        self.arms = {(172, 'lane1'): (digest(self.args.checkpoint), .03)}

    def load(self, path):
        net, state = model.load(path, self.spec, torch.device('cpu'))
        opt = torch.optim.AdamW(net.parameters(), lr=3e-6)
        opt.load_state_dict(state['optimizer'])
        cycle = Cycle.load(self.args, net, state, self.arms, games=3, keep=4)
        return net.eval(), opt, cycle

    def advance(self, triple, i, *, torn=False, ordinary=False):
        net, opt, cycle = triple
        seqs, tapes, sim, results, verdicts = prepare(*rollout(net))
        report = dict(streamed=True, disputed=[], replayed=[], checked=verdicts)
        cycle.admit(i, seqs, tapes, sim, results, report)
        for j in range(2):
            chunks = [[(s, 0) for s in seqs], [(s, 16) for s in seqs]]
            schedule = SimpleNamespace(next=0, chunks=chunks)
            with nullcontext() if ordinary else cycle.epoch(j, net, opt, plan=Plan):
                for chunk in chunks:
                    Plan().update(net, opt, chunk, resident=schedule)
                    torch.nn.utils.clip_grad_norm_(net.parameters(), 1., error_if_nonfinite=True)
                    opt.step()
            self.assertEqual(cycle.memory.cursor, i)
        if ordinary:
            return
        state = cycle.finish(i)
        path = self.args.output/f'{i:04d}.pt'
        def fail_before_rename(_):
            raise RuntimeError('simulated interruption')
        model.save(path, net, opt, 2*(i+1), teacher_free=True, source=str(self.args.checkpoint),
                   games=3*(i+1), history=state, before_publish=fail_before_rename if torn else None)
        return path

    def test_sparse_resume_matches_uninterrupted_after_partial_write(self):
        uninterrupted = self.load(self.args.checkpoint)
        zero = self.advance(uninterrupted, 0)
        self.assertEqual([p['blocks'] for p in uninterrupted[2].last['passes']], [0, 0])
        with self.assertRaisesRegex(RuntimeError, 'interruption'):
            self.advance(self.load(zero), 1, torn=True)
        self.assertFalse((self.args.output/'0001.pt').exists())
        self.assertTrue((self.args.output/'0001.partial').is_file())
        retry = self.load(zero)
        self.advance(uninterrupted, 1)
        committed = self.advance(retry, 1)
        reload = self.load(committed)
        self.assertEqual([p['blocks'] for p in retry[2].last['passes']], [4, 4])
        for candidate in (retry, reload):
            for p, q in zip(uninterrupted[0].parameters(), candidate[0].parameters(), strict=True):
                self.assertTrue(torch.equal(p, q))
            self.assertEqual(uninterrupted[2].memory.snapshot(), candidate[2].memory.snapshot())
            for a, b in zip(uninterrupted[1].state.values(), candidate[1].state.values(), strict=True):
                for key in ('exp_avg', 'exp_avg_sq', 'step'):
                    self.assertTrue(torch.equal(a[key], b[key]))

    def test_zero_coefficient_matches_ordinary_ppo(self):
        self.arms[172, 'lane1'] = digest(self.args.checkpoint), 0.
        zero = self.advance(self.load(self.args.checkpoint), 0)
        plain, study = self.load(zero), self.load(zero)
        self.advance(plain, 1, ordinary=True)
        self.advance(study, 1)
        for p, q in zip(plain[0].parameters(), study[0].parameters(), strict=True):
            self.assertTrue(torch.equal(p, q))

    @unittest.skipUnless(os.environ.get('TRACE7_ENCODER_LIBRARY'), 'Set the E627 CPU layout path')
    def test_shared_encoder_delivers_one_penalty_per_real_backward(self):
        from inspect import signature
        import numpy as np
        import shared_epoch
        from resident import Resident
        prev = torch.are_deterministic_algorithms_enabled()
        warn = torch.is_deterministic_algorithms_warn_only_enabled()
        self.addCleanup(torch.use_deterministic_algorithms, prev, warn_only=warn)
        torch.use_deterministic_algorithms(True)
        original = torch.utils.deterministic.fill_uninitialized_memory
        self.addCleanup(setattr, torch.utils.deterministic, 'fill_uninitialized_memory', original)
        torch.utils.deterministic.fill_uninitialized_memory = False
        # The native layout accepts only the current 192-wide, three-block policy.
        start = model.Policy(self.spec, width=192, depth=3, mechanics=True)
        opt = torch.optim.AdamW(start.parameters(), lr=3e-6)
        model.save(self.args.checkpoint, start, opt, 400, teacher_free=True)
        self.arms[172, 'lane1'] = digest(self.args.checkpoint), .03
        first = self.advance(self.load(self.args.checkpoint), 0)
        results = []
        for weight in (None, 0., .03):
            net, opt, cycle = self.load(first)
            cycle.coefficient = weight or 0.
            seqs, tapes, sim, games, final = prepare(*rollout(net, turns=48))
            cycle.admit(1, seqs, tapes, sim, games,
                        dict(streamed=True, checked=final, disputed=[], replayed=[]))
            args = SimpleNamespace(device='cpu', batch=1024, length=16, bf16=False, entropy=.003,
                                   kl_penalty=.2, queued_ppo=True, bucket=True, profile=True,
                                   audit_workers=1, lr=3e-6)
            net.configure_indexing('padding')
            host = Resident(seqs, net.spec, 16, 'cpu', beliefs=False)
            driver = shared_epoch._Shared(args, SimpleNamespace(resident=host, record={'passes': []}))
            rng = np.random.default_rng(1006)
            for j in range(2):
                with nullcontext() if weight is None else cycle.epoch(j, net, opt):
                    if 'encoder' in signature(learning.epoch).parameters:
                        # Checkout PPO accepts the plan directly. The archived
                        # queued learner instead routes through _Shared.run,
                        # which consumes its separate submission receipt.
                        learning.epoch(net, opt, seqs, args, rng, rl=True,
                                       resident=driver.plan.layout.cache, encoder=driver.plan)
                    else:
                        driver.run(learning.epoch, net, opt, seqs, args, rng, rl=True, resident=host)
            if weight is not None:
                self.assertEqual([p['steps'] for p in cycle.finish(1)['passes']], [1, 1])
            results.append(torch.cat([p.detach().flatten() for p in net.parameters()]))
        self.assertTrue(torch.equal(results[0], results[1]))
        self.assertFalse(torch.equal(results[0], results[2]))

    def test_incomplete_or_mismatched_recovery_rejected(self):
        first = self.load(self.args.checkpoint)
        with self.assertRaises(ValueError):
            first[2].finish(0)
        path = self.advance(first, 0)
        net, raw = model.load(path, self.spec, torch.device('cpu'))
        for key, value in [('sha256', 'a'*64), ('beta', .0), ('parent', '1'*64), ('cursor', 2)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                bad = deepcopy(raw)
                bad['metadata']['history'][key] = value
                Cycle.load(self.args, net, bad, self.arms, games=3, keep=4)


if __name__ == '__main__':
    unittest.main()
