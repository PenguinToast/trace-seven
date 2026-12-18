"""Verify both E209 terminal archives offline without loading worker code or checkpoints.

From game/ run python -B bench/neural/bounded_replicates.py .neural/cloud-bounded-e209/attempt-...
    --controller PATH/TO/dual.log [--json]

The launch, archive receipts and pinned worker attest the raw credit digest.
Advantages are not saved individually. Check the reported scale, sign, counts
and rounded moments and compare the raw first update with its matched control.
"""
import argparse
import json
import math
from pathlib import Path
import re
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_handoff
import heads_replicates as heads
from dual_pair_report import checked_round, same_time
from dual_report import digest, require
from link_replicates import LINKS, REGISTRATIONS, points, profile
from scorecard import FINAL, SIDES
from selfplay_cost import check_epochs, cost


# The registration rotation and the Linux control fingerprint are identical to E208.
BOUNDED = heads.Study(
    'cloud-bounded-e209', 'bounded', {'bounded-a': 283, 'bounded-b': 293}, 16, '.neural/progress-e205',
    {'control': {}, 'bounded': {'robust_actor': True}},
    'd43ee98ee972287637deef9b7e84902a68941ef8063fd4bbdea744daebe54389',
    '00007825f75b7ade73985b0f16a8497e9833119f47c9fe0c2f51ac27122fed4e',
    LINKS.reference)
PROFILE = profile('current')


def provenance(job, pins, files, hashes):
    name, argv = job['name'], job['args']
    queue, exp, study = (json.loads(files[k + '.json']) for k in ('queue', 'experiment', 'study'))
    order = list(BOUNDED.arms) if name == 'bounded-a' else list(reversed(BOUNDED.arms))
    inputs = {k: argv[argv.index('--' + k) + 1] for k in ('scratch', 'past', 'exe')}
    frozen = {k: pins[path] for k, path in inputs.items()}
    initial, workload = hashes['scratch.pt'], hashes['workload.json']
    n = BOUNDED.rounds
    checkpoints = dict(full=frozen['scratch'], direct=initial,
                       **{a: hashes[f'{a}/{n-1:04d}.pt'] for a in order})
    args = dict(directory=argv[1], **inputs, runtime='bun', control_cache=job['outputs'][1],
                seed=name, deals=name+'-dev', training_seed=BOUNDED.seeds[name], bounded_order=order[0]+'-first',
                current_links=True, access_links=True, iterations=n, games=144, parallel=144, workers=12,
                threads=6, slots=384, device='cuda', overlap_credit=True, persistent_audit=True,
                packed_rollout=True, defer_hashes=True, catalogue_padding=True, smoke=False, validate=False,
                pinned_readback=False, pipeline=False, split_cohorts=False, run_history=False, corp_text=False,
                study=None, reuse=None, adapt=None, compare_alternating=None, compare_blocking=None,
                compare_packed=None, compare_dense=None)
    require(queue['args'] == argv[1:] and queue['worker'] == pins[argv[0].replace('native_trial.py', 'native.py')]
            and queue['trial'] == pins[argv[0]] and (queue['parent'], queue['past'], queue['simulator']) == tuple(frozen.values())
            and exp == dict(arguments=args, frozen=frozen, arm='v9-pass', rates={'scratch': 3e-6},
                            transferred={'scratch': initial}, workload=workload)
            and study['initial'] == initial and study['lane'] == 'scratch' and study['workload'] == workload
            and study['checkpoints'] == checkpoints and len(set(checkpoints.values()) | {queue['past']}) == 5
            and study['treatments'] == BOUNDED.arms and list(study['treatments']) == order
            and study['performance'].keys() == BOUNDED.arms.keys()
            and {k for k in hashes if k.endswith('.ready.json')} ==
            {f'{a}/{i:04d}.ready.json' for a in order for i in range(n)}, name + ' provenance')
    return queue, study, args, order


