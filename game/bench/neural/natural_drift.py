"""E837. Locate the first mismatched choices in E828's unassigned games.

Run from game/ on CPU with Bun on PATH. Replay just those deals in TS.
Reconstruct the initial network and seat RNGs, then vary only arithmetic at
the split. Neither the original CUDA logits nor graph keys were recorded.
"""
from heapq import heapreplace
import json
from pathlib import Path
import random
import sys
from tempfile import TemporaryDirectory

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arena
from collect import sim_command
from dual_report import require
import native
from native_audit import _verify
from native_forward import Forward
import natural_branch as pilot


def frames(lengths, splits, width):
    """Rust refills vacant slots in ascending order before emitting each batch."""
    free = [(0, lane) for lane in range(width)]
    spans = []
    for count in lengths:
        start, lane = free[0]
        spans.append((start, start+count, lane))
        heapreplace(free, (start+count, lane))
    found = {}
    for i, pos in splits.items():
        start, end, lane = spans[i]
        tick = start + pos
        require(start <= tick < end, 'Split outside game')
        active = [slot for a, b, slot in spans if a <= tick < b]
        found[i] = dict(tick=tick, batch=len(active), row=sum(slot < lane for slot in active))
    return found


def replay(spec, data, ids):
    """Use original ordinals for chance, local ordinals only for transport."""
    cfg = dict(spec, games=len(ids), parallel=len(ids), ordinals=ids, pairs=[spec['pairs'][i] for i in ids])
    jobs = [dict(index=i, corp='net', runner='net') for i in ids]
    settings = dict(version=2, parallel=len(ids), maxSteps=native.POLICY_LIMIT, seed=spec['seed'])
    rows, ends = {i: [] for i in ids}, {}
    with TemporaryDirectory() as tmp:
        path = Path(tmp)/'subset.json'
        path.write_text(json.dumps(cfg), encoding='utf8')
        sim = native.Manual(path, None, reference=True, retry=ids)
        with sim(sim_command('bun'), settings, jobs, None) as driver:
            while driver.remaining[0]:
                reply = driver.receive(0)
                for record in reply['results']:
                    ends[ids[record['i']]] = record
                if not reply['batch']:
                    break
                answers = []
                for row in reply['batch']:
                    i = ids[row['i']]
                    answers.append(data['actions'][i][len(rows[i])])
                    rows[i].append(dict(row, i=i))
                driver.send(0, answers)
        for i, digest in zip(ids, sim.digests, strict=True):
            _verify(i, data['audit'][i], ends[i], digest)
    return rows


def measure(logits, draw, boundary):
    logp = logits.float().log_softmax(-1).numpy()
    cdf = np.exp(logp).cumsum()
    move, = arena._sample(logp, None, None, draw)
    return dict(choice=move, cdf=float(cdf[boundary]/cdf[-1]))


@torch.inference_mode()
def diagnose(net, spec, i, rows, actions):
    # The original arena consumes one 24-bit draw for every emitted seat
    # row, including singletons. Automatically bypassed passes have no row.
    generators = {(i, s): random.Random(json.dumps([pilot.SEED, spec['seed'], i, s])) for s in native.SEATS}
    memory = Forward(net, None, spec['games'], optimized=True)
    mismatches = []
    for j, row in enumerate(rows):
        key = i, row['side']
        draw = arena._draws([key], generators)
        logits, _, prior, _ = memory.step([row], bf16=False)
        if j < len(rows)-1 and measure(logits, draw, 0)['choice'] != actions[0][j]:
            mismatches.append(j)
    moves = [trace[j] for trace in actions]
    require(abs(moves[0]-moves[1]) == 1, 'Expected adjacent choices')
    lower = min(moves)
    # Hold the exact FP32 pre-action history fixed for the second forward.
    memory._history[2*i+native.SEATS.index(key[1])].copy_(prior[0])
    bf16 = memory.step([row], bf16=True)[0]
    return dict(deal=i, split=j, seat=key[1], draw=float(draw[0]), moves=moves,
                earlier_mismatches=mismatches, fp32=measure(logits, draw, lower),
                rounded=measure(logits.bfloat16(), draw, lower), bf16_step=measure(bf16, draw, lower))


def report():
    torch.set_num_threads(1)
    summary = pilot.report()
    sim, _, _ = pilot.prefix._load(pilot.ARM)
    source = torch.load(pilot.prefix.source.PARENTS[pilot.ARM], map_location='cpu', weights_only=True)
    torch.manual_seed(pilot.SEED)
    net = pilot.Policy(source['schema'], **source['config']).eval()
    require(pilot.fingerprint(net.state_dict()) == summary['mixed']['initial'], 'Changed initialization')
    arms = []
    for name in ('mixed', 'ordinary'):
        data = json.loads((pilot.ROOT/name/'evidence.json').read_bytes())
        require(pilot.evidence_hash(data['audit'], data['actions']) == summary[name]['evidence'], 'Changed pilot')
        arms.append(data)
    selected = set(arms[0]['summary']['selected'])
    splits = {}
    for i, (a, b) in enumerate(zip(*(arm['actions'] for arm in arms), strict=True)):
        if i not in selected and a != b:
            splits[i] = next(j for j, (x, y) in enumerate(zip(a, b)) if x != y)
    require(len(splits) == sim.spec['games']-len(selected)-summary['matched_ordinary'] == 3,
            'Expected only E828 unassigned differences')
    geometry = [frames(map(len, arm['actions']), splits, sim.spec['parallel']) for arm in arms]
    x, y = [replay(sim.spec, arm, list(splits)) for arm in arms]
    result = []
    for i, pos in splits.items():
        rows = x[i][:pos+1]
        require(rows == y[i][:pos+1], 'Changed observation before first differing action')
        point = diagnose(net, sim.spec, i, rows, [arm['actions'][i] for arm in arms])
        result.append(dict(point, frames=[layout[i] for layout in geometry]))
    return dict(order=['mixed', 'ordinary'], differences=result)


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
