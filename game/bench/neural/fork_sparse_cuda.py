"""E1481. Measure selective two-round training on a fixed audited GPU batch.

Use E1365's Windows CUDA environment. Each learner and file is disposable.
Independent referee required for every alternative, including timing runs.
"""
import gc
from hashlib import sha256
import json
import os
from pathlib import Path
from random import Random
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace

import torch

sys.path.insert(0,str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_arena
from fork_controls_cuda import EXE, PIN, STATES, pinned, trial
import fork_resume
import fork_selective
import fork_session
from fork_session_bench import fixture, TARGET
import fork_update
from span_window import _bind

ARMS = ('full','mass','random','distance')


def choose(arm,live,net=None,seqs=None):
    ids = [i for i,r in enumerate(live['data']) if r]
    n = len(ids)//2
    if arm == 'full':
        return ids
    if arm == 'distance':
        return fork_selective.allocate(net,live,seqs,bf16=True)
    if arm == 'random':
        return sorted(Random(1481).sample(ids,n))
    require(arm == 'mass','Unknown allocation')
    def priority(i):
        m = live['data'][i]['pair'].mass
        require(0 < m < 1,'Impossible opening')
        return m*(1-m)
    return sorted(sorted(ids,key=priority,reverse=True)[:n])


def check(live,seqs,chosen,values,full):
    """Check all live targets and both gathers, not only the number selected."""
    data = fork_selective.stage(live,seqs,chosen,values)
    a,b = data.rows,full.rows
    marks = torch.zeros(len(a),dtype=torch.bool)
    for i in chosen:
        marks[data.offsets[id(seqs[2*i+1])]+live['data'][i]['offset']] = True
    active = b[:,0] > 0
    solo = active & ~marks
    require(int(marks.sum()) == len(chosen) and torch.equal(a[:,5],b[:,5])
            and torch.equal((a[:,0] > 0) & (a[:,0] < 1),marks)
            and torch.equal(a[marks,:6],b[marks,:6]) and torch.equal(a[~active],b[~active])
            and (a[solo,0] == 1).all() and (a[solo,6] == 0).all()
            and torch.equal(a[solo,1],b[solo,1]) and torch.equal(a[solo,2],b[solo,1])
            and torch.equal(a[solo,3],b[solo,3]) and torch.equal(a[solo,4],b[solo,3]),
            'Incomplete or shifted PPO targets')
    return sha256(a.numpy()).hexdigest()


def run_lines(net,graphs,work,live,seqs):
    """All warm comparisons share the same live discounted values and clocks."""
    reference = {}
    sealed = {}
    def run(arm,session,phase):
        start = trial.clock()
        ids = choose(arm,live,net,seqs)
        partial = fork_selective.subset(live,ids)
        ready = trial.clock()
        if session is None:
            result = fork_resume.supplement(net,EXE,work,partial,bf16=True,graphs=graphs,workers=6)
        else:
            result = fork_session.supplement(session,net,EXE,work,partial,bf16=True,graphs=graphs)
        end = trial.clock()
        values,cuts,cost = result
        require(len(ids) == (424 if arm == 'full' else 212)
                and [c['deal'] for c in cuts] == list(values) == ids and not cost['replayed'],
                'Unexpected assignment, recovery or clock')
        if arm not in reference:
            require(session is None,'Missing serial control')
            reference[arm] = (values,cuts)
        require(reference[arm] == (values,cuts),'Changed trajectories under overlapped replay')
        trial.emit(arm=arm,phase=phase,select_s=ready-start,seconds=end-start,**cost['native'])
        return values,cuts

    for arm in ARMS:
        values,cuts = run(arm,None,'serial')
        if arm == 'full':
            fixture(work,cuts)
            full = fork_update.stage(seqs,fork_arena.align(live,seqs,values))
            require(sha256(full.rows.numpy()).hexdigest() == TARGET,'Changed full rollout')
            original = {c['deal']:c for c in cuts}
        ids = list(values)
        pin = check(live,seqs,ids,values,full)
        sealed[arm] = (ids,values,pin)
        prior = reference['full'][0]
        trial.emit(arm=arm,paired=len(ids),labels=pin,
                   allocation=sha256(json.dumps(ids).encode()).hexdigest(),
                   changed_trace=sum(original[c['deal']] != c for c in cuts),
                   changed_estimate=sum(prior[i] != values[i] for i in ids),
                   max_delta=max(abs(values[i]-prior[i]) for i in ids))

    for order in (ARMS,ARMS[::-1]):
        with fork_session.Session(6) as session:
            run('full',session,'warmup')
            for arm in order:
                run(arm,session,'overlap')
            require(session.sealed == 5,'Verifier rotated during timing')
    return sealed


def deviation(base,full,arm):
    """Relative error and projection on the change from single to full."""
    target = full-base
    delta = arm-base
    denom = target.dot(target)
    require(torch.isfinite(delta).all() and denom > 0 and delta.norm() > 0,'Degenerate change')
    return dict(relative_error=float((delta-target).norm()/target.norm()),
                projection=float(delta.dot(target)/denom),
                cosine=float(delta.dot(target)/(delta.norm()*target.norm())))


def updates(folder,raw,seqs,proof,live,plans):
    completed = {}
    full = plans['full'][1]
    selected = fork_arena.align(live,seqs,full)
    for arm in ('single',*ARMS):
        gc.collect()
        torch.cuda.empty_cache()
        path = folder/arm
        path.mkdir()
        train = trial.train
        if arm not in ('single','full'):
            ids,values,pin = plans[arm]
            def stage(sequences,openings,device,*,single_only):
                require(sequences is seqs and openings is selected and not single_only,
                        'Different probe or optimizer layout')
                data = fork_selective.stage(live,seqs,ids,values,device)
                require(sha256(data.rows.cpu().numpy()).hexdigest() == pin,'Changed mixed targets')
                return data
            train = _bind(train,fork_update=SimpleNamespace(stage=stage))
        single = arm == 'single'
        # Probe the same 424 menus on every learner. Single scores the
        # same actions but has no extra values in its training labels.
        roots = fork_arena.single(live,seqs) if single else selected
        result = train(path,raw,seqs,roots,proof,'single' if single else 'paired',single_only=single)
        completed[arm] = result
        if arm in ('single','full'):
            require(result['digest'] == STATES['single' if single else 'paired'],'Changed baseline')
        base = completed['single']
        require((base['start'],base['order']) == (result['start'],result['order']),
                'Unequal PPO update schedule or source')
        if arm not in ('single','full'):
            trial.emit(arm=arm,**{k:deviation(base[k],completed['full'][k],result[k])
                                 for k in ('step','odds')})
    require(len({r['digest'] for r in completed.values()}) == len(completed),'Duplicate update')
    trial.emit(checked={a:r['digest'] for a,r in completed.items()})
    return completed


def run(folder):
    trial.pins()
    require(trial.source.base.pin(EXE) == PIN and torch.cuda.device_count() == 1
            and '4090' in torch.cuda.get_device_name() and torch.cuda.is_bf16_supported()
            and torch.cuda.mem_get_info()[0] >= 14*2**30,'Expected pinned actor and an available 4090')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    raw,work = trial.inputs(folder)
    net,opt = trial.learner(raw)
    graphs = trial.inference.RolloutGraphs(net.eval(),True,compact=True)
    proof,seqs,live = trial.collect(work,net,graphs,fork_arena.Recorder(
        trial.GAMES,'ascent-a/lane0',0,sparse=True))
    require(proof['behavior'] == pinned.BASE and proof['tape'] == pinned.TAPE
            and not live['replayed'],'Changed live trajectories')
    plans = run_lines(net,graphs,work,live,seqs)
    del net,opt,graphs
    updates(folder,raw,seqs,proof,live,plans)
    trial.pins()
    require(trial.source.base.pin(EXE) == PIN and trial.source.base.pin(work) == trial.WORK,
            'Changed actor or game assignments')
    trial.emit(complete=True)


if __name__ == '__main__':
    require(os.name == 'nt' and os.environ.get('CUBLAS_WORKSPACE_CONFIG') == ':4096:8',
            'Use the E1365 Windows environment')
    with trial.device_lock(), TemporaryDirectory(dir=Path('.neural').absolute()) as tmp:
        run(Path(tmp))
