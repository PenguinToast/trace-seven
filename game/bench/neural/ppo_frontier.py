"""E1126. Do E1100's uncaptured PPO batches justify a fourth graph?

Run ppo_frontier.py E1100_ATTEMPT on the CPU operator. Keep the generation
ten prefix fixed even when new archives arrive. The old eager/graph contrast
is a price sensitivity for choosing one shape, never a throughput forecast.
"""
import argparse
from collections import Counter
from dataclasses import dataclass
from hashlib import sha256
from itertools import product
import json
from math import fsum, isfinite
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require
from ppo_capacity import MACS, T, TAIL, W
import published_window
from shared_epoch import CAPACITIES
import sweep_results


# Binary SHA-256 digests of alternating, published .ready.json markers,
# concatenated then hashed. Skip the same first two updates per learner.
START, END = 4, 222
MARKERS = {'sweep-a': '59b4a8e26b4a1d3bbb1a772b68c2d3c8f2425531ac3d114d8c24d2c09c68f798',
           'sweep-b': 'f2a2f350c8c04f697c58e556ddc4917eff0a656235868bf0ae614b3df87f47bf'}
# E629 warm wall contrast at identical padding per captured minibatch.
# Already includes its original setup. We additionally charge a fourth
# capture at today's mean host price. Neither price is a causal estimate.
REFERENCE_S = ((11.3524-6.5700)+(11.3104-6.6882))/(362+370)
LENGTH, GROUPS = 16, 64
READOUT = 2*W*W+2*T*W+TAIL
# One more static shape. Keep directed-link padding within the existing
# maximum. Never replace an existing graph or pad the final short batch.
GRID = tuple(product((208, 224, 240, 256), range(64, 161, 16), (320,), range(24, 65, 8)))


def macs(groups, shape, length=LENGTH):
    """E595 dense proxy adjusted for E627's grouped board and option rows.

    The two K/V pairs run once per representative. Each timestep still
    attends to the full group, and readout uses the dense per-step menu.
    Excludes optimizer, backward, normalization, links, gathers and softmax.
    """
    pieces, options, _, menu = shape
    repeat = (length-1)*4*T*W
    return groups*(length*(MACS['steps']+menu*READOUT)
                   + pieces*(MACS['board']+repeat)
                   + options*(MACS['actions']-READOUT+repeat))


# Only variable-size GPU tensors from streaming_resident._Cache and _Layout.
# Omit constant graph axes, graph-private buffers, metadata on CPU, temporary
# copies and allocator slack. FP32 memory comes from the arena score readback.
def resident_bytes(fields):
    n, groups, pieces, options, edges, moves = fields
    require(min(n, groups, pieces, options, moves) > 0 and edges >= 0 and options <= moves
            and groups <= n <= LENGTH*groups, 'Impossible resident tables')
    state = n*(4*4+6*8)+(1+n)*48*2                # targets, info, states
    history = groups*(W*4+LENGTH*(8+1+4)+3*(8+4))  # hidden, rows, valid, prior, starts, width
    board = (1+pieces+n)*32*2+(pieces+1)*2*4      # raw and representatives
    actions = (1+moves)*(36*2+4)+(1+options)*4*4  # raw, back, options
    return state+history+board+actions+(edges+1)*3*4


