"""E1262. Recover realized Runner action kinds after each archived E1238 fork.

From operator game/ with CUDA hidden, run plan_actions.py 0 --pilot, then
plan_actions.py SLOT for each of the four slots. The pilot writes nothing.
Every reply comes from the archived tape. No inference or hidden labels.
"""
from argparse import ArgumentParser
from contextlib import ExitStack
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular, require
from plan_features import main_menu


N, KINDS = 430, 128
PINS = (
    '7a1bb23c04a32f77bef330bfd88714116304b4447ee49b2c42feedc298349c2f',
    '54bfb6bebb982ba1aec22643fe8a916189e53c79eb097dbece6befc3f6e2bca8',
    '788337240e85b64950c557a3ba17b03660a9885b260b529bbec59e4695d9c8c2',
    'bd4825a5efc1fa23ab51d2cf6261137e3a12af429ecfb118599eaf0c2b1b859a',
)
PILOT = 'cda7c75ac884ff3eb6d54f4cf0a76107de5b92b2af88f50c434a6a5635daae1e'
ACTOR = '932476e76a13e91887078f55fcdb36592c222d44fcd81fb40a2b310ebdb84737'


def checked(path, pin):
    raw = regular(path).read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed '+path.name)
    return raw


def source(folder, slot):
    require(type(slot) is int and slot in range(4), 'Invalid E1238 slot')
    path = folder/f'opening-pairs-e1238-{slot}-{N}'
    proof = json.loads(checked(path/'proof.json', PINS[slot]))
    require(proof['slot'] == slot and proof['games'] == N and proof['actor'] == ACTOR, 'Wrong source')
    roots = json.loads(checked(path/'roots.json', proof['files']['roots.json']))
    require(len(roots) == N, 'Missing roots')
    return path, proof['files'], roots


def tapes(folder, slot, pilot):
    import opening_pairs_score as pairs
    path, files, roots = source(folder, slot)
    # Bind the two ordered proposals, registration identities, seat and
    # parent, menu widths, model, proposal logits and independent TS audits.
    pairs.sample(folder, slot, PINS[slot])
    spec = json.loads(checked(path/'work.json', files['work.json']))
    arms = [json.loads(checked(path/f'arm-{k}.json', files[f'arm-{k}.json'])) for k in (0, 1)]
    if pilot:
        require(slot == 0, 'Pilot available on slot 0 only')
        path = folder/'opening-pairs-e1238-0-24'
        files = json.loads(checked(path/'proof.json', PILOT))['files']
        spec = dict(spec, games=24, parallel=24, pairs=spec['pairs'][:24])
        require(json.loads(checked(path/'work.json', files['work.json'])) == spec, 'Wrong pilot deals')
        roots = roots[:24]
        for k, arm in enumerate(arms):
            arms[k] = {key: rows[:24] for key, rows in arm.items()}
            require(json.loads(checked(path/f'arm-{k}.json', files[f'arm-{k}.json'])) == arms[k],
                    'Pilot does not reproduce the full tapes')
    return path/'work.json', spec['seed'], roots, arms


def arrays(n):
    return dict(active=np.zeros(n, bool), state=np.zeros((n, 48), np.int16),
                actions=np.zeros((n, 2, 36), np.int16), kinds=np.zeros((n, 2), np.int16),
                before=np.zeros(n, np.int16), counts=np.zeros((n, 2, 2, KINDS), np.int16),
                reached=np.zeros((n, 2), bool), ended=np.zeros((n, 2), bool),
                ended_any=np.zeros((n, 2), bool))


def menu(row):
    b, a = map(int, row[:2])
    require(b > 0 and a > 1 and row.size == 52+33*b+36*a and row[2] == -1 and row[3] == 0
            and np.all(row[-b:] == -1), 'Invalid main menu or privileged labels')
    moves = row[52+32*b:-b].reshape(a, 36)
    require(np.all((moves[:, 1] > 0) & (moves[:, 1] < KINDS)), 'Unknown raw action kind')
    return moves


