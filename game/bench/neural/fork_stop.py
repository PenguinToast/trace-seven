"""E1340. Verify short targets against audited E1337 pilot trajectories.

Run fork_stop.py from operator game/ with CPU Torch and the pinned Bun.
Rust still drains by fixed-action replay to cross-check every complete
digest. The independent cutoff witness never receives the later actions.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import stratified_fork as trial
import stratified_score as score
from span_window import _bind

base = trial.base
PIN = 'bd9f1db8e436fb441db7baf03ab25f96d89b1c80dd4c6bacb989d3dd8eb9335a'
N = 24


def cut(path, seed, roots, arm, lane, *, observed=None):
    jobs = [dict(index=i, corp='net', runner='net') for i in range(N)]
    config = dict(version=2, parallel=N, maxSteps=base.POLICY_LIMIT, seed=seed)
    sim = base.Manual(path, base.source.EXE, shadow=True)
    ends, stops = [None]*N, {}
    with sim([], config, jobs, None) as driver:
        while driver.remaining[0]:
            frame = driver.receive(0)
            for end in frame['results']:
                i = end['i']
                ends[i] = end
                if roots[i] and i not in stops:
                    stops[i] = (len(driver.trace[i]), driver.hashes[i].hexdigest(), end['winner'])
            for item in frame['batch']:
                i = item['i']
                root, t = roots[i], len(driver.trace[i])
                if root and t == root['tick']:
                    require(root['digest'] == driver.hashes[i].hexdigest(), 'Changed fork origin')
                    if observed is not None:
                        require(i not in observed, 'Repeated fork origin')
                        observed[i] = driver.hashes[i].copy()
                if root and i not in stops and t > root['tick']:
                    state = base.row_state(item)
                    if (int.from_bytes(item['row'][2:4], 'little') > 1 and base.main_menu(state)
                            and state[2] >= root['turn']+2):
                        stops[i] = (t, driver.hashes[i].hexdigest(), 'bootstrap')
            if driver.pending:
                driver.send(0, [arm['trace'][i][len(driver.trace[i])] for i, _ in driver.pending])
    require(sim.trace == arm['trace'] and sim.digests == arm['digests'] and ends == arm['ends'],
            'Replay changed after the cutoff')
    rows = []
    for i, root in enumerate(roots):
        if not root:
            continue
        count, digest, end = stops[i]
        ticks = root.get('ticks', [[], []])[lane]
        require((end == 'bootstrap' and len(ticks) == 2 and count == ticks[1]) or
                (end in base.SEATS and len(ticks) < 2), 'Changed horizon')
        rows.append(dict(deal=i, root=root['tick'], opening=root['digest'], move=root['actions'][lane],
                         choices=sim.trace[i][:count], digest=digest, end=end))
    return rows


def run():
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and base.pin(base.source.EXE) == base.source.ACTOR,
            'Expected original CPU simulator')
    folder = trial.directory(Path('.neural').resolve(), 0, True)
    proof = json.loads(trial.audit.checked(folder/'proof.json', PIN))
    require(proof['study'] == trial.LABEL+'-pilot' and proof['code'] == score.FILES
            and proof['games'] == N and set(proof['files']) == trial.audit.FILES, 'Wrong pilot')

    def read(name):
        return json.loads(trial.audit.checked(folder/name, proof['files'][name]))

    roots = read('roots.json')
    spec = read('work.json')
    require(len(roots) == spec['games'] == N, 'Incomplete replay')
    work = folder/'work.json'
    cuts, total = [], 0
    for lane in (0, 1):
        arm = read(f'arm-{lane}.json')
        _bind(trial.audit.verify_arm, N=N)(arm, read(f'audit-{lane}.json'))
        cuts.extend(cut(work, spec['seed'], roots, arm, lane))
        total += sum(len(t) for t, root in zip(arm['trace'], roots, strict=True) if root)
    with TemporaryDirectory() as tmp:
        data = Path(tmp)/'cuts.json'
        base.save(data, cuts)
        command = ['bun', trial.HERE/'offline/fork_stop.ts', work, data]
        witnesses = json.loads(subprocess.check_output(command, timeout=120))
    for row, witness in zip(cuts, witnesses, strict=True):
        require(all(witness[k] == row[k] for k in ('deal', 'root', 'digest', 'end'))
                and len(row['choices']) == witness['tick'] == witness['steps']-witness['passes']
                and 0 <= witness['passes'] < witness['steps'] <= base.POLICY_LIMIT, 'Wrong cutoff witness')
    return dict(checked=len(cuts), bootstrap=sum(c['end'] == 'bootstrap' for c in cuts),
                steps=sum(w['steps'] for w in witnesses), passes=sum(w['passes'] for w in witnesses),
                original=total, retained=sum(len(c['choices'])+(c['end'] == 'bootstrap') for c in cuts),
                receipt=sha256(json.dumps(witnesses, sort_keys=True).encode()).hexdigest())


if __name__ == '__main__':
    print(json.dumps(run(), sort_keys=True))