def capacity(history, percent):
    """Reserve a lane's input slots once, with explicit provision for eager overflow."""
    return tuple((max(col)*(100+percent)+99)//100 for col in zip(*history, strict=True))


def storage(study, slots):
    ok = [all(n <= cap for n, cap in zip(row, slots, strict=True)) for row in study.inputs]
    high = resident_bytes(slots)
    return dict(fields=slots, variable_MiB=high/(1 << 20), fits=sum(ok), overflow=len(ok)-sum(ok),
                mean_live_MiB=fsum(map(resident_bytes, study.inputs))/len(ok)/(1 << 20),
                # Two independent learners. Each owns a separate retained input set.
                two_lane_variable_MiB=2*high/(1 << 20))


@dataclass
class Study:
    totals: Counter
    # Keys include update number to charge the graph setup exactly once.
    eager: Counter
    inputs: list


def collect(markers):
    """Use physical shapes for each submitted batch, not logical dense padding."""
    total, eager, inputs = Counter(), Counter(), []
    for index, marker in enumerate(markers):
        log = marker['log']
        timer = log[-1]
        first, second = timer['epochs_s']
        rollout = timer['ordered_ppo']
        shared = timer['shared']
        maximum = rollout['maxima'][1]
        require(len(shared['passes']) == 2 and shared['device'] == 'cuda'
                and min(first, second) > 0 and all(isfinite(t) for t in (first, second))
                and 0 < shared['capture_host_s'] < first+second, 'Bad PPO clock')
        padding = log[-3]['ppo']['padding']
        inputs.append((padding['steps']['live'], shared['blocks'], *shared['live'], padding['actions']['live']))
        total.update(updates=1, first_s=first, second_s=second, capture_s=shared['capture_host_s'],
                     legal_slots=shared['readout'], projected=shared['projected'])
        total['peak_MiB'] = max(total['peak_MiB'], timer['peak_MiB'])
        captures, coverage = set(), Counter()
        for batch, epoch in zip(shared['passes'], log[-3:-1], strict=True):
            total['live_actions'] += epoch['ppo']['padding']['actions']['live']
            groups = calls = 0
            for g, p, a, edge, menu, n in batch['shapes']:
                shape = p, a, edge, menu
                require(0 < g <= GROUPS and 0 < menu <= maximum and n > 0, 'Bad grouped shape')
                groups += g*n
                calls += n
                total['macs'] += n*macs(g, shape)
                if g < GROUPS:
                    coverage['partial'] += n
                elif shape in CAPACITIES:
                    captures.add(shape)
                    coverage['captured'] += n
                else:
                    # Uncaptured full batches report their exact maxima.
                    eager[index, maximum, shape] += n
                    coverage['eager'] += n
            require(groups == shared['blocks'] and calls == batch['steps'], 'Incomplete pass')
        require(coverage['captured'] == shared['eligible']
                and coverage['partial']+coverage['eager'] == shared['dynamic']
                and len(captures) == shared['captures'], 'Changed graph coverage')
        total.update(coverage, captures=len(captures))
    require(total['captures'] > 0 and eager, 'Need both captured and eager batches')
    return Study(total, eager, inputs)


def price(study, cap):
    """Extra calls and padding at a fixed capacity, preserving both shuffles."""
    t = study.totals
    used, extra = set(), Counter()
    cp, ca, ce, cm = cap
    for (i, maximum, (p, a, e, m)), count in study.eager.items():
        if p > cp or a > ca or e > ce or m > cm:
            continue
        # The sealed plan slices cache.apos, which ends at this UPDATE's
        # longest legal menu. A wider graph cannot replay on that layout.
        if cm > maximum:
            extra['short_table'] += count
            continue
        used.add(i)
        extra['hits'] += count
        extra['pieces'] += GROUPS*count*(cp-p)
        extra['options'] += GROUPS*count*(ca-a)
        extra['edges'] += GROUPS*count*(ce-e)
        extra['menu'] += GROUPS*LENGTH*count*(cm-m)
    hits = extra['hits']
    delta = (extra['pieces']*(MACS['board']+(LENGTH-1)*4*T*W)
             + extra['options']*(MACS['actions']-READOUT+(LENGTH-1)*4*T*W)
             + extra['menu']*READOUT)
    fraction = delta/t['macs']
    # Charge changed tensor work at the average non-setup price per MAC.
    # This omits differences in launch, edge reduction and memory cost.
    pad = fraction*(t['first_s']+t['second_s']-t['capture_s'])
    setup = len(used)*t['capture_s']/t['captures']
    cost = setup+pad
    return dict(shape=cap, new_captures=len(used), converted=hits, rejected_short_table=extra['short_table'],
                extra_projection_fraction=(extra['pieces']+extra['options'])/t['projected'],
                extra_menu_fraction=extra['menu']/t['legal_slots'], extra_edge_rows=extra['edges'],
                extra_forward_mac_fraction=fraction,
                # One output from the 192 -> 768 linear in the action FFN.
                # Not the full peak memory or CUDA graph pool reservation.
                one_bf16_readout_hidden_MiB=GROUPS*LENGTH*cm*4*W*2/(1 << 20),
                setup_proxy_s_per_update=setup/t['updates'], padding_proxy_s_per_update=pad/t['updates'],
                break_even_ms=1000*cost/hits if hits else None,
                reference_net_s_per_update=(hits*REFERENCE_S-cost)/t['updates'],
                half_reference_net_s_per_update=(hits*REFERENCE_S/2-cost)/t['updates'])


def fit(train):
    prices = (price(train, cap) for cap in GRID if cap not in CAPACITIES)
    return max((p for p in prices if p['converted']), key=lambda p: p['reference_net_s_per_update'])


def describe(study, chosen):
    t = study.totals
    batches = t['captured']+t['partial']+t['eager']
    seconds = t['first_s']+t['second_s']
    return dict(updates=t['updates'], games=t['updates']*432,
                ppo_s_per_update=seconds/t['updates'], capture_host_s_per_update=t['capture_s']/t['updates'],
                capture_host_fraction=t['capture_s']/seconds,
                peak_process_MiB=t['peak_MiB'], captures=t['captures'], warmup_backwards=3*t['captures'],
                batches=batches, full_eager=t['eager'], partial=t['partial'],
                unique_full_eager_shapes=len({s for _, _, s in study.eager}),
                dense_readout_live_fraction=t['live_actions']/t['legal_slots'],
                coverage=t['captured']/batches, coverage_plus_one=(t['captured']+chosen['converted'])/batches,
                candidate=chosen)


def report(attempt):
    jobs, course, scripts = sweep_results._inputs(attempt)
    result = {}
    require([j['name'] for j in jobs] == list(MARKERS) and
            CAPACITIES == ((144, 48, 160, 16), (192, 64, 320, 16), (208, 96, 320, 24)),
            'Changed A/B order or graph policy')
    for job in jobs:
        name = job['name']
        files, manifest, source = published_window.read(attempt, job)
        review = sweep_results._review(files, manifest, job, course, scripts)
        require(review['updates'] >= END, 'Need generation ten or later')
        raw = [files[f'lane{i%2}/{i//2:04d}.ready.json'] for i in range(END)]
        del files
        require(digest(b''.join(sha256(x).digest() for x in raw)) == MARKERS[name], 'Changed Sweep prefix')
        study = collect(map(json.loads, raw[START:]))
        if name == 'sweep-a':
            chosen = fit(study)
            cap = chosen['shape']
            # Use A's early 32 updates for an independent table capacity screen.
            limits = {p: capacity(study.inputs[:32], p) for p in (0, 10)}
        else:
            chosen = price(study, cap)
        result[name] = dict(source=source, prefix=MARKERS[name], **describe(study, chosen),
                            fixed_inputs={p: storage(study, shape) for p, shape in limits.items()})
    return dict(devices=result, reference_ms=1000*REFERENCE_S,
                note='Fit on A, freeze on B. Timers overlap. Setup includes synchronization. '
                     'Only original timings and shapes are measured. The other prices are scenarios. '
                     'New padding can change BF16 updates. Require independent parity and memory checks.')


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    print(json.dumps(report(cli.parse_args().attempt), allow_nan=False))
