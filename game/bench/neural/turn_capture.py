"""E1173. Capture the public clock and Runner forecasts on the E1168 training deals.

Run from operator game/ with CUDA hidden. Each device argument selects one
pair of archived learners on CPU. Reuse the two small arrays for all scoring.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys
from types import SimpleNamespace

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular
from dual_report import require
import draw_slope as source

BASE = Path('.neural/draw-e1168.npz')
PIN = '7c1317f67ef11e0c454ffd1d7db3cd2d03116ea4d4e41a44239f8f3e7aaf1ad4'
COHORT = dict(actor=source.ACTOR, pairs=source.PAIRS, evidence=PIN,
              study='E1173', turn=['turn', 'active_runner'], seat='runner', options='multiple')
SIZE = source.ORDINARY


def validate(rows, device, counts):
    require(type(device) is int and device in (0, 1) and set(rows) == {'values', 'turns', 'ends', 'winners'},
            'Expected one pair of learners')
    values, turns, ends, winners = (rows[k] for k in ('values', 'turns', 'ends', 'winners'))
    lengths = counts[device*2:device*2+2].reshape(-1)
    require(ends.shape == winners.shape == lengths.shape == (2*SIZE,) and ends.dtype == np.int64
            and winners.dtype == np.int8 and np.isin(winners, [-1, 1]).all()
            and (lengths > 0).all() and np.array_equal(ends, lengths.cumsum())
            and values.dtype == np.float32 and values.shape == (ends[-1],)
            and np.isfinite(values).all() and (np.abs(values) <= 1).all()
            and turns.dtype == np.int16 and turns.shape == (ends[-1], 2)
            and (turns[:, 0] >= 0).all() and np.isin(turns[:, 1], [0, 1]).all(),
            'Invalid forecast, turn or registration coverage')
    start = 0
    for end, winner in zip(ends, winners, strict=True):
        t = turns[start:end]
        require((t[1:, 0] >= t[:-1, 0]).all(), 'Decreasing public turn')
        yield values[start:end], int(winner), t
        start = end


def capture(device, out):
    import torch
    import list_gradient as actor
    import circuit_panels
    out = out.absolute()
    require(type(device) is int and device in (0, 1) and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1'
            and not torch.cuda.is_available() and out.parent == Path('.neural').resolve(strict=True)
            and not os.path.lexists(out) and out.suffix == '.npz', 'Use CPU and a new output')
    torch.set_num_threads(5)
    exe = source.EXE.resolve(strict=True)
    actor.actor.pinned(exe, source.ACTOR)
    field = circuit_panels.study(sustain=True)
    key = field.reference()
    root = (field.source/circuit_panels.SOURCE/'bench/neural').resolve()
    sys.path.insert(0, str(root))
    import model
    import learning
    sys.path.pop(0)
    require(all(Path(m.__file__).resolve() == root/(m.__name__+'.py') for m in (model, learning)),
            'Wrong frozen scorer')
    prior = source.read(BASE, PIN)
    course, jobs, registration = source.inputs()
    records = source.metadata(course, jobs)
    source.validate(records, registration, prior)
    raw = source._bind(actor.parents, cache=source.study)(course)
    forecasts, turns, labels = [], [], []
    for slot in range(2*device, 2*device+2):
        name, lane, _, _, work, moves, evidence = jobs[slot]
        record = records[slot]
        data = raw[name, lane]
        state = torch.load(BytesIO(data), map_location='cpu', weights_only=True)
        require(state['metadata']['teacher_free'] is True and state['schema']['profile'] == 'manual-compact-9-pass'
                and state['config'] == dict(width=192, depth=3, mechanics=True), 'Unexpected training policy')
        net, _ = model.load(BytesIO(data), state['schema'], torch.device('cpu'))
        histories = actor.replay(exe, work, moves, evidence, SIZE)
        # Keep exact pre-action FP32 values prior to subtracting from the sign.
        # Capture them after each complete recurrent pass, retaining singleton inputs.
        predictions = {}
        def remember(history, outcome, behavior):
            require(id(history) not in predictions, 'Duplicate Runner history')
            predictions[id(history)] = np.asarray([v for _, v, _ in behavior], np.float32)
            return learning.Sequence(history, outcome, behavior)
        reader = SimpleNamespace(Sequence=remember, credit=learning.credit)
        games = actor.capture(model, reader, net.eval(), histories, evidence)
        for i, (g, rows) in enumerate(zip(games, histories, strict=True)):
            x = source.measure(g, record['seed'], record['deal'], i)
            require(np.array_equal(x, prior[slot, i]), 'Changed E1168 draw replay')
            value = predictions.pop(id(rows))
            win = 1 if evidence[i]['winner'] == 'runner' else -1
            live = g.lengths.numpy() > 1
            require(np.array_equal(win-value, g.terminal.numpy()) and all(r[4] == 1 for r in rows),
                    'Mixed value or seat evidence')
            forecasts.append(value[live])
            turns.append(np.asarray([(r[6], r[5]) for r in rows if r[1] > 1], np.int16))
            labels.append(win)
        require(not predictions, 'Unmatched histories')
        print('matched', name, lane, len(games), sum(len(v) for v in forecasts[-SIZE:]), flush=True)
        del net, histories, games, state
    rows = dict(values=np.concatenate(forecasts), turns=np.concatenate(turns),
                winners=np.asarray(labels, np.int8), ends=np.cumsum(list(map(len, forecasts)), dtype=np.int64))
    list(validate(rows, device, prior[..., source.COUNT].sum(2)))
    actor.actor.pinned(exe, source.ACTOR)
    require(field.reference() == key, 'Changed frozen model code')
    with out.open('xb') as f:
        np.savez_compressed(f, cohort=json.dumps(COHORT), device=device, **rows)
    print('sha256', sha256(out.read_bytes()).hexdigest(), flush=True)


def score(inputs):
    import turn_innovation as study
    counts = source.read(BASE, PIN)[..., source.COUNT].sum(2)
    result = []
    require(len(inputs) == 2, 'Both capture pins are required')
    for device, (path, pin) in enumerate(inputs):
        raw = regular(path.absolute()).read_bytes()
        require(sha256(raw).hexdigest() == pin, 'Wrong forecast digest')
        with np.load(BytesIO(raw), allow_pickle=False) as data:
            require(json.loads(str(data['cohort'])) == COHORT and int(data['device']) == device,
                    'Wrong source or order')
            rows = {k: data[k] for k in data.files if k not in ('device', 'cohort')}
        result.extend(study.summarize(*game) for game in validate(rows, device, counts))
    scores = np.stack(result).reshape(4, SIZE, len(study.FIELDS))
    return dict(inputs=[pin for _, pin in inputs], design=study.DESIGN, results=study.report(scores))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    modes = p.add_subparsers(dest='mode', required=True)
    active = modes.add_parser('capture')
    active.add_argument('device', choices=(0, 1), type=int)
    active.add_argument('out', type=Path)
    read = modes.add_parser('report')
    for name in ('a', 'b'):
        read.add_argument(name, type=Path)
        read.add_argument(name+'_sha256')
    args = p.parse_args()
    if args.mode == 'capture':
        capture(args.device, args.out)
    else:
        print(json.dumps(score([(args.a, args.a_sha256), (args.b, args.b_sha256)]),
                         allow_nan=False, sort_keys=True))
