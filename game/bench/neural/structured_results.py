"""E413 and E417. Compare compact 10 to compact 9 before and after Scratch training.

Read only local operator receipts and archive contents, never model objects.
From game/ run python -B bench/neural/structured_results.py ATTEMPT.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import heads_replicates as heads
from horizon_inputs import ORIGINS
import link_replicates as links
from dual_report import require


PROFILES = {'current': 'v9-pass', 'structured': 'v10-pass'}


def protocol(plan):
    require(plan.SEEDS == {'runs-402-a': 569, 'runs-402-b': 571}
            and plan.ROUNDS == 16 and plan.REGISTRATIONS == links.REGISTRATIONS,
            'Changed structured history schedule')
    return heads.Study(plan.TARGET.name, 'runs', plan.SEEDS, plan.ROUNDS, plan.EXE,
                       {arm: {'lr': 3e-6} for arm in PROFILES}, plan.PLAN, plan.LAUNCH, plan.REFERENCE)


def report(attempt):
    if attempt.parent.name == 'cloud-history-e417':
        import history_release as plan
    else:
        import structured_plan as plan
    study = protocol(plan)
    jobs, pins = heads.plan(attempt.parent, study=study)
    require([j['name'] for j in jobs] == list(study.seeds)
            and all(pins[k] == v for k, v in ORIGINS.items()) and pins[study.exe] == plan.SIM,
            'Unexpected inputs for structured history')
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=study)
    repeats = []
    for job in jobs:
        name = job['name']
        result = links.trial(attempt, job, pins, receipts[name], study, PROFILES)
        require(result['workload'] == plan.WORKLOADS[name] and '4090' in result['device'],
                'Changed workload or GPU')
        repeats.append(result)
    require(repeats[0]['past'] == repeats[1]['past'], 'Different evaluation rival')
    return dict(links.summarize(*repeats, PROFILES),
                note='Structured minus current. Endpoint compares final wins. Gain difference subtracts '
                     'the initial gap on the same openings. Intervals condition on each training seed. '
                     'Medium+guarded excludes Past. Family counts are descriptive. '
                     'Time covers committed training segments, excluding panels, idle time and abandoned work.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), allow_nan=False))
