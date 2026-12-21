"""Independent causal prefix oracle for the experimental turn memory.

From game/, run python -B bench/neural/test_turn_memory.py --archive for
the optional CPU check on Heads B/C round 1 control tapes. All recorded
prompts, including expanded passes, are inputs. The frozen full Scratch
encoder supplies query contexts. No game is played or history written.
"""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from recent import Recent
from turn_memory import TurnMemory


def sample():
    # Include mulligans, long runs, skipped turns and integers which would
    # collide if the turn number were first cast to BF16 or clipped at 255.
    turns = torch.tensor([[0, 0, 1, 1, 1, 2, 5, 6, 6, 6, 9] + [10] * 14,
                          [0, 1, 1, 3, 4, 7, 255, 256, 257, 258] + list(range(300, 315))])
    n = turns.numel()
    state = torch.randint(20, size=(n, 48), dtype=torch.int32)
    state[:, 0] = torch.arange(n) // turns.size(1)
    state[:, 2] = turns.flatten()
    state[:, 5] = torch.arange(n)
    legal = torch.arange(7) < torch.randint(1, 8, (n, 1))
    return torch.randn(n, 32), state, torch.randint(128, size=(n,)), legal


def oracle(state, chosen, legal, seats):
    """Materialize each prefix separately, without any rolling state."""
    words = torch.cat([state[:, [*range(25), 26, 27, 38, 39]].float(),
                       chosen[:, None].float(), legal.sum(1, keepdim=True).float(),
                       torch.ones(len(state), 1)], 1).reshape(seats, -1, 32)
    histories = []
    for seat in words:
        for t in range(len(seat) + 1):
            start = max(t - 4, 0)
            latest = {int(row[2]): row for row in seat[:start]}
            archive = list(latest.values())[-4:]
            recent = list(seat[start:t])
            selected = archive + recent
            histories.append(torch.stack([torch.zeros(32)] * (8 - len(selected)) + selected))
    return torch.stack(histories).view(seats, -1, 256)


def blocks(model, inputs, seats, size):
    view = [t.unflatten(0, (seats, -1)) for t in inputs]
    history = torch.zeros(seats, 256)
    out = []
    for start in range(0, view[0].size(1), size):
        part = [t[:, start:start+size].flatten(0, 1) for t in view]
        delta, history = model(*part, history)
        out.append(delta.unflatten(0, (seats, -1)))
    return torch.cat(out, 1).flatten(0, 1), history


