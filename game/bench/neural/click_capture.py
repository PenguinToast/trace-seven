"""E1272. Reconstruct ordinary Runner openings without rerolling a choice.

From operator game/ with CUDA hidden, use click_capture.py OUTPUT.npz.
Keep only chronological chosen kinds and first-main seat-visible features.
Recheck the native history against the archived independent referee and
reproduce all four E1168 policy measurements before publication.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import os
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_panels
import list_gradient as actor
import turn_capture as archive
from checkpoint_window import regular, require
from plan_features import main_menu


@torch.inference_mode()
def opening(history, game, i, offset, net):
    states = np.stack([r[4:52] for r in history])
    n = game.lengths.numpy()
    active = np.flatnonzero(main_menu(states) & (n > 1))
    turns = states[active, 2]
    require((states[:, 0] == 1).all() and (np.diff(turns) >= 0).all(), 'Invalid history')
    roots = active[np.flatnonzero(np.diff(turns, prepend=-1))] if len(active) else active
    kinds = []
    for j in active:
        row = history[j]
        b, a, choice = map(int, row[:3])
        require(b > 0 and 1 < a == n[j] and 0 <= choice < a and choice == game.chosen[j].item()
                and row.size == 52+33*b+36*a, 'Malformed main decision')
        kinds.append(int(row[52+32*b+36*choice+1]))
    events = np.column_stack((active+offset, np.full(len(active), i), turns, kinds)).astype(np.int64)
    start = n.cumsum()-n
    projected = net.policy[:-1](game.readout)
    require(projected.shape == game.readout.shape and torch.allclose(
        net.policy[-1](projected)[:, 1], game.logits, atol=2e-5, rtol=1e-5), 'Wrong projection')
    vectors = torch.cat((game.readout, projected), dim=1)
    selected = vectors[start[roots]+game.chosen.numpy()[roots]]
    mean = torch.empty_like(selected)
    for k, j in enumerate(roots):
        sl = slice(start[j], start[j]+n[j])
        mean[k] = game.logits[sl].softmax(0) @ vectors[sl]
    return events, roots+offset, selected.numpy(), mean.numpy()


def capture(out):
    source = archive.source
    out = out.absolute()
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and out.parent == Path('.neural').resolve(strict=True)
            and not os.path.lexists(out) and out.suffix == '.npz', 'Use CPU and a new capture')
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
            'Wrong scorer')
    prior = source.read(archive.BASE, archive.PIN)
    course, jobs, registration = source.inputs()
    records = source.metadata(course, jobs)
    source.validate(records, registration, prior)
    parents = source._bind(actor.parents, cache=source.study)(course)
    result = dict(archive=archive.PIN, registration=registration)
    for slot, (item, job) in enumerate(zip(records, jobs, strict=True)):
        name, lane, _, _, work, moves, evidence = job
        raw = parents[name, lane]
        schema = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['schema']
        net, state = model.load(BytesIO(raw), schema, torch.device('cpu'))
        require(state['metadata']['teacher_free'] is True and net.width == 192
                and state['config'] == dict(width=192, depth=3, mechanics=True), 'Changed parent')
        print('Replaying', name, lane, flush=True)
        histories = actor.replay(exe, work, moves, evidence, archive.SIZE)
        games = actor.capture(model, learning, net.eval(), histories, evidence)
        parts, offset = [], 0
        for i, (history, game) in enumerate(zip(histories, games, strict=True)):
            check = source.measure(game, item['seed'], item['deal'], i)
            require(np.array_equal(check, prior[slot, i]),
                    f'Changed E1168 policy in {slot}/{i}, difference {check-prior[slot,i]}')
            parts.append(opening(history, game, i, offset, net))
            offset += len(history)
        require(len(parts) == archive.SIZE, 'Missing training games')
        for index, label in enumerate(('events', 'roots', 'selected', 'mean')):
            value = np.concatenate([row[index] for row in parts])
            require(np.isfinite(value).all(), 'Nonfinite capture')
            result[label+str(slot)] = value
        print('Verified', slot, len(result['events'+str(slot)]), len(result['roots'+str(slot)]), flush=True)
        del games, histories, net, state
    actor.actor.pinned(exe, source.ACTOR)
    require(key == field.reference(), 'Changed scorer')
    with out.open('xb') as dest:
        np.savez_compressed(dest, **result)
    print(sha256(regular(out).read_bytes()).hexdigest(), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('out', type=Path)
    capture(cli.parse_args().out)
