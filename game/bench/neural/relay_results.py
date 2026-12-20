"""E859. Authenticate every paired save and compare realized staging paths."""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_activity
import circuit_results as prior
import queue_relay as worker
import relay_plan as plan
from relay_rule import LANES, MID, ROUNDS, SEEDS, WORKLOADS, require
import relay_window as window
from span_window import _bind


def protocol():
    require(plan.TARGET.name == 'cloud-relay-e859' and (ROUNDS, MID) == (240, 120)
            and tuple(SEEDS) == worker.CROSSOVER.jobs == window.NAMES
            and len({s for pair in SEEDS.values() for s in pair}) == len(set(WORKLOADS.values())) == 4
            and plan.PLAN and plan.LAUNCH, 'Missing sealed E859 inputs')
    return replace(prior.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=ROUNDS,
                   arms={lane: {} for lane in LANES}, seeds=SEEDS, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


_inputs = _bind(prior._inputs, plan=plan, protocol=protocol)
_review = _bind(prior._review, plan=plan, WORKLOADS=WORKLOADS, SEEDS=SEEDS, worker=worker)
progress = _bind(prior.progress, _inputs=_inputs, _review=_review)
_training = _bind(prior._training, protocol=protocol)
_device = _bind(prior._device, window=window, _review=_review, worker=worker, _training=_training, plan=plan)
_checked = _bind(prior.report, _inputs=_inputs, protocol=protocol, _device=_device)


def compare(groups):
    """Reuse the two-GPU matched duration calculation with the same block widths."""
    rows = [[dict(row, large=row['overlap']) for row in group] for group in groups]
    scores = circuit_activity._contrast(rows)
    for before, after in (('standard', 'carry'), ('large', 'overlap')):
        selected = [r for g in groups for r in g if r['overlap'] == (after == 'overlap')]
        scores[after] = dict(scores.pop(before), repaired_updates=sum(r['repairs'] for r in selected))
        if after == 'overlap':
            scores[after]['games_ready_at_rollout_end'] = sum(r['ready'] for r in selected)
    scores['overlap_faster_pairs'] = scores.pop('large_faster_pairs')
    return scores


def report(attempt, controller=None):
    result = _checked(attempt, controller)
    # The full check above has authenticated the primary tapes. Do not
    # decompress all archives again for the small timing records.
    groups = []
    if result['pooled'] is not None:
        jobs = plan.jobs()
        for job, device in zip(jobs, result['devices'], strict=True):
            files = circuit_activity._markers(attempt/(job['name']+'.tar.gz'), device['archive'], job, ROUNDS)
            clock = json.loads(files['study.json'])['clock']
            evidence = {2*i+slot: worker.CROSSOVER.verify_marker(
                json.loads(files[f'{lane}/{i:04d}.ready.json']), job['name'], lane, i)
                for slot, lane in enumerate(LANES) for i in range(ROUNDS)}
            blocks = worker.CROSSOVER.score_blocks(job['name'], files, clock, evidence)
            groups.append(blocks)
            device['packing'] = compare([blocks])
    result['packing'] = compare(groups) if groups else None
    return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--progress', action='store_true')
    args = cli.parse_args()
    print(json.dumps((progress if args.progress else report)(args.attempt), allow_nan=False))
