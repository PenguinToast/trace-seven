"""Measure one Runner plan per deal against the same frozen policies.

Each triple plays out normally, attacks a protected advanced remote now, or
installs a breaker and tries that remote on the next main action. With
--install-only, the middle arm installs the same breaker and continues
normally. With --credit-first, the last arm takes a credit then tries the
same protected remote. This does not require a breaker in grip. The first
eligible menu is selected before consulting the policy draw. No PPO data.
"""
import argparse
from collections import Counter
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import random
import sys
from time import perf_counter

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from deviation import Twins
from wire import words
from workers import WorkerPool, rollout

ARMS = ('baseline', 'attack', 'install')
INSTALL_ARMS = ('baseline', 'install_only', 'install')
CREDIT_ARMS = ('baseline', 'attack', 'funded')
FUNDING_ARMS = ('baseline', 'credit_only', 'funded')
TYPES = ('fracter', 'decoder', 'killer')


def breaker_types(ids, catalog):
    """Keys are the encoder's one-based prints. Match only printed icebreakers."""
    result = {}
    for i, name in enumerate(ids, 1):
        c = catalog[name]
        types = c['subtypes']
        if c['type'] == 'program' and 'icebreaker' in types:
            result[i] = tuple(j for j, kind in enumerate(TYPES) if kind in types or 'ai' in types)
    return result


def unpack(row):
    n, m = map(int, row[:2])
    border = 52 + 32*n
    if (n < 1 or m < 1 or len(row) != border + 36*m + n
            or row[2] != -1 or row[3] or np.any(row[-n:] != -1)):
        raise ValueError('Expected an unlabelled full v2 menu')
    return row[4:52], row[52:border].reshape(n, 32), row[border:-n].reshape(m, 36)


def main_action(state):
    return state[0] == state[1] == 1 and state[3] == 2 and not state[24]


def installed(board, card):
    zone = board[:, 1]
    rig = (zone == 13) | ((zone == 17) & (board[:, 26] == 1))
    return int(np.count_nonzero(rig & (board[:, 0] == card) & ((board[:, 19] & 2) == 0)))


def site(board, target):
    """Full v2 has no physical IDs. Resolve the visible ordinal again after installing.

    Refuse a changed server count, reindexed or visibly changed defenses or
    root. Identically appearing physical replacements remain indistinguishable.
    """
    linked = ((board[:, 1] == 15) | (board[:, 1] == 16)) & (board[:, 21] == target)
    return dict(count=int(np.count_nonzero(board[:, 1] == 14)),
                ordinal=int(board[target-1, 2]),
                pieces=board[linked][:, [1, 3, 0, 5, 7]].tolist())


def propose(row, breakers, seed):
    state, board, actions = unpack(row)
    if not main_action(state) or state[14] < 2:
        return
    plays = [(i, int(a[0])) for i, a in enumerate(actions)
             if a[1] == 4 and a[0] in breakers and a[2] > 0
             and board[a[2]-1, 1] == 6 and board[a[2]-1, 0] == a[0]]
    if not plays:
        return
    visible, unrezzed = [], []
    for run, action in enumerate(actions):
        target = int(action[3])
        if action[1] != 3 or target <= 0:
            continue
        remote = board[target-1]
        if remote[1] != 14 or not remote[13] or remote[5] <= 0 or remote[7] <= 0:
            continue
        ice = board[(board[:, 1] == 15) & (board[:, 21] == target)]
        if len(ice) != remote[5] or np.count_nonzero(ice[:, 5]) != remote[8]:
            raise ValueError('Inconsistent projected ice links')
        # Never consult the print or type of an unrezzed card. A match says
        # nothing about affordability, restrictions or eventual success.
        live = ice[(ice[:, 5] == 1) & ((ice[:, 19] & 2) == 0)]
        types = live[:, 23:26].any(axis=0)
        candidates = [(i, card) for i, card in plays
                      if (not remote[8] or any(types[t] for t in breakers[card]))
                      and max(1, int(actions[i, 6])) + max(1, int(action[6])) <= state[14]]
        if candidates:
            (visible if remote[8] else unrezzed).append((run, target, candidates))
    if not visible and not unrezzed:
        return
    # Uniform destinations, then one physical legal install. Separate RNG
    # from the policy, and independent of the baseline answer.
    rng = random.Random(seed)
    attack, target, candidates = rng.choice(visible or unrezzed)
    install, card = rng.choice(candidates)
    return dict(stratum='visible' if visible else 'unrezzed', turn=int(state[2]),
                clicks=int(state[14]), credits=int(state[13]), site=site(board, target),
                attack=attack, install=install, breaker=card, copies=installed(board, card),
                visible_sites=len(visible), unrezzed_sites=len(unrezzed), installs=len(candidates),
                quoted_cost=int(actions[install, 5]), follow=None)


