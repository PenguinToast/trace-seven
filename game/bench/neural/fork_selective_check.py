"""Disposable CPU check of E1372 on the E1361 live histories and repairs.

Run fork_selective_check.py EXE SHA256 from operator game/ with the E1364
continuation binary, pinned Bun, CPU Torch, one BLAS thread and CUDA hidden.
"""
from argparse import ArgumentParser
from copy import deepcopy
from hashlib import sha256
import json
import os
from pathlib import Path
from statistics import median
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_allocation
import fork_arena
import fork_epoch
import fork_recovery as recovery
import fork_resume
import fork_selective as selective
import fork_update

pilot = recovery.pilot


def archives(folder):
    """Compare selections on all E1337 menus. Quantize only the archived readouts."""
    records = []
    for slot, pin in enumerate(fork_allocation.PINS):
        roots, z, _ = fork_allocation.direct.verify(folder, slot, pin)
        available = [r for r in roots if r]
        scores = fork_allocation.menus(available, z)[:, 1]
        sizes = torch.tensor([len(r['scores']) for r in available])
        actions = torch.split(torch.as_tensor(z, dtype=torch.float32), sizes.tolist())
        batch = torch.nn.utils.rnn.pad_sequence(actions, batch_first=True)
        logits = torch.nn.utils.rnn.pad_sequence(
            [torch.tensor(r['scores'], dtype=torch.float32) for r in available],
            batch_first=True, padding_value=-torch.inf)

        def select(x):
            return set(np.argsort(-x, kind='stable')[:len(x)//2])

        reference = select(scores)
        actual = selective.distances(logits, batch, sizes).numpy()
        low = selective.distances(logits, batch.bfloat16(), sizes).numpy()
        require(np.isfinite(low).all() and np.isfinite(actual).all(), 'Invalid priority')
        records.append(dict(eligible=len(available), selected=len(reference),
                            fp32_swaps=len(reference-select(actual)), bf16_swaps=len(reference-select(low)),
                            max_relative=float((abs(scores-actual)/np.maximum(1e-10, scores)).max())))
    return records


def check_scores(net, openings):
    """Check each priority against E1371 with the same padded forward."""
    saved = []
    with net.policy[-1].register_forward_pre_hook(lambda m, args: saved.append(args[0])), \
            net.register_forward_hook(lambda m, args, output: saved.append(output[0])):
        scores = selective.replay(net, openings)
    z, logits = saved
    reference = []
    delta = []
    for i, (seq, k) in enumerate(openings):
        n, move = int(seq.rows[k][1]), int(seq.rows[k][2])
        x = logits[i, :n]
        reference.append(fork_allocation.priority(x.double().numpy(), z[i, :n].double().numpy())[1])
        delta.append(abs(float(x.log_softmax(0)[move])-seq.behavior[k][0]))
    np.testing.assert_allclose(scores, reference, atol=1e-6, rtol=1e-5)
    require(max(delta) < 1e-4, 'Changed live distribution at recorded action')
    times = []
    for _ in range(11):
        start = perf_counter()
        replayed = selective.replay(net, openings)
        times.append(perf_counter()-start)
        np.testing.assert_array_equal(replayed, scores)
    return dict(max_priority_delta=float(abs(scores-reference).max()),
                max_action_logp_delta=float(max(delta)), warm_ms=1000*median(times))


def learn(net, data, openings):
    """Two disposable PPO passes. Every actor row keeps its original chronology."""
    model = deepcopy(net).requires_grad_(True).train()
    opt = torch.optim.AdamW(model.parameters(), lr=3e-6)
    update = fork_update.make_update(data, 'paired')
    rng = np.random.default_rng(1372)
    order = [(seq, k) for seq in data.sequences for k in range(0, len(seq.rows), fork_update.LENGTH)]
    rows = singles = paired = steps = 0
    for _ in range(2):
        rng.shuffle(order)
        for j in range(0, len(order), 24):
            batch = order[j:j+24]
            live = data.host(batch)[:, 0]
            singles += int((live == 1).sum())
            paired += int(((live > 0) & (live < 1)).sum())
            opt.zero_grad(set_to_none=True)
            metrics = update(model, opt, batch, fork_update.LENGTH, True, False, bonus=.003,
                             kl_penalty=.2, beliefs=False, backward_only=True, mechanics_weight=.2)
            require(torch.isfinite(metrics).all(), 'Invalid PPO loss')
            torch.nn.utils.clip_grad_norm_(model.parameters(), 1., error_if_nonfinite=True)
            opt.step()
            steps += 1
            rows += int(metrics[3])
    digest = fork_epoch.digest(model)
    require(rows == 2*len(data.rows) and singles+paired == 2*openings and paired == 2*(openings//2)
            and digest != fork_epoch.digest(net), 'Missing updates')
    return dict(steps=steps, rows=rows, singles=singles, paired=paired, digest=digest)


def run(exe, pin):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and pilot.base.pin(exe) == pin, 'Expected CPU and pinned executable')
    torch.use_deterministic_algorithms(True)
    torch.set_num_threads(1)
    os.environ['TRACE7_POLICY_THREADS'] = '1'
    net, stamp, spec, _, _ = pilot.trial.load(0)
    spec.update(games=pilot.N, parallel=pilot.N, pairs=spec['pairs'][:pilot.N])
    recorder = fork_arena.Recorder(pilot.N, 'ascent-a/lane0', 0, sparse=True)
    with TemporaryDirectory() as folder:
        accepted, seqs, live, work = recovery.collect(
            net, Path(folder), spec, recorder, repairs=(2, 7, 10))
        singles = fork_arena.single(live, seqs)
        scores = check_scores(net, [(s, k) for s, k, _, _ in singles])
        original = fork_update.stage(seqs, singles, single_only=True)
        all_values, all_cuts, full = fork_resume.supplement(net, exe, work, live, workers=2)
        reference = fork_update.stage(seqs, fork_arena.align(live, seqs, all_values))
        arms = {}
        for name, seed in [('distance', None), ('random', 1372)]:
            chosen = selective.allocate(net, live, seqs, random_seed=seed)
            data, cuts, stats = selective.collect(net, exe, work, live, seqs, workers=2, random_seed=seed)
            require([c['deal'] for c in cuts] == chosen and len(chosen) == len(singles)//2
                    and stats['ordinary'] == sorted(set(chosen) & set(live['replayed'])),
                    'Wrong allocation or replay provenance')
            torch.testing.assert_close(data.rows[:, 5], original.rows[:, 5], atol=0, rtol=0)
            paired = (data.rows[:, 0] > 0) & (data.rows[:, 0] < 1)
            torch.testing.assert_close(data.rows[paired, :6], reference.rows[paired, :6], atol=0, rtol=0)
            arms[name] = dict(chosen=chosen, stats=stats, targets=sha256(data.rows.numpy()).hexdigest(),
                              changed=[c['deal'] for c in cuts if c not in all_cuts],
                              max_target_delta=float(abs(data.rows[paired, 6]-reference.rows[paired, 6]).max()))
            if seed is None:
                training = data
    require(pilot.base.pin(exe) == pin and pilot.base.pin(pilot.base.source.EXE) == stamp['actor']
            and len(singles) == pilot.N, 'Changed actor or eligibility')
    return dict(accepted={k: v for k, v in accepted.items() if k != 'digests'},
                scores=scores, full=full, **arms, learned=learn(net, training, len(singles)))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('exe', type=Path)
    cli.add_argument('pin')
    print(json.dumps(run(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
