"""E900. Check Stride's training receipts and compare the E901 verifier paths.

Direct/ordinary ratios measure complete learner throughput at matched saves.
Only uninterrupted pairs have comparable clocks. --progress authenticates
published windows without scoring a partial trial.
"""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_activity
import circuit_results as prior
import queue_stride as worker
from span_window import _bind
import stride_plan as plan
from stride_rule import LANES, MID, ROUNDS, SEEDS, WORKLOADS, require
import stride_window as window


def protocol():
    require(plan.TARGET.name == 'cloud-stride-e900' and (ROUNDS, MID) == (240, 120)
            and tuple(SEEDS) == worker.CROSSOVER.jobs == window.NAMES
            and len({s for pair in SEEDS.values() for s in pair}) == len(set(WORKLOADS.values())) == 4
            and plan.PLAN and plan.LAUNCH, 'Missing sealed E900 inputs')
    return replace(prior.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=ROUNDS,
                   arms={lane: {} for lane in LANES}, seeds=SEEDS, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


_inputs = _bind(prior._inputs, plan=plan, protocol=protocol)
_review = _bind(prior._review, plan=plan, WORKLOADS=WORKLOADS, SEEDS=SEEDS, worker=worker)
progress = _bind(prior.progress, _inputs=_inputs, _review=_review)
_training = _bind(prior._training, protocol=protocol)


class _Trial:
    """Capture scores during the normal tape check, after the clock check."""
    blocks = None

    def verify_archive(self, name, files):
        evidence = worker.CROSSOVER.verify_archive(name, files)
        study = json.loads(files['study.json'])
        if not study['resumed']:
            self.blocks = worker.CROSSOVER.score_blocks(name, files, study['clock'], evidence)
        return evidence


def _device(attempt, job, sha, slot, course, scripts):
    # Use a private reader per invocation. Only compact scores enter the
    # verified terminal cache. No second archive scan or global gate patch.
    trial = _Trial()
    read = _bind(prior._device, window=window, _review=_review, worker=SimpleNamespace(CROSSOVER=trial),
                 _training=_training, plan=plan)
    result = read(attempt, job, sha, slot, course, scripts)
    require(result['resumed'] is (trial.blocks is None), 'Missing verifier comparison')
    return dict(result, referee_blocks=trial.blocks)


_checked = _bind(prior.report, _inputs=_inputs, protocol=protocol, _device=_device)


def compare(groups):
    rows = [[dict(row, large=row['direct']) for row in group] for group in groups]
    require(all([r['start'] for r in group] == list(range(16, ROUNDS, 8)) for group in rows),
            'Incomplete verifier blocks')
    scores = circuit_activity._contrast(rows)
    for before, after in (('standard', 'ordinary'), ('large', 'direct')):
        repairs = sum(r['repairs'] for group in groups for r in group if r['direct'] is (after == 'direct'))
        scores[after] = dict(scores.pop(before), repaired_updates=repairs)
    scores['direct_faster_pairs'] = scores.pop('large_faster_pairs')
    return scores


def report(attempt, controller=None):
    result = _checked(attempt, controller)
    devices = result['devices']
    groups = [device.pop('referee_blocks') for device in devices]
    result['referee'] = None
    if result['pooled'] is not None:
        require(len(groups) == 2 and all(groups), 'Expected both verifier clocks')
        result['referee'] = compare(groups)
        for device, group in zip(devices, groups, strict=True):
            device['referee'] = compare([group])
    return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--progress', action='store_true')
    args = cli.parse_args()
    print(json.dumps((progress if args.progress else report)(args.attempt), allow_nan=False))
