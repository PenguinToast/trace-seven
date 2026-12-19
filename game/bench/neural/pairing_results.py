"""Verify E494 Scratch pairing curves from window archives without loading models."""
import argparse
from dataclasses import replace
from functools import partial
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results as base
from dual_report import digest, require
import heads_replicates as heads
from mix_results import matched_summary
import ordered_actor
from ordered_curve_results import coverage
import ordered_learner
import ordered_submit
import pairing_plan as plan
import pairing_probe
from tail_results import contrasts
import window_results


def protocol():
    require(plan.TARGET.name == 'cloud-pairing-e494' and plan.ROUNDS == 40
            and list(plan.SEEDS.items()) == [('pairing-a', (701, 701)), ('pairing-b', (709, 709))]
            and plan.TREATMENT == {'pairing-a': 1, 'pairing-b': 0}
            and set(plan.WORKLOADS) == {f'{name}-{i}' for name in plan.SEEDS for i in (0, 1)}
            and len(set(plan.WORKLOADS.values())) == 4
            and digest(pairing_probe.encode(plan.RATINGS, sort=True)) == pairing_probe.RATINGS_SHA,
            'Changed pairing study or ratings')
    for module in (ordered_actor, ordered_submit, ordered_learner):
        p = Path(module.__file__)
        raw = p.read_bytes().replace(b'\r\n', b'\n')
        if module is ordered_learner:
            raw = ordered_submit.inject(p.name, raw)
        require(digest(raw) == plan.SCRIPTS[p.name], 'Changed ordered training verifier')
    return replace(base.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=plan.ROUNDS,
                   seeds=plan.SEEDS, arms={k: dict(ordered_actor=True, queued_ppo=True) for k in base.LANES},
                   manifest=plan.PLAN, launch=plan.LAUNCH, reference=plan.REFERENCE)


def schedules(files, name, plan, spec):
    """Both lanes use the same chance namespace. Only Runner registrations may move."""
    paired = plan.TREATMENT[name]
    raw = [files[lane+'-workload.json'] for lane in base.LANES]
    require(all(digest(data) == plan.WORKLOADS[f'{name}-{i}'] for i, data in enumerate(raw)),
            'Changed training schedule')
    rounds = [heads.workload(data, name+'-0', spec, links='current') for data in raw]
    stock = [r['pairs'] for r in rounds[1-paired]]
    require(digest(json.dumps(stock, separators=(',', ':')).encode()) == plan.REGISTRATIONS,
            'Changed stock registrations')
    require(raw[paired] == pairing_probe.transform(raw[1-paired], plan.RATINGS) != raw[1-paired]
            and rounds[0][0] == rounds[1][0], 'Changed pairing transform or opening')
    return rounds


def shared_opening(files, omitted):
    """Compare post-update state even when serialization produces different file hashes."""
    proofs = []
    for lane in base.LANES:
        marker = json.loads(files[lane+'/0000.ready.json'])
        sha = marker.get('opening_tensors')
        require(isinstance(sha, str) and re.fullmatch('[0-9a-f]{64}', sha) and sha != digest(b''),
                'Missing opening tensor commitment')
        proofs.append((sha, marker['shuffle'], marker['cpu'], marker['cuda'], marker['log'][-3:-1]))
    require(proofs[0] == proofs[1], 'Unmatched opening tensors, RNG or PPO')
    return omitted['lane0/0000.pt'] == omitted['lane1/0000.pt']


def training(files, paired, rounds):
    """Count verified wins by seat on changed and unchanged self-play slots."""
    # The curve reader already bound these ordered deals and winners to the audit.
    groups = []
    for i in range(rounds):
        deals = [json.loads(files[f'{lane}/{i:04d}.json'])['pairs'] for lane in base.LANES]
        groups.append(['lessons' if j >= 430 else 'moved' if a != b else 'fixed'
                       for j, (a, b) in enumerate(zip(*deals, strict=True))])
    result = {}
    for slot, lane in enumerate(base.LANES):
        wins = {group: dict(corp=0, runner=0) for group in ('moved', 'fixed', 'lessons')}
        previous, segment = [0, 0, 0], None
        decisions = batches = 0
        for i in range(rounds):
            key = f'{lane}/{i:04d}'
            marker = json.loads(files[key+'.ready.json'])
            log = marker['log']
            require(log[-4]['iteration'] == i and ('opening_tensors' in marker) == (i == 0),
                    'Wrong pairing update or opening proof')
            proof = ordered_actor.verify(log, True)
            submit = ordered_submit.verify(log, True)
            if marker['segment'] != segment:
                previous, segment = [0, 0, 0], marker['segment']
            require(proof['before'] == previous, 'Discontinuous actor counters')
            previous = [a+b for a, b in zip(previous, proof['frames'], strict=True)]
            decisions += proof['ordered'][1]
            batches += sum(p['gathers'] for p in submit['passes'])
            checked = json.loads(files[key+'.audit.json'])['checked']
            for group, game in zip(groups[i], checked, strict=True):
                wins[group][game['winner']] += 1
        require(decisions > 0, 'Missing ordered actor decisions')
        result['paired' if slot == paired else 'control'] = dict(
            lane=lane, ordered_decisions=decisions, minibatches=batches, wins=wins)
    return result


def detail(files, panels, *, paired):
    rows = list(contrasts(panels, base.LANES[1-paired], base.LANES[paired]))
    for row in rows:
        row['paired'] = row.pop('tail')
        row['paired_caps'] = row.pop('tail_caps')
    return dict(training=training(files, paired, plan.ROUNDS), rows=rows)


def report(attempt, controller=None):
    spec = protocol()
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    devices = [base.device(attempt, j, receipts[j['name']], i, pins, plan, spec,
                           scripts=plan.SCRIPTS, coverage=coverage, window_check=window_results.terminal,
                           matched=True, detail=partial(detail, paired=plan.TREATMENT[j['name']]))
               for i, j in enumerate(jobs)]
    return matched_summary(devices, spec.seeds,
                           'Paired minus stock. Training wins describe self-play slots, including the fixed opening. '
                           'Intervals cluster by opening within each development grid. Training excludes panels. '
                           'No pooled timing after a restart. Retired checkpoints are marker commitments only.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
