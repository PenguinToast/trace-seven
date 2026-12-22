"""E1339. Rehearse one extra counterfactual trajectory per ordinary training game.

CPU only, separate training streams, full terminal TypeScript verification
on each arm. Compute a root-only gradient through the frozen model and
discard it. Never write a checkpoint or change the running curriculum.
"""
import json
import os
from pathlib import Path
from random import Random
import sys
from tempfile import TemporaryDirectory

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arena
from checkpoint_window import require
import fork_coupling as coupling
import fork_surrogate as loss
from native_forward import batch_rows
from plan_features import main_menu
import stratified_fork as trial
from span_window import _bind

base = trial.base
N = 12
LABEL = 'E1339'


def raw(item):
    row = np.frombuffer(item['row'], dtype='<i2')
    require(row[2] == -1 and row[3] == 0 and (row[-int(row[0]):] == -1).all(),
            'Expected unlabeled inference')
    return row


def watch(info, row, value, tick):
    if row[1] > 1 and main_menu(row[4:52]) and row[6] >= info['turn']+2 and 'future' not in info:
        info.update(future=float(value), bootstrap=tick)


@torch.inference_mode()
def rollout(net, path, seed, *, primary=None, record=None, evidence=None):
    ordinary = primary is None
    require(ordinary or evidence is None, 'Only primary games may supply live evidence')
    config = dict(version=2, parallel=N, maxSteps=base.POLICY_LIMIT, seed=seed)
    jobs = [dict(index=i, corp='net', runner='net') for i in range(N)]
    sim = base.Manual(path, base.source.EXE, shadow=True)
    policy = base.Forward(net, None, N, optimized=True)
    target = _bind(base.target, LABEL=LABEL)
    streams = {(i, s): Random(f'{LABEL}/live/{i}/{s}') for i in range(N) for s in base.SEATS}
    data = [dict(rows=[], logs=[]) for _ in jobs]
    ends = [None]*N
    seen = 0
    with sim([], config, jobs, None) as driver:
        while driver.remaining[0]:
            frame = driver.receive(0)
            for end in frame['results']:
                i = end['i']
                require(ends[i] is None and end['winner'] in base.SEATS, 'Incomplete episode')
                ends[i] = end
            requests, replies = [], {}
            for item in frame['batch']:
                i = item['i']
                t = len(driver.trace[i])
                if ordinary:
                    requests.append(item)
                    continue
                source = primary['data'][i]
                if 'tick' not in source or t < source['tick']:
                    replies[i] = primary['trace'][i][t]
                elif t == source['tick']:
                    require(item['row'] == source['wire'] and driver.hashes[i].hexdigest() == source['prefix']
                            and 'tick' not in data[i], 'Different observed opening')
                    data[i].update(tick=t, turn=source['turn'])
                    policy._history[2*i:2*i+2].copy_(source['after'])
                    replies[i] = source['pair'].extra
                else:
                    requests.append(item)
            if requests:
                seen += len(requests)
                logits, values, hidden, _ = policy.step(requests, bf16=False)
                logp = logits.log_softmax(-1).numpy()
                rows = [raw(item) for item in requests]
                if ordinary:
                    picks = arena._sample(logp, [(r['i'], r['side']) for r in requests], streams)
                else:
                    active = [j for j, row in enumerate(rows) if row[1] > 1]
                    masses = coupling.masses([logp[j, :rows[j][1]] for j in active]) if active else []
                    picks = [0]*len(requests)
                    for j, m in zip(active, masses, strict=True):
                        tape = primary['data'][requests[j]['i']]['clocks']
                        picks[j] = tape.choose(rows[j], m[:rows[j][1]])
                for j, (item, row, action) in enumerate(zip(requests, rows, picks, strict=True)):
                    i = item['i']
                    t = len(driver.trace[i])
                    replies[i] = action
                    if ordinary and record is not None:
                        record(i, t, row, action, float(logp[j, action]), float(values[j]), hidden[j])
                    if evidence is not None:
                        evidence.append(i, t, row, action, logp[j, :row[1]], float(values[j]),
                                        driver.hashes[i], policy._history[2*i:2*i+2])
                        continue
                    info = data[i]
                    if 'tick' in info:
                        watch(info, row, values[j], t)
                        if ordinary and row[1] > 1:
                            observed = row.copy()
                            observed[2] = action
                            info['rows'].append(observed)
                            info['logs'].append(logp[j, :row[1]].copy())
                    elif ordinary and base.main_menu(row[4:52]) and row[1] > 1 and row[6] >= target(0, i):
                        pair = loss.branch(logp[j, :row[1]], action, Random(f'{LABEL}/extra/{i}'))
                        if pair is not None:
                            info.update(tick=t, turn=int(row[6]), pair=pair, wire=bytes(item['row']),
                                        before=float(values[j]), prefix=driver.hashes[i].hexdigest(),
                                        observed=driver.hashes[i].copy(),
                                        hidden=hidden[j].clone(), after=policy._history[2*i:2*i+2].clone())
            if driver.pending:
                driver.send(0, [replies[i] for i, _ in driver.pending])
    arm = dict(trace=sim.trace, ends=ends, digests=sim.digests)
    audit = base.audit_games(path, 'bun', 2, ends, sim.trace, sim.digests)
    _bind(trial.audit.verify_arm, N=N)(arm, audit)
    if evidence is not None:
        return dict(**arm, data=evidence.finish(arm), rows=seen)
    for i, info in enumerate(data):
        if ordinary:
            rng = np.random.default_rng([1339, i])
            info['clocks'] = coupling.Coupling(rng)
            info['clocks'].record(info.pop('rows'), info.pop('logs'))
        else:
            source = primary['data'][i]
            if 'tick' in source:
                t = source['tick']
                require(info['tick'] == t and sim.trace[i][:t] == primary['trace'][i][:t]
                        and primary['trace'][i][t] == source['pair'].live
                        and sim.trace[i][t] == source['pair'].extra, 'Wrong live or extra draw')
            else:
                require(all(arm[k][i] == primary[k][i] for k in arm), 'Changed untouched game')
        info.setdefault('future', 1. if ends[i]['winner'] == 'runner' else -1.)
    return dict(**arm, data=data, rows=seen)


