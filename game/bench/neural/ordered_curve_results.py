"""E428. Verify both complete development curves and ordered PPO coverage.

From game/ run python -B bench/neural/ordered_curve_results.py ATTEMPT.
Times in coverage are child phase totals, overlapping between learners.
Only the coordinator clock in totals is suitable for throughput.
"""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results as base
from dual_report import digest, require
import heads_replicates as heads
import ordered_curve_plan as plan
import ordered_learner


PROTOCOL = replace(base.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE,
                   rounds=plan.ROUNDS, seeds=plan.SEEDS, arms={k: {} for k in base.LANES},
                   manifest=plan.PLAN, launch=plan.LAUNCH, reference=plan.REFERENCE)


def coverage(files, runs, *, rounds=PROTOCOL.rounds, shared=False, streamed=False):
    """Require both passes for every accepted update, including restored prefixes."""
    if streamed:
        require(not shared, 'Choose a single learner receipt format')
        from stream_epoch import verify
    elif shared:
        from shared_epoch import verify
    else:
        verify = ordered_learner.verify
    result = {}
    for lane in base.LANES:
        modes = {k: 0 for k in ('none', 'links', 'dense')}
        if shared or streamed:
            modes['shared'] = 0
        batches = {k: 0 for k in ('forward', 'backward', 'board', 'actions')}
        maxima = {k: [0, 0] for k in ('peaks', 'maxima')}
        times = {k: 0. for k in ('rollout_s', 'credit_s', 'staging_s', 'save_s')}
        epochs = [0., 0.]
        decisions = observations = 0
        for i in range(rounds):
            log = json.loads(files[f'{lane}/{i:04d}.ready.json'])['log']
            record = verify(log)
            if streamed or (shared and record['fallback'] == 'shared'):
                require(log[-1]['shared']['device'] == 'cuda', 'CPU rehearsal in cloud PPO evidence')
            modes[record['fallback']] += 1
            observations += record['observations']
            decisions += log[-4]['decisions']
            for field, values in maxima.items():
                maxima[field] = list(map(max, values, record[field]))
            for j, counts in enumerate(record['passes']):
                for field in batches:
                    batches[field] += counts[field]
                epochs[j] += log[-1]['epochs_s'][j]
            for field in times:
                times[field] += log[-1][field]
        require(decisions == runs[lane]['decisions'], lane+' inconsistent accepted choices')
        result[lane] = dict(observations=observations, fallback=modes, epochs_s=epochs, ppo_s=sum(epochs),
                            **maxima, **batches, **times)
    return result


def report(attempt, controller=None, *, detail=None):
    source = Path(ordered_learner.__file__).read_bytes().replace(b'\r\n', b'\n')
    require(digest(source) == plan.SCRIPTS['ordered_learner.py'], 'Changed PPO coverage verifier')
    jobs, pins = heads.plan(attempt.parent, study=PROTOCOL)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=PROTOCOL)
    return base.summarize([base.device(attempt, j, receipts[j['name']], i, pins, plan, PROTOCOL,
                                       scripts=plan.SCRIPTS, coverage=coverage, detail=detail)
                           for i, j in enumerate(jobs)])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