def fund(row, seed):
    """Compare now vs after one credit at the first eligible public menu."""
    state, board, actions = unpack(row)
    if not main_action(state) or state[14] < 2:
        return
    credit = np.flatnonzero(actions[:, 1] == 1)
    if len(credit) != 1:
        return
    take = int(credit[0])
    choices = []
    for i in np.flatnonzero(actions[:, 1] == 3):
        target = int(actions[i, 3])
        if (not 0 < target <= len(board) or
                max(1, int(actions[take, 6])) + max(1, int(actions[i, 6])) > state[14]):
            continue
        server = board[target-1]
        if server[1] != 14 or not server[13] or server[5] < 1 or server[7] < 1:
            continue
        # Counters must be on the unknown root itself. A remembered asset,
        # face-up upgrade or another card at this address cannot qualify it.
        roots = board[(board[:, 1] == 16) & (board[:, 21] == target)]
        unknown = roots[(roots[:, 0] == 0) & (roots[:, 7] > 0)]
        if not len(unknown):
            continue
        choices.append((int(i), target, int(unknown[:, 7].max())))
    if not choices:
        return
    attack, target, advances = random.Random(seed).choice(choices)
    server = board[target-1]
    return dict(stratum='visible' if server[8] else 'unrezzed', turn=int(state[2]),
                clicks=int(state[14]), credits=int(state[13]), corp_credits=int(state[5]),
                site=site(board, target), advances=advances, ice=int(server[5]),
                prior_stops=int(server[18]), attack=attack, credit=take, follow=None)


def follow(event, row, sampled):
    """Return the action to send. No retry after a canceled or lost second click."""
    if event['follow'] is not None:
        return sampled
    state, board, actions = unpack(row)
    if state[2] != event['turn'] or state[1] != 1:
        event['follow'] = 'turn-ended'
    elif main_action(state):
        if state[14] <= 0:
            event['follow'] = 'no-click'
        elif 'credit' in event and state[13] <= event['credits']:
            event['follow'] = 'no-credit-gain'
        elif 'credit' not in event and installed(board, event['breaker']) <= event['copies']:
            event['follow'] = 'install-unconfirmed'
        else:
            servers = np.flatnonzero((board[:, 1] == 14) & (board[:, 2] == event['site']['ordinal']))
            if len(servers) != 1 or site(board, int(servers[0]+1)) != event['site']:
                event['follow'] = 'site-changed'
            else:
                runs = np.flatnonzero((actions[:, 1] == 3) & (actions[:, 3] == servers[0]+1))
                if len(runs) == 1:
                    event['follow'] = 'sampled-run' if runs[0] == sampled else 'forced-run'
                    event['second'] = int(runs[0])
                    return int(runs[0])
                event['follow'] = 'no-unique-run'
    return sampled


