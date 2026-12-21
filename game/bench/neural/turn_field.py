"""E1198. Does a single extra credit before an affordable attack change ordinary wins?

From the operator game directory run turn_field.py a OUTPUT or b OUTPUT
with Bun on PATH. CPU development diagnostic only. Both members of every
pair start from the same shuffle with identical seat-specific draw streams.
"""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys
from time import perf_counter
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arena
import circuit_panels
from controls import _lineup, runtime_identity, reference_hash
from dual_report import require
import model
from plans_field import check_result, paired, LIMIT, SEED
from scorecard import TRANSFER
from turn_price import Trial, Detector, audit
from workers import WorkerPool

REPORT = '3bc90edfac338a3880ebf11fb90eb0b34859d29d73e595e7f3d8a08915c57fb7'
ARMS = ('baseline', 'credit')
FIELD = (*TRANSFER, 'hard')


def policy(path, expected, profile):
    require(path.is_file() and sha256(path.read_bytes()).hexdigest() == expected, 'Changed weights')
    spec = torch.load(path, map_location='cpu', weights_only=True)['schema']
    require(spec['version'] == 2 and spec.get('profile') == profile, 'Unexpected policy schema')
    return model.load(path, spec, 'cpu')[0].eval()


def load(grid):
    field = circuit_panels.study(sustain=True)
    proof, = field.plan.TARGET.glob('attempt-*/sustain.verified.json')
    raw = proof.read_bytes()
    require(sha256(raw).hexdigest() == REPORT, 'Wrong E1148 run')
    # Fixed before scoring. The two ordinary 3e-6 continuations, one per grid.
    index = ('a', 'b').index(grid)
    row = json.loads(raw)['devices'][index]
    lane = f'lane{index}'
    require(row['job'] == 'sustain-'+grid and row['training'][lane]['rate'] == 3e-6, 'Wrong lane')
    pin = row['endpoints'][lane]
    actor = policy(field.root/'weights'/(pin+'.pt'), pin, 'manual-compact-9-pass')
    past = policy(field.source/field.plan.PAST, field.plan.PAST_SHA, None)
    require(actor.spec['cardIds'] == past.spec['cardIds'], 'Different card vocabulary')
    return actor, past, dict(report=REPORT, runner=pin, past=field.plan.PAST_SHA)


class Intervention:
    """Pair on the sampled action too. Neither pilot sees the other game's state."""
    def __init__(self, ids, size):
        detector = Detector(ids)
        self.trials = [Trial(detector, arm) for _ in range(size) for arm in ARMS]
        self.inputs = None
        self.draw = arena._sample

    def capture(self, module, args):
        require(self.inputs is None, 'Previous batch still pending')
        self.inputs = tuple(t.numpy() for t in args[:3])

    def sample(self, scores, seats, generators, draws=None):
        if self.inputs is None:
            require(all(s == 'corp' for _, s in seats), 'Unseen Runner menu')
            return self.draw(scores, seats, generators, draws)
        states, boards, actions = self.inputs
        self.inputs = None
        legal = actions[:, :, 1] != 0
        require(len(seats) == len(states) and all(side == 'runner' for _, side in seats)
                and np.array_equal(legal, np.isfinite(scores)), 'Wrong menu order or padding')
        counts = legal.sum(axis=1)
        for j, (i, _) in enumerate(seats):
            board = boards[j]
            n = np.count_nonzero(board[:, 1])
            require(n > 0 and board[n-1, 1] and legal[j, counts[j]-1], 'Internal padding')
            self.trials[i].observe(states[j], board[:n], actions[j, :counts[j]])
        moves = self.draw(scores, seats, generators, draws)
        probabilities = np.exp(scores.astype(np.float64))
        probabilities /= probabilities.sum(axis=1, keepdims=True)
        return [self.trials[i].choose(moves[j], probabilities[j, :counts[j]])
                for j, (i, _) in enumerate(seats)]

    def collect(self, games, start, opponent):
        require(len(games) == len(self.trials) and self.inputs is None, 'Incomplete matches')
        for i, game in enumerate(games):
            require(game['i'] == i, 'Wrong match index')
            check_result(game)
        for i in range(0, len(games), 2):
            lineup = _lineup(games[i], 'dev')
            require(_lineup(games[i+1], 'dev') == lineup, 'Changed registration')
            base, alternative = [self.trials[k].finish(games[k]) for k in (i, i+1)]
            audit(base, alternative)
            yield dict(index=start+i//2, opponent=opponent, schedule=lineup[3],
                       baseline=base, credit=alternative)


