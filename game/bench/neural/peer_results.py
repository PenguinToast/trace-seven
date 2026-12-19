"""E541. Verify the two fixed vs rotating Scratch pairs on a deployment.

From game/ run python -IB bench/neural/peer_results.py ATTEMPT. Supply
--other SECOND_ATTEMPT for the complete, exposure-balanced comparison.
Use --smoke with the full/.neural/peer-a directory of a CPU rehearsal.
Authentication uses the original both-seat receipts. Only the learner's
sequences enter the two PPO passes. No weights are deserialized.
"""
import argparse
from collections import Counter
from dataclasses import replace
from functools import partial
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from bounded_replicates import PEER_GROUPS
import curve_results as base
from dual_report import digest, require
import heads_replicates as heads
import lagged_proof
from native_audit import _can_replace
import ordered_learner
from ordered_curve_results import coverage
import peer_league as league
import peer_proof
from queue_warm import PAST_SHA
from scorecard import FINAL, TRANSFER, paired
from tail_results import contrasts
import warm_rate
import window_results


def _jobs(group):
    require(group in ('ab', 'cd'), 'Expected E541 group ab or cd')
    return {'peer-'+key: (seed, seed) for key, seed in zip('abcd', (743, 751, 757, 761), strict=True)
            if key in group}