class Triples(Twins):
    """Use the paired driver's wire routing. Job IDs are distinct even on a shared deal."""
    def __init__(self, driver, jobs, seed, breakers, *, install_only=False, credit_first=False, credit_only=False):
        super().__init__(driver, jobs, seed, 'plans', breakers)
        if (install_only and credit_first) or (credit_only and not credit_first):
            raise ValueError('Only one intervention per triple')
        self.same_setup = install_only or credit_only
        self.arms = (FUNDING_ARMS if credit_only else CREDIT_ARMS if credit_first else
                     INSTALL_ARMS if install_only else ARMS)
        self.credit_first = credit_first
        self.setup = 'credit' if credit_first else 'install'
        if len(jobs) % 3 or any(jobs[i] != jobs[i-i%3] for i in range(len(jobs))):
            raise ValueError('Expected three identical jobs per deal')

    def send(self, w, answers):
        batch = self.pending.pop(w)
        reply = list(answers)
        started = set()
        positions = {item['i']: j for j, item in enumerate(batch)}
        for item, move in zip(batch, answers, strict=True):
            i = item['i']
            root = i - i % 3
            if root in self.events:
                # Both setup arms must share every intervening choice, including
                # Corp reactions, up to and including the second policy draw.
                if self.same_setup and i != root and self.events[root]['follow'] != 'forced-run':
                    other = positions.get(root + (2 if i == root+1 else 1))
                    if (other is None or batch[other]['side'] != item['side']
                            or batch[other]['row'] != item['row'] or answers[other] != move):
                        raise ValueError('Divergent setup histories before the run override')
                continue
            if not all(k in positions for k in range(root, root+3)):
                raise ValueError('Triple split before decision')
            if i != root:
                continue
            data = item['row']
            for k in (root+1, root+2):
                other = positions[k]
                if (batch[other]['side'] != item['side'] or batch[other]['row'] != data
                        or answers[other] != move):
                    raise ValueError('Divergent pre-intervention observations or actions')
            h = self.hashes[root]
            h.update(len(data).to_bytes(4, 'little'))
            h.update(data)
            h.update(int(move).to_bytes(4, 'little'))
            if item['side'] != 'runner':
                continue
            row = words(data)
            state = row[4:52]
            if not main_action(state) or row[1] < 2 or state[14] < 2:
                continue
            seed = f"{self.seed}/{self.jobs[root]['index']}/plans"
            event = fund(row, seed) if self.credit_first else propose(row, self.breakers, seed)
            if event:
                event.update(prefix=h.hexdigest(), sampled=int(move), kind=int(unpack(row)[2][move, 1]))
                self.events[root] = event
                started.add(root)
                reply[positions[root+1]] = event[self.setup if self.same_setup else 'attack']
                reply[positions[root+2]] = event[self.setup]
        # The ordering of requests is irrelevant. Never evaluate the second
        # instruction on the very row on which the plan was selected.
        for j, item in enumerate(batch):
            i = item['i']
            if i % 3 != 2 or item['side'] != 'runner' or i-2 not in self.events:
                continue
            event = self.events[i-2]
            if i-2 in started:
                continue
            if event['follow'] is None:
                reply[j] = follow(event, words(item['row']), answers[j])
        self.driver.send(w, reply)

    def results(self, games):
        if len(games) != len(self.jobs):
            raise ValueError('Missing triple result')
        for i in range(0, len(games), 3):
            triple = games[i:i+3]
            if any(g['lists'] != triple[0]['lists'] for g in triple):
                raise ValueError('Different decks within a triple')
            event = self.events.get(i)
            if event and event['follow'] is None:
                event['follow'] = 'game-ended' if triple[2].get('winner') else 'incomplete'
            outcomes = {}
            arms = self.arms
            for arm, game in zip(arms, triple, strict=True):
                outcomes[arm] = {k: game.get(k) for k in ('winner', 'steps', 'reason')}
                unchanged = (not event or (arm == 'attack' and event['sampled'] == event['attack'])
                             or (arm == arms[1] and self.same_setup and event['sampled'] == event[self.setup])
                             or (arm == arms[2] and event['sampled'] == event[self.setup]
                                 and event['follow'] != 'forced-run'))
                if unchanged and outcomes[arm] != outcomes['baseline']:
                    raise ValueError('Unchanged game diverged')
            if (self.same_setup and event and event['follow'] != 'forced-run'
                    and outcomes[arms[1]] != outcomes[arms[2]]):
                raise ValueError('Identical setup continuations diverged')
            yield dict(index=self.jobs[i]['index'], lists=triple[0]['lists'], event=event, **outcomes)