class Decisions:
    """Read from visible Runner rows only. A skipped round need not be terminal."""
    def __init__(self, roots, targets):
        self.roots, self.targets = roots, targets
        self.data = arrays(len(roots))
        self.events = []
        self.last = np.full((len(roots), 2), -1, int)
        self.ordinal = np.zeros((len(roots), 2, 2), int)

    def observe(self, i, arm, tick, item, choice, digest):
        root = self.roots[i]
        opening = root is not None and tick == root['tick']
        if item['side'] != 'runner':
            require(not opening, 'Wrong acting seat at root')
            return
        row = np.frombuffer(item['row'], dtype='<i2')
        state = row[4:52]
        if row[1] <= 1 or not main_menu(state):
            require(not opening, 'Wrong menu at root')
            return
        turn = int(state[2])
        require(turn >= self.last[i, arm], 'Decreasing Runner clock')
        self.last[i, arm] = turn
        moves = menu(row)
        require(type(choice) is int and 0 <= choice < len(moves), 'Invalid choice')
        if root is None or tick < root['tick']:
            if root and turn == root['turn'] and arm == 0:
                self.data['before'][i] += 1
            require(turn < self.targets[i], 'Skipped eligible opening')
            return
        if opening:
            actions = root['actions']
            require(turn == root['turn'] >= self.targets[i] and digest.hexdigest() == root['digest']
                    and choice == actions[arm] and len(moves) == len(root['scores'])
                    and len(set(actions)) == 2 and all(0 <= j < len(moves) for j in actions),
                    'Opening observation or proposal changed')
            if arm == 0:
                self.data['state'][i] = state
                self.data['actions'][i] = moves[actions]
                self.data['kinds'][i] = moves[actions, 1]
                self.data['active'][i] = True
            else:
                require(self.data['active'][i] and np.array_equal(self.data['state'][i], state)
                        and np.array_equal(self.data['actions'][i], moves[actions]), 'Unmatched root')
            return
        delta = turn-root['turn']
        require(self.data['active'][i] and delta >= 0, 'Missing opening')
        if delta <= 1:
            kind = int(moves[choice, 1])
            key = (i, arm, delta)
            self.events.append((*key, self.ordinal[key], tick, kind))
            self.ordinal[key] += 1
            self.data['counts'][key+(kind,)] += 1

    def finish(self):
        data = self.data
        for i, root in enumerate(self.roots):
            if root is None:
                continue
            for arm in (0, 1):
                future = root['future'][arm]
                require(data['active'][i] and len(future) == min(2, self.last[i, arm]-root['turn']),
                        'Unmatched continuation horizon')
                data['reached'][i, arm] = self.ordinal[i, arm, 1] > 0
                data['ended'][i, arm] = not future
                data['ended_any'][i, arm] = not future and not self.ordinal[i, arm, 0]
        data['events'] = np.array(sorted(self.events), np.int32).reshape(-1, 6)
        validate(data, self.roots)
        return data


def matched(roots, tick, batches):
    for i in batches[0].keys() | batches[1].keys():
        if roots[i] is None or tick <= roots[i]['tick']:
            require(batches[0].get(i) == batches[1].get(i), 'Mismatched pre-action observations')


def replay(path, seed, roots, arms, slot):
    from native import Manual, POLICY_LIMIT
    from opening_pairs import target, source as original
    n = len(roots)
    jobs = [dict(index=i, corp='net', runner='net') for i in range(n)]
    config = dict(version=2, parallel=n, maxSteps=POLICY_LIMIT, seed=seed)
    choices = Decisions(roots, [target(slot, i) for i in range(n)])
    checked(original.EXE, ACTOR)
    sims = [Manual(path, original.EXE, shadow=True) for _ in arms]
    ends = [[None]*n for _ in arms]
    with ExitStack() as stack:
        drivers = [stack.enter_context(sim([], config, jobs, None)) for sim in sims]
        tick = 0
        while any(d.remaining[0] for d in drivers):
            batches = []
            for k, d in enumerate(drivers):
                frame = d.receive(0) if d.remaining[0] else dict(results=[], batch=[])
                for result in frame['results']:
                    i = result['i']
                    require(ends[k][i] is None and result == arms[k]['ends'][i], 'Wrong terminal')
                    ends[k][i] = result
                batches.append({r['i']: r for r in frame['batch']})
            matched(roots, tick, batches)
            for k, d in enumerate(drivers):
                answers = []
                for i, width in d.pending:
                    tape = arms[k]['trace'][i]
                    require(len(d.trace[i]) == tick < len(tape), 'Unexpected trajectory cursor')
                    move = tape[tick]
                    require(type(move) is int and 0 <= move < width, 'Invalid taped move')
                    choices.observe(i, k, tick, batches[k][i], move, d.hashes[i])
                    answers.append(move)
                if answers:
                    d.send(0, answers)
            tick += 1
    checked(original.EXE, ACTOR)
    for k, sim in enumerate(sims):
        # The driver hashes every ordered raw observation before its reply.
        # pairs.sample has already matched these exact digests to TypeScript.
        require(sim.trace == arms[k]['trace'] and sim.digests == arms[k]['digests']
                and ends[k] == arms[k]['ends'], 'Replay differed from audited trajectories')
    return choices.finish()


