"""E799. Stage a primary-only score readback crossover on the E763 worker.

Use Crossover(tuple(SEEDS)) for both devices. Both lanes of a named job
run on the same device. Store the new native.py hash in the study manifest.
Keep recovery on the original blocking path. Run readback_crossover.py
from game/ to rehearse the common overlay without a GPU.
"""
from dataclasses import dataclass
from hashlib import sha256
import json
from math import isfinite
from pathlib import Path
import re
import tarfile

NATIVE = 'c2bd026d426231d890b00043959aac596baac96100fb01f62a22b34612c31786'
ARENA = 'aea345027a041a9cb2f6ba09296583b6311a41c7530e125829c0722bca2edd81'
LANES = ('lane0', 'lane1')


def schedule(device, lane):
    """Pair the first deal stream for parity. Warm up, then ABBA and BAAB."""
    if type(device) is not int or device not in (0, 1) or type(lane) is not int or lane not in (0, 1):
        raise ValueError('Expected a two-GPU pair')
    pattern = (False, True, True, False, True, False, False, True)
    return (bool(device ^ lane),) + (False,)*7 + tuple(
        enabled ^ bool(device) for enabled in pattern for _ in range(4))


@dataclass(frozen=True)
class Crossover:
    jobs: tuple[str, str]
    baseline_credit: bool = False

    def __post_init__(self):
        if (type(self.jobs) is not tuple or len(self.jobs) != 2 or self.jobs[0] == self.jobs[1]
                or any(type(k) is not str or not re.fullmatch('[a-z0-9]+(-[a-z0-9]+)*', k) for k in self.jobs)
                or type(self.baseline_credit) is not bool):
            raise ValueError('Expected two distinct job identifiers in GPU order')

    def inject(self, native, arena, *, edits=()):
        """Compile one module in memory. Apply the study's learner edits after adjudication."""
        if sha256(native).hexdigest() != NATIVE or sha256(arena).hexdigest() != ARENA:
            raise ValueError('Wrong shared actor package')
        modes = {(job, lane): schedule(d, slot) for d, job in enumerate(self.jobs)
                 for slot, lane in enumerate(LANES)}
        # warm_rate.admit checks job and lane against seeds, paired deals and
        # starting weights. Both children see CUDA device zero. Resume keeps i.
        text = native.decode()
        start = '            results, trajectories = play(primary, jobs,'
        option = 'pinned_readback=pinned_readback, pipeline=pipeline,'
        credit = '        del prepared, trajectories'
        timer = 'dict(warm_rate=warm, shared=shared,'
        end = '        end = phase_end()\n        total = end - start'
        for anchor in (start, option, credit, timer, end):
            if text.count(anchor) != 1:
                raise ValueError('Missing E763 instrumentation point')
        text = text.replace(start, f"""            if pinned_readback or pipeline or split or early is not None or not packed_rollout:
                raise ValueError('Expected blocking single primary actor')
            readback_job = args.output.parent.name
            readback_lane = args.output.name
            primary_pinned = {modes!r}[readback_job, readback_lane][i]
{start}""").replace(option, 'pinned_readback=primary_pinned, pipeline=pipeline,')
        text = text.replace(timer, 'dict(primary_pinned=primary_pinned, readback_job=readback_job, '
                            'readback_lane=readback_lane, readback_behavior=readback_behavior, warm_rate=warm, shared=shared,')
        # Record the accepted behavior before any optional change to PPO credit.
        before, rest = text.split(credit)
        learner, after = (credit+rest).split(end)
        for old, new in edits:
            if learner.count(old) != 1:
                raise ValueError('Changed or misplaced learner edit')
            learner = learner.replace(old, new)
        text = before + '        readback_behavior = behavior.hexdigest()\n' + learner + end + after
        compile(text, 'native.py', 'exec')
        return text.encode()

    def verify_marker(self, log, job, lane, i, *, smoke=False):
        """Check a committed or restored timer. Return the pre-intervention opening signature."""
        if type(smoke) is not bool or type(i) is not int or not 0 <= i < (4 if smoke else 40):
            raise ValueError('Bad update')
        enabled = schedule(self.jobs.index(job), LANES.index(lane))[i]
        update, = (r for r in log if 'iteration' in r)
        timer = log[-1]
        key = 'baseline_behavior_sha256' if self.baseline_credit else 'behavior_sha256'
        for field in {'rollout_sha256', 'behavior_sha256', key}:
            digest = update.get(field)
            if type(digest) is not str or not re.fullmatch('[0-9a-f]{64}', digest):
                raise ValueError('Invalid actor fingerprint')
        if not (update['iteration'] == i and update['teacher_free'] is True
                and update['games'] == (2 if smoke else 432)
                and timer.get('readback_job') == job and timer.get('readback_lane') == lane
                and timer.get('primary_pinned') is enabled and timer.get('readback_behavior') == update[key]):
            raise ValueError('Unmatched score readback')
        return update['rollout_sha256'], update[key]

    def verify_receipt(self, path, row, *, smoke=False):
        """Call before queue.receipt in a child and on every restored ready marker.

        The learner gate guarantees lane0 has published its opening before
        lane1 may commit. No extra polling, publication or GPU work here.
        """
        root, lane = path.parent.parent, path.parent.name
        if not re.fullmatch(r'[0-9]{4}\.ready\.json', path.name):
            raise ValueError('Expected a ready marker')
        i = int(path.name[:4])
        signature = self.verify_marker(row['log'], root.name, lane, i, smoke=smoke)
        if i == 0 and lane == 'lane1':
            sibling = json.loads((root/'lane0'/path.name).read_bytes())
            if self.verify_marker(sibling['log'], root.name, 'lane0', 0, smoke=smoke) != signature:
                raise ValueError('Different opening actor outputs')

    def blocks(self, job, files, clock):
        """After archive and clock validation, measure uninterrupted save windows.

        Arena telemetry is outside the marker log and absent on restored
        updates. Never report a throughput comparison from a partial clock.
        """
        openings = []
        for lane in LANES:
            records = iter(map(json.loads, files[lane+'.log'].splitlines()))
            for i in range(40):
                marker = json.loads(files[f'{lane}/{i:04d}.ready.json'])['log']
                signature = self.verify_marker(marker, job, lane, i)
                if not i:
                    openings.append(signature)
                primary = next(records, {}).get('arena', {})
                wait = primary.get('readback_wait_s', 0)
                count = primary.get('readback_bytes')
                if not (primary.get('games') == 432 and type(count) is int and count > 0
                        and ('readback_wait_s' in primary) == marker[-1]['primary_pinned']
                        and type(wait) in (float, int) and isfinite(wait) and wait >= 0):
                    raise ValueError('Missing or inconsistent primary arena')
                row = next(records, None)
                while row and 'arena' in row:
                    if 'readback_wait_s' in row['arena']:
                        raise ValueError('Unexpected pinned recovery')
                    row = next(records, None)
                if [row] + [next(records, None) for _ in marker[1:]] != marker:
                    raise ValueError('Actor log disagrees with marker')
            if next(records, None) is not None:
                raise ValueError('Unexpected extra update')
        if openings[0] != openings[1]:
            raise ValueError('Different opening actor outputs')
        saves = [(e['index'], e['clock']) for r in clock['runs'] for e in r['events'] if e['event'] == 'saved']
        if sorted(k for k, _ in saves) != list(range(80)):
            raise ValueError('Incomplete or duplicate saves')
        saved = dict(saves)
        if any(not isfinite(t) or (i and t <= saved[i-1]) for i, t in saves):
            raise ValueError('Out-of-order saves')
        return [dict(start=i, pinned=schedule(self.jobs.index(job), 0)[i], games=8*432,
                     seconds=saved[2*i+7]-saved[2*i-1]) for i in range(8, 40, 4)]


def source():
    prefix = '.neural/bounded-ab-source/bench/neural/'
    with tarfile.open(Path('.neural/cloud-shared-e763/inputs.tar.gz')) as f:
        return tuple(f.extractfile(prefix+name+'.py').read() for name in ('native', 'arena'))


def rehearse():
    example = Crossover(('rehearsal-a', 'rehearsal-b'))
    return sha256(example.inject(*source())).hexdigest()


if __name__ == '__main__':
    print(json.dumps(rehearse()))
