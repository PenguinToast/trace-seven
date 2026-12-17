"""Paired CPU evaluation of a frozen v2 policy with hand-copy odds corrected at inference."""
import argparse
from collections import Counter, defaultdict
import json
import math
from pathlib import Path
import statistics
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from collect import positive
from controls import runtime_identity
from model import load, schema
from panel import digest
from scorecard import FINAL, SIDES, TRANSFER
from train import reference_hash
from workers import WorkerPool


def copies(side, board, actions):
    """Count distinct hand sources sharing all the visible features of a play.

    Full v2 only. Each destination, target, cost, warning, caption and mode
    stays separate. Exclude sources with incoming messages, since even equal
    face rows might then yield different representations in Policy._members.
    """
    groups = defaultdict(list)
    for i in np.flatnonzero((actions[:, 1] == 4) & (actions[:, 2] > 0)):
        move = actions[i]
        source = int(move[2])
        face = board[source - 1]
        if face[1] == 5 + side and face[0] and face[0] == move[0]:
            key = (face.tobytes(), move[:2].tobytes(), move[3:].tobytes())
            groups[key].append((i, source))
    k = np.ones(len(actions), dtype=np.float32)
    for group in groups.values():
        if len(group) < 2:
            continue
        indices, sources = zip(*group)
        if len(set(sources)) == len(group) and not any((board[:, 20:22] == s).any() for s in sources):
            k[list(indices)] = len(group)
    return k


class Corrected(torch.nn.Module):
    """Preserve every action index, padding mask, state estimate and memory."""
    def __init__(self, policy):
        super().__init__()
        self.policy = policy
        self.spec, self.width, self.device = policy.spec, policy.width, policy.device
        if self.device.type != 'cpu' or self.spec['version'] != 2 or self.spec.get('profile'):
            raise ValueError('Use a full v2 checkpoint on CPU')
        self.train(policy.training)

    def forward(self, state, board, actions, hidden):
        logits, *rest = self.policy(state, board, actions, hidden=hidden)
        a = actions.numpy()
        candidates = np.flatnonzero(((a[:, :, 1] == 4) & (a[:, :, 2] > 0)).sum(1) >= 2)
        if len(candidates):
            k = np.ones(a.shape[:2], dtype=np.float32)
            seats, b = state[:, 0].tolist(), board.numpy()
            for j in candidates:
                k[j] = copies(seats[j], b[j], a[j])
            logits = logits - torch.from_numpy(np.log(k))
        return logits, *rest


def exposure(trajectory, seat, corrected):
    """Compare both distributions locally at each position this arm visited."""
    stats = Counter()
    for row, logp, _, _, menu in trajectory:
        b, a, picked = map(int, row[:3])
        if row[4] != seat or len(menu) != a or menu[picked] != logp:
            raise ValueError('Misaligned action or seat')
        if a < 2:
            continue
        stats['choices'] += 1
        offset = 4 + 48 + b * 32
        actions = row[offset:offset+a*36].reshape(a, 36)
        if not (actions[:, 1] == 4).any():
            continue
        stats['play_menus'] += 1
        board = row[4+48:offset].reshape(b, 32)
        k = copies(seat, board, actions)
        mask = k > 1
        if not mask.any():
            continue
        p = np.exp(menu.astype(np.float64))
        p /= p.sum()
        q = p*k if corrected else p/k
        q /= q.sum()
        raw, adjusted = (q, p) if corrected else (p, q)
        stats.update(affected=1, groups=round(float((1/k[mask]).sum())), rows=int(mask.sum()),
                     selected=int(mask[picked]), mass_before=float(raw[mask].sum()),
                     mass_after=float(adjusted[mask].sum()), tv=float(abs(p-q).sum())/2)
    return dict(stats)


def arm(policy, rival, jobs, config, seed, pool, corrected):
    torch.random.default_generator.manual_seed(seed)
    # Request menu probabilities for diagnostics. No supervision, optimizer,
    # checkpoint writes, or access to the opponent's recorded decisions.
    outcomes, paths = play(config, jobs, dict(net=policy, past=rival), sample=True,
                           record=True, record_menu=True, pool=pool)
    if len(paths) != len(jobs) or any(p.job != i for i, p in enumerate(paths)):
        raise ValueError('Missing or capped games. Refusing to drop unmatched results')
    for job, outcome, path in zip(jobs, outcomes, paths, strict=True):
        seat = int(job['runner'] == 'net')
        if outcome.get('winner') not in SIDES or not outcome.get('schedule'):
            raise ValueError('Expected a completed development deal')
        outcome['exposure'] = exposure(path, seat, corrected)
    return outcomes


