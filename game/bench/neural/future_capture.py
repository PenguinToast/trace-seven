"""E906. Replay the first E859 self-play update under its frozen FP32 parent.

Run from the trusted operator game directory with --capture ATTEMPT on CPU.
Each output is a temporary table for future_signal.py. Do not feed it to PPO.
The full wire transcripts and final outcomes are verified before inference.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import ModuleType

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import future_menu
from future_objective import require
import future_smoke
from native_replay import replay
import relay_referee
import relay_results

BASE = Path('.neural/forecast-e906')
EXE = Path('.neural/listener-e869/debug/trace7-sim.exe')
SIM = '9117b6ac0b308e54e1adbb1a4eedc527e7cfd9f7ed06d0200621e59ac84a7e47'
MODEL = '60f628a2c4d560bf8e889cc70c0f9ad451c465c2034b1394d9418f2f002457fb'
SLOTS = (('relay-a', 'lane0'), ('relay-b', 'lane1'))


def read(pin, path):
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed input '+str(path))
    return raw


def verified(entry):
    proof, data, moves, checked = entry
    traces = [[] for _ in range(864)]
    cursors = [iter(seq) for seq in moves]

    def observe(batch):
        for item in batch:
            row = np.frombuffer(item['row'], dtype='<i2')
            board, actions, choice, reward, seat = map(int, row[:5])
            require((choice, reward) == (-1, 0) and item['side'] == future_menu.SIDES[seat]
                    and actions and len(row) == 52+33*board+36*actions
                    and (row[-board:] == -1).all(), 'Unexpected visible row')
            clean = row.copy()
            answer = next(cursors[item['i']])
            require(0 <= answer < actions, 'Illegal archived choice')
            clean[2] = answer
            traces[2*item['i']+seat].append(clean)

    require(proof['counts']['recovered'] == 0, 'Expected an unchanged opening')
    read(SIM, EXE)
    with TemporaryDirectory() as tmp:
        path = Path(tmp)/'batch.json'
        path.write_bytes(data)
        path.with_suffix('.choices.json').write_text(json.dumps(moves))
        path.with_suffix('.audit.json').write_text(json.dumps(dict(checked=checked, replayed=[], disputed={})))
        report = replay(path, EXE, observe=observe)
    require(report['complete'] == 432 and report['rows'] == proof['counts']['rows']
            and report['steps'] == proof['counts']['steps'] and all(traces), 'Incomplete replay')
    require(all(next(cur, None) is None for cur in cursors), 'Trailing moves')
    return traces


def model(pin):
    module = ModuleType('frozen_e859')
    module.__file__ = str((future_smoke.SOURCE/'model.py').resolve())
    raw = read(MODEL, future_smoke.SOURCE/'model.py')
    exec(compile(raw, 'model.py', 'exec'), vars(module))
    saved = torch.load(BytesIO(read(pin, future_smoke.ROOT/'weights'/(pin+'.pt'))),
                       map_location='cpu', weights_only=True)
    require(saved['metadata']['teacher_free'] is True and saved['config'] ==
            dict(width=192, depth=3, mechanics=True), 'Wrong policy')
    net = module.Policy(saved['schema'], **saved['config'])
    net.load_state_dict(saved['model'])
    return module, net.eval()


def targets(trace):
    """Index future voluntary rows before chopping into recurrent blocks."""
    voluntary = [i for i, row in enumerate(trace) if row[1] > 1]
    masks = np.zeros((len(voluntary), future_menu.KINDS), dtype=np.int16)
    for i, index in enumerate(voluntary):
        row = trace[index]
        start = 52 + 32*int(row[0])
        kinds = row[start+1:start+36*int(row[1]):36]
        require((kinds > 0).all() and (kinds < future_menu.KINDS).all(), 'Invalid action kind')
        masks[i, kinds] = 1
    h = len(future_menu.WEIGHTS)
    n = max(0, len(voluntary)-h)
    delta = -future_menu.TOTAL*masks[:n]
    for j, w in enumerate(future_menu.WEIGHTS, 1):
        delta += w*masks[j:j+n]
    return np.array(voluntary[:n], dtype=np.int64), delta


@torch.inference_mode()
def capture(traces, pin):
    module, net = model(pin)
    # Contiguous blocks preserve GRU history. Padding occurs only AFTER
    # a seat's last action, so its ending memory cannot affect another row.
    memories = torch.zeros(len(traces), 192)
    store = {}
    result = {k: [] for k in ('game', 'side', 'chosen', 'mean', 'change')}
    answers = [targets(t) for t in traces[:860]]
    length = 16

    def hook(_, args, output):
        store['readout'] = output

    with net.readout.register_forward_hook(hook):
        for i in range(0, max(map(len, traces[:860])), length):
            ids = [j for j, trace in enumerate(traces[:860]) if i < len(trace)]
            if i % 256 == 0:
                print('Recurrent block', i, len(ids), flush=True)
            for k in range(0, len(ids), 32):
                group = ids[k:k+32]
                packed, take = [], []
                for j in group:
                    seq = traces[j][i:i+length]
                    loc, delta = answers[j]
                    for p in np.nonzero((loc >= i) & (loc < i+length))[0]:
                        take.append(len(packed)+loc[p]-i)
                        result['game'].append(j//2)
                        result['side'].append(j%2)
                        result['change'].append(delta[p])
                    packed.extend(seq)
                    packed.extend([seq[-1]]*(length-len(seq)))
                inputs = module.batch_rows(packed, 'cpu', net.spec)
                logits, _, _, final = net(*inputs, hidden=memories[group], compute_belief=False)
                memories[group] = final
                features = store.pop('readout')
                if take:
                    action = [int(packed[t][2]) for t in take]
                    chosen = features[take, action]
                    expected = (logits[take].softmax(-1)[:, None] @ features[take]).squeeze(1)
                    result['chosen'].append(chosen.numpy())
                    result['mean'].append(expected.numpy())
    return {k: np.concatenate(v) if k in ('mean', 'chosen') else np.asarray(v) for k, v in result.items()}


def main(attempt):
    torch.set_num_threads(4)
    require(not torch.cuda.is_available(), 'Run with CUDA hidden')
    attempt = attempt.absolute()
    require(attempt.parent == relay_results.plan.TARGET.absolute() and
            attempt.resolve(strict=True) == attempt, 'Unexpected relay attempt')
    _, course, _ = relay_results._inputs(attempt)
    inputs = relay_referee.accepted(attempt, 0)
    BASE.mkdir(exist_ok=True)
    require(BASE.resolve(strict=True) == BASE.absolute(), 'Unexpected table directory')
    for job, lane in SLOTS:
        target = BASE/(job+'.npz')
        require(not target.exists(), 'Existing E906 result')
        parent = course.parents[job][lane]
        require(parent['rate'] == 3e-6, 'Expected both lower-rate Scratch parents')
        entry, = [r for r in inputs if r[0]['job'] == job and r[0]['update'] == lane+'/0000']
        print(job, lane, entry[0], flush=True)
        values = capture(verified(entry), parent['checkpoint'])
        require(all(np.isfinite(x).all() and len(x) == len(values['game']) for x in values.values()),
                'Non-finite or incomplete table')
        with target.open('xb') as handle:
            np.savez(handle, **values, parent=parent['checkpoint'], marker=entry[0]['marker'])
        print(job, len(values['game']), sha256(target.read_bytes()).hexdigest(), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--capture', type=Path, required=True)
    main(cli.parse_args().capture)
