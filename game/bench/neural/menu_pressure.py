"""E1410. Measure 251-choice naming menus in ordinary and planning training games.

From operator game/, run menu_pressure.py with CUDA hidden. Replay just the
two Complete Image registrations per update on the E1365 Windows actor.
The replay shards never determine the occupancy of the original batch.
"""
from bisect import bisect_right
from hashlib import sha256
from heapq import heapreplace
import json
from pathlib import Path
from struct import unpack_from
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import actor_promotion
from checkpoint_window import require
import curve_replay
import fork_assignment
import fork_plan
import menu_probe
import published_window
from span_window import _bind
import traverse_results


ACTOR = HERE.parent/'rust/target/release/trace7-sim.exe'
PIN = '932476e76a13e91887078f55fcdb36592c222d44fcd81fb40a2b310ebdb84737'
TERMINAL = {
    'traverse-a': 'c8c42ee97ffaedba2d0433b5088c0afce15f1923b53190fb0923c80fa775e1dd',
    'traverse-b': 'bcbcdf096700d597a20faa659b0248873a81902b106cd34466d5b0b497d64f1f',
}
# Bind the exact marker prefixes of wave zero A generation 7 and B generation 11.
# New publications may omit old weights, but must retain the original markers.
PREFIX = {
    'traverse-a': (97, '783ae45fab1adc19675df1b68da94182067d8ccf466ac3751851c701072760fe'),
    'traverse-b': (240, '8b548099545d0746fef51677a5e9bb5177c9585104aac995d363caa47c7979c9'),
}


def occupancy(lengths, width):
    """Rust refills in slot order on each frame. Return start times and final slot ends."""
    require(type(width) is int and 1 <= width <= len(lengths)
            and all(type(n) is int and n > 0 for n in lengths), 'Invalid schedule')
    slots = [(0, i) for i in range(width)]
    starts = []
    for n in lengths:
        start, slot = slots[0]
        starts.append(start)
        heapreplace(slots, (start+n, slot))
    return starts, sorted(t for t, _ in slots)


def active(ends, frame):
    # A seat completing at frame t-1 is already absent at frame t unless refilled.
    return len(ends)-bisect_right(ends, frame)