def gradient(net, live, extra):
    paired = [(a, b) for a, b in zip(live['data'], extra['data'], strict=True) if 'tick' in a]
    require(paired, 'No roots')
    staged = loss.table([(a['pair'], a['before'], a['future'], b['future']) for a, b in paired])
    rows = [np.frombuffer(a['wire'], dtype='<i2') for a, _ in paired]
    hidden = torch.stack([a['hidden'] for a, _ in paired])
    net.requires_grad_(True)
    logits, _, _, _ = net(*batch_rows(rows, net.device, net.spec), hidden=hidden)
    logp = logits.log_softmax(-1)
    replay = logp.gather(1, staged[:, 1:3].long())
    drift = float((replay.detach()-staged[:, 3:5]).abs().max())
    require(drift < 1e-4, 'Changed pre-action policy')
    objective = -loss.surrogate(logp, torch.zeros(len(rows)), staged).mean()
    objective.backward()
    norm = torch.nn.utils.clip_grad_norm_(net.parameters(), 1., error_if_nonfinite=True)
    require(norm > 0 and net.policy[-1].weight.grad[1].abs().sum() > 0, 'No Runner gradient')
    net.zero_grad(set_to_none=True)
    return dict(roots=len(rows), drift=drift, norm=float(norm))


def run():
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.use_deterministic_algorithms(True)
    torch.set_num_threads(1)
    os.environ['TRACE7_POLICY_THREADS'] = '1'
    net, stamp, spec, _, _ = trial.load(0)
    spec.update(games=N, parallel=N, pairs=spec['pairs'][:N])
    with TemporaryDirectory() as tmp:
        path = Path(tmp)/'work.json'
        base.save(path, spec)
        live = rollout(net, path, spec['seed'])
        extra = rollout(net, path, spec['seed'], primary=live)
    require(base.pin(base.source.EXE) == stamp['actor'], 'Changed simulator')
    result = gradient(net, live, extra)
    return dict(**result, rows=[a['rows'] for a in (live, extra)],
                steps=[sum(e['steps'] for e in a['ends']) for a in (live, extra)],
                tapes=[trial.sha256(json.dumps(a['digests']).encode()).hexdigest() for a in (live, extra)])


if __name__ == '__main__':
    print(json.dumps(run(), sort_keys=True, allow_nan=False))
