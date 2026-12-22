"""E1382. Does a million games of scaling change the value of keeping clicks together?

From operator game/ use turn_blocks.py ORIGIN SHARD with CUDA hidden and one
BLAS thread. Use --pilot for the same-weight control on a separate seed.
The two networks see only the public and Runner-visible history of their
own game. Assignment uses the public round and a precommitted coin stream.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
from random import Random
import shutil
import subprocess
import sys
import tarfile
from time import perf_counter

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import require, regular
from fork_precision import SUMMIT, history
import model
from peer_follow import save
import relay_parents
import stride_parents
import traverse_parents
import turn_switch as prior


REFERENCE = '38eae06d0f35b8afd8fcd6180aeeebcdeba4d3ed4e391ab0d73c7b18022a95f5'
CHAIN = 'edc5b442e932657873ae4581e411916a7efea75115ce6c4c4dc22385491e1f41'
ORIGINS, FIELD, LIMIT = prior.ORIGINS, prior.FIELD, prior.LIMIT
SHARDS, WIDTH = 2, 3
# Relative to the checkpoint assigned to the block's first round.
FLIPS = {'same': (0, 0), 'both': (1, 1), 'opening': (1, 0), 'follow': (0, 1)}
ARMS = ('early', 'late', *(k+str(i) for k in FLIPS for i in (0, 1)))
ROOT = Path('.neural')
OUTPUT = ROOT/'turn-blocks-e1382'


def lineage():
    chain = {key: [] for key in ORIGINS}
    for name in history.COURSES:
        field = history.panels.study(**{name: True})
        pin = SUMMIT['end'] if name == 'summit' else history.CLOSED[field.receipt][2]
        proof = prior.read(field.root/'through-240.json', pin)
        for (grid, lane), path in chain.items():
            table = proof['panels'][name+'-'+grid]
            start, end = [table[f'lane{lane}-{i}']['sha'] for i in (0, 240)]
            if not path:
                path.append(start)
            require(path[-1] == start and end not in path, 'Disconnected or repeated checkpoint')
            path.append(end)
    require(sha256(json.dumps(chain, sort_keys=True).encode()).hexdigest() == CHAIN, 'Changed ancestry')
    return chain


def identity(origin, pilot=False):
    require(origin in ORIGINS, 'Wrong origin')
    path = lineage()[origin]
    reference = prior.reference_hash()
    require(reference == REFERENCE, 'Changed planning referee')
    runtime = subprocess.check_output([shutil.which('bun'), '--version'], text=True).strip()
    code = {name: sha256(regular(HERE/name).read_bytes().replace(b'\r\n', b'\n')).hexdigest()
            for name in ('turn_blocks.py', 'turn_switch.py', 'turn_horizon.py',
                         prior.WORKER, 'offline/turn_branch.ts')}
    seed = ('blocks-pilot-e1382-' if pilot else 'blocks-dev-e1382-')+origin[0]
    return dict(origin=origin, seed=seed, chain=CHAIN, pins=[path[0], path[-1]], runtime=runtime,
                torch=str(torch.__version__), code=code, reference=reference)


def models(spec):
    grid, slot = spec['origin']
    lane = 'lane'+slot
    relay = ROOT/'cloud-relay-e859'
    first, last = spec['pins']
    with tarfile.open(regular(relay/'inputs.tar.gz'), mode='r|gz') as stream:
        name = f'.neural/study/relay-{grid}/'+('lane1.pt' if slot == '1' else 'parent.pt')
        for entry in stream:
            if entry.name == name:
                require(entry.isfile() and 0 < entry.size <= 64 << 20, 'Bad archive member')
                early = stream.extractfile(entry).read()
                break
        else:
            raise ValueError('Missing starting checkpoint')
    late = regular(ROOT/'summit-field-e1293/weights'/(last+'.pt')).read_bytes()
    nets = []
    for prefix, family, manifest, pin, raw in (
        ('relay', relay_parents, relay/'origins.json', stride_parents.MANIFEST, early),
        ('traverse', traverse_parents, ROOT/'cloud-traverse-e1343/origins.json', traverse_parents.PARENTS, late),
    ):
        job = prefix+'-'+grid
        record = family.decode(regular(manifest).read_bytes(), pin)[job][lane]
        family.admit(record, job, lane, raw)
        require(record['checkpoint'] == (first if prefix == 'relay' else last), 'Wrong endpoints')
        state = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
        schema = state['schema']
        require(state['metadata']['teacher_free'] is True and schema['profile'] == 'manual-compact-9-pass'
                and state['config'] == dict(width=192, depth=3, mechanics=True), 'Wrong architecture')
        net, _ = model.load(BytesIO(raw), schema, torch.device('cpu'))
        nets.append(net.eval().requires_grad_(False))
    require(nets[0].spec == nets[1].spec, 'Different observation inputs')
    return nets


def config(seed, start, width=WIDTH):
    return dict(seed=seed, limit=LIMIT, worlds=0,
                jobs=[dict(index=i, corp=rival, arm=arm, turn=3)
                      for i in range(start, start+width) for rival in FIELD for arm in ARMS])


def roles(seed, index, arm, turn):
    """Opening and rest of this public Runner round, in earlier/later bits.

    Offset 1 begins with a singleton. Only the second round of a full
    block changes hands. Never renumber a missed or skipped round.
    """
    require(arm in ARMS and type(turn) is int and turn >= 1, 'Invalid assignment')
    if arm in ('early', 'late'):
        return (int(arm == 'late'),)*2
    key = f'{seed}/{index}/'
    offset = sha256((key+'offset').encode()).digest()[0] & 1
    block, second = divmod(turn-1+offset, 2)
    initial = (sha256((key+str(block)).encode()).digest()[0] & 1) ^ int(arm[-1])
    x, y = FLIPS[arm[:-1]] if second and turn > 1 else (0, 0)
    return initial ^ x, initial ^ y


class Game(prior.Game):
    def __init__(self, job, zero, seed):
        super().__init__(job, zero)
        self.seed = seed
        self.owner = self.roles(1)[0]
        self.route = sha256()
        self.segments = [[0, 0]]

    def roles(self, turn):
        return roles(self.seed, self.job['index'], self.job['arm'], turn)

    def act(self, frame, moves, tv):
        phase = self.phase(frame)
        require(all(0 <= m < frame['count'] for m in moves), 'Invalid move')
        use = self.owner
        if phase == 'first':
            use, self.owner = self.roles(self.turn)
            self.segments.append([self.turn, 0])
        # Keep answering with the assigned policy through the Corp reply
        # and the next pre-action windows, up to the next voluntary main.
        self.segments[-1][1] += 1
        self.route.update(bytes([use]))
        choice = moves[use]
        self.tally[phase] += 1
        self.tally[phase+'_tv'] += tv
        self.tally[phase+'_different'] += int(moves[0] != moves[1])
        self.tally['late_rows'] += use
        self.trace.update(frame['row'].encode())
        self.trace.update(choice.to_bytes(4, 'little'))
        return choice

    def result(self):
        return dict(super().result(), route=self.route.hexdigest(), segments=self.segments)


class Blocks(prior.Switch):
    # The common-prefix assertion groups exactly the copies of one game.
    respond = torch.inference_mode()(prior._bind(prior.Switch.respond.__wrapped__, ARMS=ARMS))

    def __init__(self, actors, config):
        self.actors = actors
        self.rows = Counter()
        zero = torch.zeros(model.state_width(actors[0]))
        seed = config['seed']
        self.games = [Game(j, zero, seed) for j in config['jobs']]
        self.rng = [Random(json.dumps(['blocks-choice', seed, j['index']])) for j in config['jobs']]


play = prior._bind(prior.evaluate, Rollout=Blocks)
check_common = prior._bind(prior.validate, ARMS=ARMS)


def validate(rows, cfg):
    count = check_common(rows, cfg)
    for r in rows:
        segments = r['segments']
        require(segments and segments[0][0] == 0 and len(segments) == r['tally'].get('first', 0)+1,
                'Missing opening')
        expected = bytearray()
        previous = -1
        for turn, n in segments:
            require(previous < turn <= r['steps'] and type(n) is int
                    and int(turn > 0) <= n <= r['steps']-len(expected), 'Bad segment')
            previous = turn
            a, b = roles(cfg['seed'], r['index'], r['arm'], max(1, turn))
            if n:
                expected.append(a)
                expected.extend(bytes([b])*(n-1))
        require(len(expected) == sum(r['tally'].get(k, 0) for k in ('first','later','forced','other'))
                and sum(expected) == r['tally'].get('late_rows', 0)
                and sha256(expected).hexdigest() == r['route'], 'Wrong actor route')
    return count


def offsets(shard):
    require(shard in range(SHARDS) and 144 % (WIDTH*SHARDS) == 0, 'Bad shard')
    return range(shard*WIDTH, 144, WIDTH*SHARDS)


def checked(folder, spec, start):
    path = folder/f'{start}.json'
    raw = regular(path).read_bytes()
    doc = json.loads(raw)
    require(doc['spec'] == spec and doc['seconds'] > 0, 'Changed batch inputs')
    count = validate(doc['games'], config(spec['seed'], start))
    require(count == doc['rows'], 'Missing observations')
    return doc, sha256(raw).hexdigest()


def run(origin, shard, pilot=False):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and torch.get_num_threads() == 1, 'Use one CPU thread per shard')
    torch.manual_seed(1382)
    torch.use_deterministic_algorithms(True)
    spec = identity(origin, pilot)
    actors = models(spec)
    folder = OUTPUT/f'{origin}-{shard}'
    if not pilot:
        folder.mkdir(parents=True, exist_ok=True)
        require(not folder.is_symlink() and not (folder/'complete.json').exists(), 'Already complete')
    print(origin, shard, 'pilot' if pilot else 'ready', spec['seed'], flush=True)
    cmd = [shutil.which('bun'), '--no-install', '--no-env-file', 'bench/neural/'+prior.WORKER]
    hashes = {}
    with subprocess.Popen(cmd, cwd=HERE.parents[1], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          encoding='utf8') as proc:
        try:
            if pilot:
                cfg = config(spec['seed'], 0, 1)
                for same in (True, False):
                    games, counts = play(proc, [actors[0]]*2 if same else actors, cfg)
                    require(counts['runner'] == validate(games, cfg), 'Bad pilot count')
                    distinct = [len({g['trace'] for g in games if g['corp'] == f}) for f in FIELD]
                    require(all(n == 1 for n in distinct) if same else max(distinct) > 1, 'Pilot failed')
                    print('identical' if same else 'cross-age', counts['runner'], distinct, flush=True)
            else:
                for start in offsets(shard):
                    path = folder/f'{start}.json'
                    if not path.exists():
                        cfg = config(spec['seed'], start)
                        begin = perf_counter()
                        rows, counts = play(proc, actors, cfg)
                        require(counts['runner'] == validate(rows, cfg), 'Missing observation')
                        record = dict(games=rows, rows=counts['runner'], seconds=perf_counter()-begin, spec=spec)
                        save(path, record, exclusive=True)
                        require(json.loads(regular(path).read_bytes()) == record, 'Publication race')
                    doc, hashes[str(start)] = checked(folder, spec, start)
                    print(origin, shard, len(hashes), start, doc['rows'], round(doc['seconds'], 2), flush=True)
            proc.stdin.close()
            require(proc.wait(timeout=15) == 0, 'Worker exit')
        finally:
            if proc.poll() is None:
                proc.kill()
    require(identity(origin, pilot) == spec, 'Inputs changed during play')
    if not pilot:
        receipt = dict(spec=spec, batches=hashes)
        save(folder/'complete.json', receipt, exclusive=True)
        require(json.loads(regular(folder/'complete.json').read_bytes()) == receipt, 'Changed receipt')
        print('complete', origin, shard, flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('origin', choices=ORIGINS)
    cli.add_argument('shard', type=int, choices=range(SHARDS))
    cli.add_argument('--pilot', action='store_true')
    run(**vars(cli.parse_args()))
