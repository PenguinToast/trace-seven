"""E1052. Freeze voluntary Runner main menus from the four E1027 starting policies.

Run from the operator game directory with CUDA disabled, using Python -IB.
The replay checks all 432 games per lane against the independent referee.
Only ordinary games contribute. Never keep hidden labels, actions chosen or outcomes.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import list_gradient as source
from dual_report import require
from play_prior import CARDS


ACTOR = '2bb221865bd126417e101e5efe21d6c6cf880abe4349015e7c6910909945ac32'


@torch.inference_mode()
def capture(model, net, histories):
    """Preserve each complete Runner history, including forced choices."""
    order = sorted(range(len(histories)), key=lambda i: len(histories[i]))
    counts = np.array([sum(int(r[1]) > 1 for r in hist) for hist in histories], dtype=np.int32)
    data = []
    for first in range(0, len(order), 24):
        ids = order[first:first+24]
        memory = torch.zeros(len(ids), net.width)
        for start in range(0, len(histories[ids[-1]]), 16):
            active = [j for j, i in enumerate(ids) if len(histories[i]) > start]
            parts = [histories[ids[j]][start:start+16] for j in active]
            rows = [r for part in parts for r in part+[part[-1]]*(16-len(part))]
            state, board, actions = model.batch_rows(rows, net.device, net.spec)
            require((state[:, 0] == 1).all(), 'Wrong seat')
            logits, _, _, final = net(state, board, actions, memory[active], compute_belief=False)
            memory[active] = final
            valid = actions[..., 1] != 0
            widths = valid.sum(1)
            require(torch.equal(logits.isfinite(), valid)
                    and widths.tolist() == [int(r[1]) for r in rows], 'Wrong menu widths')
            real = torch.arange(16)[None] < torch.tensor([len(p) for p in parts])[:, None]
            main = (real.flatten() & (state[:, 1] == 1) & (state[:, 3] == 2)
                    & (state[:, 24] == 0) & (widths > 1))
            if main.any():
                keep = main[:, None] & valid
                deal = torch.tensor([ids[j] for j in active]).repeat_interleave(16)
                data.append((deal[main], widths[main], actions[..., 0][keep], actions[..., 1][keep], logits[keep]))
    fields = ('deal', 'width', 'card', 'kind', 'logits')
    arrays = {k: torch.cat(batch).numpy() for k, batch in zip(fields, zip(*data, strict=True), strict=True)}
    for k in fields[:-1]:
        x = arrays[k]
        require(0 <= x.min() and x.max() < 32768, 'Invalid public menu')
        arrays[k] = x.astype(np.int16)
    return dict(arrays, counts=counts)


def run(attempt, exe, out):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(),
            'Expected a CPU-only capture')
    require(out.parent == Path('.neural').resolve(strict=True) and out.suffix == '.npz'
            and not os.path.lexists(out), 'Supply a fresh capture path under .neural')
    torch.set_num_threads(5)
    source.actor.pinned(exe, ACTOR)
    field = source.circuit_panels.study(cache=True)
    key = field.reference()
    root = (field.source/source.circuit_panels.SOURCE/'bench/neural').resolve()
    sys.path.insert(0, str(root))
    import model
    sys.path.pop(0)
    require(Path(model.__file__).resolve() == root/'model.py', 'Wrong frozen model source')
    course, selected, pairs = source.sources(attempt)
    raw = source.parents(course)
    catalogue = Path('.neural/coverage-e652/cards.json').read_bytes()
    require(sha256(catalogue).hexdigest() == CARDS, 'Changed E652 public catalogue')
    cards = sorted(json.loads(catalogue))
    ids = [c[0] for c in cards]
    runner = np.array([False] + [c[3] == 'runner' and c[2] != 'identity' for c in cards])
    records, tables = [], {}
    for slot, (name, lane, archive, marker, work, moves, evidence) in enumerate(selected):
        start = perf_counter()
        data = raw[name, lane]
        state = torch.load(BytesIO(data), map_location='cpu', weights_only=True)
        require(state['metadata']['teacher_free'] is True
                and state['schema']['profile'] == 'manual-compact-9-pass'
                and list(state['schema']['cardIds']) == ids
                and state['config'] == dict(width=192, depth=3, mechanics=True), 'Wrong parent')
        net, _ = model.load(BytesIO(data), state['schema'], torch.device('cpu'))
        histories = source.replay(exe, work, moves, evidence, source.ORDINARY)
        table = capture(model, net.eval(), histories)
        require(runner[table['card'][table['kind'] == 4]].all(), 'Unexpected Runner play design')
        record = dict(job=name, lane=lane, archive=archive, marker=marker, parent=sha256(data).hexdigest(),
                      rows=sum(map(len, histories)), voluntary=int(table['counts'].sum()), main=len(table['deal']))
        print(json.dumps(dict(record, seconds=round(perf_counter()-start, 2))), flush=True)
        tables.update({str(slot)+'_'+k: v for k, v in table.items()})
        records.append(record)
        del histories, net, state, _
    require(key == field.reference(), 'Scorer changed during capture')
    source.actor.pinned(exe, ACTOR)
    with out.open('xb') as dest:
        np.savez_compressed(dest, pairs=json.dumps(pairs), records=json.dumps(records), actor=ACTOR, **tables)
    print('bytes', out.stat().st_size, 'sha256', sha256(out.read_bytes()).hexdigest())


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--exe', type=Path, required=True)
    cli.add_argument('--out', type=Path, required=True)
    args = cli.parse_args()
    run(args.attempt.absolute(), args.exe.resolve(strict=True), args.out.absolute())
