"""E1232. Extract decision features for a two-turn Runner policy.

Run plan_features.py SLOT in the operator game directory with CUDA hidden.
Use the four E1168 verified training batches. No development labels.
"""
from argparse import ArgumentParser
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from dual_report import require


def main_menu(state):
    # A voluntary menu is additionally required at both call sites.
    return ((state[...,0] == 1) & (state[...,1] == 1) & (state[...,3] == 2)
            & (state[...,4] == 0) & (state[...,14] > 0) & (state[...,24] == 0))


def partition(logits, lengths, draws):
    """Center on the exact 24-bit partition of the replayed policy.

    The experiment changes the probability of the original random number
    intervals. The logged GPU choice can differ from its CPU reconstruction.
    """
    n, scale = len(lengths), 1 << 24
    require(n and logits.shape == (lengths.sum(),) and draws.shape == (n,) and
            np.isfinite(logits).all() and (lengths > 1).all() and
            (draws >= 0).all() and (draws < scale).all(), 'Invalid menus')
    legal = np.arange(lengths.max()) < lengths[:,None]
    x = np.full(legal.shape, -np.inf)
    x[legal] = logits
    c = np.exp(x-x.max(axis=1,keepdims=True)).cumsum(axis=1)
    edges = np.ceil(c/c[:, -1:]*scale).astype(np.int64)
    chosen = (edges <= draws[:,None]).sum(axis=1)
    weights = np.diff(edges,axis=1,prepend=0)
    require((chosen < lengths).all() and (weights >= 0).all() and
            (weights[np.arange(n),chosen] > 0).all(), 'Invalid action partition')
    return chosen, weights[legal].astype(np.float32)/scale


def capture(slot):
    import torch
    import turn_capture as archive
    import circuit_panels
    import list_gradient as actor
    source = archive.source
    out = Path(f'.neural/plan-features-e1232-{slot}.npz').absolute()
    require(os.environ.get('CUDA_VISIBLE_DEVICES')=='-1' and not torch.cuda.is_available()
            and not os.path.lexists(out) and out.parent.resolve(strict=True)==out.parent, 'CPU only, new file')
    # Match E1168 exactly. CPU reduction order can change action bins.
    torch.set_num_threads(5)
    exe = source.EXE.resolve(strict=True)
    actor.actor.pinned(exe,source.ACTOR)
    field = circuit_panels.study(sustain=True)
    key = field.reference()
    root = (field.source/circuit_panels.SOURCE/'bench/neural').resolve()
    sys.path.insert(0,str(root))
    import model
    import learning
    sys.path.pop(0)
    require(all(Path(m.__file__).resolve()==root/(m.__name__+'.py') for m in (model,learning)),
            'Unexpected policy code')
    prior = source.read(archive.BASE,archive.PIN)
    course,jobs,registration = source.inputs()
    records = source.metadata(course,jobs)
    source.validate(records,registration,prior)
    name,lane,_,_,work,moves,evidence = jobs[slot]
    item = records[slot]
    raw = source._bind(actor.parents,cache=source.study)(course)[name,lane]
    net,state = model.load(BytesIO(raw),torch.load(BytesIO(raw),map_location='cpu',
                                                  weights_only=True)['schema'],torch.device('cpu'))
    require(state['metadata']['teacher_free'] is True and getattr(net,'runner_projection',None) is None and
            state['config']==dict(width=192,depth=3,mechanics=True) and net.width==192, 'Wrong parent')
    print('Verified parent',name,lane,item['parent'],flush=True)
    histories = actor.replay(exe,work,moves,evidence,archive.SIZE)
    games = actor.capture(model,learning,net.eval(),histories,evidence)
    print('Replayed',len(games),'games',flush=True)
    rows = []
    with torch.inference_mode():
        head = net.policy[:-1]
        for i,(g,hist) in enumerate(zip(games,histories,strict=True)):
            check = source.measure(g,item['seed'],item['deal'],i)
            require(np.array_equal(check,prior[slot,i]), f'Changed draw statistics in game {i}, diff={check-prior[slot,i]}')
            s = np.stack([r[4:52] for r in hist])
            lengths = g.lengths.numpy()
            use = main_menu(s) & (lengths > 1)
            where = np.flatnonzero(use)
            if not len(where):
                continue
            at = np.repeat(use,lengths)
            z = head(g.readout[at]).contiguous()
            f = g.logits.numpy()[at]
            require(z.shape==(len(f),192) and torch.isfinite(z).all() and
                    np.allclose(net.policy[-1](z)[:,1].numpy(), f, atol=2e-5, rtol=1e-5),
                    'Changed move projection')
            choice,prob = partition(f,lengths[use],source.draws(item['seed'],item['deal'],i,len(hist))[use])
            rows.append(dict(game=np.full(len(where),i), turn=s[use,2], step=where, n=lengths[use],
                             selected=choice, logged=g.chosen.numpy()[use], mass=prob,
                             feature=z.half().numpy(), advantage=g.gae.numpy()[use],
                             terminal=g.terminal.numpy()[use]))
    require(field.reference()==key and len(games)==archive.SIZE, 'Incomplete archive')
    actor.actor.pinned(exe,source.ACTOR)
    arrays = {k:np.concatenate([r[k] for r in rows]) for k in rows[0]}
    require(all(np.isfinite(x).all() for x in arrays.values()), 'Nonfinite inputs')
    with out.open('xb') as fp:
        np.savez_compressed(fp,meta=json.dumps(dict(slot=slot,registration=registration,parent=item['parent'],
                                                 archive=archive.PIN)),**arrays)
    print('Main decisions',len(arrays['n']),'moves',len(arrays['mass']),
          'draw mismatch',np.count_nonzero(arrays['logged']!=arrays['selected']),
          'digest',sha256(out.read_bytes()).hexdigest(),flush=True)


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('slot',type=int,choices=range(4))
    capture(**vars(cli.parse_args()))
