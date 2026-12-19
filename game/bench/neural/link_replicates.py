"""Read both completed E208 links jobs locally, without loading model objects.

From game/: python -B bench/neural/link_replicates.py .neural/cloud-links-e208/attempt-...
    --controller PATH/TO/dual.log [--json]

The pinned launch, controller receipts and worker's checked transfer are the
trust boundary. Training time covers committed segments, including verification
and recovery, excluding panels, backups, downtime and abandoned work.
"""
import argparse
import json
from math import sqrt
from pathlib import Path
from statistics import fmean, stdev
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import heads_replicates as heads
from dual_report import digest, require
from scorecard import FINAL, SIDES, TRANSFER, Z, paired


PROFILES = {'access': 'v8-pass', 'current': 'v9-pass'}
LINKS = heads.Study(
    'cloud-links-e208', 'links', {'links-a': 277, 'links-b': 281}, 16, '.neural/progress-e205',
    {arm: {'lr': 3e-6} for arm in PROFILES},
    '558a84f0b678368ae0f3f283e59751ce0f6bb32428b48a6073949f955284f38d',
    'bcfb1be6942cff5425016c5ee44fe210a7c35b721420cd117dcd806fb26b8c89',
    'b5f7fbbc775064541295411df279161c062cb00582a561ffb1376e3a599589e2')
# Frozen policy_probe.ts --seed links-a (also links-b) --rounds 16 --shards 1 --shard 0.
# Hash just the registration arrays, preserving the physical order of card keys.
REGISTRATIONS = 'e567650ea3632df4468a9bb7dc435327ca389ffb94204bc7c5f471b80a1cec6f'


def profile(arm, profiles=PROFILES):
    return 'manual-compact-' + profiles[arm][1:]


def schedule(raw, name, arm, protocol=None):
    rounds = heads.workload(raw, name, protocol or LINKS, links=arm)
    ordered = json.dumps([r['pairs'] for r in rounds], separators=(',', ':')).encode()
    require(digest(ordered) == REGISTRATIONS, 'Wrong ordered registration schedule')
    return rounds


def provenance(job, pins, files, hashes, protocol=LINKS, profiles=PROFILES):
    args, name = job['args'], job['name']
    queue, exp, study = (json.loads(files[k + '.json']) for k in ('queue', 'experiment', 'study'))
    # E208 ran the baseline first on A. E413 runs the treatment first on A.
    runs = protocol.key == 'runs'
    order = list(profiles)
    first_slot = name == next(iter(protocol.seeds))
    if (runs and first_slot) or (not runs and not first_slot):
        order.reverse()
    deals = 'runs-402-dev-' + name[-1] if runs else name + '-dev'
    option = '--run-order' if runs else '--link-order'
    inputs = {k: args[args.index('--' + k) + 1] for k in ('scratch', 'past', 'exe')}
    frozen = {k: pins[path] for k, path in inputs.items()}
    initial = {arm: hashes[arm + '.pt'] for arm in profiles}
    n = protocol.rounds
    checkpoints = {'full': frozen['scratch']}
    for arm in profiles:
        checkpoints[arm + '-before'] = initial[arm]
        checkpoints[arm + '-after'] = hashes[f'{arm}/{n-1:04d}.pt']
    arguments = dict(directory=args[1], **inputs, runtime='bun', control_cache=job['outputs'][1],
                     defer_hashes=True, pinned_readback=False, split_cohorts=False, pipeline=False,
                     study=None, reuse=None, adapt=None, compare_alternating=None, compare_blocking=None,
                     compare_packed=None, compare_dense=None, packed_rollout=True, corp_text=False,
                     run_history=False, seed=name, deals=deals, workers=12, threads=6,
                     iterations=n, slots=384, smoke=False, games=144, parallel=144, device='cuda',
                     validate=False, persistent_audit=True,
                     training_seed=protocol.seeds[name], overlap_credit=True, catalogue_padding=True)
    arguments['run_order' if runs else 'link_order'] = order[0] + '-first'
    require(queue['args'] == args[1:] and queue['trial'] == pins[args[0]]
            and queue['worker'] == pins[args[0].replace('native_trial.py', 'native.py')]
            and (queue['parent'], queue['past'], queue['simulator']) == tuple(frozen.values())
            and inputs['exe'] == protocol.exe and args[args.index(option) + 1] == order[0] + '-first'
            and exp == dict(arguments=arguments, rates={'scratch': 3e-6}, frozen=frozen,
                            workload=hashes['workload.json'], arm='paired-' + protocol.key, transferred=initial)
            and study['lane'] == 'scratch' and study['profiles'] == profiles and study['order'] == order
            and study['workload'] == exp['workload'] and study['performance'].keys() == profiles.keys()
            and study['checkpoints'] == checkpoints and len(set(checkpoints.values()) | {queue['past']}) == 6
            and {k for k in hashes if k.endswith('.ready.json')} ==
            {f'{arm}/{i:04d}.ready.json' for arm in order for i in range(n)}, name + ' provenance')
    return queue, study, arguments


