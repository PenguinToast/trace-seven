"""E799. Stage a primary-only score readback crossover on the E763 worker.

For new packages only. Embed the schedule in the sealed native.py before
any learning changes. The treatment is pinned buffer readback during CPU
work. Leave the frozen arg, recovery path and all audits intact. Run
readback_crossover.py from game/ to rehearse the overlay without a GPU.
"""
from hashlib import sha256
import json
from pathlib import Path
import tarfile

NATIVE = 'c2bd026d426231d890b00043959aac596baac96100fb01f62a22b34612c31786'
ARENA = 'aea345027a041a9cb2f6ba09296583b6311a41c7530e125829c0722bca2edd81'


def schedule(device, lane):
    """Pair the first deal stream for parity. Warm up, then ABBA and BAAB."""
    if device not in (0, 1) or lane not in (0, 1):
        raise ValueError('Expected a two-GPU pair')
    pattern = (False, True, True, False, True, False, False, True)
    return (bool(device ^ lane),) + (False,)*7 + tuple(
        enabled ^ bool(device) for enabled in pattern for _ in range(4))


def inject(native, arena, device):
    """Return bytes for one GPU. Never write into an existing package."""
    if sha256(native).hexdigest() != NATIVE or sha256(arena).hexdigest() != ARENA:
        raise ValueError('Wrong shared actor package')
    modes = {'lane'+str(lane): schedule(device, lane) for lane in range(2)}
    text = native.decode()
    start = '            results, trajectories = play(primary, jobs,'
    option = 'pinned_readback=pinned_readback, pipeline=pipeline,'
    timer = 'dict(warm_rate=warm, shared=shared,'
    for anchor in (start, option, timer):
        if text.count(anchor) != 1:
            raise ValueError('Missing E763 instrumentation point')
    text = text.replace(start, f"""            if pinned_readback or pipeline or split or early is not None or not packed_rollout:
                raise ValueError('Expected blocking single primary actor')
            primary_pinned = {modes!r}[args.output.name][i]
{start}""").replace(option, 'pinned_readback=primary_pinned, pipeline=pipeline,')
    text = text.replace(timer, 'dict(primary_pinned=primary_pinned, warm_rate=warm, shared=shared,')
    compile(text, 'native.py', 'exec')
    return text.encode()


def verify(log, device, lane, i):
    """Require evidence from the actual primary actor, independently of its timer."""
    if not 0 <= i < 40:
        raise ValueError('Bad update')
    enabled = schedule(device, lane)[i]
    primary = next(row['arena'] for row in log if 'arena' in row)
    update, = (row for row in log if 'iteration' in row)
    if not (update['iteration'] == i and update['teacher_free'] is True and update['games'] == 432
            and log[-1]['primary_pinned'] is enabled and primary['readback_bytes'] > 0
            and ('readback_wait_s' in primary) == enabled and primary.get('readback_wait_s', 0) >= 0):
        raise ValueError('Unmatched score readback')
    return update


def check_pair(a, b, device):
    x, y = (verify(log, device, lane, 0) for lane, log in enumerate((a, b)))
    for key in ('rollout_sha256', 'behavior_sha256'):
        if x[key] != y[key] or len(bytes.fromhex(x[key])) != 32:
            raise ValueError('Different opening actor outputs')


def blocks(device, files, clock):
    """After full archive and clock validation, measure consecutive save windows.

    Use the primary arena from the lane log. The commit marker omits arena
    lines. Keep any recovery time in the elapsed clock, once per update.
    """
    logs = []
    for lane in range(2):
        records = iter(map(json.loads, files[f'lane{lane}.log'].splitlines()))
        for i in range(40):
            marker = json.loads(files[f'lane{lane}/{i:04d}.ready.json'])['log']
            primary = next(records)
            row = next(records)
            while 'arena' in row:
                row = next(records)
            if [row] + [next(records) for _ in marker[1:]] != marker:
                raise ValueError('Actor log disagrees with marker')
            log = [primary, *marker]
            verify(log, device, lane, i)
            if i == 0:
                logs.append(log)
        if next(records, None) is not None:
            raise ValueError('Unexpected extra update')
    check_pair(*logs, device)
    saved = {e['index']: e['clock'] for r in clock['runs'] for e in r['events'] if e['event'] == 'saved'}
    if sorted(saved) != list(range(80)) or any(saved[i] <= saved[i-1] for i in range(1, 80)):
        raise ValueError('Incomplete or out-of-order saves')
    return [dict(start=i, pinned=schedule(device, 0)[i], games=8*432,
                 seconds=saved[2*i+7]-saved[2*i-1]) for i in range(8, 40, 4)]


def rehearse():
    prefix = '.neural/bounded-ab-source/bench/neural/'
    with tarfile.open(Path('.neural/cloud-shared-e763/inputs.tar.gz')) as f:
        native, arena = [f.extractfile(prefix+name+'.py').read() for name in ('native', 'arena')]
    return [sha256(inject(native, arena, gpu)).hexdigest() for gpu in range(2)]


if __name__ == '__main__':
    print(json.dumps(rehearse()))
