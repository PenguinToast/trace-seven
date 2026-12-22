"""E1365. Freeze both two-round comparisons against the same four Traverse courses.

Run fork_assignment.py from the trusted operator game directory. Read only
the original assignments and first rollout commitments for matching. No
evaluation scores, weight loading, deployment or checkpoint selection.
"""
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require, regular
import published_window
import traverse_results as source


ATTEMPT = 'attempt-63de1fe57b6046888c472dd59656da6c'
SELECTION = '6ea0bd9189b8296b5e8edb14a6f94c71ccc997f8b1c45e7d3fdaeca5f60c34aa'
LAUNCH = 'ab8c7c7f4804b5960e687899cccbcd1be41d7b4107a958c69b7c396c57ae3b49'
PARENTS = '63c70e3be525601ab5438641f44f53f3742b671206a62b0b20f9900872512146'
START = '2d2e263ac0748957c9e8caf0c90f4c89c217e42c8830da382d18c0512ed72ddf'
ORDER = {'traverse-a': ('paired', 'single'), 'traverse-b': ('single', 'paired')}
PIN = 'fbcbf2b40ca8ac803c33760f620476452a640477c83936fe94540d4b8c23effe'


def digest(data):
    return sha256(data).hexdigest()


def opening(log):
    row = log[-4]
    require(row['iteration'] == 0 and row['teacher_free'] is True and row['games'] == 432,
            'Expected first ordinary batch')
    return {key: row[key] for key in ('rollout_sha256', 'behavior_sha256', 'decisions')}


def schedule():
    import circuit_panels
    field = circuit_panels.study(traverse=True)
    root = source.plan.TARGET.resolve(strict=True)
    a = root/ATTEMPT
    require(source.protocol().launch == LAUNCH and source.plan.parents.PARENTS == PARENTS
            and digest(regular(a/'selection.json').read_bytes()) == SELECTION
            and json.loads(regular(a/'deployed.json').read_bytes())['key'] == LAUNCH
            and (source.plan.MID, source.plan.ROUNDS) == (120, 240), 'Unexpected baseline attempt')
    start = regular((field.root/'through-0.json').absolute()).read_bytes()
    require(digest(start) == START, 'Unrecognized original panels')
    panels = json.loads(start)['panels']
    jobs, course, scripts = source._inputs(a)
    require([j['name'] for j in jobs] == list(ORDER), 'Wrong paired jobs')
    rows = []
    for job in jobs:
        name = job['name']
        files, manifest, _ = published_window.read(a, job)
        source._review(files, manifest, job, course, scripts)
        for slot, lane in enumerate(('lane0', 'lane1')):
            seed = source.plan.SEEDS[name][slot]
            raw = files[lane+'-workload.json']
            sha = digest(raw)
            record = course.assignment(seed, lane, sha)
            marker = json.loads(files[lane+'/0000.ready.json'])
            require(record == marker['log'][-1]['warm_rate'] and sha == source.plan.WORKLOADS[f'{name}-{slot}']
                    and record['parent']['checkpoint'] == panels[name][lane+'-0']['sha'],
                    'Changed deal stream or optimizer origin')
            rows.append(dict(job=name, lane=lane, learner=f'{name}/{lane}', order=ORDER[name],
                             settings=record, initial=opening(marker['log'])))
        del files
    return dict(launch=LAUNCH, parents=PARENTS, start=START, points=[120, 240], rows=rows)


def checked():
    data = schedule()
    pin = digest(json.dumps(data, sort_keys=True, separators=(',', ':'), allow_nan=False).encode())
    require(pin == PIN, 'Changed paired baseline '+pin)
    return data


if __name__ == '__main__':
    manifest = checked()
    print(json.dumps(dict(pin=PIN, points=manifest['points'], learners=[
        (r['learner'], r['settings']['seed'], r['settings']['rate'], r['initial']['decisions'])
        for r in manifest['rows']]), allow_nan=False))