def protocol(group):
    import peer_plan
    expected = _jobs(group)
    plan = peer_plan.study(group)
    require(PEER_GROUPS.get(plan.TARGET.name) == group and plan.ROUNDS == 40
            and list(plan.SEEDS.items()) == list(expected.items())
            and plan.PARENTS == dict.fromkeys(expected, league.PARENT)
            and plan.TREATMENT == dict(zip(expected, (1, 0), strict=True))
            and league.ROLE_SEED == 743 and league.SEEDS == (743, 751, 757, 761)
            and league.PARENT == warm_rate.PARENTS[673]['checkpoint']
            and warm_rate.PARENTS[673]['adam_steps'] == 15112
            and len({*league.PEERS, league.PARENT, PAST_SHA, warm_rate.PARENTS[677]['checkpoint']}) == 7,
            'Changed peer assignment, warm parent or evaluation rival')
    require(set(plan.WORKLOADS) == {f'{name}-{i}' for name in expected for i in range(2)}
            and all(plan.WORKLOADS[name+'-0'] == plan.WORKLOADS[name+'-1'] for name in expected)
            and len(set(plan.WORKLOADS.values())) == 2, 'Changed peer chances')
    for module in (league, ordered_learner, lagged_proof, peer_proof):
        path = Path(module.__file__)
        require(digest(path.read_bytes().replace(b'\r\n', b'\n')) == plan.SCRIPTS[path.name],
                'Changed peer assignment or ordered PPO verifier')
    return replace(base.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=40,
                   seeds=plan.SEEDS, arms={k: {} for k in base.LANES}, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


def assignment(seed, lane, workload):
    """Recreate the injected E475 warm record without importing the worker."""
    parent = dict(warm_rate.PARENTS[673], worker=warm_rate.ORIGINAL, lane=0, update=40)
    return dict(parent=parent, seed=seed, workload=workload, rate=3e-6,
                opening=league.assignment(seed, lane, 0))


def checked_peer(marker, seed, lane, step, checked, rows, *, games):
    """Check masked PPO against the independently accepted, unmasked tapes.

    Called after checked_rollout has checked all 432 schedules and choices.
    Small CPU rehearsals exercise the same accounting with eight games.
    """
    log = marker['log']
    require(games in (432, 8) and (games == 432 or step < 4), 'Invalid peer rehearsal length')
    info = peer_proof.check(log, seed, lane, step, games)
    update, timer = log[-4], log[-1]
    r = update['rotation']
    require(timer['warm_rate'] == assignment(seed, lane, marker['identity']['workload'])
            and not any('warm_rate' in event for event in log[:-1])
            and not any('rotation' in event for event in log if event is not update)
            and len(checked) == games and all(_can_replace(i, row) and 'mismatch' not in row
                                               for i, row in enumerate(checked)),
            'Wrong peer warm start or accepted evidence')
    # Only the assigned deals may lose rows. The learner still acts at
    # least once in each one, even if the game finishes very early.
    lengths = [row['steps']-row['passes'] for row in checked]
    order = sorted(range(games), key=lambda j: digest(f'scratch-rotation-v1/{league.ROLE_SEED}/{step}/{j}'.encode()))
    bounds = [sum(lengths[j]-1 for j in order[offset:games//4:2]) for offset in (0, 1)]
    require(rows == sum(lengths) and info['excluded'] <= rows-info['rows'] <= sum(bounds)
            and all(r['seats'][seat]['excluded'] <= limit for seat, limit in zip(('corp', 'runner'), bounds))
            and type(r['all_decisions']) is int and type(update['decisions']) is int,
            'Peer learner and excluded decisions exceed complete rollout')
    # first_round excludes the fitted epochs from equality, but checks both
    # behavior digests, roles, seat counts and RNG before the peers diverge.
    return dict(epochs=log[-3:-1], all_behavior=r['all_behavior_sha256'], peer=r['peer_sha256'],
                roles=r['roles_sha256'], seats=r['seats'], rng=[marker[k] for k in ('cpu', 'cuda', 'shuffle')])


def detail(files, panels, *, seed):
    fixed, rotating = base.LANES if league.SEEDS.index(seed) % 2 == 0 else base.LANES[::-1]
    require(files['lane0-workload.json'] == files['lane1-workload.json'], 'Unmatched peer schedules')
    training = {}
    for arm, lane in (('fixed', fixed), ('rotating', rotating)):
        age = warm_rate.PARENTS[673]['adam_steps']
        steps = {'0': age}
        seats = {'corp': Counter(), 'runner': Counter()}
        peers = []
        for i in range(40):
            log = json.loads(files[f'{lane}/{i:04d}.ready.json'])['log']
            r = log[-4]['rotation']
            require(r['rotating'] is (arm == 'rotating'), 'Changed peer arm')
            peers.append(r['peer'])
            for seat in seats:
                seats[seat].update(r['seats'][seat])
            age += sum(p['backward'] for p in log[-1]['ordered_ppo']['passes'])
            if i+1 in (16, 40):
                steps[str(i+1)] = age
        training[arm] = dict(lane=lane, peers=peers, adam_steps=steps, seats=seats)
    rows = list(contrasts(panels, fixed, rotating))
    for row in rows:
        opponent = row['opponent']
        rivals = {'transfer': TRANSFER, 'medium+guarded': ('medium', 'guarded')}.get(opponent, (opponent,))
        parent = paired(panels['direct'][1], row['seat'], rivals)
        require(parent['games'] == row['games'] and parent['hard_wins'] ==
                paired(panels[f"{fixed}-{row['update']}"][1], row['seat'], rivals)['hard_wins'],
                'Different parent panel or Hard reference')
        row.update(parent=parent['wins'], hard_control=parent['hard_wins'])
        for old, new in (('control', 'fixed'), ('tail', 'rotating')):
            row[new] = row.pop(old)
            row[new+'_caps'] = row.pop(old+'_caps')
    return dict(training=training, rows=rows)


def summarize(devices, groups):
    """Count matched opportunities across the four grids only after both deployments."""
    expected = {k: v for group in groups for k, v in _jobs(group).items()}
    n = len(devices)
    require(n == len(expected) and n in (2, 4) and all(
        d['job'] == name and d['seeds'] == seeds and d['initial'] == league.PARENT
        and d['openings']['lane0'] == d['openings']['lane1']
        for d, (name, seeds) in zip(devices, expected.items(), strict=True))
        and all(len({d['openings']['lane0'][key] for d in devices}) == n for key in ('rollout', 'actions', 'behavior'))
        and all(len({d['controls'][key] for d in devices}) == n for key in FINAL)
        and len({v for d in devices for k in ('midpoints', 'endpoints') for v in d[k].values()}
                | {*league.PEERS, league.PARENT, PAST_SHA}) == 4*n + 6,
        'Changed peer assignment, unmatched opening or reused grid or checkpoint')
    decisions = excluded = 0
    for device in devices:
        seed = device['seeds'][0]
        require(device['detail']['training'].keys() == {'fixed', 'rotating'}, 'Missing peer arm')
        for arm, info in device['detail']['training'].items():
            lane = info['lane']
            run = device['training'][lane]
            seats = info['seats'].values()
            require(info['peers'] == [league.assignment(seed, lane, i)['peer'] for i in range(40)]
                    and (arm == 'rotating') == league.assignment(seed, lane, 0)['rotating']
                    and run['games'] == 17280 and all(r['seats'] == 15120 for r in seats)
                    and sum(r['decisions'] for r in seats) == run['decisions'],
                    'Changed peer schedule, seats or decision count')
            decisions += run['decisions']
            excluded += sum(r['excluded'] for r in seats)
    if n == 4:
        # All proofs use ROLE_SEED, the same registered lists at each
        # index and the same verified seat digest at that update.
        require(all(sorted(d['detail']['training'][arm]['peers'][i] for d in devices) == list(range(4))
                    for i in range(40) for arm in ('fixed', 'rotating')), 'Unbalanced four-seed peer exposure')
    pooled = None
    if not any(d['resumed'] for d in devices):
        seconds = sum(d['totals']['seconds'] for d in devices)
        games = sum(d['totals']['games'] for d in devices)
        pooled = dict(games=games, gpu_seconds=seconds, games_per_gpu_hour=games*3600/seconds,
                      decisions=decisions, decisions_per_gpu_second=decisions/seconds,
                      excluded_decisions=excluded, all_voluntary_per_gpu_second=(decisions+excluded)/seconds)
    summary = []
    for rows in zip(*(d['detail']['rows'] for d in devices), strict=True):
        key = {k: rows[0][k] for k in ('update', 'seat', 'opponent')}
        require(all(key.items() <= r.items() and r['games'] == rows[0]['games'] for r in rows),
                'Unmatched peer comparisons')
        totals = {k: sum(r[k] for r in rows) for k in
                  ('games', 'parent', 'fixed', 'rotating', 'hard_control', 'gains', 'losses')}
        # Gains relative to the same untrained fork on each grid distinguish
        # genuine improvements from deterioration of the other arm. Both
        # learners overlap on one GPU, so only joint wall time is identifiable.
        progress = {}
        for arm in ('fixed', 'rotating'):
            delta = 100*(totals[arm]-totals['parent'])/totals['games']
            hourly = delta*n*3600/seconds if pooled and key['update'] == 40 else None
            progress[arm] = dict(pp=delta, pp_per_10k_games=delta*10000/(432*key['update']),
                                 pp_per_paired_gpu_hour=hourly)
        summary.append(dict(**key, **totals, progress=progress, by_grid_pp=[r['pp'] for r in rows],
                            mean_pp=sum(r['pp'] for r in rows)/n))
    return dict(devices=devices, pooled=pooled, summary=summary, balanced=n == 4,
                games_per_arm={'16': 6912*n, '40': 17280*n},
                note='Rotating minus fixed. All forks share E428 A0. Intervals pair development openings '
                     'within a seed. Only the complete four-seed comparison balances peer exposure. '
                     'Progress measures gain over the common parent. Endpoint rates use the full shared '
                     'GPU time per pair. Pooled training excludes panels and restarted clocks. Decisions count learner seats, '
                     'and excluded decisions count frozen seats. AdamW ages are inferred from verified passes.')


def report(attempt, controller=None):
    import peer_plan
    group = PEER_GROUPS.get(attempt.parent.name)
    spec = protocol(group)
    plan = peer_plan.study(group)
    jobs, pins = heads.plan(attempt.parent, study=spec)
    require(all(pins[(league.ROOT/f'peer-{i}.pt').as_posix()] == peer for i, peer in enumerate(league.PEERS))
            and all(pins[j['args'][7]] == PAST_SHA for j in jobs), 'Wrong peer or reserved evaluation inputs')
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    return summarize([base.device(attempt, j, receipts[j['name']], i, pins, plan, spec,
                                  scripts=plan.SCRIPTS, coverage=coverage, window_check=window_results.terminal,
                                  matched=True, detail=partial(detail, seed=plan.SEEDS[j['name']][0]))
                      for i, j in enumerate(jobs)], (group,))


def smoke(root: Path, *, review=None):
    """Check both complete four-update CPU lanes. No GPU clock or strength claims."""
    import panel_pair_proof
    import queue_peer
    from checkpoint_window import digest as file_hash

    name = root.name
    require(name in league.NAMES and root.is_dir() and root.resolve() == root.absolute(),
            'Expected a local peer pilot')
    seed = league.SEEDS[league.NAMES.index(name)]
    workload = queue_peer.PILOTS[name]
    exp = root/'experiment.json'
    require(file_hash(root/'scratch.pt') == league.PARENT
            and json.loads(exp.read_bytes()) == dict(
                parent=league.PARENT, initial=league.PARENT, profile='v9-pass', teacher_free=True,
                simultaneous=True, seeds=[seed, seed], workloads={f'{name}-{i}': workload for i in range(2)}),
            'Changed peer pilot lineage')
    opening, result = [], {}
    with queue_peer.round_proof():
        for lane in base.LANES:
            folder = root/lane
            path = root/(lane+'-workload.json')
            require(file_hash(path) == workload, 'Changed pilot deals')
            rounds = json.loads(path.read_bytes())['rounds']
            require(len(rounds) == 4 and all(r['games'] == 8 for r in rounds), 'Wrong pilot budget')
            totals = dict(peers=[], games=32, decisions=0, excluded=0, adam_steps=15112)
            for i, spec in enumerate(rounds):
                marker = json.loads((folder/f'{i:04d}.ready.json').read_bytes())
                identity = marker['identity']
                require(identity['workload'] == workload and identity['initial'] == league.PARENT
                        and identity['worker'] == queue_peer.SCRIPTS['native.py']
                        and identity['experiment'] == file_hash(exp), 'Changed pilot identity')
                (review or panel_pair_proof._round)(folder, i, spec, marker)
                checked = json.loads((folder/f'{i:04d}.audit.json').read_bytes())['checked']
                rows = sum(c['steps']-c['passes'] for c in checked)
                proof = checked_peer(marker, seed, lane, i, checked, rows, games=8)
                update = marker['log'][-4]
                totals['peers'].append(update['rotation']['peer'])
                totals['decisions'] += update['decisions']
                totals['excluded'] += update['rotation']['all_decisions']-update['decisions']
                totals['adam_steps'] += sum(p['backward'] for p in marker['log'][-1]['ordered_ppo']['passes'])
                if i == 0:
                    opening.append((proof, checked, marker['files']['.choices.json'], update['behavior_sha256'],
                                    update['rollout_sha256']))
            result[lane] = totals
    require(opening[0] == opening[1], 'Unmatched peer pilot opening')
    return result


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('attempt', type=Path)
    p.add_argument('--controller', type=Path)
    p.add_argument('--other', type=Path)
    p.add_argument('--smoke', action='store_true')
    args = p.parse_args()
    if args.smoke:
        require(not args.other and not args.controller, 'Expected one CPU pilot directory')
        print(json.dumps(smoke(args.attempt), allow_nan=False))
        sys.exit()
    result = report(args.attempt, args.controller)
    if args.other:
        devices = result['devices'] + report(args.other)['devices']
        result = summarize(sorted(devices, key=lambda d: d['job']), ('ab', 'cd'))
    print(json.dumps(result, allow_nan=False))