class TurnMemoryTest(unittest.TestCase):
    def setUp(self):
        torch.manual_seed(37)

    def test_exact_selection_even_inside_a_long_turn(self):
        net = TurnMemory(32)
        inputs = sample()
        expected = oracle(*inputs[1:], 2)
        history = expected[:, 0].clone()
        for t in range(25):
            one = [x[t::25] for x in inputs]
            _, history = net(*one, history)
            self.assertTrue(torch.equal(history, expected[:, t+1]), t)
        # At most one per older turn, plus the four latest even if
        # all four have the same turn as the last archive record.
        self.assertEqual(history[0].view(8, 32)[:, 5].tolist(), [6, 9, 10, 20, 21, 22, 23, 24])

    def test_full_split_single_and_independent_oracle(self):
        inputs = sample()
        expected = oracle(*inputs[1:], 2)
        net = TurnMemory(32)
        torch.nn.init.eye_(net.out.weight)
        ordinary = Recent(32)
        ordinary.load_state_dict(net.state_dict(), strict=True)
        rng = torch.get_rng_state()
        for amp in (False, True):
            with torch.autocast('cpu', dtype=torch.bfloat16, enabled=amp):
                reference, _ = ordinary(*inputs, expected[:, :-1].flatten(0, 1))
                for size in (25, 16, 8, 7, 2, 1):
                    with self.subTest(amp=amp, steps=size):
                        output, tail = blocks(net, inputs, 2, size)
                        torch.testing.assert_close(output, reference)
                        self.assertTrue(torch.equal(tail, expected[:, -1]))
                        self.assertEqual(tail.dtype, torch.float32)
        self.assertTrue(torch.equal(torch.get_rng_state(), rng))

    def test_repeated_reads_accumulate_gradients_and_never_look_ahead(self):
        net = TurnMemory(32)
        torch.nn.init.eye_(net.out.weight)
        inputs = sample()
        context, state, chosen, legal = inputs
        state = state.float().requires_grad_()
        args = context, state, chosen, legal
        full, _ = blocks(net, args, 2, 25)
        # An individual read in seat 0 must give zero gradient to seat
        # 1, evicted rows, and this decision's own and all future data.
        grad, = torch.autograd.grad(full[23].sum(), state, retain_graph=True)
        self.assertEqual(grad.abs().sum(1).nonzero().flatten().tolist(),
                         [6, 9, 10, 18, 19, 20, 21, 22])
        changed = state.detach().clone()
        changed[23:] += 100
        altered, _ = blocks(net, (context, changed, chosen, legal), 2, 25)
        self.assertTrue(torch.equal(full[:24], altered[:24]))
        split, _ = blocks(net, args, 2, 1)
        params = [state, *net.parameters()]
        full_grad = torch.autograd.grad(full.square().mean(), params)
        split_grad = torch.autograd.grad(split.square().mean(), params)
        torch.testing.assert_close(full_grad, split_grad)

    def test_zero_init_and_empty_history(self):
        net = TurnMemory(32)
        self.assertEqual((net.extra, net.kind), (256, 'turn_memory'))
        self.assertNotEqual(net.kind, Recent.kind)
        inputs = sample()
        delta, _ = blocks(net, inputs, 2, 25)
        self.assertFalse(delta.any())
        delta.sum().backward()
        self.assertTrue(net.out.weight.grad.any())
        torch.nn.init.eye_(net.out.weight)
        net.zero_grad(set_to_none=True)
        empty = torch.zeros(2, 256)
        delta, _ = net(*(x[::25] for x in inputs), empty)
        self.assertFalse(delta.any())
        delta.sum().backward()
        for p in net.parameters():
            self.assertIsNotNone(p.grad)
            self.assertFalse(p.grad.any())
        self.assertFalse(empty.any())
        with self.assertRaises(ValueError):
            net(*inputs, empty.half())


@torch.no_grad()
def _contexts(net, rows):
    """Apply the trusted parent to one projected seat history at a time."""
    import model
    contexts = []
    hidden = torch.zeros(1, net.width)
    handle = net.context.register_forward_hook(lambda m, args, out: contexts.append(out.clone()))
    try:
        for start in range(0, len(rows), 24):
            batch = model.batch_rows(rows[start:start+24], 'cpu', net.spec)
            hidden = net(*batch, hidden, compute_belief=False)[3]
    finally:
        handle.remove()
    state = torch.tensor([r[4:52] for r in rows], dtype=torch.int32)
    prior = torch.tensor([sum(r[i+3] for i in range(52, 52 + 32*r[0], 32) if r[i+1] == 22)
                          for r in rows])
    legal = torch.arange(128) < torch.tensor([r[1] for r in rows])[:, None]
    if legal.sum() != sum(r[1] for r in rows):
        raise ValueError('Unexpected menu width')
    return torch.cat(contexts), state, prior, legal


