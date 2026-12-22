"""E1483. Separate changing the subset of openings from changing its BF16 batches.

Use the E1481 temporary learner environment. Replay both batch shapes once
to recover deleted states, then train each mask with its full-batch forecasts.
"""
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import torch

sys.path.insert(0,str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_sparse_cuda as bench
from span_window import _bind

trial = bench.trial
CHECKS = {
    'full': ('7f32348a20bb6c4b935b290f964785f3bb1714d9b857bcd206fc8ff162d1bc8f',
              'feda828ef36273647fa9c34afbe7de3209992099b10f36dd6f2fe38d3f377ba2'),
    'mass': ('cf384631167f8c5b86bec04ede7f2db5f66ce2e3960725126bacfa04429c0c86',
              'fa0df50d2fadc497dff152986a95ae65fd9256cbdf91f9970515b057be42badd'),
    'random': ('ccfaf55d043b79981768a77b51f50a3e6a597d250fd217a4306e23b16ef3854a',
                'cc6cabd97733465857d889cd7fbc494ba5a320f287b692ac8001022d9f519454'),
    'distance': ('b810ee72b92163d3585be972ef2643eac7277e973bc0e06213e0d2c0dc111844',
                  '1eb977f26740b3b72ef24b618de06965171a34eaf93f2b17bdcacd7d5172c441'),
}


def plans(net,graphs,work,live,seqs):
    data = {}
    with bench.fork_session.Session(6) as session:
        for arm in bench.ARMS:
            ids = bench.choose(arm,live,net,seqs)
            partial = bench.fork_selective.subset(live,ids)
            values,cuts,cost = bench.fork_session.supplement(
                session,net,bench.EXE,work,partial,bf16=True,graphs=graphs)
            require(not cost['replayed'] and ids == list(values) == [c['deal'] for c in cuts],
                    'Unexpected repairs or coverage')
            if arm == 'full':
                bench.fixture(work,cuts)
                base = bench.fork_update.stage(seqs,bench.fork_arena.align(live,seqs,values))
                original = {c['deal']:c for c in cuts}
            digest = bench.check(live,seqs,ids,values,base)
            require(digest == CHECKS[arm][0],'Different E1481 allocation or targets')
            data[arm] = ids,values,digest
            if arm == 'full':
                continue
            # Same eligibility, choices, credit and weights. Replace only
            # the forecast column of the selected openings in this arm.
            fixed = {i:data['full'][1][i] for i in ids}
            pin = bench.check(live,seqs,ids,fixed,base)
            data[arm+'_fixed'] = ids,fixed,pin
            shift = {i:(values[i]-fixed[i])**2 for i in ids}
            changed = [c['deal'] for c in cuts if c['choices'] != original[c['deal']]['choices']]
            require(sum(shift.values())>0,'No forecast difference')
            trial.emit(arm=arm,fixed=pin,different=len(changed),
                       changed_ending=sum(c['end']!=original[c['deal']]['end'] for c in cuts),
                       squared_share=sum(shift[i] for i in changed)/sum(shift.values()))
    return data


def attribution(single,full,fixed,actual):
    """Break total squared discrepancy into a mask, a layout and their cross term."""
    target = full-single
    scale = target.dot(target)
    require(scale>0,'No reference update')
    mask,batch = fixed-full,actual-fixed
    parts = torch.stack((mask.dot(mask),batch.dot(batch),2*mask.dot(batch)))/scale
    require(torch.isfinite(parts).all(),'Nonfinite comparison')
    torch.testing.assert_close(parts.sum(),(actual-full).square().sum()/scale)
    return dict(fixed=bench.deviation(single,full,fixed),
                batch_over_reference=float(parts[1].sqrt()),
                squared=parts.tolist())


def compare(folder,raw,seqs,proof,live,batches):
    completed = _bind(bench.updates,ARMS=tuple(batches))(folder,raw,seqs,proof,live,batches)
    for arm in bench.ARMS[1:]:
        require(completed[arm]['digest']==CHECKS[arm][1],'Different actual learner')
        trial.emit(measure=arm,**{field:attribution(*[completed[k][field] for k in
            ('single','full',arm+'_fixed',arm)]) for field in ('step','odds')})


if __name__ == '__main__':
    require(os.name == 'nt' and os.environ.get('CUBLAS_WORKSPACE_CONFIG') == ':4096:8',
            'Use the E1365 Windows environment')
    with trial.device_lock(), TemporaryDirectory(dir=Path('.neural').absolute()) as tmp:
        _bind(bench.run,run_lines=plans,updates=compare)(Path(tmp))