def worker(queue, hashes, arm, seed):
    """Check command and saved config against one recipe, including the placement of the sole extra flag."""
    root = queue['args'][0]
    settings = dict(checkpoint=root+'/scratch.pt', runtime='bun', exe=BOUNDED.exe, captions=True,
                    forced_passes=True, stream_audit=True, repair_mismatches=True, audit_workers=12,
                    parallel=384, iterations=BOUNDED.rounds, lr=3e-6, kl_penalty=.2, entropy=.003, length=16,
                    batch=1024, seed=seed, epochs=2, resident=True, device='cuda', persistent_audit=True,
                    overlap_credit=True, catalogue_padding=True, defer_hashes=True, packed_rollout=True,
                    current_links=True, bf16=True, cuda_graphs=True, compact_graphs=True, **BOUNDED.arms[arm])
    cmd = [root+'/workload.json', root+'/'+arm]
    for key, value in settings.items():
        cmd.append('--' + key.replace('_', '-'))
        if value is not True:
            cmd.append(str(value))
    identity = dict(args=cmd, worker=queue['worker'], torch=queue['torch'], experiment=hashes['experiment.json'],
                    initial=hashes['scratch.pt'], workload=hashes['workload.json'])
    settings.update(workload=cmd[0], output=cmd[1], checkpoint_sha256=identity['initial'],
                    workload_sha256=identity['workload'], profile=PROFILE, access_links=True,
                    width=64, depth=2, bucket=True, belief_mode='none', reference=False, joint_recovery=False,
                    pump_gae=False, live_ice=False, subroutines=False, corp_text=False, run_history=False,
                    transfer=False, split_cohorts=False, pipeline=False, pinned_readback=False, pack_readout=False)
    return identity, settings


def standard_digest(update, arm):
    if arm == 'control':
        require('baseline_behavior_sha256' not in update and 'robust_actor' not in update, 'Contaminated control')
        return update['behavior_sha256']
    raw, sides = update['baseline_behavior_sha256'], update['robust_actor']
    require(re.fullmatch('[0-9a-f]{64}', raw) and set(sides) == set(SIDES)
            and sum(x['decisions'] for x in sides.values()) == update['decisions'], 'Invalid baseline or seat counts')
    for seat, row in sides.items():
        n, k, scale = row['decisions'], row['clipped'], row['scale']
        old, new = row['standard_l1'], row['actor_l1']
        rms, adjusted = row['standard_rms'], row['actor_rms']
        # The pre-scale vector contains k entries at the cap. The remaining
        # mass and squared norm must fit n-k entries in [0, .25]. Allow for
        # rounding the actual scaled advantages back to FP32.
        require(type(n) is int and type(k) is int and 0 <= k <= n and n > 0
                and row['limit'] == .25 and row['sign_changes'] == 0 and row['fraction'] == k / n
                and all(type(x) in (int, float) and math.isfinite(x) and x > 0 for x in (old, new, rms, adjusted, scale))
                and math.isclose(new, old, rel_tol=1e-7) and scale >= 1 and (scale > 1) == (k > 0)
                and adjusted <= rms + 2e-7 and rms <= 2
                and (k or adjusted == rms), seat + ' invalid actor diagnostics')
        rest = old/scale - .25*k
        square = n * (adjusted/scale)**2 - .25**2*k
        tol = 2e-7*n
        require(-tol <= rest <= .25*(n-k) + tol
                and rest**2/max(n-k, 1) - tol <= square <= .25*rest + tol,
                seat + ' impossible clipped moments')
    if any(r['actor_rms'] != r['standard_rms'] for r in sides.values()):
        require(raw != update['behavior_sha256'], 'Transformed advantages reused raw digest')
    return raw