def comparison(data, arm, reference):
    # Resample whole deals, including all zero differences. The multinomial
    # has the same distribution as explicitly resampling the signed deltas.
    change = Counter(int(r[arm]['winner'] == 'runner') - int(r[reference]['winner'] == 'runner')
                     for r in data)
    gains, losses, n = change[1], change[-1], len(data)
    result = dict(deals=n, gained=gains, lost=losses, tied=change[0],
                  pp=round(100*(gains-losses)/n, 2) if n else None)
    if gains + losses >= 12:
        counts = np.array([gains, losses, change[0]])
        bootstrap = np.random.default_rng(8128).multinomial(n, counts/n, 10000)
        delta = 100*(bootstrap[:, 0]-bootstrap[:, 1])/n
        result['interval95'] = np.quantile(delta, [.025, .975]).round(2).tolist()
    return result


def report(data):
    if not data or len({r['index'] for r in data}) != len(data):
        raise ValueError('Missing or repeated deal')
    arms = (FUNDING_ARMS if 'credit_only' in data[0] else CREDIT_ARMS if 'funded' in data[0] else
            INSTALL_ARMS if 'install_only' in data[0] else ARMS)
    _, middle, last = arms
    setup = 'credit' if last == 'funded' else 'install'
    possible = set(ARMS + INSTALL_ARMS + CREDIT_ARMS + FUNDING_ARMS)
    if any(possible.intersection(r) != set(arms) for r in data):
        raise ValueError('Mixed or missing comparison arms')
    eligible = [r for r in data if r['event']]
    invalid = [r['index'] for r in data if any(r[a]['winner'] not in ('corp', 'runner') for a in arms)]
    out = dict(triples=len(data), eligible=len(eligible), ineligible=len(data)-len(eligible), invalid=invalid)
    groups = [('all', data), ('eligible_only', eligible)]
    groups.extend((s, [r for r in eligible if r['event']['stratum'] == s])
                  for s in ('visible', 'unrezzed'))
    if last == 'funded':
        for name, match in [('low_credits', lambda e: e['credits'] <= 2),
                            ('higher_credits', lambda e: e['credits'] > 2),
                            ('sampled_attack', lambda e: e['sampled'] == e['attack']),
                            ('other_move', lambda e: e['sampled'] != e['attack']),
                            ('retry', lambda e: e['prior_stops'] > 0)]:
            groups.append((name, [r for r in eligible if match(r['event'])]))
    for key, rows in groups:
        plans = [r['event'] for r in rows if r['event']]
        followed = Counter(e['follow'] for e in plans)
        counts = Counter('attack' if e['sampled'] == e['attack'] else
                         setup if e['sampled'] == e[setup] else 'other' for e in plans)
        group = dict(deals=len(rows), baseline_moves=dict(counts), follow=dict(followed),
                     fallback=len(plans)-followed['forced-run']-followed['sampled-run'])
        if not invalid:
            group['wins'] = {a: sum(r[a]['winner'] == 'runner' for r in rows) for a in arms}
            for a, b in [(last, middle), (last, 'baseline'), (middle, 'baseline')]:
                group[f'{a}_vs_{b}'] = comparison(rows, a, b)
        out[key] = group
    return out