def summary(rows):
    def group(items):
        exposure = Counter()
        for r in items:
            exposure.update(r['baseline']['exposure'])
        return dict(pairs=len(items), eligible=sum(r['baseline']['event'] is not None for r in items),
                    changed=sum(bool(r['credit']['changed']) for r in items),
                    wins={a: sum(r[a]['winner'] == 'runner' for r in items) for a in ARMS},
                    capped={a: sum(not r[a]['winner'] for r in items) for a in ARMS},
                    exposure=exposure, result=paired(items, 'credit', 'baseline'))
    return {opponent: group([r for r in rows if r['opponent'] in opponents])
            for opponent, opponents in [('transfer', TRANSFER), *((name, [name]) for name in FIELD)]}


def run(grid, folder, games=144, batch=72, workers=4):
    require(0 < batch <= games <= 144 and games % batch == 0 and 0 < workers <= batch and batch % workers == 0,
            'Expected complete paired development batches')
    runtime = shutil.which('bun')
    require(runtime is not None, 'Bun required')
    actor, past, pins = load(grid)
    torch.manual_seed(SEED)
    torch.use_deterministic_algorithms(True)
    config = dict(pool='dev', seed='turn-price-e1198-'+grid, runtime=runtime, workers=workers, parallel=2*batch,
                  headless=True, version=2, binary=True, manual=True, selective=False, temperature=.6,
                  deterministic=True, maxSteps=LIMIT)
    folder.mkdir(exist_ok=False)
    def evidence():
        return dict(config=config, policy_seed=SEED, games=games, pins=pins, runtime=runtime_identity(runtime),
                    reference=reference_hash(), torch=str(torch.__version__),
                    code={f: sha256(Path(__file__).with_name(f).read_bytes()).hexdigest()
                          for f in ('turn_field.py', 'turn_price.py', 'price_field.py')})
    prior = evidence()
    rows = []
    started = perf_counter()
    with WorkerPool() as pool:
        for foe in FIELD:
            networks = {'net': actor, **({'past': past} if foe == 'past' else {})}
            for start in range(0, games, batch):
                jobs = [dict(index=i, runner='net', corp=foe) for i in range(start, start+batch) for _ in ARMS]
                measure = Intervention(actor.spec['cardIds'], batch)
                with actor.register_forward_pre_hook(measure.capture), patch.object(arena, '_sample', measure.sample):
                    outcomes, training = arena.play(config, jobs, networks, sample=True, pool=pool)
                require(not training, 'Unexpected training data')
                pairs = list(measure.collect(outcomes, start, foe))
                rows.extend(pairs)
                with (folder/f'{foe}-{start}.json').open('x') as out:
                    json.dump(pairs, out, allow_nan=False)
                print(foe, start+batch, 'eligible', sum(r['baseline']['event'] is not None for r in pairs),
                      round(perf_counter()-started, 1), flush=True)
    require(prior == evidence() and len(rows) == games*len(FIELD), 'Incomplete or changed field')
    result = dict(evidence=prior, summary=summary(rows), elapsed=perf_counter()-started)
    with (folder/'result.json').open('x') as out:
        json.dump(result, out, allow_nan=False, sort_keys=True)
    return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a', 'b'))
    cli.add_argument('folder', type=Path)
    cli.add_argument('--games', type=int, default=144)
    cli.add_argument('--batch', type=int, default=72)
    cli.add_argument('--workers', type=int, default=4)
    print(json.dumps(run(**vars(cli.parse_args()))['summary'], allow_nan=False))
