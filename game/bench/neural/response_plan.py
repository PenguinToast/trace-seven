"""E1186. Fixed Scratch Runners for two controlled Corp best responses.

Run response_plan.py from operator game/ with Bun on PATH. The preview
authenticates the four Sweep endpoints without touching the running queue.
"""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

BASE = Path('.neural/cloud-sustain-e1148')
FILES = '73277504b82f476d2789f36eabcc88d8b171424779fddc3887e39915ba043b41'
ORIGINS = 'e8d45d4333b7e5c4a056025a2c750b59e92438d46710bc76a189ddbf0e7073fe'
START, ROUNDS = 2832, 40
ACTIVE = {'a0': ('a1', 'b0'), 'b1': ('a1', 'b0')}
TRAIN = {'a0': 1723, 'b1': 1733}
EVAL = {'a0': 1741, 'b1': 1747}
RUNTIME = '.neural/bounded-ab-source/'
SMOKE = (2, 2)


def require(test, why):
    if not test:
        raise ValueError(why)


def digest(raw):
    return sha256(raw).hexdigest()


def canonical(data):
    return json.dumps(data, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()


def parents(folder=BASE):
    raw = (folder/'origins.json').read_bytes()
    require(digest(raw) == ORIGINS, 'Changed Sweep ancestry')
    records = json.loads(raw)['parents']
    selected = {}
    for device in 'ab':
        for lane in (0, 1):
            name = device+str(lane)
            data = records['sustain-'+device]['lane'+str(lane)]
            require(data['job'] == 'sweep-'+device and data['lane'] == lane and data['update'] == 240
                    and data['rate'] == (3e-6 if name in ACTIVE else 6e-6), 'Changed Scratch assignments')
            selected[name] = data
    require(len({x['checkpoint'] for x in selected.values()}) == 4, 'Shared parent')
    return selected


def materialize(root, table):
    raw = (BASE/'files.json').read_bytes()
    require(digest(raw) == FILES and not root.exists(), 'Changed input inventory or existing destination')
    sources = json.loads(raw)
    ancestry = parents()
    members = {}
    for key, record in ancestry.items():
        member = '.neural/study/sustain-'+key[0]+('/parent.pt' if key[1]=='0' else '/lane1.pt')
        require(sources[member] == record['checkpoint'], 'Changed weight pin')
        members[member] = key+'.pt'
    for path in sources:
        if path.startswith(RUNTIME) and path != RUNTIME+'bench/rust/range.json':
            members[path] = 'source/'+path[len(RUNTIME):]
    root.mkdir()
    (root/'origins.json').write_bytes((BASE/'origins.json').read_bytes())
    require(parents(root) == ancestry, 'Changed origins during staging')
    with tarfile.open(BASE/'inputs.tar.gz', 'r|gz') as package:
        for item in package:
            if item.name not in members:
                continue
            rel = Path(members.pop(item.name))
            require(item.isfile() and 0 < item.size <= 64 << 20 and not rel.is_absolute()
                    and '..' not in rel.parts, 'Unexpected source or checkpoint')
            data = package.extractfile(item).read()
            require(digest(data) == sources[item.name], 'Changed archived bytes')
            target = root/rel
            target.parent.mkdir(exist_ok=True, parents=True)
            with target.open('xb') as f:
                f.write(data)
    require(not members, 'Incomplete Sweep input package')
    (root/'source/bench/rust/range.json').write_bytes(table)


def generate(root):
    import route_registration
    import fresh_registration
    require(route_registration.START+route_registration.ROUNDS == START, 'Overlapping schedule')
    table = fresh_registration.table(START, ROUNDS)
    materialize(root, table)
    pins = {}
    for origin in ACTIVE:
        seed = 'response-e1186-'+origin
        raw = subprocess.check_output(['bun', '--no-env-file', '--no-install',
                                      root/'source/bench/rust/policy_probe.ts',
                                      '--seed', seed, '--rounds', str(ROUNDS), '--shards', '1', '--shard', '0'])
        rounds = json.loads(raw)['rounds']
        require(len(rounds) == ROUNDS and all(r['seed'] == f'{seed}/{i}/0' and
                len(r['pairs']) == r['games'] == 432 for i, r in enumerate(rounds)), 'Bad chance schedule')
        key = digest(canonical([r['pairs'] for r in rounds]))
        if pins:
            require(key == pins['a0']['pairs'], 'Different physical matches')
        (root/(origin+'.json')).write_bytes(raw)
        tiny = [dict(r, games=SMOKE[1], parallel=SMOKE[1], pairs=r['pairs'][:SMOKE[1]])
                for r in rounds[:SMOKE[0]]]
        smoke = canonical(dict(rounds=tiny))
        (root/(origin+'-smoke.json')).write_bytes(smoke)
        pins[origin] = dict(pairs=key, full=digest(raw), smoke=digest(smoke))
    spec = dict(start=START, rounds=ROUNDS, table=digest(table), pins=pins,
                origins=ORIGINS, manifest=FILES, targets=ACTIVE, train=TRAIN, evaluation=EVAL)
    (root/'schedule.json').write_bytes(canonical(spec))
    return spec


if __name__ == '__main__':
    with TemporaryDirectory(dir='.neural') as temp:
        spec = generate(Path(temp)/'inputs')
        print(json.dumps(spec, sort_keys=True))
        print(digest(canonical(spec)))