def training(files, hashes, queue, arm, perf, rounds, seed):
    identity, settings = worker(queue, hashes, arm, seed)
    require(json.loads(files[arm+'/args.json']) == settings, arm + ' training settings')
    logs, counts, second, segments = [], [], [], set()
    wall = 0.
    for i, spec in enumerate(rounds):
        key = f'{arm}/{i:04d}'
        row = json.loads(files[key+'.ready.json'])
        expected = check_handoff._files(hashes, key)
        recovery = {k: hashes[key+k] for k in (*check_handoff.OPTIONAL, *check_handoff.REPAIRS) if key+k in hashes}
        expected.update({(f'{i:04d}' if k in check_handoff.REPAIRS else '') + k: v for k, v in recovery.items()})
        expected['args.json'] = hashes[arm+'/args.json']
        require(row['identity'] == identity and row['files'] == expected, key + ' commit mismatch')
        check_handoff._resume(row, key, i, 'scratch')
        logs.extend(row['log'])
        segments.add(row['segment'])
        update, = [r for r in row['log'] if 'iteration' in r]
        verified, = [r for r in row['log'] if 'verified' in r]
        epochs = [r['ppo'] for r in row['log'] if 'ppo' in r]
        stats, proof = checked_round(files, key, spec, update, verified, epochs)
        extra = set()
        if stats['replayed'] > stats['disputed']:
            extra.update(('.provisional.json', '.retry.json'))
        if stats['disputed']:
            extra.update(('.disputed.json', '.disputes.json', '.referee.json'))
        require(recovery.keys() == extra, key + ' incomplete or stale recovery evidence')
        raw = standard_digest(update, arm)
        if i == 0:
            proof.pop('epochs')
            opening = dict(proof, behavior=raw, decisions=stats['decisions'], recovery=recovery)
        timer = logs[-1]
        require(wall < row['wall_s'] <= perf['wall_s'] and 0 <= timer['early_credit_s'] <= timer['credit_s']
                and type(timer['reused_credit']) is bool
                and (not timer['reused_credit'] or timer['early_credit_s'] > 0 and not stats['replayed'])
                and all(math.isfinite(e[k]) for e in epochs for k in
                        ('behavior_kl', 'clip_fraction', 'entropy', 'value_mse', 'change_loss', 'policy_loss')),
                key + ' inconsistent credit or PPO evidence')
        wall = row['wall_s']
        counts.append(stats)
        second.append(dict(iteration=i, **{k: epochs[1][k] for k in ('choices', 'behavior_kl', 'clip_fraction', 'entropy')}))
    recorded = [json.loads(line) for line in files[arm+'.log'].splitlines()]
    updates, times = check_epochs(logs, 2)
    stats = cost(perf, updates, times, 2)
    require(logs == [r for r in recorded if set(r) != {'arena'}] and perf['timing_segments'] == len(segments)
            and perf['epoch2'] == second and all(perf[k] == sum(r[k] for r in counts) for k in counts[0])
            and same_time(perf['games_s'], stats['games']/stats['wall_s'])
            and same_time(perf['decisions_s'], stats['decisions_per_second'])
            and all(same_time(perf[k], sum(r[k] for r in logs if 'verified' in r))
                    for k in ('native_s', 'audit_s', 'recovery_s')), arm + ' inconsistent metrics')
    if arm == 'bounded':
        stats['actor'] = [r['robust_actor'] for r in updates]
    return dict(stats, segments=len(segments), epoch2=second, replayed=perf['replayed'], disputed=perf['disputed'],
                reused_credit_rounds=sum(t['reused_credit'] for t in times)), opening


def panels(files, cache, study, args, past):
    require(len(cache) == len(FINAL), 'Expected four shared control caches')
    evaluated = {}
    for arm, sha in study['checkpoints'].items():
        name = arm+'-after' if arm in BOUNDED.arms else arm
        path = args['scratch'] if arm == 'full' else args['directory'] + '/' + (
            'scratch.pt' if arm == 'direct' else f'{arm}/{BOUNDED.rounds-1:04d}.pt')
        cmd = ['--pool', 'dev', '--checkpoint', path, '--games', '144', '--deals', args['deals'],
               '--workers', '12', '--parallel', '144', '--baseline', 'hard', '--runtime', 'bun',
               '--groups', '1', '--control-cache', args['control_cache'], '--temperature', '0.6',
               '--max-steps', '6000', '--sample', '--manual', '--binary', '--profile', '--headless',
               '--deterministic']
        plan = dict(opponents=list(FINAL), common=cmd, past=past, checkpoint=sha)
        if arm != 'full':
            cmd.append('--compact')
            plan['profiles'] = {'net': PROFILE}
        require(json.loads(files[name+'/plan.json']) == plan, name + ' changed evaluation command')
        evaluated[arm] = heads.panel(files, name, sha, past, args['deals'], BOUNDED,
                                     profile=PROFILE, cache_hashes=cache)
    return evaluated


def results(evaluated, runs, order, recorded):
    # Trial B trains bounded first. The endpoint contrast remains bounded minus control.
    pairs = [('full', 'direct'), *((a, b) for b in order for a in ('full', 'direct')), ('control', 'bounded')]
    contrasts = [dict(before=a, treatment=b, rows=list(heads.compare(evaluated[a], evaluated[b]))) for a, b in pairs]
    require(contrasts == recorded, 'Changed development contrasts')
    games = {k: p[1] for k, p in evaluated.items()}
    for start, end in zip(contrasts[0]['rows'], contrasts[-1]['rows'], strict=True):
        seat, rival = end['seat'], end['opponent']
        yield dict(seat=seat, opponent=rival, games=end['games'], full=start['before'], direct=start['after'],
                   control=end['before'], bounded=end['after'], **points(end),
                   **heads.efficiency(games, runs, seat, rival, BOUNDED))


