"""E1448. Play paired development games with controlled access to registered lists.

Use the E1433 CPU environment from operator game/. Run list_play.py
--pilot a0 for the intact duplicate and intervention preflight. Use --lane a
or --lane b for the two corresponding independent streams of batches.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from time import perf_counter

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from async_snapshot import _claim
import arena
from checkpoint_window import regular, require, digest
from circuit_panels import study
from controls import _lineup, runtime_identity, reference_hash
from peer_follow import save
from span_window import _bind
from turn_robust import families
from workers import WorkerPool
from wire import words


ROOT = Path('.neural/list-play-e1448')
REFERENCE = '38eae06d0f35b8afd8fcd6180aeeebcdeba4d3ed4e391ab0d73c7b18022a95f5'
PARENT = '1b876a25cc64ab6e8879dd0d235148fdacdf46dd08cde61ad33b93f6b8c19852'
START = 'dd694d86dea537f608ec89c6ebde4560c6b2e9c7d27dbe06b065a6dc2d84420c'
ORIGINS = ('a0', 'a1', 'b0', 'b1')
SIDES = ('corp', 'runner')
FIELD = ('medium', 'guarded', 'past', 'hard')
ARMS = ('open', 'own', 'opposing', 'neither', 'anonymous')
PHASES = ('mulligan', 'first', 'later', 'other', 'forced')
WIDTH, LIMIT = 12, 24000


def mask(state, board, actions, modes):
    """Change only registered-list rows. Keep board and action indices intact."""
    zone = board[:, :, 1]
    corp, runner = zone == 1, zone == 2
    counts = torch.stack((corp.sum(1), runner.sum(1)), 1)
    n = counts.sum(1, keepdim=True)
    require(modes.shape == (len(board), 1) and ((modes >= 0) & (modes < len(ARMS))).all()
            and (counts > 0).all() and ((corp | runner) == (torch.arange(zone.size(1)) < n)).all()
            and ((state[:, 0] == 0) | (state[:, 0] == 1)).all(), 'Bad registration prefix')
    for ptr in (board[:, :, 20:22], actions[:, :, 2:4]):
        require(((ptr == 0) | ((ptr > n[:, :, None]) & (ptr <= zone.size(1)))).all(),
                'Link touches registration or outside board')
    own = zone == 1 + state[:, :1]
    opposing = zone == 2 - state[:, :1]
    remove = (own & ((modes == 2) | (modes == 3))) | (opposing & ((modes == 1) | (modes == 3)))
    out = board.masked_fill(remove[:, :, None], 0)
    out[:, :, 0].masked_fill_((modes == 4) & (corp | runner), 0)
    return out


def difference(left, right):
    """Only ascribe the first change if both observed histories still match."""
    for i, (a, b) in enumerate(zip(left, right)):
        require(a[:-1] == b[:-1], 'Observations differed before a sampled move changed')
        if a[-1] != b[-1]:
            require(a[0] == 'net' and a[1] in PHASES[:-1], 'Uncontrolled first difference')
            return dict(at=i, phase=a[1], turn=a[2])
    require(len(left) == len(right), 'One trajectory ended with no differing choice')
    return None


class Audit:
    def __init__(self, jobs, sham):
        self.jobs = jobs
        self.modes = torch.tensor([[0 if sham else i % len(ARMS)] for i in range(len(jobs))])
        self.steps = [[] for j in jobs]
        self.opened = [None]*len(jobs)
        self.pending = []
        self.exposure = Counter()

    def capture(self, module, args):
        state, board, actions = args
        ids = self.pending
        require(len(state) == len(ids) and len(ids) > 0, 'Unexpected candidate rows')
        require(all(self.jobs[i][SIDES[s]] == 'net' for i, s in zip(ids, state[:, 0].tolist(), strict=True)),
                'Wrong candidate side')
        modes = self.modes[ids]
        self.pending = []
        self.exposure.update(modes[:, 0].tolist())
        return state, mask(state, board, actions, modes), actions

    def decide(self, batch, *args, **kwargs):
        self.pending = [f['i'] for f in batch if f['pilot'] == 'net']
        chosen = arena._decide(batch, *args, **kwargs)
        require(not self.pending, 'Missed register treatment')
        for f, move in zip(batch, chosen, strict=True):
            i, player = f['i'], f['pilot']
            row = words(f['row'])
            b, n = int(row[0]), int(row[1])
            state = row[4:52]
            side, active, turn, phase = map(int, state[:4])
            require(self.jobs[i][f['side']] == player and SIDES[side] == f['side']
                    and 0 <= move < n and len(row) >= 52+32*b+36*n, 'Wrong routing or menu')
            if n == 1:
                label = 'forced'
            elif phase == 1:
                label = 'mulligan'
            elif side == active and phase == 2 and not state[24]:
                label = 'later' if self.opened[i] == turn else 'first'
                if player == 'net':
                    self.opened[i] = turn
            else:
                label = 'other'
            # Hash only the unmodified acting inputs, without the label tail.
            h = sha256(row[:2].tobytes() + row[4:52+32*b+36*n].tobytes()).digest()
            self.steps[i].append((player, label, turn, h, int(move)))
        return chosen


def layout(start, width, rival):
    return [dict(index=index, corp='net' if side == 'corp' else rival,
                 runner='net' if side == 'runner' else rival)
            for index in range(start, start+width) for side in SIDES for _ in ARMS]


def collect(audit, games, sham):
    require(len(games) == len(audit.jobs), 'Missing result')
    rows, exposure = [], Counter()
    for i, game in enumerate(games):
        job = audit.jobs[i]
        index = job['index']
        seat = SIDES.index('runner' if job['runner'] == 'net' else 'corp')
        arm = i % len(ARMS)
        a = i-arm
        log = audit.steps[i]
        phases = Counter(row[1] for row in log if row[0] == 'net')
        exposure[0 if sham else arm] += phases.total()
        require(game['i'] == i and game.get('winner') in SIDES and 'step_cap' not in game
                and 0 < game['steps'] <= LIMIT and phases.total() > 0
                and _lineup(game, 'dev') == _lineup(games[a], 'dev'), 'Different or incomplete game')
        change = difference(audit.steps[a], log)
        if change is None:
            require(all(game.get(k) == games[a].get(k) for k in ('winner', 'reason', 'steps')),
                    'Changed outcome on identical histories')
        require(not sham or change is None, 'Unmatched duplicate')
        if not arm:
            rows.append(dict(index=index, seat=SIDES[seat], lineup=_lineup(game, 'dev'), arms={}))
        rows[-1]['arms'][ARMS[arm]] = dict(winner=game['winner'], steps=game['steps'],
                                            phases=dict(phases), first=change)
    require(exposure == audit.exposure, 'Unaccounted candidate rows')
    return rows


@torch.inference_mode()
def play(spec, networks, pool, rival, start, width=WIDTH, sham=False):
    jobs = layout(start, width, rival)
    config = dict(spec['config'], parallel=len(jobs))
    audit = Audit(jobs, sham)
    run = _bind(arena.play.__wrapped__, _decide=audit.decide)
    active = {name: actor for name, actor in networks.items() if name in ('net', rival)}
    torch.manual_seed(spec['seed'])
    with active['net'].register_forward_pre_hook(audit.capture):
        games, training = run(config, jobs, active, sample=True, pool=pool)
    require(not training, 'Unexpected training data')
    return collect(audit, games, sham)

def files(origin):
    field = study(traverse=True)
    start = study(advance=True)
    pins = []
    for src, age, tag, check in ((field, 240, 'traverse', PARENT), (start, 0, 'advance', START)):
        path = regular(src.root/f'through-{age}.json')
        raw = path.read_bytes()
        require(sha256(raw).hexdigest() == check, 'Unexpected development source')
        table = json.loads(raw)['panels']
        pins.append(tuple(table[tag+'-'+g][f'lane{lane}-{age}']['sha'] for g, lane in ORIGINS))
    require(pins[0] == pins[1] and len(set(pins[0])) == 4 and origin in ORIGINS,
            'Wrong unchanged learner')
    pin = pins[0][ORIGINS.index(origin)]
    return dict(net=(field.root/'weights'/(pin+'.pt'), pin),
                past=(field.source/field.plan.PAST, field.plan.PAST_SHA))


def identity(origin, pilot=False):
    paths = files(origin)
    runtime = runtime_identity('bun')
    ref = reference_hash()
    require(ref == REFERENCE and runtime['version'] == '1.4.4'
            and all(digest(regular(p)) == v for p, v in paths.values()), 'Changed reference')
    tag = 'pilot' if pilot else 'dev'
    cfg = dict(seed=f'list-{tag}-e1448-'+origin[0], runtime='bun', pool='dev', workers=4, groups=1,
               manual=True, binary=True, version=2, headless=True, deterministic=True, temperature=.6,
               maxSteps=LIMIT)
    return dict(origin=origin, checkpoints={k: v for k, (_, v) in paths.items()}, reference=ref,
                code=sha256(regular(Path(__file__)).read_bytes().replace(b'\r\n', b'\n')).hexdigest(),
                runtime=runtime, torch=str(torch.__version__), seed=17, config=cfg)


def load(origin, spec):
    import model
    networks = {}
    live = model.schema(2, 'bun')
    for k, (path, pin) in files(origin).items():
        require(digest(regular(path)) == pin == spec['checkpoints'][k], 'Changed policy')
        schema = dict(live, profile='manual-compact-9-pass') if k == 'net' else live
        net, info = model.load(path, schema, 'cpu')
        require(info['schema'] == schema and schema['version'] == 2
                and schema['dimensions'] == dict(state=48, board=32, actions=36)
                and (k != 'net' or info['metadata']['teacher_free'] is True), 'Unexpected policy')
        networks[k] = net.eval()
    require(networks['net'].spec['cardIds'] == networks['past'].spec['cardIds'], 'Vocabularies differ')
    return networks


def pilot(origin):
    spec = identity(origin, True)
    nets = load(origin, spec)
    with WorkerPool() as pool:
        for foe, sham in [('medium', True), ('past', True), ('hard', True), ('hard', False)]:
            start = perf_counter()
            rows = play(spec, nets, pool, foe, 0, width=2, sham=sham)
            for row in rows:
                for result in row['arms'].values():
                    require(0 < sum(result['phases'].values()) <= result['steps'], 'Bad row count')
            print(foe, 'sham', sham, 'games', len(rows)*len(ARMS),
                  'frames', sum(sum(a['phases'].values()) for r in rows for a in r['arms'].values()),
                  'differences', sum(a['first'] is not None for r in rows for a in r['arms'].values()),
                  'seconds', round(perf_counter()-start, 2), flush=True)
    require(identity(origin, True) == spec, 'Pilot inputs changed')


def cpu():
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')


def schedule(lane):
    require(lane in ('a', 'b'), 'Bad grid')
    # Keep both siblings at the same depth of each shuffled panel.
    return [(lane+slot, rival, i) for i in range(0, 144, WIDTH)
            for rival in FIELD for slot in ('0', '1')]


def evidence(value):
    return sha256(json.dumps(value, sort_keys=True, allow_nan=False, separators=(',', ':')).encode()).hexdigest()


def check(record, spec, keys, rival, start):
    body = record['batch']
    require(record['sha256'] == evidence(body) and body['spec'] == spec
            and body['rival'] == rival and body['start'] == start and body['seconds'] > 0
            and len(body['rows']) == WIDTH*2, 'Changed batch')
    for j, row in enumerate(body['rows']):
        i = start+j//2
        c, r, lists, names = row['lineup']
        ids = tuple(n.rsplit('-', 1)[0] for n in names)
        require(row['index'] == i and row['seat'] == SIDES[j % 2] and set(row['arms']) == set(ARMS)
                and (ids, ((c, r), tuple(lists))) == keys[i], 'Unpaired registration')
        base = row['arms']['open']
        for arm, result in row['arms'].items():
            phases, change = result['phases'], result['first']
            require(result['winner'] in SIDES and 0 < result['steps'] <= LIMIT and set(phases) <= set(PHASES)
                    and all(type(n) is int and n > 0 for n in phases.values())
                    and 0 < sum(phases.values()) <= result['steps'], 'Invalid game')
            if change is None:
                require(result == base, 'Unexplained change')
            else:
                require(arm != 'open' and change['phase'] in PHASES[:-1]
                        and phases.get(change['phase'], 0) > 0 and 0 <= change['turn']
                        and 0 <= change['at'] < min(result['steps'], base['steps']), 'Unverified first move')
    return body['rows']


def read(path, spec, keys, rival, start):
    raw = regular(path).read_bytes()
    return check(json.loads(raw), spec, keys, rival, start), sha256(raw).hexdigest()


def run(lane):
    specs = {o: identity(o) for o in ORIGINS if o[0] == lane}
    nets = {o: load(o, spec) for o, spec in specs.items()}
    keys = families()
    folder = ROOT/lane
    folder.mkdir(parents=True, exist_ok=True)
    require(folder.resolve() == folder.absolute(), 'Wrong output directory')
    with _claim(folder), WorkerPool() as pool:
        stamps = {}
        for origin, rival, i in schedule(lane):
            name = f'{origin}-{rival}-{i}.json'
            path = folder/name
            spec = specs[origin]
            if not path.exists():
                start = perf_counter()
                rows = play(spec, nets[origin], pool, rival, i)
                batch = dict(spec=spec, rival=rival, start=i, rows=rows, seconds=perf_counter()-start)
                record = dict(batch=batch, sha256=evidence(batch))
                check(record, spec, keys, rival, i)
                save(path, record, exclusive=True)
                require(json.loads(regular(path).read_bytes()) == json.loads(json.dumps(record)),
                        'Published different result')
            _, stamps[name] = read(path, spec, keys, rival, i)
            print(lane, len(stamps), name, stamps[name], flush=True)
        require(all(identity(o) == s for o, s in specs.items()), 'Inputs changed during evaluation')
        final = folder/'complete.json'
        if not final.exists():
            save(final, stamps, exclusive=True)
        require(json.loads(regular(final).read_bytes()) == stamps, 'Different completed field')


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    options = cli.add_mutually_exclusive_group(required=True)
    options.add_argument('--pilot', choices=ORIGINS)
    options.add_argument('--lane', choices=('a', 'b'))
    args = cli.parse_args()
    cpu()
    if args.pilot:
        pilot(args.pilot)
    else:
        run(args.lane)
