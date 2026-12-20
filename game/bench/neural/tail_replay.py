"""E778. Time one extra forced successor per game on fixed E769 rollout tails.

No actor or training changes. From game/ use frame_scatter's environment and
python -B bench/neural/tail_replay.py. The ordinary prefix runs once. All
variants start from identical pre-tail memory, actions and seat RNG streams.
"""
import json
from pathlib import Path
import random
from statistics import fmean
import sys
from time import perf_counter
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import frame_scatter as frames
import tail_pairs as tapes
from dual_report import require

GAMES = 432
SLOTS = GAMES*2


def chained(gru, sequence, hidden, index):
    """An upper-bank address denotes the previous row's same-seat successor.

    Recompute the cheap recurrent layer. The first pass runs from the gathered
    histories. Only the second pass has the corrected successor inputs. The
    first row's final write is diverted to scratch, never to the live bank.
    """
    successor = index >= SLOTS
    _, first = gru(sequence, hidden)
    hidden.copy_(torch.where(successor[None, :, None], first.roll(1, 1), hidden))
    index.copy_(index.remainder(SLOTS) + successor.roll(-1).long()*SLOTS)
    return gru(sequence, hidden)


class TwoStep(frames.Captured):
    def _forward(self, inputs, *, capture=False):
        gru = self.net.history
        forward = gru.forward

        def both(sequence, hidden):
            return chained(forward, sequence, hidden, self.layout.index)

        with patch.object(gru, 'forward', both):
            return super()._forward(inputs, capture=capture)


class Replay(frames.ScatterActor):
    def __init__(self, net):
        super().__init__(net, 2*GAMES, 384)
        self.pairs = {}

    def step_pair(self, batch, pred):
        # Validation and pair detection happen in the offline scheduler.
        if max(pred) < 0:
            return self.step(batch, bf16=True)
        slots = [2*r['i'] + frames._SEAT[r['side']] + (SLOTS if k >= 0 else 0)
                 for r, k in zip(batch, pred, strict=True)]
        n = len(slots)
        host, b, a = self._pack(batch, slots)
        key = frames.bucket(n, b, a, compact=True)
        peak, _ = frames.speed.inspect(host, n, b, a)
        require(key and peak < frames.speed.links.WIDE, 'Unsupported paired frame')
        if key not in self.pairs:
            self.pairs[key] = TwoStep(self.model, frames.Layout(key, self._history))
        entry = self.pairs[key]
        entry.layout.upload(host, n, b, a)
        return (*entry.launch(self, n, a), None)


def run(actor, batches, incoming):
    actor._history.copy_(incoming)
    torch.cuda.synchronize()
    outputs = []
    start = perf_counter()
    for batch, pred in batches:
        logits, value, history, _ = actor.step_pair(batch, pred)
        outputs.append(torch.cat((logits.float().log_softmax(-1), value[:, None], history), 1).cpu().numpy())
    elapsed = perf_counter()-start
    require(not actor.stock.fallback and not actor.fast.fallback and not actor.stats['ordinary'],
            'Unexpected uncaptured replay')
    return elapsed, outputs, actor._history.clone()


def check_same_shape(actor, batches, incoming, expected, final):
    """Independent sequential oracle using each paired row's exact graph shape.

    Evaluate ordinary single-step inference twice. Pass one commits all initial
    seats. Pass two commits only successors. Route discarded outputs to spare
    addresses without changing a single board or menu, including padding.
    """
    actor._history.copy_(incoming)
    count = 0
    for (batch, pred), answer in zip(batches, expected, strict=True):
        second = np.asarray(pred) >= 0
        for later in range(1+int(second.any())):
            keep = second == later
            routed = [item if live else dict(item, i=item['i']+GAMES)
                      for item, live in zip(batch, keep, strict=True)]
            logits, value, history, _ = actor.step(routed, bf16=True)
            actual = torch.cat((logits.float().log_softmax(-1), value[:, None], history), 1).cpu().numpy()
            require(np.array_equal(actual[keep], answer[keep]), 'Different recurrent output at same shape')
            count += int(keep.sum())
    require(torch.equal(actor._history[:SLOTS], final[:SLOTS]), 'Different final history at same shape')
    return count


