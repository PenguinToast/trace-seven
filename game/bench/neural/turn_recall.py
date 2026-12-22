"""E1241. Measure the playing contribution of old Runner recurrent state.

Run turn_recall.py GRID OUTPUT in operator game/ with CUDA hidden.
Only Runner hidden state in these isolated development games is changed.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import sys
from time import perf_counter
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arena
import circuit_panels
from controls import _lineup, runtime_identity, reference_hash
from dual_report import require
from plans_field import check_result, LIMIT, SEED
from turn_field import FIELD, policy
from workers import WorkerPool

REPORT = 'ed47764421341a82d6ce62c813fd3278e38e634f1b12c802ca194d87b55f835c'
ARMS = ('full', 'two', 'round', 'current')


def load(grid):
    study = circuit_panels.study(grow=True)
    proof, = study.plan.TARGET.glob('attempt-*/grow.verified.json')
    raw = proof.read_bytes()
    require(sha256(raw).hexdigest() == REPORT, 'Changed Grow report')
    index = ('a', 'b').index(grid)
    row = json.loads(raw)['devices'][index]
    lane = f'lane{index}'
    require(row['job'] == 'grow-'+grid and row['training'][lane]['rate'] == 3e-6, 'Wrong endpoint')
    pin = row['endpoints'][lane]
    net = policy(study.root/'weights'/(pin+'.pt'), pin, 'manual-compact-9-pass')
    past = policy(study.source/study.plan.PAST, study.plan.PAST_SHA, None)
    require(net.spec['cardIds'] == past.spec['cardIds'] and net.relation is None
            and isinstance(net.history, torch.nn.GRU), 'Wrong recurrent policy')
    return net, past, dict(report=REPORT, runner=pin, past=study.plan.PAST_SHA)


def reset(arm, previous, turn):
    """None keeps the live state. Shadow starts from the preceding round only."""
    require(arm in ARMS and turn >= 0 and (previous is None or previous <= turn), 'Invalid clock')
    if previous is None or arm == 'full':
        return None
    if arm == 'current':
        return 'zero'
    if previous == turn:
        return None
    return 'shadow' if arm == 'two' and previous+1 == turn else 'zero'


def first_change(base, arm):
    for step, (a, b) in enumerate(zip(base, arm)):
        require(a[:2] == b[:2], 'Different Runner observation before action change')
        if a[2] != b[2]:
            return dict(step=step, turn=a[0])
    require(len(base) == len(arm), 'Incomplete unchanged game')
    return None


class Recall:
    def __init__(self, net, count):
        self.net = net
        self.original = arena._decide
        self.log = [[] for _ in range(count)]
        self.shadow = {}
        self.sequence = None

    def capture(self, module, args):
        require(self.sequence is None, 'Duplicate Runner call')
        self.sequence = args[0]

    def decide(self, batch, networks, memory, *args, **kwargs):
        # The input to this policy's GRU is computed without the previous
        # hidden state. Reuse it to maintain just this round from zero.
        require(networks['net'] is self.net and isinstance(memory, dict), 'Wrong arena')
        requests = []
        for pos, item in enumerate(batch):
            if item['pilot'] != 'net':
                continue
            i = item['i']
            s = arena.words(item['row'])
            require(item['side'] == 'runner' and s[4] == 1, 'Wrong seat')
            seat = (i, 'runner')
            # Keep pre-game setup in the first round. Otherwise the
            # round reset can discard mulligan memory at the opening.
            require(s[6] >= 0, 'Invalid public round')
            turn = max(1, int(s[6]))
            past = self.log[i][-1][0] if self.log[i] else None
            arm = ARMS[i % len(ARMS)]
            rule = reset(arm, past, turn)
            if rule == 'shadow':
                memory[seat] = self.shadow[i]
            elif rule == 'zero':
                memory.pop(seat, None)
            requests.append((pos, i, turn, sha256(s.tobytes()).hexdigest(), arm, past))
        answers = self.original(batch, networks, memory, *args, **kwargs)
        if requests:
            require(self.sequence.shape == (len(requests), 1, self.net.width), 'Missing GRU inputs')
            slots = [j for j, r in enumerate(requests) if r[4] == 'two']
            if slots:
                zero = self.sequence.new_zeros(self.net.width)
                state = torch.stack([self.shadow[i] if past == turn else zero
                                     for _, i, turn, _, _, past in (requests[j] for j in slots)])
                # Direct forward bypasses the hook used to record the main stream.
                _, new = self.net.history.forward(self.sequence[slots], state[None])
                for j, hidden in zip(slots, new[0], strict=True):
                    self.shadow[requests[j][1]] = hidden.clone()
            self.sequence = None
            for pos, i, turn, obs, _, _ in requests:
                self.log[i].append((turn, obs, int(answers[pos])))
        return answers

    def collect(self, games, start, foe):
        require(len(games) == len(self.log) and self.sequence is None, 'Incomplete matches')
        for i, g in enumerate(games):
            require(i == g['i'], 'Misordered game')
            check_result(g)
        for j in range(0, len(games), len(ARMS)):
            lineup = _lineup(games[j], 'dev')
            row = dict(index=start+j//len(ARMS), opponent=foe, schedule=lineup[3])
            for k, arm in enumerate(ARMS):
                g = games[j+k]
                require(_lineup(g, 'dev') == lineup, 'Changed deal')
                delta = first_change(self.log[j], self.log[j+k])
                result = {name:g.get(name) for name in ('winner','reason','step_cap','steps')}
                if delta is not None and arm in ('round', 'two'):
                    require(delta['turn'] >= (2 if arm == 'round' else 3), 'Premature divergence')
                if delta is None:
                    require(all(games[j].get(n) == v for n, v in result.items()), 'Unchanged play diverged')
                row[arm] = dict(**result, first=delta, decisions=len(self.log[j+k]))
            yield row


def run(grid, folder, games, batch, workers):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and 0 < batch <= games <= 144 and games % batch == 0 and 0 < workers <= batch
            and batch % workers == 0, 'Expected paired CPU development batches')
    torch.set_num_threads(1)
    runtime = shutil.which('bun')
    require(runtime is not None, 'Bun required')
    actor, past, pins = load(grid)
    torch.manual_seed(SEED)
    torch.use_deterministic_algorithms(True)
    config = dict(pool='dev', seed='turn-recall-e1241-'+grid, runtime=runtime, workers=workers,
                  parallel=len(ARMS)*batch, headless=True, version=2, binary=True, manual=True,
                  selective=False, temperature=.6, deterministic=True, maxSteps=LIMIT)
    folder.mkdir(exist_ok=False)

    def evidence():
        return dict(config=config, policy_seed=SEED, games=games, pins=pins, runtime=runtime_identity(runtime),
                    reference=reference_hash(), torch=str(torch.__version__),
                    code=sha256(Path(__file__).read_bytes()).hexdigest())

    original = evidence()
    rows = []
    started = perf_counter()
    with WorkerPool() as pool:
        for foe in FIELD:
            networks = {'net': actor, **({'past': past} if foe == 'past' else {})}
            for start in range(0, games, batch):
                jobs = [dict(index=i, runner='net', corp=foe) for i in range(start, start+batch) for _ in ARMS]
                monitor = Recall(actor, len(jobs))
                with actor.history.register_forward_pre_hook(monitor.capture), patch.object(arena, '_decide', monitor.decide):
                    results, training = arena.play(config, jobs, networks, sample=True, pool=pool)
                require(not training, 'Unexpected training data')
                group = list(monitor.collect(results, start, foe))
                rows.extend(group)
                with (folder/f'{foe}-{start}.json').open('x') as out:
                    json.dump(group, out, allow_nan=False)
                print(foe, start+batch, 'of', games, round(perf_counter()-started, 1), flush=True)
    require(original == evidence() and len(rows) == games*len(FIELD), 'Changed field')
    raw = json.dumps(dict(evidence=original, rows=rows), allow_nan=False, sort_keys=True).encode()
    with (folder/'result.json').open('xb') as out:
        out.write(raw)
    print('verified', sha256(raw).hexdigest(), len(rows)*len(ARMS), flush=True)


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('grid', choices=('a', 'b'))
    parser.add_argument('folder', type=Path)
    parser.add_argument('--games', type=int, default=144)
    parser.add_argument('--batch', type=int, default=36)
    parser.add_argument('--workers', type=int, default=2)
    run(**vars(parser.parse_args()))