def _archive():
    import gzip
    import json
    import model

    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    torch.manual_seed(367)
    torch.use_deterministic_algorithms(True)
    path = Path('.neural/long-f/scratch-245760.pt')
    spec = torch.load(path, map_location='cpu', weights_only=True)['schema']
    net, ck = model.load(path, spec, 'cpu')
    if not ck['metadata']['teacher_free'] or net.width != 192:
        raise ValueError('Expected the teacher-free Scratch parent')
    net.eval()
    ordinary, trial = Recent(192), TurnMemory(192)
    torch.nn.init.xavier_uniform_(ordinary.out.weight)  # exercise a nonzero read
    trial.load_state_dict(ordinary.state_dict())
    samples, peak, counts = [], {}, [0, 0]
    games = 0
    with torch.no_grad():
        for key in ('b', 'c'):
            path = Path(f'.neural/target-{key}001.jsonl')
            with (path.open('rb') if path.exists() else gzip.open(path.with_suffix('.jsonl.gz'), 'rb')) as f:
                for line in f:
                    event = json.loads(line)
                    if event['type'] == 'game':
                        seats = [[], []]
                        continue
                    if event['type'] == 'step':
                        row = event['tensor']
                        if (row[6] != event['view']['turn'] or row[4] != int(event['side'] == 'runner')
                                or len(row) != 52 + 33*row[0] + 36*row[1]):
                            raise ValueError('Unexpected seat, turn or tensor shape')
                        seats[row[4]].append(row)
                        continue
                    if event['type'] != 'end':
                        raise ValueError('Unexpected tape record')
                    for side, rows in enumerate(seats):
                        x = _contexts(net, rows)
                        counts[side] += len(rows)
                        if len(samples) < 16 and len(rows) >= 64:
                            samples.append(x)
                        for amp in (False, True):
                            with torch.autocast('cpu', dtype=torch.bfloat16, enabled=amp):
                                full, tail = blocks(trial, x, 1, len(rows))
                                for size in (1, 16):
                                    part, saved = blocks(trial, x, 1, size)
                                    torch.testing.assert_close(saved, tail, rtol=0, atol=0)
                                    torch.testing.assert_close(part, full)
                                    diff = (part.float() - full.float()).abs().max().item()
                                    peak[amp, size] = max(peak.get((amp, size), 0.), diff)
                                k = len(rows) // 2
                                changed = [t.clone() for t in x]
                                changed[1][k:] += 10
                                changed[2][k:] = 0
                                other, _ = blocks(trial, changed, 1, len(rows))
                                torch.testing.assert_close(full[:k+1], other[:k+1], rtol=0, atol=0)
                    games += 1
    if games != 24:
        raise ValueError('Expected 12+12 complete games')
    print('games', games, 'Corp/Runner prompts', counts, 'max error (BF16, steps)', peak, flush=True)
    _measure(ordinary, trial, samples)


def _measure(ordinary, trial, samples):
    """Isolated FP32 memory cost. Recycle real histories without mixing seats."""
    import statistics
    import time

    # Prepare four consecutive blocks per seat. Reuse the final block's
    # initial state and first observation 27 times to mimic 432 actor slots.
    data = [torch.stack([x[:64] for x in parts]) for parts in zip(*samples)]
    histories = []
    with torch.no_grad():
        for module in (ordinary, trial):
            states = []
            h = torch.zeros(16, 256)
            for t in range(0, 64, 16):
                states.append(h)
                _, h = module(*(x[:, t:t+16].flatten(0, 1) for x in data), h)
            histories.append(torch.stack(states, 1))

    for backward in (False, True):
        inputs = [x.flatten(0, 1) if backward else x[:, 48].repeat((27,) + (1,) * (x.ndim - 2))
                  for x in data]
        initial = [x.flatten(0, 1) if backward else x[:, 3].repeat(27, 1) for x in histories]
        inputs[0] = inputs[0].detach().requires_grad_(backward)
        weight = torch.randn_like(inputs[0])
        times = [[], []]
        for repeat in range(36):
            for i in ((0, 1) if repeat % 2 == 0 else (1, 0)):
                module = (ordinary, trial)[i]
                start = time.perf_counter()
                module.zero_grad(set_to_none=True)
                inputs[0].grad = None
                with torch.set_grad_enabled(backward):
                    out, _ = module(*inputs, initial[i])
                if backward:
                    out.backward(weight)
                if repeat >= 6:
                    times[i].append(1000 * (time.perf_counter() - start))
        print('PPO' if backward else 'actor', 'Recent / TurnMemory median ms',
              *map(statistics.median, times), flush=True)


if __name__ == '__main__':
    if sys.argv[1:] == ['--archive']:
        _archive()
    else:
        unittest.main()