def sample(batches, outputs, rng, reference=None):
    rows = {}
    changed = wrong = 0
    peak = np.zeros(3)
    for (batch, _), out in zip(batches, outputs, strict=True):
        seats = [(x['i'], x['side']) for x in batch]
        moves = frames.speed._sample(out[:, :-193], seats, rng)
        for item, vec, move in zip(batch, out, moves, strict=True):
            key = item['i'], item['turn']
            legal = frames.speed.HEADER.unpack_from(item['row'])[1]
            parts = (vec[:legal], vec[-193:-192], vec[-192:])
            require(move < legal and np.isfinite(vec[:legal]).all() and np.isfinite(vec[-193:]).all()
                    and np.isneginf(vec[legal:-193]).all(), 'Invalid actor output')
            wrong += move != item['move']
            if reference is not None:
                old = reference[key]
                changed += move != old[0]
                peak = np.maximum(peak, [np.max(np.abs(x-y)) for x, y in zip(parts, old[1], strict=True)])
            rows[key] = move, parts
    return rows, dict(rows=len(rows), archived_mismatches=wrong, sample_changes=changed,
                      max_logp_value_memory=peak.tolist())


def benchmark(arm, update=20):
    _, weights, seed, schedule = tapes.inputs(arm, update)
    data = tapes.extract(arm, update)
    paired = tapes.schedule(data)
    tapes.check(data, paired)
    cut = next(i for i, batch in enumerate(data) if len(batch) <= 32)
    spec = torch.load(weights, map_location='cpu', weights_only=True)['schema']
    net, state = frames.speed.load(weights, spec, 'cuda')
    net.eval()
    require(spec['profile'] == 'manual-compact-9-pass' and state['metadata']['teacher_free'] is True
            and net.width == 192 and net.relation is None, 'Wrong benchmark model')
    rng = {(i, s): random.Random(json.dumps([seed, schedule, i, s]))
           for i in range(GAMES) for s in ('corp', 'runner')}

    def prepare(raw):
        return [(b, tapes.predecessors(b)) for b in raw]

    work = dict(ordinary=prepare(data[cut:]), paired=prepare(paired[cut:]))
    require(all(max(p) < 0 for _, p in work['ordinary']), 'Unexpected repeated seat')
    with torch.inference_mode(), frames.speed.prefill(None):
        actor = Replay(net)
        prefix = prepare(data[:cut])
        seconds, out, incoming = run(actor, prefix, actor._history.clone())
        _, stats = sample(prefix, out, rng)
        require(not stats['archived_mismatches'], f'Original prefix failed {stats}')
        del _, out, prefix, paired, data
        draws = {k: g.getstate() for k, g in rng.items()}
        ref = final = None
        results = []
        for rep in range(3):
            for name in (work if (rep % 2 == 0) == (arm == 'a') else reversed(work)):
                elapsed, out, last = run(actor, work[name], incoming)
                results.append(dict(method=name, rep=rep, seconds=elapsed))
                if rep == 0:
                    results[-1]['cold'] = True
                    results[-1]['output'] = out
                    results[-1]['last'] = last
                else:
                    base = next(r for r in results if r['method'] == name)
                    require(torch.equal(base['last'], last) and all(np.array_equal(x, y) for x, y in
                            zip(out, base['output'], strict=True)), 'Nonrepeatable warm replay')
        checks = {}
        for name, batches in work.items():
            record = next(r for r in results if r['method'] == name)
            for k, g in rng.items():
                g.setstate(draws[k])
            if name == 'paired':
                matched = check_same_shape(actor, batches, incoming, record['output'], record['last'])
            rows, check = sample(batches, record.pop('output'), rng, ref)
            memory = record.pop('last')[:SLOTS]
            if ref is None:
                require(not check['archived_mismatches'], f'Ordinary answer mismatch {check}')
                ref, final = rows, memory
            require(ref.keys() == rows.keys(), 'Changed observed rows')
            checks[name] = dict(calls=len(batches), final_memory_max=(memory-final).abs().max().item(), **check)
        warm = {name: fmean(r['seconds'] for r in results if r['method'] == name and r['rep']) for name in work}
        require(matched == checks['paired']['rows'], 'Incomplete sequential comparison')
        return dict(arm=arm, update=update, same_shape_matched=matched,
                    prefix_calls=cut, prefix_rows=stats['rows'], prefix_s=seconds,
                    checks=checks, trials=results, warm=warm, saving=1-warm['paired']/warm['ordinary'])


if __name__ == '__main__':
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    with frames.device_lock(), frames.ordered():
        for arm in 'ab':
            print(json.dumps(benchmark(arm), allow_nan=False), flush=True)
            torch.cuda.empty_cache()
