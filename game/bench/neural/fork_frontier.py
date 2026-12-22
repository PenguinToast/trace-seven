"""E1404. Check the first restarted update against the original partial transcript.

Use only a fully published, independently checked wave-zero snapshot.
Recover the pre-crash frontier from the original marker hashes even after
a later snapshot retires the two physical weights.
"""
from hashlib import sha256
from heapq import heapify, heapreplace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_panels
import fork_plan
import published_window
from window_archive import encode

WINDOW = 'ef94c1274675de7b7cb245ff037586df803c249948cfbd8c2d2832c1d51bd176'
FAILED = '0fd94b1fbf365e184a3a788cc1167c87b9143051f5ce744f857bc971657ec6a5'
SIZE = 488361


def pin(raw):
    return sha256(raw).hexdigest()


def interrupted(traces, width, size, digest):
    """Replay Rust's slot refill order. Never treat the failure as an outcome."""
    require(type(width) is int and 1 <= width <= len(traces) and all(traces), 'Invalid frame width')
    slots = [(0, j) for j in range(width)]
    heapify(slots)
    starts = []
    for trace in traces:
        offset, slot = slots[0]
        starts.append(offset)
        heapreplace(slots, (offset+len(trace), slot))

    def prefix(n):
        return [t[:max(n-s, 0)] for s, t in zip(starts, traces, strict=True)]

    # A successful send appends one ordinal per active slot. Default
    # json.dump, including spaces, is the failure writer's wire format.
    lo, hi = 0, max(slots)[0]
    while lo < hi:
        mid = (lo+hi)//2
        if len(json.dumps(prefix(mid))) < size:
            lo = mid+1
        else:
            hi = mid
    before = prefix(lo)
    raw = json.dumps(before).encode()
    require(len(raw) == size and pin(raw) == digest, 'Changed pre-crash behavior')
    return dict(frames=lo, choices=sum(map(len, before)), active=sum(
        s <= lo < s+len(t) for s, t in zip(starts, traces, strict=True)))


SECOND = '2f06dae6be965889336784d4682c147c78ba8f871c9f7e6337e5e8314b5e90e5'
SECOND_FAILED = '2e4696250a1971d7fef528b3f8f589e20187cb426f46b47187b6847e60ac5533'


def verify(*, second=False):
    count, stem, expected, size, failed = (
        (74, 'lane1/0037', SECOND, 239452, SECOND_FAILED) if second else
        (61, 'lane1/0030', WINDOW, SIZE, FAILED))
    _, _, attempt = fork_panels.study(0)
    reader = fork_plan.readers(0)
    jobs, course, scripts = reader.inputs(attempt)
    job, = [j for j in jobs if j['name'] == 'traverse-a']
    files, manifest, archive, physical = published_window.read_with_hashes(attempt, job)
    checked = reader.review(files, manifest, job, course, scripts)
    n = manifest['count']
    require(n >= 2*(count//2+1) and checked['games'] == n*432, 'Restart has no verified successor')
    keys = [f'lane{i%2}/{i//2:04d}' for i in range(count)]
    hashes = physical | manifest['omitted']
    window = dict(manifest, count=count, terminal=False, markers={k: pin(files[k+'.ready.json']) for k in keys},
                  omitted={k+'.pt': hashes[k+'.pt'] for k in keys[:-2]})
    require(pin(encode(window)) == expected, 'Changed original restart window')
    work = json.loads(files[stem+'.json'])
    traces = json.loads(files.get(stem+'.provisional.json', files.get(
        stem+'.disputed.json', files[stem+'.choices.json'])))
    require(len(traces) == work['games'] == 432, 'Changed batch size')
    return dict(archive=archive, updates=n, recovered=checked['replays'], games=checked['games'],
                prior=expected, failed=failed, successor=hashes[stem+'.ready.json'],
                prefix=interrupted(traces, work['parallel'], size, failed))


if __name__ == '__main__':
    require(sys.argv[1:] in ([], ['--second']), 'Expected only --second')
    print(json.dumps(verify(second=len(sys.argv) == 2), sort_keys=True))
