"""E1435. Offline balanced planning schedule. No deployment or package writes.

From operator game/ run balanced_fork.py in the fork_progress environment.
Check E1365, both sealed E1367 settings and the first E1434 prefix. Reuse
existing learner IDs and deal streams. Future deployment needs distinct
packages, launch keys and confirmation of concurrent resource usage.
"""
from ast import literal_eval
import json
from math import isfinite
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_assignment as baseline
import fork_overlay
import fork_overhead
import fork_plan
import fork_receipt
import published_window
import queue_fork
from span_window import _bind


# The higher inherited rate belongs to A1 and B0. Opposite phases on
# the two devices would put both high rates in one arm for a full wave.
ORDERS = {'lane0': ('paired', 'single'), 'lane1': ('single', 'paired')}
PIN = baseline.digest(json.dumps(dict(original=baseline.PIN, orders=ORDERS),
                                 sort_keys=True, separators=(',', ':')).encode())


def settings(data, wave):
    """Generate a fork_settings.py payload in memory from a sealed original."""
    original = fork_overlay.settings(data, wave)
    require(baseline.digest(original.encode()) == queue_fork.SETTINGS[wave], 'Changed source settings')
    fields = {name: literal_eval(value) for name, value in
              (line.split(' = ', 1) for line in original.splitlines())}
    require(fields['PIN'] == baseline.PIN and fields['WAVE'] == wave, 'Wrong planning inputs')
    fields['PIN'] = PIN
    arms = fields['ARMS']
    for row in data['rows']:
        name = row['learner']
        arms[name] = (ORDERS[row['lane']][wave], *arms[name][1:])
    for job in baseline.ORDER:
        require({arms[job+'/'+lane][0] for lane in ORDERS} == {'single', 'paired'}, 'Unbalanced device')
    for mode in ('paired', 'single'):
        require(sorted(r[2] for r in arms.values() if r[0] == mode) == [3e-6, 6e-6], 'Unbalanced rates')
    payload = ''.join(f'{key} = {value!r}\n' for key, value in fields.items()).encode()
    compile(payload, 'fork_settings.py', 'exec')
    return payload


def check(log, job, lane, wave, *, smoke=False):
    """Lane-local equivalent of fork_receipt.check, with the same checks on retries."""
    require(job in baseline.ORDER and lane in ORDERS and type(wave) is int and wave in (0, 1),
            'Unexpected balanced lane')
    validate = _bind(fork_receipt.check, ORDER={job: ORDERS[lane]}, PIN=PIN)
    validate(log, job, lane, wave, smoke=smoke)


def estimate(paired, single):
    """Count-only model. Assume matched ordinary cost and fixed time per treatment."""
    require(all(type(t) in (float, int) and isfinite(t) and t >= 0 for t in (paired, single)),
            'Invalid supplementary time')
    each = (paired+single)/2
    return dict(original_s=[paired, single], balanced_s=[each, each],
                original_gap_s=abs(paired-single), balanced_gap_s=0.,
                ideal_wall_saved_s=max(paired, single)-each)


def report():
    data = baseline.checked()
    pins = []
    for wave in range(2):
        plan = fork_plan.course(wave)
        _, _, source = plan._sealed(plan.TARGET.absolute())
        require(source['fork_settings.py'] == queue_fork.SETTINGS[wave], 'Wrong sealed inputs')
        pins.append(baseline.digest(settings(data, wave)))
    require(len(set((*queue_fork.SETTINGS, *pins))) == 4, 'Reused settings')
    reader = fork_plan.readers(0)
    attempt, = reader.plan.TARGET.absolute().glob('attempt-*')
    jobs, course, scripts = reader.inputs(attempt)
    expected = {r['learner']: r['settings'] for r in data['rows']}
    seconds, counts = {}, [0, 0]
    for job in jobs:
        files, manifest, _ = published_window.read(attempt, job)
        require(manifest['count'] >= 240, 'Incomplete prefix')
        reader.review(files, manifest, job, course, scripts)
        name = job['name']
        mode = baseline.ORDER[name][0]
        seconds[mode] = fork_overhead.measure(files, name, 0, 240)['seconds']
        for i in range(240):
            lane = 'lane'+str(i%2)
            log = json.loads(files[f'{lane}/{i//2:04d}.ready.json'])['log']
            timer = log[-1]
            require(timer['warm_rate'] == expected[name+'/'+lane], 'Changed optimizer or deal stream')
            # The original is already authenticated by review and measure.
            # Project only its two schedule tags on a copy. These are
            # validator fixtures, never new training or recovery evidence.
            wave = ORDERS[lane].index(mode)
            fixture = [*log[:-1], dict(timer, planning=dict(timer['planning'], wave=wave, pin=PIN))]
            check(fixture, name, lane, wave)
            counts[wave] += 1
        del files
    require(counts == [240, 240], 'Missing planning evidence')
    return dict(pin=PIN, settings=pins, projected_checks=counts, estimate=estimate(**seconds))


if __name__ == '__main__':
    print(json.dumps(report(), sort_keys=True, allow_nan=False))