def sample(files, name, stems, gates, plan):
    """Keep the original deal IDs and the actual primary lengths even after repairs."""
    shards = [[], []]
    for slot in (0, 1):
        lane = f'lane{slot}'
        workload = files[lane+'-workload.json']
        require(sha256(workload).hexdigest() == plan.WORKLOADS[f'{name}-{slot}'], 'Wrong workload')
        rounds = json.loads(workload)['rounds']
        for i in range(slot, len(stems), 2):
            stem = f'{lane}/{i//2:04d}'
            spec = rounds[i//2]
            _, moves, checked, _ = actor_promotion.inputs(
                name, stem, stems[stem], files, spec, gates=gates)
            record = json.loads(files[stem+'.ready.json'])
            retired = record['log'][0]['replayed']
            primary = moves
            if retired:
                suffix = next(k for k in ('.provisional.json', '.disputed.json') if stem+k in files)
                raw = files[stem+suffix]
                require(sha256(raw).hexdigest() == record['files'][suffix], 'Unbound first rollout')
                primary = json.loads(raw)
                require(len(primary) == len(moves) and all(t == moves[j] for j, t in enumerate(primary)
                        if j not in retired), 'Changed original schedule')
            starts, ends = occupancy(list(map(len, primary)), 384)
            ids = [j for j, (corp, _) in enumerate(spec['pairs']) if 'complete_image' in corp['cards']]
            require(len(ids) == 2 and not set(ids).intersection(retired), 'Recheck the selected deals')
            # Frozen replay allows at most one contiguous section per seed prefix.
            for rows, j in zip(shards, ids, strict=True):
                rows.append(dict(stem=stem, deal=j, seed=spec['seed']+'/'+str(j),
                                 pair=spec['pairs'][j], choices=moves[j], checked=checked[j],
                                 start=starts[j], ends=ends))
    return shards


class Capture:
    """Pass the original bytes to the independent comparator, recording naming rows only."""
    def __init__(self, stream, rows, names, hits):
        self.stream, self.rows, self.names, self.hits = stream, rows, names, hits
        self.offsets = [0]*len(rows)
        self.header = None

    def read(self, n):
        data = self.stream.read(n)
        if self.header is None:
            self.header = unpack_from('<4I', data)
            return data
        _, length, live, done = self.header
        self.header = None
        at = done*16
        for _ in range(live):
            i, words, board, menu, _, _, seat = unpack_from('<II5h', data, at)
            if menu == 251:
                start = at+8+2*(52+board*32)
                ids = [unpack_from('<h', data, start+72*j)[0] for j in range(menu)]
                require(seat == 0 and ids == self.names, 'Unexpected naming menu')
                row = self.rows[i]
                pos = self.offsets[i]
                t = row['start'] + pos
                self.hits.append((row['stem'], row['deal'], t, active(row['ends'], t), row['choices'][pos]))
            self.offsets[i] += 1
            at += 8+2*words
        require(at == length == len(data), 'Incomplete width capture')
        return data


def replay(shards, names):
    hits = []
    counts = []
    for rows in shards:
        def check(stream, *args):
            reader = Capture(stream, rows, names, hits)
            proof = curve_replay.check_frames(reader, *args)
            require(reader.offsets == [len(r['choices']) for r in rows], 'Missing observed menus')
            return proof
        counts.append(_bind(menu_probe.replay, check_frames=check)(rows, ACTOR, 'replay-policy'))
    totals = {k: sum(c[k] for c in counts) for k in counts[0]}
    require(totals['games'] == 2*len(shards[0]), 'Missing replay games')
    return sorted(hits), totals


def summarize(hits):
    frames = {(s, t): n for s, i, t, n, move in hits}
    require(all(0 < n <= 384 and frames[s, t] == n for s, i, t, n, move in hits), 'Wrong occupancy')
    return dict(games=len({(s, i) for s, i, *_ in hits}), menus=len(hits), frames=len(frames),
                over_budget=sum(n*251 > 384*64 for n in frames.values()),
                at_least_248=sum(n >= 248 for n in frames.values()),
                full=sum(n == 384 for n in frames.values()), peak=max(frames.values(), default=0))


def study(planning, names):
    reader = fork_plan.readers(0) if planning else traverse_results.api
    plan = reader.plan if planning else traverse_results.plan
    attempt, = plan.TARGET.absolute().glob('attempt-*')
    cfg = json.loads((attempt/'selection.json').read_bytes())
    require(cfg['plan'] == reader.protocol().launch and cfg['attempt'] == attempt.name
            and (cfg['after']['sha256'] == fork_assignment.SELECTION if planning else
                 attempt.name == fork_assignment.ATTEMPT), 'Wrong study')
    jobs, course, scripts = reader.inputs(attempt)
    detail = {}
    for job in jobs:
        name = job['name']
        files, window, archive = published_window.read(attempt, job)
        reader.review(files, window, job, course, scripts)
        count, pin = PREFIX[name]
        if planning:
            require(window['count'] >= count, 'Missing published prefix')
        else:
            require(window['terminal'] and window['count'] == 480 and archive == TERMINAL[name],
                    'Wrong ordinary terminal')
            count = 480
        keys = [f'lane{i%2}/{i//2:04d}' for i in range(count)]
        stems = {s: window['markers'][s] for s in keys}
        digest = sha256(b''.join(bytes.fromhex(d) for d in stems.values())).hexdigest()
        require(not planning or digest == pin, 'Different wave-zero marker prefix')
        shards = sample(files, name, stems, plan.worker.CROSSOVER, plan)
        del files
        hits, proof = replay(shards, names)
        detail[name] = dict(markers=digest, count=count, checked=proof,
                            hits=hits, summary=summarize(hits))
    require(detail.keys() == PREFIX.keys(), 'Missing device')
    return detail


def run():
    actor_promotion.pinned(ACTOR, PIN)
    cards = sorted(json.loads((HERE.parents[1]/'data/cards.json').read_bytes()), key=lambda c: c['id'])
    names = [i for i, c in enumerate(cards, 1) if c['side'] == 'runner' and c['type'] != 'identity']
    require(len(names) == 251, 'Changed frozen naming vocabulary')
    data = dict(actor=PIN, ordinary=study(False, names), planning=study(True, names))
    actor_promotion.pinned(ACTOR, PIN)
    for name, entry in data['planning'].items():
        ordinary = [r for r in data['ordinary'][name]['hits']
                    if 2*int(r[0][-4:])+int(r[0][4]) < entry['count']]
        entry['matched_ordinary'] = summarize(ordinary)
        entry['same_deal'] = len({r[:2] for r in ordinary} & {r[:2] for r in entry['hits']})
    require({('lane1/0030', 183, 453, 248, 33), ('lane1/0037', 49, 204, 384, 211)}
            <= set(data['planning']['traverse-a']['hits']), 'Changed crash frames')
    return data


if __name__ == '__main__':
    require(len(sys.argv) == 1, 'No arguments expected')
    print(json.dumps(run(), sort_keys=True, allow_nan=False))