def panels(files, cache, study, args, past, protocol=LINKS):
    require(len(cache) == len(FINAL), 'Expected four frozen control caches')
    result = {}
    for name, sha in study['checkpoints'].items():
        arm = name.split('-')[0]
        path = args['scratch'] if name == 'full' else args['directory'] + '/' + (
            arm + '.pt' if name.endswith('-before') else f'{arm}/{protocol.rounds-1:04d}.pt')
        cmd = ['--pool', 'dev', '--checkpoint', path, '--games', '144', '--deals', args['deals'],
               '--workers', '12', '--parallel', '144', '--baseline', 'hard', '--runtime', 'bun',
               '--groups', '1', '--control-cache', args['control_cache'], '--temperature', '0.6',
               '--max-steps', '6000', '--sample', '--manual', '--binary', '--profile', '--headless',
               '--deterministic']
        plan = dict(opponents=list(FINAL), common=cmd, past=past, checkpoint=sha)
        if name != 'full':
            cmd.append('--compact')
            plan['profiles'] = {'net': profile(arm, study['profiles'])}
        require(json.loads(files[name + '/plan.json']) == plan, name + ' panel launch')
        result[name] = heads.panel(files, name, sha, past, args['deals'], protocol,
                                   profile=plan.get('profiles', {}).get('net'), cache_hashes=cache)
    return result


def comparisons(panels, profiles=PROFILES):
    control, treatment = profiles
    pairs = [('full', arm + stage) for arm in profiles for stage in ('-before', '-after')]
    pairs += [(arm + '-before', arm + '-after') for arm in profiles]
    pairs += [(control + stage, treatment + stage) for stage in ('-before', '-after')]
    return [dict(before=a, treatment=b, rows=list(heads.compare(panels[a], panels[b]))) for a, b in pairs]


def gain_contrast(games, seat, rivals, profiles=PROFILES):
    """Pair all four cells within an opening, then average its repeated rivals.

    The checked panel has exactly one opening per family pair. This is the
    scorecard's balanced-grid variance, with a possible range of +/-200 pp.
    """
    keys = [('net', o) if seat == 'corp' else (o, 'net') for o in rivals]

    def wins(deal):
        return sum(deal.winners[k] == seat for k in keys)

    changes = []
    control, treatment = profiles
    for a0, a1, c0, c1 in zip(games[control+'-before'], games[control+'-after'],
                              games[treatment+'-before'], games[treatment+'-after'], strict=True):
        changes.append(((wins(c1) - wins(c0)) - (wins(a1) - wins(a0))) / len(keys))
    mean = fmean(changes) * 100
    interval = None
    if len(set(changes)) > 1:
        half = Z * stdev(changes) * 100 / sqrt(len(changes))
        interval = [max(-200., mean - half), min(200., mean + half)]
    return dict(pp=mean, paired95_pp=interval)


def points(change):
    bounds = change['paired95']
    return dict(pp=100 * change['delta'], paired95_pp=[100*x for x in bounds] if bounds else None)


def results(panels, training, recorded, profiles=PROFILES, *, field=False):
    contrasts = comparisons(panels, profiles)
    require(contrasts == recorded, 'Changed paired outcomes or contrasts')
    games = {name: p[1] for name, p in panels.items()}
    full = games['full']
    require(len(full) == len({d.families for d in full}) == 144
            and all(len({d.families[j] for d in full}) == 12 for j in (0, 1)),
            'Expected one opening for each of 12 by 12 families')
    def rows(c):
        if field:
            return heads.compare(panels[c['before']], panels[c['treatment']], field=True)
        return c['rows']

    for baseline, treatment, initial, endpoint in zip(*(rows(c) for c in contrasts[-4:]), strict=True):
        seat, group = initial['seat'], initial['opponent']
        rivals = {'transfer': TRANSFER, 'medium+guarded': ('medium', 'guarded')}.get(group, (group,))
        base = paired(full, seat, rivals)
        arms = {}
        for arm, change in zip(profiles, (baseline, treatment), strict=True):
            stats = training[arm]
            gain = points(change)
            arms[arm] = dict(before=change['before'], after=change['after'], **gain,
                             pp_per_training_hour=gain['pp'] * 3600 / stats['wall_s'],
                             pp_per_1000_games=gain['pp'] * 1000 / stats['games'])
        row = dict(seat=seat, opponent=group, games=base['games'], full=base['wins'],
                   hard_control=base['hard_wins'], **arms, initial=points(initial),
                   endpoint=points(endpoint), gain_difference=gain_contrast(games, seat, rivals, profiles))
        if field:
            first, second = profiles
            row['families'] = heads.family_effects(games[second+'-after'], games[first+'-after'], seat, rivals)
        yield row

