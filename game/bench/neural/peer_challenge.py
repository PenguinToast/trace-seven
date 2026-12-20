"""E892. Do past training losses predict which peers remain challenging?

Use only the E541 masked training games, never its development panels.
For each learner and seat, freeze a distribution after 20 updates,
then score it on five complete future rotations. This is a diagnostic
of rival selection, not a counterfactual estimate of training gains.
"""
from hashlib import file_digest, sha256
from pathlib import Path
import argparse
import json
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import peer_league
from peer_proof import check
from lagged_credit import rotation
from dual_report import require


# E541 terminal checksums recorded at completion before looking at
# difficulty. Do not load weights, dev outcomes or opponent policies.
PAIRS = (
    ('ab', '40dfa21d943d4133aab208082d8dc437',
     ('16111eafbe1f6d0510e2da9b2319f448d1892bf53c5bed6a331033979984bfc2',
      '2880092c009674cf35097fb1d59fff7b2d8e750a24fd78f35854a77396485037')),
    ('cd', '5c3101a312dd4222a66bfb83efbdcb27',
     ('f9fd45a875b6b30faef88a2a7f3f91deed10ca889acfb4e3295cbf01f0d71ac3',
      '8ef6def612e25af0193b02627b8bd621ed52f641f7f7eb41493ab43e8e067cfc')),
)
SEATS = ('corp', 'runner')
RIVALS = range(4)
SPLIT = 20
GAMES = 432
PER_SEAT = 54


def read_training(source, name, pin):
    """Read only the accepted audit and marker for each training update."""
    prefix = '.neural/'+name+'/'
    selected = {f'{prefix}lane{slot}/{step:04d}.{kind}.json'
                for slot in (0, 1) for step in range(40) for kind in ('ready', 'audit')}
    raw = {}
    require(source.resolve(strict=True) == source.absolute() and source.is_file()
            and 0 < source.stat().st_size < 512 << 20, 'Unsafe E541 archive')
    with source.open('rb') as f:
        require(file_digest(f, 'sha256').hexdigest() == pin, 'Changed E541 training bytes')
        f.seek(0)
        with tarfile.open(fileobj=f, mode='r|gz') as data:
            for entry in data:
                if entry.name not in selected:
                    continue
                require(entry.name not in raw and entry.isfile() and 0 < entry.size < 1 << 20,
                        'Duplicate or invalid E541 witness')
                raw[entry.name] = data.extractfile(entry).read()
    require(raw.keys() == selected, 'Missing E541 witness')
    return {k[len(prefix):]: v for k, v in raw.items()}


def wins(checked, step):
    """The scheduled role names the frozen seat. Count the other seat's wins."""
    roles = rotation(GAMES, peer_league.ROLE_SEED, step)
    require(len(checked) == len(roles) == GAMES
            and all(type(r['deal']) is int and r['deal'] == i and r['winner'] in SEATS
                    for i, r in enumerate(checked))
            and all(roles.count(s) == PER_SEAT for s in SEATS), 'Invalid peer seat coverage')
    return tuple(sum(r['winner'] == seat for r, role in zip(checked, roles, strict=True)
                     if role is not None and role != seat) for seat in SEATS)


def pairs(files, seed):
    rows = []
    for step in range(40):
        by_role = {}
        schedules = set()
        for lane in ('lane0', 'lane1'):
            stem = f'{lane}/{step:04d}'
            marker = json.loads(files[stem+'.ready.json'])
            info = check(marker['log'], seed, lane, step, GAMES)
            audit = files[stem+'.audit.json']
            require(sha256(audit).hexdigest() == marker['files']['.audit.json']
                    and info['rotating'] not in by_role, 'Changed assignment or audit')
            schedules.add(marker['files']['.json'])
            by_role[info['rotating']] = info['peer'], wins(json.loads(audit)['checked'], step)
        peer, rotating = by_role[True]
        fixed, control = by_role[False]
        require(len(schedules) == 1 and fixed == peer_league.SEEDS.index(seed)
                and peer == (fixed+step) % 4, 'Unmatched schedules or rival assignment')
        rows.append((peer, rotating, control))
    return rows


def draw(counts, games):
    """Mix uniform draws equally with squared posterior loss frequency.

    Symmetric shrinkage is one update of prior exposure per opponent.
    """
    require(len(counts) == 4 and type(games) is int and games >= 0
            and all(type(v) is int and 0 <= v <= games for v in counts), 'Bad exposure')
    mass = [(games-v+PER_SEAT/2)**2 for v in counts]
    return [0.125 + 0.5*x/sum(mass) for x in mass]


def weights(histories, side, *, concentrated=False):
    counts = [0]*4
    for rows in histories:
        require(len(rows) == SPLIT and sorted(r[0] for r in rows) == sorted(list(RIVALS)*5),
                'Expected five completed training rotations')
        for peer, rotated, _ in rows:
            counts[peer] += rotated[side]
    if concentrated:
        # Sensitivity check only. Keep half the draws uniform and
        # split the remainder over the fewest prior wins, including ties.
        fewest = min(counts)
        return [0.125 + 0.5*(x == fewest)/counts.count(fewest) for x in counts]
    return draw(counts, len(histories)*5*PER_SEAT)


def contrast(block, side, q):
    """Percentage point change in loss exposure relative to a uniform draw."""
    require(len(block) == len(q) == 4 and {r[0] for r in block} == set(RIVALS)
            and min(q) >= 0.125 and abs(sum(q)-1) < 1e-10, 'Incomplete future block')
    raw = fixed = 0.
    for peer, rotating, control in block:
        shift = 100*(q[peer]-.25)/PER_SEAT
        raw -= shift*rotating[side]
        fixed -= shift*control[side]
    return raw, raw-fixed


def screen(rows, side, other, *, concentrated=False):
    import statistics
    result, scheduled = [], []
    for i in RIVALS:
        indices = [j for j in RIVALS if j != i] if other else [i]
        q = weights([rows[j][:SPLIT] for j in indices], side, concentrated=concentrated)
        scheduled.append(q)
        require(len(rows[i]) == 40, 'Incomplete future rotations')
        result.append([contrast(rows[i][j:j+4], side, q) for j in range(SPLIT, 40, 4)])

    def summarize(metric):
        table = [[values[metric] for values in learner] for learner in result]
        by_seed = list(map(statistics.mean, table))
        return dict(mean_pp=statistics.mean(by_seed), by_seed=by_seed,
                    by_cycle=list(map(statistics.mean, zip(*table, strict=True))))

    return dict(weights=scheduled, raw=summarize(0), paired=summarize(1))


def report():
    tables = []
    for group, tag, checksums in PAIRS:
        folder = Path(f'.neural/cloud-peer-{group}-e541/attempt-{tag}')
        for job, pin in zip(group, checksums, strict=True):
            name = 'peer-'+job
            raw = read_training(folder/(name+'.tar.gz'), name, pin)
            tables.append(pairs(raw, peer_league.SEEDS[len(tables)]))
    def evaluate(concentrated):
        return {seat: {label: screen(tables, side, cross, concentrated=concentrated)
                       for label, cross in [('local', False), ('others', True)]}
                for side, seat in enumerate(SEATS)}

    return dict(seeds=peer_league.SEEDS, split=SPLIT, arm_games_per_seat=4*40*PER_SEAT,
                seats=evaluate(False), exploratory=evaluate(True))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.parse_args()
    print(json.dumps(report(), allow_nan=False))
