"""E838. Reconstruct natural starts from the signed-off E769 control.

From game/ run natural_stream.py --build with CPU Torch. Output contains
only fixed split positions and hashes. Live actors consume no counters
or historical labels. No historical suffix is used in training.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import sys
from time import perf_counter

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require
import e769_inputs as source
from native import Manual, SEATS
import natural_prefix as prefix
import tail_pairs


ROOT = Path('.neural/natural-e838')
COUNT = 24


def sources(arm):
    """Authenticate all schedule and audit bytes before using a single prefix."""
    raw = (tail_pairs.ROOT/'trained.json').read_bytes()
    schedule = (source.ROOT/(arm+'.json')).read_bytes()
    require(digest(raw) == tail_pairs.REPORT and digest(schedule) == source.PINS[arm]
            and digest(source.EXE.read_bytes()) == source.SIM
            and digest(source.PARENTS[arm].read_bytes()) == source.HASHES[arm], 'Changed E769 input')
    learner = json.loads(raw)['learners'][arm]
    rounds = json.loads(schedule)['rounds']
    require(len(rounds) == COUNT, 'Incomplete E769 workload')
    records = []
    for label, folder, indices in (('prefix', source.ROOT, range(8)), ('suffix', tail_pairs.ROOT, range(8, COUNT))):
        witness = sha256()
        for i in indices:
            item = rounds[i]
            expected = dict(item, parallel=384, forced_passes=True, live_ice=True, subroutines=True, captions=True,
                            access_links=True, current_links=True, run_history=True, mode='policy', warmup=0)
            path = folder/'graph'/(arm+'-graph')/f'{i:04d}.json'
            require(expected == json.loads(path.read_bytes()) and item['games'] == len(item['pairs']) == prefix.GAMES,
                    'Changed simulator schedule')
            checks = [digest(path.with_suffix(f'.{k}.json').read_bytes()) for k in ('audit', 'choices')]
            for pin in checks:
                witness.update(bytes.fromhex(pin))
            records.append((path, digest(path.read_bytes()), *checks))
        require(witness.hexdigest() == learner[label]['audit_and_choices_sha256'], 'Changed archived E769 tapes')
    return records


def read(record):
    path, schedule, check, moves = record
    audit = path.with_suffix('.audit.json').read_bytes()
    actions = path.with_suffix('.choices.json').read_bytes()
    require((digest(path.read_bytes()), digest(audit), digest(actions)) == (schedule, check, moves),
            'Changed source since verification')
    result = json.loads(audit)
    require(result['streamed'] and not result['disputed'] and not result['replayed']
            and len(result['checked']) == prefix.GAMES, 'Expected independently verified games')
    return json.loads(actions), result['checked']


def reconstruct(record):
    from natural_assignment import candidates
    trace, checked = read(record)
    cut = {}
    def length(i, rows):
        cut[i] = cut.get(i, 0) + len(rows)
    sim = Manual(record[0], source.EXE, shadow=True)
    stats = prefix._reconstruct(sim, trace, checked, candidates(int(record[0].stem)), prefix.ORDINARY, (length, length))
    require(len(cut) == stats['continued'] and sum(cut.values()) == sum(stats['burn_in'].values()),
            'Missing private burn-in')
    # Keep no observations, seat identifiers, outcomes, lengths of games or live move labels.
    del stats['replay_s']
    return dict(cuts=sorted(cut.items()), evidence=stats, source=record[-1])


def build():
    start = perf_counter()
    records = {a: sources(a) for a in 'ab'}
    ROOT.mkdir(exist_ok=True)
    with ProcessPoolExecutor(max_workers=3) as pool:
        for a, tape in records.items():
            rows = list(pool.map(reconstruct, tape))
            data = json.dumps(rows, sort_keys=True, separators=(',', ':')).encode()
            path = ROOT/(a+'.balanced.json')
            if path.exists():
                require(path.read_bytes() == data, 'Inconsistent replays')
            else:
                with path.open('xb') as f:
                    f.write(data)
            print(a, digest(data), sum(len(r['cuts']) for r in rows),
                  sum(n for r in rows for _, n in r['cuts']), round(perf_counter()-start, 2), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--build', action='store_true', required=True)
    cli.parse_args()
    build()