def validate(data, roots):
    n = len(roots)
    expected = arrays(n)
    require(set(data) == set(expected) | {'events'}, 'Wrong action fields')
    for key, value in expected.items():
        require(data[key].shape == value.shape and data[key].dtype == value.dtype, 'Invalid '+key)
    events = data['events']
    require(events.dtype == np.int32 and events.ndim == 2 and events.shape[1] == 6, 'Invalid event table')
    last, order = {}, None
    ordinal = np.zeros((n, 2, 2), int)
    for i, arm, delta, j, tick, kind in events.tolist():
        key = i, arm, delta
        require(0 <= i < n and roots[i] and arm in (0, 1) and delta in (0, 1)
                and (order is None or order <= key) and j == ordinal[key] and 0 < kind < KINDS
                and tick > last.get((i, arm), roots[i]['tick']), 'Invalid event order or kind')
        order = key
        ordinal[key] += 1
        last[i, arm] = tick
        expected['counts'][key+(kind,)] += 1
    for i, root in enumerate(roots):
        if root is None:
            continue
        expected['active'][i] = True
        state, kinds = data['state'][i], data['actions'][i, :, 1]
        require(main_menu(state) and state[2] == root['turn'] and np.all((kinds > 0) & (kinds < KINDS)),
                'Bad root state or proposal kinds')
        expected['state'][i] = state
        expected['actions'][i] = data['actions'][i]
        expected['kinds'][i] = kinds
        for k, future in enumerate(root['future']):
            hit = ordinal[i, k, 1] > 0
            require(not hit or future, 'Unexpected continuation')
            expected['reached'][i, k] = hit
            expected['ended'][i, k] = not future
            expected['ended_any'][i, k] = not future and not ordinal[i, k, 0]
    # The first qualifying menu is always the first main in its round.
    for key, value in expected.items():
        require(np.array_equal(data[key], value), 'Inconsistent '+key)


def artifact(folder, slot):
    return folder/f'plan-actions-e1262-{slot}.npz'


def read(folder, slot, pin):
    """Return validated arrays in E1238 order. Events are deal, arm, round
    delta, zero-based ordinal in that follow-up window, tape tick and kind.
    Reached means a main in exactly the following round. Ended means no main
    in any later round. Ended_any means no subsequent main even this round.
    Inactive games have all-zero entries, including the terminal flags.
    """
    folder = Path(folder)
    _, _, roots = source(folder, slot)
    raw = checked(artifact(folder, slot), pin)
    with np.load(BytesIO(raw), allow_pickle=False) as values:
        require(str(values['source']) == PINS[slot] and str(values['actor']) == ACTOR
                and values['slot'].item() == slot, 'Wrong action capture')
        data = {k: values[k] for k in values if k not in ('actor', 'source', 'slot')}
    validate(data, roots)
    return data


def capture(slot, pilot=False):
    folder = Path('.neural').absolute()
    require(folder.resolve(strict=True) == folder and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1'
            and os.environ.get('TRACE7_WIRE_LISTS', '0') != '1', 'Expected local CPU and full inputs')
    os.environ['TRACE7_POLICY_THREADS'] = '1'
    output = artifact(folder, slot)
    require(pilot or not os.path.lexists(output), 'Action capture exists')
    data = replay(*tapes(folder, slot, pilot), slot)
    stats = dict(slot=slot, games=len(data['active']), active=int(data['active'].sum()),
                 events=len(data['events']), source=PINS[slot], pilot=pilot)
    if not pilot:
        buf = BytesIO()
        np.savez_compressed(buf, slot=slot, source=PINS[slot], actor=ACTOR, **data)
        raw = buf.getvalue()
        with output.open('xb') as out:
            out.write(raw)
        stats['sha256'] = sha256(raw).hexdigest()
        read(folder, slot, stats['sha256'])
    print(json.dumps(stats), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('slot', type=int, choices=range(4))
    cli.add_argument('--pilot', action='store_true')
    capture(**vars(cli.parse_args()))
