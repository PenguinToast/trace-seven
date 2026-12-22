"""E1475. Reconstruct two verified Runner histories after the same opening.

CPU rehearsal on E1342. Preserve the live training package and both seeds.
Only the actual policy output supplies a baseline, old likelihood and memory.
"""
from dataclasses import dataclass
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace

import numpy as np
import torch

sys.path.insert(0,str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_batch
import fork_grouped
import fork_wire
from plan_features import main_menu
from span_window import _bind

pilot = fork_batch.pilot
EXE = Path(__file__).resolve().parents[1]/'rust/target/fork-e1341/release/trace7-sim.exe'
PIN = '9465b621b9def0f578bbcb082ec382c9e1f0da31c87041f4f694017fd8ba695c'


@dataclass(frozen=True)
class Line:
    rows: list
    behavior: list
    root: int
    end: float

    def targets(self):
        """Index strictly later voluntary mains. Keep non-main rows for memory."""
        require(0 <= self.root < len(self.rows) == len(self.behavior) and -1 <= self.end <= 1,
                'Incomplete Runner history')
        turn = int(self.rows[self.root][6])
        last = turn
        for j in range(self.root,len(self.rows)):
            row = self.rows[j]
            old, value, hidden = self.behavior[j]
            require(row[4] == 1 and 0 <= row[2] < row[1] and last <= row[6]
                    and np.isfinite(old) and old <= 0 and -1 <= value <= 1
                    and hidden.ndim == 1 and np.isfinite(hidden).all(), 'Bad branch history')
            last = int(row[6])
            eligible = row[1] > 1 and main_menu(row[4:52])
            if j == self.root:
                require(eligible, 'Wrong fork point')
            elif eligible:
                require(last < turn+2, 'Crossed the bootstrap')
                yield j, self.end-value


def split(seq, k, pair, live_end, extra_end, frames, cut):
    """Use the original PPO block boundaries, even for the new branch."""
    turn = int(seq.rows[k][6])
    require(seq.rows[k][2] == pair.live and pair.live != pair.extra and seq.behavior[k][0] == pair.old[0],
            'Wrong opening or likelihood')
    stop = next((j for j in range(k+1,len(seq.rows)) if seq.rows[j][1] > 1
                 and seq.rows[j][6] >= turn+2 and main_menu(seq.rows[j][4:52])),len(seq.rows))
    require(live_end == (seq.result if stop == len(seq.rows) else seq.behavior[stop][1]),
            'Wrong live endpoint')
    real = Line(seq.rows[:stop],seq.behavior[:stop],k,live_end)
    chosen = seq.rows[k].copy()
    chosen[2] = pair.extra
    rows = [*seq.rows[:k],chosen]
    behavior = [*seq.behavior[:k],(pair.old[1],*seq.behavior[k][1:])]
    suffix = cut['choices'][cut['root']+1:]
    require(cut['end'] in fork_wire.ENDS and pair.extra == cut['move'] == cut['choices'][cut['root']]
            and len(frames) == len(suffix)+int(cut['end']=='bootstrap'), 'Wrong branch length')
    for pick,(row,action,info) in zip(suffix,frames[:len(suffix)],strict=True):
        require(pick == action and row[2] == -1 and row[4] in (0,1), 'Changed reply')
        if row[4] == 1:
            item = row.copy()
            item[2] = action
            rows.append(item)
            behavior.append(info)
    if cut['end'] == 'bootstrap':
        final,action,info = frames[-1]
        require(action is None and final[1] > 1 and main_menu(final[4:52]) and final[6] >= turn+2
                and info[1] == extra_end, 'Missing final forecast')
    else:
        require(extra_end == (1. if cut['end']=='runner' else -1.), 'Wrong terminal')
    return real,Line(rows,behavior,k,extra_end)


class Recorder:
    """Observe fork_batch's existing CPU forward and sampled replies in lockstep."""
    def __init__(self,exe,work):
        self.exe,self.work = exe,work
        self.current = None
        self.frames = {}

    def forward(self,*args,**kwargs):
        actor = pilot.base.Forward(*args,**kwargs)

        def step(rows,*,bf16):
            require(not bf16 and self.current is None, 'Expected one CPU forward per frame')
            result = actor.step(rows,bf16=False)
            logits,values,hidden,_ = result
            self.current = rows,logits.float().log_softmax(-1),values,hidden
            return result

        return SimpleNamespace(_history=actor._history,step=step)

    def drive(self,plans,answer):
        self.frames = {p.deal:[] for p in plans}

        def record(rows,pending):
            replies = answer(rows,pending)
            observed,logp,values,hidden = self.current
            require(observed is rows and len(rows) == len(hidden), 'Wrong policy frame')
            self.current = None
            for j,item in enumerate(rows):
                i = item['i']
                move = replies.get(i)
                old = float(logp[j,move]) if move is not None else None
                info = old,float(values[j]),hidden[j].numpy().copy()
                self.frames[i].append((pilot.raw(item).copy(),move,info))
            return replies

        return fork_wire.drive(self.exe,self.work,plans,record)

    @torch.inference_mode()
    def collect(self,net,live):
        local = SimpleNamespace(raw=pilot.raw,base=SimpleNamespace(Forward=self.forward))
        attempt = _bind(fork_batch.attempt.__wrapped__,pilot=local)
        ids = [i for i,r in enumerate(live['data']) if 'tick' in r]
        values,cuts,seen = attempt(net,live,ids,self.drive,bf16=False,graphs=None)
        require(self.current is None and seen == sum(map(len,self.frames.values())), 'Incomplete capture')
        for cut in cuts:
            i = cut['deal']
            root = live['data'][i]
            require(cut['root'] == root['tick'] and cut['choices'][:cut['root']] == live['trace'][i][:root['tick']]
                    and root['prefix'] == cut['opening'], 'Different prefix')
            h = root['observed'].copy()
            h.update(cut['move'].to_bytes(4,'little'))
            for row,move,_ in self.frames[i]:
                h.update(row.nbytes.to_bytes(4,'little'))
                h.update(row)
                if move is not None:
                    h.update(move.to_bytes(4,'little'))
            require(h.hexdigest() == cut['digest'], 'Captured bytes differ from verified trajectory')
        return values,cuts


def capture():
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and pilot.base.pin(EXE) == PIN, 'Expected pinned branch actor and CPU')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1342)
    os.environ['TRACE7_POLICY_THREADS'] = '1'
    net,stamp,spec,_,_ = pilot.trial.load(0)
    spec.update(games=pilot.N,parallel=pilot.N,pairs=spec['pairs'][:pilot.N])
    primary = fork_batch.Capture(pilot.N)
    with TemporaryDirectory() as tmp:
        work = Path(tmp)/'work.json'
        pilot.base.save(work,spec)
        live = pilot.rollout(net,work,spec['seed'],record=primary.append)
        primary.credit(live)
        recorded = Recorder(EXE,work)
        values,cuts = recorded.collect(net,live)
    require(sha256(json.dumps(live['digests']).encode()).hexdigest() == fork_grouped.epoch.LIVE
            and sha256(json.dumps(cuts,sort_keys=True).encode()).hexdigest() == fork_grouped.CUTS
            and pilot.base.pin(EXE) == PIN and pilot.base.pin(pilot.base.source.EXE) == stamp['actor'],
            'Different audited fixture')
    selected = primary.align(live,values)
    branches = []
    for (seq,k,pair,end),cut in zip(selected,cuts,strict=True):
        i = cut['deal']
        require(primary.sequences[2*i+1] is seq and i == len(branches), 'Different Runner')
        lines = split(seq,k,pair,live['data'][i]['future'],end,recorded.frames[i],cut)
        branches.append((pair.mass,*lines))
    require(len(branches) == pilot.N, 'Incomplete fixture')
    return net,primary.sequences,selected,branches


def counts(branches):
    result = []
    for mass,live,extra in branches:
        def summary(line):
            turns = [int(line.rows[j][6]-line.rows[line.root][6]) for j,_ in line.targets()]
            return [len(line.rows)-line.root-1,turns.count(0),turns.count(1)]
        result.append(dict(mass=mass,live=summary(live),extra=summary(extra)))
    return result


if __name__ == '__main__':
    print(json.dumps(counts(capture()[-1]),sort_keys=True))
