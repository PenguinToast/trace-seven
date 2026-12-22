"""E1478. Do the conditional gradient savings generalize to current Scratch?

Use fork_follow_sample.py --run in the E1475 operator CPU environment.
A new shuffle of training registrations only. Do not use for strength.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
from random import Random
import sys
from tempfile import TemporaryDirectory
from time import perf_counter
from types import SimpleNamespace

import numpy as np
import torch

sys.path.insert(0,str(Path(__file__).resolve().parent))
from async_snapshot import _claim
from checkpoint_window import require, regular
import fork_follow_loss as loss
import list_play
from peer_follow import save
from span_window import _bind

f = loss.study
ROOT = Path('.neural/follow-sample-e1478')
N = 96
ORIGINS = list_play.ORIGINS
SEED = 'follow-e1478-training'
INDEX = Random(SEED).sample(range(12,430),N)


def code():
    return {p.name:sha256(regular(p).read_bytes().replace(b'\r\n',b'\n')).hexdigest()
            for p in [Path(__file__),Path(f.__file__),Path(loss.__file__),Path(f.pilot.__file__),
                      Path(f.fork_batch.__file__),Path(f.fork_wire.__file__)]}


def evaluate(net,mass,a,b):
    terms,meta = loss.score(net,[a,b])
    require(max(meta['logp'],meta['value']) < .001, 'Recurrent mismatch')
    x = loss.gradient(net,terms[0],retain=True)
    y = loss.gradient(net,terms[1])
    moments = loss.moments(mass,x,y)
    counts, = f.counts([(mass,a,b)])
    return dict(**counts,**meta,moments=moments)


def sample(net,workload,origin):
    label = SEED
    net.eval().requires_grad_(False)
    clock = perf_counter()
    history = f.fork_batch.Capture(N)
    # Retain the original arena sampler. Separate policy and coupling
    # streams by learner, but use the same deal shuffles for all four.
    class Streams:
        @staticmethod
        def default_rng(pair):
            require(pair[0] == 1339, 'Different pilot coupling')
            return np.random.default_rng([1478,ORIGINS.index(origin),pair[1]])

    # target() uses a distinct module, so all learners share a scheduled turn.
    rollout = _bind(f.pilot.rollout.__wrapped__,N=N,LABEL=label,np=SimpleNamespace(random=Streams),
                    Random=lambda key:Random(origin+'/'+key))
    with TemporaryDirectory() as tmp:
        path = Path(tmp)/'work.json'
        f.pilot.base.save(path,workload)
        with torch.inference_mode():
            live = rollout(net,path,SEED,record=history.append)
        history.credit(live)
        recorder = f.Recorder(f.EXE,path)
        values,cuts = recorder.collect(net,live)
    proof = dict(ordinary=list_play.evidence(live['digests']),alternatives=list_play.evidence(cuts))
    selected = history.align(live,values)
    print('Verified',origin,len(selected),live['rows'],round(perf_counter()-clock,2),flush=True)
    net.requires_grad_(True).train()
    rows = [None]*N
    for (seq,k,pair,end),cut in zip(selected,cuts,strict=True):
        i = cut['deal']
        require(seq is history.sequences[2*i+1] and rows[i] is None, 'Mismatched alternative')
        lines = f.split(seq,k,pair,live['data'][i]['future'],end,recorder.frames[i],cut)
        rows[i] = evaluate(net,pair.mass,*lines)
    require([i for i,row in enumerate(rows) if row] == [i for i,r in enumerate(live['data']) if 'tick' in r],
            'Missing branch')
    return dict(proof=proof,rows=rows,primary=live['rows'],steps=sum(e['steps'] for e in live['ends']),
                terminals=sum(c['end']!='bootstrap' for c in cuts))


def summarize(matrix):
    """Resample registered matchups together across learners. Keep absent rows."""
    require(matrix.shape == (4,N,3) and np.isfinite(matrix).all() and (matrix >= 0).all()
            and np.allclose(matrix[:,:,0],matrix[:,:,1]+matrix[:,:,2],atol=1e-7,rtol=2e-5)
            and (matrix[:,:,0].sum(1) > 0).all(), 'Invalid second moments')
    pooled = matrix.sum(0)
    total = pooled.sum(0)
    jack = total - pooled
    require((jack[:,0] > 0).all(),'One informative registration')
    samples = np.random.default_rng(1478).integers(0,N,(8000,N))
    draws = pooled[samples].sum(1)
    require((draws[:,0] > 0).all(), 'No gradient on bootstrap draw')
    shares = matrix.sum(1)
    return dict(single=float(total[0]),paired=float(total[1]),removed=float(total[2]),
                percent=float(100*total[2]/total[0]),
                paired95=np.quantile(100*draws[:,2]/draws[:,0],[.025,.975]).tolist(),
                by_policy=(100*shares[:,2]/shares[:,0]).tolist(),
                omit_one=np.quantile(100*jack[:,2]/jack[:,0],[0,1]).tolist(),
                largest_pair_share=float(pooled[:,2].max()/total[2]) if total[2] else None)


def report(run):
    require(f.pilot.base.pin(f.EXE) == f.PIN and ROOT.absolute() == ROOT.resolve(), 'Wrong rehearsal')
    prior,stamp,config,*_ = f.pilot.trial.load(0)
    config.update(seed=SEED,games=N,parallel=N,pairs=[config['pairs'][i] for i in INDEX])
    common = dict(work=list_play.evidence(config),source=stamp['registration'],base=stamp['actor'],
                  fork=f.PIN,code=code(),torch=str(torch.__version__))
    matrix = np.zeros((4,N,3))
    counts = {}
    if run:
        ROOT.mkdir(exist_ok=True)
    with _claim(ROOT):
        for j,origin in enumerate(ORIGINS):
            identity = list_play.identity(origin)
            key = dict(common,origin=origin,checkpoint=identity['checkpoints']['net'],
                       reference=identity['reference'],runtime=identity['runtime'])
            path = ROOT/(origin+'.json')
            if not path.exists():
                require(run,'Missing learner')
                net = list_play.load(origin,identity)['net']
                require(net.spec == prior.spec and net.config == prior.config, 'Changed policy inputs')
                data = sample(net,config,origin)
                require(code() == common['code'] and list_play.identity(origin) == identity
                        and f.pilot.base.pin(f.EXE) == f.PIN and f.pilot.base.pin(f.pilot.base.source.EXE)
                        == stamp['actor'],'Changed collection')
                save(path,dict(key=key,data=data,sha256=list_play.evidence([key,data])),exclusive=True)
            record = json.loads(regular(path).read_bytes())
            data = record['data']
            require(key == record['key'] and record['sha256'] == list_play.evidence([key,data])
                    and len(data['rows']) == N and data['steps'] >= data['primary'] > 0, 'Wrong sample')
            included = []
            for i,row in enumerate(data['rows']):
                if row is None:
                    continue
                require(0 < row['mass'] < 1 and row['moves'] == sum(row['live'][1:])+sum(row['extra'][1:])
                        and max(row['logp'],row['value']) < .001, 'Wrong branch or coverage')
                matrix[j,i] = row['moments']
                included.append(row)
            counts[origin] = dict(roots=len(included),primary=data['primary'],terminals=data['terminals'],
                                  moves=sum(r['moves'] for r in included),
                                  extra_moves=sum(sum(r['extra'][1:]) for r in included),
                                  sha=record['sha256'])
            print('Checked',origin,counts[origin],flush=True)
    return dict(counts=counts,results=summarize(matrix))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--run',action='store_true')
    list_play.cpu()
    print(json.dumps(report(cli.parse_args().run),sort_keys=True,allow_nan=False))
