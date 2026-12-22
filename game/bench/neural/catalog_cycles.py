"""E1473. Offline, paired policy replay of a capped training deal.

Run catalog_cycles.py on the CPU operator. No new training data or weights.
"""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_retry as retry
from catalog_retry import game, require, wide
from repeat_visits import Visits, key


def shape(row):
    """Caller has validated the compact frame with Visits.observe."""
    n = int(row[0])
    board = row[52:52+32*n].reshape(-1,32)
    options = row[52+32*n:-n].reshape(-1,36)
    # Keep multiplicity. Drop history, server and card pointers, position,
    # cost and other details. This is a stall signal, never a state identity.
    return (row[4:52].tobytes(),
            tuple(sorted(x[:2].tobytes() for x in board if x[1] != 22)),
            tuple(sorted(x[:2].tobytes() for x in options)))


class Diagnostic:
    def __init__(self, enable):
        self.precise = Visits()
        self.counts = {}
        self.extra = []
        self.enable = enable
        self.step = 0

    def observe(self, seat, row):
        original = self.precise.observe(seat, row)
        counts = self.counts.setdefault(seat, Counter())
        signal = shape(row)
        counts[signal] += 1
        extra = counts[signal] >= 16 and row[1] > 1 and not original
        if extra:
            self.extra.append(self.step)
        self.step += 1
        return original or bool(self.enable and extra)


def trial(bun, root, path, pair, net, enable):
    batch = game.batch
    ids = {v:i for i,v in enumerate(net.spec['cardIds'],1)}
    actual = batch.lists(pair, ids), pair
    draws = batch.streams([(retry.DEAL,s) for s in batch.SIDES], wide.label(retry.ROUND), None)
    rng = {(0,s):draws[retry.DEAL,s] for s in batch.SIDES}
    memory = {k:torch.zeros(net.width) for k in rng}
    seen = set()
    detector = Diagnostic(enable)
    trace = sha256()
    choices, frames = [], []
    base = ("import { openEngine, replay } from './catalog_oracle.ts';"
            "import { play } from './catalog_batch.ts';"
            f"const engine = await openEngine({json.dumps(str(root))});"
            f"const [p] = await Bun.file({json.dumps(str(path))}).json();")
    args = [bun,'--no-install','--no-env-file','-e']
    cwd = wide.HERE/'offline'
    end = None
    with subprocess.Popen([*args,base+'await play(engine,[p])'], cwd=cwd, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as proc, torch.inference_mode():
        try:
            for t in range(2401):
                packet = json.loads(proc.stdout.readline())
                if packet['results']:
                    end, = packet['results']
                    require(not packet['batch'] and end['steps'] == t + end['passes'], 'Wrong end')
                    break
                if t == 2400:
                    break
                f, = packet['batch']
                k = (0,f['side'])
                row = batch.frame(f, actual, ids, k not in seen)
                seen.add(k)
                a, _, _, memory[k] = batch.dispatch([k],[row],memory,rng,[(net,net)],1.,detector)[0]
                frames.append(key(row))
                choices.append(a)
                trace.update(row.nbytes.to_bytes(4,'little'))
                trace.update(row)
                trace.update(a.to_bytes(4,'little'))
                proc.stdin.write((json.dumps([a])+'\n').encode())
                proc.stdin.flush()
        finally:
            if end is None and proc.poll() is None:
                proc.kill()
            proc.stdin.close()
            proc.wait(timeout=30)
    if end is not None:
        require(proc.returncode == 0, 'Worker failed')
        # A single deal keeps the original /30 seed rather than a renumbered /0.
        check = base + 'const a = ' + json.dumps(choices) + """;
        const { checked } = await replay(engine, [[p.corp,p.runner]], {
          seeds:[p.seed], start: () => {
            let j = 0
            return {choose: () => a[j], observe(_g,v,i) {
              if ((v.actions.length !== 1 || v.actions[0].kind !== 'continue') && i !== a[j++])
                throw Error('Wrong choice')
            }, finish() { if (j !== a.length) throw Error('Wrong length') }}
          }
        })
        console.log(JSON.stringify(checked))"""
        checked = subprocess.check_output([*args,check],cwd=cwd,timeout=90)
        require(json.loads(checked) == [dict(end,digest=trace.hexdigest())], 'Replay mismatch')
    tail = Counter(frames[-500:])
    print(json.dumps(dict(enabled=enable, rows=len(choices), end=end, trace=trace.hexdigest(),
                          exact=detector.precise.summary(), distinct_tail=len(tail),
                          max_tail=max(tail.values()), extra=len(detector.extra),
                          first_extra=detector.extra[:1])), flush=True)
    return frames, choices, detector.extra


def run():
    bun = shutil.which('bun')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    retry.evidence()
    with TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()/wide.field.NEW
        require(wide.field.stage(root,root.name) == wide.field.EXPECTED[root.name], 'Changed engine')
        ck = wide.template()
        models = ck.load(game.command(bun,root))
        rounds, _, excluded = wide.prepare(bun,root,models)
        require(wide.recover(rounds,excluded,wide.software(bun),models,ck,retry.PARENT)
                == (retry.ROUND,1403098), 'Wrong parent')
        pair = rounds[retry.ROUND][retry.DEAL]
        path = Path(tmp)/'pair.json'
        game.store(path,[pair])
        args = bun,root,path,pair,models[2].eval()
        x,a,original = trial(*args,False)
        y,b,candidate = trial(*args,True)
        require(original[:1] == candidate[:1] and original, 'Missing or changed first activation')
        first = next((i for i,(u,v) in enumerate(zip(a,b)) if u != v), None)
        require((first is None and a == b and x == y) or
                (first is not None and first >= original[0] and x[:first+1] == y[:first+1]),
                'Changed common prefix')
        print('First different choice (zero based)',first)


if __name__ == '__main__':
    run()