def trial(attempt, job, pins, sha):
    name, cache = job['name'], {}
    files, hashes = heads.read_archive(attempt / (name+'.tar.gz'), job, sha, cache_hashes=cache)
    queue, study, args, order = provenance(job, pins, files, hashes)
    rounds = heads.workload(files['workload.json'], name, BOUNDED, links='current')
    ordered = json.dumps([r['pairs'] for r in rounds], separators=(',', ':')).encode()
    require(digest(ordered) == REGISTRATIONS, 'Changed registration order')
    runs, opening = {}, {}
    for arm in order:
        runs[arm], opening[arm] = training(files, hashes, queue, arm, study['performance'][arm],
                                           rounds, args['training_seed'])
    require(opening['control'] == opening['bounded'], 'Unmatched initial rollout, recovery or standard credit')
    evaluated = panels(files, cache, study, args, queue['past'])
    return dict(name=name, seed=args['training_seed'], deals=args['deals'], archive=sha, device=queue['device'],
                order=order, checkpoints=study['checkpoints'], workload=study['workload'], past=queue['past'],
                controls=evaluated['full'][0]['controls'], training=runs,
                opening={k: opening['control'][k] for k in ('rollout', 'behavior', 'actions')},
                capped_nonwins={k: sum(len(d.capped) for d in games) for k, (_, games) in evaluated.items()},
                rows=list(results(evaluated, runs, order, study['comparisons'])))


def report(attempt, controller):
    jobs, pins = heads.plan(attempt.parent, study=BOUNDED)
    hashes = heads.receipts(controller, attempt, study=BOUNDED)
    a, b = [trial(attempt, j, pins, hashes[j['name']]) for j in jobs]
    require(a['checkpoints']['direct'] == b['checkpoints']['direct'] and a['workload'] != b['workload']
            and a['opening']['rollout'] != b['opening']['rollout'] and a['order'] == b['order'][::-1]
            and all(a['controls'][k] != b['controls'][k] for k in FINAL),
            'Expected shared initial weights, separate seeds and reversed order')
    summary = []
    for x, y in zip(a['rows'], b['rows'], strict=True):
        values = x['pp'], y['pp']
        summary.append(dict(seat=x['seat'], opponent=x['opponent'], mean_pp=fmean(values), range_pp=sorted(values)))
    return dict(repeats=[a, b], registrations=REGISTRATIONS, summary=summary)


def display(result):
    print('Bounded minus control. Paired 95% intervals in pp condition on each training seed.')
    for run in result['repeats']:
        print(run['name'], run['seed'], run['device'], 'capped nonwins', run['capped_nonwins'])
        for arm, stats in run['training'].items():
            print(f"  {arm:7} {stats['games']} games, {stats['games_per_hour']:,.0f}/h,"
                  f" {stats['replayed']} recovered, {stats['disputed']} disputed")
        for seat in SIDES:
            rows = [d[seat] for d in run['training']['bounded']['actor']]
            count = sum(r['clipped'] for r in rows)
            n = sum(r['decisions'] for r in rows)
            print(f'  {seat} clipped {count}/{n} ({count/n:.2%})')
        print('  Seat    Rival     Games Full Direct Control Bounded    Diff  Paired interval')
        for r in run['rows']:
            ci = r['paired95_pp']
            bounds = f'[{ci[0]:+.2f}, {ci[1]:+.2f}]' if ci else 'inconclusive'
            print(f"  {r['seat']:7} {r['opponent']:9} {r['games']:4} {r['full']:4} {r['direct']:6}"
                  f" {r['control']:7} {r['bounded']:7} {r['pp']:+7.2f}  {bounds}")
    print('Equal-seed mean and range in pp. No pooled interval.')
    for r in result['summary']:
        lo, hi = r['range_pp']
        print(f"  {r['seat']:7} {r['opponent']:9} {r['mean_pp']:+7.2f} [{lo:+.2f}, {hi:+.2f}]")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path, required=True)
    parser.add_argument('--json', action='store_true')
    opts = parser.parse_args()
    try:
        result = report(opts.attempt, opts.controller)
    except (ValueError, OSError, KeyError, TypeError, IndexError, RecursionError) as exc:
        parser.error(str(exc))
    if opts.json:
        print(json.dumps(result, allow_nan=False))
    else:
        display(result)
