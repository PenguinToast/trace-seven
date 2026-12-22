"""E1245. Recover typed main menus without rerunning any model or training.

Run turn_critic_data.py .neural on the CPU operator. E1173 supplies
forecasts, E1168 supplies the authenticated order, masks and outcomes.
"""
from argparse import ArgumentParser
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
from plan_features import main_menu
import turn_capture as base
from turn_capture import source

PINS = ('6d5d600fe0f657b70723f10c01d7a5ab02ef1aa9a79ad53cee6fda619b261e6a',
        'eba75c327bd679fc582aa70e76f9aa31c75a4522430923903b8dc768a3951523')


def records(folder):
    counts = source.read(base.BASE, base.PIN)[..., source.COUNT].sum(2)
    for device, pin in enumerate(PINS):
        raw = regular(folder/f'turn-e1173-{device}.npz').read_bytes()
        require(sha256(raw).hexdigest() == pin, 'Changed forecasts')
        with np.load(BytesIO(raw), allow_pickle=False) as data:
            require(json.loads(str(data['cohort'])) == base.COHORT and int(data['device']) == device,
                    'Wrong source or order')
            arrays = {k:data[k] for k in ('values','turns','ends','winners')}
        yield from base.validate(arrays, device, counts)


def capture(folder):
    import list_gradient as replay
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'CPU audit only')
    path = folder/'critic-states-e1245.npz'
    require(not os.path.lexists(path), 'Existing capture')
    course, jobs, registration = source.inputs()
    source.validate(source.metadata(course, jobs), registration, source.read(base.BASE, base.PIN))
    replay.actor.pinned(source.EXE, source.ACTOR)
    expected = iter(records(folder))
    states, n = [], []
    for slot, (_, _, _, _, work, moves, evidence) in enumerate(jobs):
        histories = replay.replay(source.EXE, work, moves, evidence, base.SIZE)
        require(len(histories) == base.SIZE, 'Missing games')
        for i, history in enumerate(histories):
            v, win, clock = next(expected)
            rows = np.stack([r[:52] for r in history if r[1] > 1])
            require(rows.shape == (len(v),52) and (rows[:,4] == 1).all()
                    and np.array_equal(rows[:,[6,5]], clock)
                    and evidence[i]['winner'] == ('runner' if win == 1 else 'corp'),
                    'Wrong player, decision order or clock')
            states.append(rows[:,4:].copy())
            n.append(len(v))
        print('Replayed', slot, sum(n), flush=True)
        del histories
    require(next(expected, None) is None, 'Extra valuations')
    replay.actor.pinned(source.EXE, source.ACTOR)
    table = np.concatenate(states)
    require(len(n) == 1720 and main_menu(table).sum() == 101816, 'Wrong main menu population')
    with path.open('xb') as f:
        np.savez_compressed(f, state=table, n=np.array(n))
    print('Verified', len(table), sha256(regular(path).read_bytes()).hexdigest(), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    capture(**vars(cli.parse_args()))