def summary(pairs, opponents):
    grouped = defaultdict(dict)
    stats = {name: Counter() for name in ('baseline', 'corrected')}
    wins = Counter()
    for pair in pairs:
        opponent = pair['opponent']
        if opponent not in opponents:
            continue
        group = grouped[pair['index']]
        if opponent in group:
            raise ValueError('Repeated seat and opponent')
        scores = []
        for name in stats:
            result = pair[name]
            stats[name].update(result['exposure'])
            scores.append(int(result['winner'] == pair['seat']))
            wins[name] += scores[-1]
        group[opponent] = scores[1] - scores[0]
    if not grouped or any(set(g) != set(opponents) for g in grouped.values()):
        raise ValueError('Unmatched opponent panel')
    # Treat an opening, including all repeated opponents, as one observation.
    changes = [statistics.mean(g.values()) for g in grouped.values()]
    delta = statistics.mean(changes)
    interval = None
    if len(set(changes)) > 1:
        half = 1.96 * statistics.stdev(changes) / math.sqrt(len(changes))
        interval = [max(-1., delta-half), min(1., delta+half)]
    result = dict(deals=len(changes), games=len(changes)*len(opponents), delta=delta, paired95=interval)
    for name, total in stats.items():
        means = {key: total[key]/total['affected'] if total['affected'] else None
                 for key in ('mass_before', 'mass_after', 'tv')}
        result[name] = dict(wins=wins[name], choices=total['choices'], play_menus=total['play_menus'],
                            affected=total['affected'], groups=total['groups'], rows=total['rows'],
                            selected=total['selected'], mean_when_affected=means)
    return result


def run(args):
    if not args.deals or args.deals.startswith('confirm'):
        raise ValueError('Use a development prefix')
    torch.set_num_threads(args.threads)
    torch.use_deterministic_algorithms(True)
    spec = schema(2, args.runtime)
    policy, _ = load(args.checkpoint, spec, 'cpu')
    rival, _ = load(args.past, spec, 'cpu')
    corrected = Corrected(policy)
    config = dict(pool='dev', seed=args.deals, runtime=args.runtime, workers=args.workers,
                  parallel=args.parallel, binary=True, headless=True, selective=True,
                  deterministic=True, maxSteps=3000, version=2)
    plan = dict(checkpoint=digest(args.checkpoint), past=digest(args.past), games=args.games,
                config=config, seed=args.seed, threads=args.threads, opponents=FINAL, sample=True,
                runtime=runtime_identity(args.runtime), torch=str(torch.__version__),
                reference=reference_hash(), analysis=digest(Path(__file__)))
    if plan['checkpoint'] == plan['past']:
        raise ValueError('Select a distinct past opponent')
    args.directory.mkdir(parents=True, exist_ok=False)
    (args.directory / 'plan.json').write_text(json.dumps(plan, indent=2), encoding='utf8')
    records = defaultdict(list)
    with WorkerPool() as pool, (args.directory / 'results.jsonl').open('x', encoding='utf8') as out:
        for start in range(0, args.games, args.parallel):
            end = min(start + args.parallel, args.games)
            for opponent in FINAL:
                jobs = [dict(index=i, **{seat: 'net', SIDES[1-j]: opponent})
                        for i in range(start, end) for j, seat in enumerate(SIDES)]
                base = arm(policy, rival, jobs, config, args.seed, pool, False)
                treatment = arm(corrected, rival, jobs, config, args.seed, pool, True)
                for job, left, right in zip(jobs, base, treatment, strict=True):
                    if any(left[k] != right[k] for k in ('corp', 'runner', 'schedule', 'lists')):
                        raise ValueError('Unmatched identities, registrations or schedule')
                    seat = SIDES[int(job['runner'] == 'net')]
                    row = dict(index=job['index'], opponent=opponent, seat=seat,
                               baseline=left, corrected=right)
                    records[seat].append(row)
                    print(json.dumps(row, allow_nan=False), file=out)
                out.flush()
            print(f'{end} paired deals per seat and opponent', flush=True)
    report = {seat: dict(transfer=summary(rows, TRANSFER),
                         by_opponent={o: summary(rows, [o]) for o in FINAL}) for seat, rows in records.items()}
    (args.directory / 'report.json').write_text(json.dumps(report, indent=2, allow_nan=False), encoding='utf8')
    for seat in SIDES:
        print(json.dumps(dict(seat=seat, transfer=report[seat]['transfer'],
                              hard=report[seat]['by_opponent']['hard'])))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory', type=Path)
    p.add_argument('--checkpoint', type=Path, required=True)
    p.add_argument('--past', type=Path, required=True)
    p.add_argument('--games', type=positive, default=144)
    p.add_argument('--parallel', type=positive, default=64)
    p.add_argument('--workers', type=positive, default=2)
    p.add_argument('--threads', type=positive, default=2)
    p.add_argument('--seed', type=int, default=17)
    p.add_argument('--deals', default='copy-probe-a')
    p.add_argument('--runtime', default='node')
    run(p.parse_args())