def collect(args):
    import torch
    from arena import play
    from model import CATALOG, schema, load

    if args.out.exists() or not args.deals or args.deals.startswith('confirm'):
        raise ValueError('Expected a fresh development output and seed prefix')
    if args.parallel % args.workers or args.triples % args.parallel:
        raise ValueError('Use whole batches with equal triple counts per worker')
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(args.seed)
    spec = schema(2, args.runtime)
    nets, parents = {}, {}
    install_only = getattr(args, 'install_only', False)
    credit_first = getattr(args, 'credit_first', False)
    for pilot, path in [('net', args.checkpoint), ('past', args.past)]:
        nets[pilot], checkpoint = load(path, spec, args.device)
        meta = checkpoint['metadata']
        parents[pilot] = dict(teacher_free=meta.get('teacher_free'), games=meta['games'],
                              sha256=hashlib.sha256(path.read_bytes()).hexdigest())
        del checkpoint
    lane = parents['net']['teacher_free']
    if (type(lane) is not bool or parents['past']['teacher_free'] is not lane
            or parents['past']['games'] >= parents['net']['games']):
        raise ValueError('Expected an earlier Corp checkpoint from the same lineage')
    catalog = {c['id']: c for c in json.loads(CATALOG.read_bytes())}
    breakers = breaker_types(spec['cardIds'], catalog)
    # arena._decide applies temperature only to net. Corp is always past.
    config = dict(pool='varied', seed=args.deals, workers=args.workers, parallel=3*args.parallel,
                  runtime=args.runtime, binary=True, headless=True, selective=True,
                  maxSteps=6000, version=2, deterministic=True, temperature=.6)
    data = []
    started = perf_counter()
    with WorkerPool() as pool:
        for start in range(0, args.triples, args.parallel):
            jobs = [dict(index=i, corp='past', runner='net') for i in range(start, start+args.parallel)
                    for _ in ARMS]
            triples = None

            @contextmanager
            def simulator(*params):
                nonlocal triples
                with rollout(*params) as driver:
                    triples = Triples(driver, jobs, args.deals, breakers, install_only=install_only,
                                      credit_first=credit_first)
                    yield triples

            games, paths = play(config, jobs, nets, sample=True, record=False, pool=pool, simulator=simulator)
            if paths:
                raise ValueError('Interventions cannot generate PPO data')
            data.extend(triples.results(games))
            print('triples', len(data), 'eligible', sum(bool(r['event']) for r in data),
                  'seconds', round(perf_counter()-started, 2), flush=True)
    summary = report(data)
    result = dict(config=config, parents=parents, seed=args.seed, seconds=perf_counter()-started,
                  script=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(), encoder=spec['encoder'],
                  device=args.device, torch=str(torch.__version__), data=data, summary=summary)
    if install_only:
        result['install_only'] = True
    if credit_first:
        result['credit_first'] = True
    with args.out.open('x', encoding='utf8') as f:
        json.dump(result, f)
    return summary


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('checkpoint', type=Path)
    p.add_argument('past', type=Path)
    p.add_argument('out', type=Path)
    p.add_argument('--triples', type=positive, default=512)
    p.add_argument('--parallel', type=positive, default=32, help='Triples in flight, three games each')
    p.add_argument('--workers', type=positive, default=4)
    p.add_argument('--runtime', default='node')
    p.add_argument('--device', default='cpu', choices=('cpu', 'cuda'))
    p.add_argument('--deals', default='plans-a')
    p.add_argument('--seed', type=int, default=717)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument('--install-only', action='store_true',
                      help='Replace the immediate attack arm with the same installation followed by normal play')
    mode.add_argument('--credit-first', action='store_true',
                      help='Compare normal play, attacking now and taking one credit then attacking')
    summary = collect(p.parse_args())
    print(json.dumps(summary))
    if summary['invalid']:
        raise SystemExit('Incomplete triples, output preserved but comparisons withheld')