def trial(attempt, job, pins, sha, protocol=LINKS, profiles=PROFILES):
    name = job['name']
    cache = {}
    files, hashes = heads.read_archive(attempt / (name + '.tar.gz'), job, sha, cache_hashes=cache)
    queue, study, args = provenance(job, pins, files, hashes, protocol, profiles)
    runs, settings = {}, []
    for arm in study['order']:
        rounds = schedule(files['workload.json'], name, arm, protocol)
        runs[arm], config, _ = heads.training(files, hashes, queue, arm, study['performance'][arm],
                                              rounds, args['training_seed'], protocol, profile=profile(arm, profiles))
        # No constraint on opening actions. The observation already differs.
        settings.append({k: v for k, v in config.items()
                         if k not in ('checkpoint', 'checkpoint_sha256', 'profile', 'current_links', 'structured_runs')})
    require(settings[0] == settings[1], 'Mixed training settings')
    evaluated = panels(files, cache, study, args, queue['past'], protocol)
    return dict(name=name, seed=args['training_seed'], deals=args['deals'], archive=sha,
                device=queue['device'], order=study['order'], checkpoints=study['checkpoints'],
                past=queue['past'], workload=study['workload'], controls=evaluated['full'][0]['controls'],
                training=runs, capped_nonwins={k: sum(len(d.capped) for d in games)
                                               for k, (_, games) in evaluated.items()},
                rows=list(results(evaluated, runs, study['comparisons'], profiles, field=protocol.key == 'runs')))


def report(attempt, controller):
    jobs, pins = heads.plan(attempt.parent, study=LINKS)
    hashes = heads.receipts(controller, attempt, study=LINKS)
    a, b = [trial(attempt, j, pins, hashes[j['name']]) for j in jobs]
    return summarize(a, b, PROFILES)


def summarize(a, b, profiles):
    anchors = ['full', *(arm+'-before' for arm in profiles)]
    require(a['workload'] != b['workload'] and a['order'] == b['order'][::-1]
            and all(a['controls'][k] != b['controls'][k] for k in FINAL)
            and all(a['checkpoints'][k] == b['checkpoints'][k] for k in anchors),
            'Expected distinct paired seeds with shared anchors and reversed order')
    summary = []
    for x, y in zip(a['rows'], b['rows'], strict=True):
        row = dict(seat=x['seat'], opponent=x['opponent'])
        require(all(y[k] == v for k, v in row.items()), 'Mismatched paired contrasts')
        for key in ('initial', 'endpoint', 'gain_difference'):
            values = x[key]['pp'], y[key]['pp']
            row[key] = dict(mean_pp=fmean(values), range_pp=sorted(values))
        summary.append(row)
    return dict(repeats=[a, b], registrations=REGISTRATIONS, summary=summary)


def display(result):
    print('Current (v9) minus access (v8), pp. Paired 95% intervals condition on each training seed.')
    for repeat in result['repeats']:
        print(repeat['name'], 'training seed', repeat['seed'], repeat['device'],
              'capped nonwins', repeat['capped_nonwins'])
        for arm in repeat['order']:
            r = repeat['training'][arm]
            print(f"  {arm:7} {r['games']} accepted games, {r['games_per_hour']:,.0f}/h,"
                  f" {r['segments']} segments, {r['replayed']} recovered, {r['disputed']} disputed")
        print('  Seat    Rival     Games Full Hard    v8 wins     v9 wins    Initial Endpoint  Gain difference [95%]    Gain pp/h v8,v9')
        for r in repeat['rows']:
            gap = r['gain_difference']
            ci = gap['paired95_pp']
            bounds = f'[{ci[0]:+.2f}, {ci[1]:+.2f}]' if ci else 'inconclusive'
            wins = ' '.join(f"{r[k]['before']:4}->{r[k]['after']:<4}" for k in PROFILES)
            rates = ', '.join(f"{r[k]['pp_per_training_hour']:+.2f}" for k in PROFILES)
            print(f"  {r['seat']:7} {r['opponent']:9} {r['games']:4} {r['full']:4} {r['hard_control']:4} "
                  f"{wins} {r['initial']['pp']:+8.2f} {r['endpoint']['pp']:+8.2f}"
                  f" {gap['pp']:+8.2f} {bounds:19} {rates}")
    print('Equal-seed mean [range] in pp. No pooled interval.')
    for row in result['summary']:
        print(f"  {row['seat']:7} {row['opponent']:9}", *(
            f"{k} {v['mean_pp']:+.2f} [{v['range_pp'][0]:+.2f}, {v['range_pp'][1]:+.2f}]"
            for k, v in row.items() if k in ('initial', 'endpoint', 'gain_difference')))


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
