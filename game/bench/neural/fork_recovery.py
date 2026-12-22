"""Exercise E1361 on twelve E1342 games, including forced TS replacements.

Run fork_recovery.py EXE SHA256 from the operator game directory with the
E1341 fork binary, pinned Bun, CPU Torch and CUDA hidden. Disposable only.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arena
from checkpoint_window import require
from fork_arena import Recorder, align
import fork_batch
import fork_update
import native
import native_audit

pilot = fork_batch.pilot
N = pilot.N


def collect(net, folder, spec, recorder, *, repairs=()):
    ids = list(range(N))
    jobs = [dict(index=i, corp='net', runner='net') for i in ids]
    work = folder/'ordinary.json'
    if not work.exists():
        pilot.base.save(work, spec)
    sim = native.Manual(work, pilot.base.source.EXE, shadow=True, defer_hashes=True)
    settings = dict(runtime='bun', parallel=N, seed=spec['seed'], maxSteps=native.POLICY_LIMIT)
    torch.manual_seed(1361)
    results, tapes = arena.play(settings, jobs, {'net': net}, True, record=True, simulator=sim,
                                packed_rollout=True, pinned_readback=True, dispatch_before_record=True,
                                sample_observer=recorder)
    require(all(r['winner'] for r in results), 'Unexpected retirement in pinned rehearsal')
    if repairs:
        # Simulate a verifier dispute. Re-run the two seats from scratch on
        # the reference. Keep the seed and map back by original ordinal.
        ids = list(repairs)
        kept = native_audit.retire_disputes(results, tapes, ids)
        subset = dict(spec, ordinals=ids, games=len(ids), parallel=len(ids),
                      pairs=[spec['pairs'][i] for i in ids])
        file = folder/'reference.json'
        pilot.base.save(file, subset)
        retry = native.Manual(file, None, reference=True, retry=ids, defer_hashes=True)
        ends, fresh = arena.play(dict(settings, parallel=len(ids)), [jobs[i] for i in ids],
                                 {'net': net}, True, record=True, simulator=retry,
                                 packed_rollout=True, sample_observer=recorder)
        tapes = native_audit.replace_games(results, kept, sim, ends, fresh, retry)
    verdicts = native_audit.audit_games(work, 'bun', 2, results, sim.trace, sim.digests)
    verified = dict(replayed=list(repairs), disputed=list(repairs), checked=verdicts)
    sequences, _, rows, behavior, decisions, _ = native._prepare_credit(results, tapes, N, False, None)
    stamp = dict(inputs=rows.hexdigest(), behavior=behavior.hexdigest(), decisions=decisions,
                 frames=sum(map(len, sim.trace)), digests=sim.digests)
    if recorder is None:
        return stamp
    live = recorder.verified(sim, results, verified)
    return stamp, sequences, live, work


def run(exe, pin):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and pilot.base.pin(exe) == pin, 'Expected CPU and pinned executable')
    torch.use_deterministic_algorithms(True)
    torch.set_num_threads(1)
    os.environ['TRACE7_POLICY_THREADS'] = '1'
    net, stamp, spec, _, _ = pilot.trial.load(0)
    spec.update(games=N, parallel=N, pairs=spec['pairs'][:N])
    repaired = (2, 7, 10)
    with TemporaryDirectory() as folder:
        path = Path(folder)
        ordinary = collect(net, path, spec, None)
        captured, primary, initial, _ = collect(net, path, spec, Recorder(N, 'ascent-a/lane0', 0))
        require(ordinary == captured, 'Observer changed the rollout or PPO input')
        recorder = Recorder(N, 'ascent-a/lane0', 0)
        checked, sequences, live, work = collect(net, path, spec, recorder, repairs=repaired)
        changed = [i for i, (a, b) in enumerate(zip(ordinary['digests'], checked['digests'], strict=True))
                   if a != b]
        require(set(changed) <= set(repaired), 'Changed another trajectory')
        # Even if moves and terminal receipts match, a retry has a different
        # inference batch. Compare raw network outputs separately from labels.
        differences = []
        for i, (before, after) in enumerate(zip(primary, sequences, strict=True)):
            deal = i//2
            if deal in changed:
                continue
            for tick, (a, b) in enumerate(zip(before.behavior, after.behavior, strict=True)):
                diffs = (abs(a[0]-b[0]), abs(a[1]-b[1]), float(abs(a[2]-b[2]).max()))
                if any(diffs):
                    require(deal in repaired, 'Unrelated policy outputs changed')
                    differences.append((deal, tick, *diffs))
        altered = [i for i in repaired if i not in changed and
                   initial['data'][i]['pair'] != live['data'][i]['pair']]
        values, cuts, extra = fork_batch.supplement(net, exe, work, live)
        selected = align(live, sequences, values)
        staged = fork_update.stage(sequences, selected)
        require(set(repaired) <= values.keys() and len(cuts) == len(selected) ==
                int(staged.rows[:, 0].count_nonzero()) and pilot.base.pin(exe) == pin
                and pilot.base.pin(pilot.base.source.EXE) == stamp['actor'], 'Lost repairs or changed simulator')
        return dict(ordinary={k: v for k, v in ordinary.items() if k != 'digests'},
                    accepted={k: v for k, v in checked.items() if k != 'digests'},
                    repaired=repaired, changed=changed, shifted_rows=len(differences), shifted_pairs=altered,
                    max_delta=[max((r[j] for r in differences), default=0.) for j in (2, 3, 4)],
                    branches=len(selected), extra=extra,
                    bootstrap=sum(c['end'] == 'bootstrap' for c in cuts),
                    cuts=sha256(json.dumps(cuts, sort_keys=True).encode()).hexdigest(),
                    targets=sha256(staged.rows.numpy()).hexdigest())


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('exe', type=Path)
    cli.add_argument('pin')
    print(json.dumps(run(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
