"""Verify E209, E243, E280 or E322 terminal archives offline without loading worker code or checkpoints.

From game/ run python -B bench/neural/bounded_replicates.py .neural/cloud-bounded-e209/attempt-...
    --controller PATH/TO/dual.log [--json]
For Focus or Paired use the corresponding attempt and its controller log.

The launch, archive receipts and pinned worker attest the raw credit digest.
Advantages are not saved individually. Check the reported scale, sign, counts
and rounded moments and compare the raw first update with its matched control.
E243's worker reports pre-update Brier scores only in the focused arm. The
reader checks normalization, row coverage and bounds, not the unsaved menus.
E280 checks the reported seat counts against both PPO passes and matches
first-round population and ordinary credit before the joint adjustment.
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
from dual_pair_report import checked_rollout, checked_round, same_time
from dual_report import digest, require
import group_clock
from link_replicates import LINKS, REGISTRATIONS, points, profile
from scorecard import FINAL, SIDES
from selfplay_cost import check_epochs, cost


PEER_GROUPS = {'cloud-peer-ab-e541': 'ab', 'cloud-peer-cd-e541': 'cd'}
SPAN_ROOT = 'cloud-span-e542'
RANGE_ROOT = 'cloud-range-e712'
SUSTAINED_ROOTS = (SPAN_ROOT, RANGE_ROOT)


# The registration rotation and the Linux control fingerprint are identical to E208.
BOUNDED = heads.Study(
    'cloud-bounded-e209', 'bounded', {'bounded-a': 283, 'bounded-b': 293}, 16, '.neural/progress-e205',
    {'control': {}, 'bounded': {'robust_actor': True}},
    'd43ee98ee972287637deef9b7e84902a68941ef8063fd4bbdea744daebe54389',
    '00007825f75b7ade73985b0f16a8497e9833119f47c9fe0c2f51ac27122fed4e',
    LINKS.reference)
FOCUS = heads.Study(
    'cloud-focus-e243', 'focus', {'focus-a': 353, 'focus-b': 359}, 16, '.neural/progress-e205',
    {'control': {}, 'focused': {'decision_critic': True}},
    'ecd0863a4738271b5c71013e8666fd9aba4f0d0886cedd02e40b0f115e001cf1',
    '12070db52fadf151e38d446ab861b3513d397adc811aa789b8cb823c492d6c08',
    LINKS.reference)
FOCUS_WORKLOADS = {
    'focus-a': '4ea8e8b855660c81559a4d11df91940bbae7fb62b1285b414ada3e2266fa09f8',
    'focus-b': 'e0089c31cf04d7d2253fb12bd1c2cce6cb490c33b34be0fc253f1bcc7eda5aff',
}
PAIRED = heads.Study(
    'cloud-paired-e280', 'paired', {'paired-a': 379, 'paired-b': 383}, 16, FOCUS.exe,
    {'control': {'paired_actor': 'control'}, 'joint': {'paired_actor': 'joint'}},
    'df272db162f8b85cbc69fe7e0056f6597257d2fe8165e6f4789680b5af8ef680',
    'fd9c134122029cd7a76d3648d26447f8b96aad207a05c6d7181dd298137d6a22',
    # All three Paired packages changed arena.py, part of the Linux control key.
    '3313ba5a018971eea3397876dc3b0fa935d5e08d1fd6e9f0cf34acb8a4d35a88')
PAIRED_FIXED = heads.Study(
    'cloud-paired-e284', 'paired', PAIRED.seeds, PAIRED.rounds, '.neural/progress-e283', PAIRED.arms,
    '8a4c1d08bacf8f20400265b245690f68496e7e2c4f708ec39e43c616507c06b2',
    'e7817b4142402f1a3847af7121dfea56e2f9275ad7034953aa6f39aec7991069',
    PAIRED.reference)
PAIRED_286 = heads.Study(
    'cloud-paired-e286', 'paired', PAIRED.seeds, PAIRED.rounds, '.neural/progress-e286', PAIRED.arms,
    'fec94dbb650906892dd5c62811292062f41e7d3ab8434c69b4aba2029ff0e1ee',
    '12ed3aaa89e84a6f0395747545f985da82951337e3476adf7e3d255736b4928b',
    PAIRED.reference)
BOOST = heads.Study(
    'cloud-boost-e322', 'boost', {'boost-a': 389, 'boost-b': 397}, 32, '.neural/progress-e320',
    {'control': {}, 'boost': {'conversion_rounds': 16}},
    'aecb6989983954b49af7143d849aca31e8a5f586af26685acdac54acfc67ad79',
    '7b48e96147e98a466949c1514e46dd9316e6964066e2b0b2a9b193c09a10b629',
    'd86b31dffd169ec91f6ab51687c01a4f806d1bbd850986095a6801390e562300')
BOOST_WORKLOADS = {'boost-a': '97871330f44bf64ea53ebf2b040710146c691ff2567292c76b64906b5a9ab747',
                   'boost-b': 'b99d677a4946f2f1bf09ff6f9bcde325b26608af4e440aa06736603c1cb56dfe'}
BOOST_REGISTRATIONS = '808c1fa536f15d2668d319e6a16a65ebf4e904793d2c80b7da94757f24f89130'
SAMPLE = heads.Study(
    'cloud-sample-e344', 'sample', {'sample-a': 419, 'sample-b': 431}, 16, BOOST.exe,
    {'control': {}, 'uniform': {'block_sample': 'uniform'}, 'priority': {'block_sample': 'priority'}},
    '309be0c9f9fa54c002868728db62bba6b2f1969bf0b3da94275c8cfa0aa03d1f',
    'cf239bbc9c1a4b7be6263702bddff6df1b6cf553f1dc6ac883aba13822c2cbc2', BOOST.reference)
SAMPLE_WORKLOADS = {
    'sample-a': 'cbf562987db7d496372957360ef20cf642db8f6ba8f543eec8a1cd304c3cb133',
    'sample-b': '8d231f7619a5f5bc77639f73da87ebdd64f6e4ce0750d7fad3af22d5ed12bc73',
}
SAMPLE_REGISTRATIONS = 'e567650ea3632df4468a9bb7dc435327ca389ffb94204bc7c5f471b80a1cec6f'
CREDIT_STUDIES = (FOCUS, PAIRED, PAIRED_FIXED, PAIRED_286, BOOST)
PAIRED_WORKLOADS = {'paired-a': 'e56042e5c4de3846840bd393eaef203301609332421f0e896c0b30676937d710',
                    'paired-b': 'ae3ec959d5731f7e2fc3563ee2d5348b678096d0951c25222d8434ef415a2bef'}
PROFILE = profile('current')


def training_inputs(job, pins, files, hashes, protocol):
    """Common immutable inputs, independent of panel and training completion."""
    name, argv = job['name'], job['args']
    queue, exp = (json.loads(files[k + '.json']) for k in ('queue', 'experiment'))
    order = list(protocol.arms) if name == next(iter(protocol.seeds)) else list(reversed(protocol.arms))
    flags = {'bounded': 'bounded_order', 'focus': 'decision_critic_order', 'paired': 'paired_actor_order',
             'boost': 'boost_order', 'sample': 'sample_order', 'horizon': 'horizon_order'}
    require(protocol.key in flags and name in protocol.seeds, 'Unexpected actor or critic protocol')
    flag = flags[protocol.key]
    inputs = {k: argv[argv.index('--' + k) + 1] for k in ('scratch', 'past', 'exe')}
    frozen = {k: pins[path] for k, path in inputs.items()}
    initial, workload = hashes['scratch.pt'], hashes['workload.json']
    if protocol.key in ('boost', 'sample', 'horizon'):
        if protocol.key == 'horizon':
            from horizon_inputs import ORIGINS, PAST, REFERENCES, SCRATCH
            from horizon_spec import HORIZON_WORKLOADS as schedules
            require(inputs == dict(scratch=REFERENCES[SCRATCH], past=REFERENCES[PAST], exe=protocol.exe)
                    and pins.get(SCRATCH) == ORIGINS[SCRATCH] and ORIGINS[SCRATCH] not in frozen.values(),
                    'Expected original Scratch for transfer and separate Horizon evaluation references')
        else:
            schedules = BOOST_WORKLOADS if protocol.key == 'boost' else SAMPLE_WORKLOADS
        option = '--' + protocol.key + '-order'
        require(workload == schedules[name] and argv.count(option) == 1
                and argv[argv.index(option)+1] == order[0]+'-first'
                and argv.count('--overlap-credit') == 1, name + ' changed conversion schedule')
    if protocol.key == 'focus':
        require(workload == FOCUS_WORKLOADS[name], name + ' changed training schedule')
    if protocol.key == 'paired':
        require(workload == PAIRED_WORKLOADS[name], name + ' changed training schedule')
        require(argv.count('--paired-actor-order') == 1 and '--overlap-credit' not in argv
                and argv[argv.index('--paired-actor-order')+1] == order[0]+'-first',
                name + ' changed paired order or credit')
    n = protocol.rounds
    args = dict(directory=argv[1], **inputs, runtime='bun', control_cache=job['outputs'][1],
                seed=name, deals=name+'-dev', training_seed=protocol.seeds[name], **{flag: order[0]+'-first'},
                current_links=True, access_links=True, iterations=n, games=144, parallel=144, workers=12,
                threads=6, slots=384, device='cuda', overlap_credit=True, persistent_audit=True,
                packed_rollout=True, defer_hashes=True, catalogue_padding=True, smoke=False, validate=False,
                pinned_readback=False, pipeline=False, split_cohorts=False, run_history=False, corp_text=False,
                study=None, reuse=None, adapt=None, compare_alternating=None, compare_blocking=None,
                compare_packed=None, compare_dense=None)
    if protocol.key == 'paired':
        del args['overlap_credit']
    require(queue['args'] == argv[1:] and queue['worker'] == pins[argv[0].replace('native_trial.py', 'native.py')]
            and queue['trial'] == pins[argv[0]] and (queue['parent'], queue['past'], queue['simulator']) == tuple(frozen.values())
            and exp == dict(arguments=args, frozen=frozen, arm='v9-pass', rates={'scratch': 3e-6},
                            transferred={'scratch': initial}, workload=workload)
            and len({queue['parent'], initial, queue['past']}) == 3, name + ' provenance')
    return queue, args, order


def provenance(job, pins, files, hashes, *, protocol=None):
    protocol = protocol or BOUNDED
    queue, args, order = training_inputs(job, pins, files, hashes, protocol)
    name, n = job['name'], protocol.rounds
    initial, workload = hashes['scratch.pt'], hashes['workload.json']
    study = json.loads(files['study.json'])
    checkpoints = dict(full=queue['parent'], direct=initial,
                       **{a: hashes[f'{a}/{n-1:04d}.pt'] for a in order})
    require(study['initial'] == initial and study['lane'] == 'scratch' and study['workload'] == workload
            and study['checkpoints'] == checkpoints and len(set(checkpoints.values()) | {queue['past']}) == 3 + len(order)
            and study['treatments'] == protocol.arms and list(study['treatments']) == order
            and study['performance'].keys() == protocol.arms.keys()
            and {k for k in hashes if k.endswith('.ready.json')} ==
            {f'{a}/{i:04d}.ready.json' for a in order for i in range(n)}, name + ' provenance')
    return queue, study, args, order


def worker(queue, hashes, arm, seed, *, protocol=None, workload=None):
    """Check command and saved config against one recipe, including the placement of the sole extra flag."""
    protocol = protocol or BOUNDED
    root = queue['args'][0]
    settings = dict(checkpoint=root+'/scratch.pt', runtime='bun', exe=protocol.exe, captions=True,
                    forced_passes=True, stream_audit=True, repair_mismatches=True, audit_workers=12,
                    parallel=384, iterations=protocol.rounds, lr=3e-6, kl_penalty=.2, entropy=.003, length=16,
                    batch=1024, seed=seed, epochs=2, resident=True, device='cuda', persistent_audit=True,
                    overlap_credit=True, catalogue_padding=True, defer_hashes=True, packed_rollout=True,
                    current_links=True, bf16=True, cuda_graphs=True, compact_graphs=True)
    if protocol.key in ('boost', 'sample', 'horizon', 'encoder'):
        settings['ppo_no_prefill'] = True
    settings.update(protocol.arms[arm])
    if protocol.root == group_clock.TEMPO:
        import tempo_rule
        settings['lr'] = tempo_rule.rate(Path(root).name, tempo_rule.LANES.index(arm))
    if protocol.key == 'paired':
        del settings['overlap_credit']
    workload = 'workload.json' if workload is None else workload
    cmd = [root+'/'+workload, root+'/'+arm]
    for key, value in settings.items():
        cmd.append('--' + key.replace('_', '-'))
        if key == 'runner_critic':
            cmd.extend(map(str, value))
        elif value is not True:
            cmd.append(str(value))
    identity = dict(args=cmd, worker=queue['worker'], torch=queue['torch'], experiment=hashes['experiment.json'],
                    initial=hashes['scratch.pt'], workload=hashes[workload])
    settings.update(workload=cmd[0], output=cmd[1], checkpoint_sha256=identity['initial'],
                    workload_sha256=identity['workload'], profile=PROFILE, access_links=True,
                    width=64, depth=2, bucket=True, belief_mode='none', reference=False, joint_recovery=False,
                    pump_gae=False, live_ice=False, subroutines=False, corp_text=False, run_history=False,
                    transfer=False, split_cohorts=False, pipeline=False, pinned_readback=False, pack_readout=False)
    if protocol.key == 'recent':
        settings.update(initial_sha256=identity['initial'], start_iteration=0)
    return identity, settings


def standard_digest(update, arm):
    require(arm in BOUNDED.arms and 'paired_actor' not in update, 'Unexpected actor treatment')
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


def focus_digest(update, arm, epochs):
    """Validate the pre-action mask accounting against both actual PPO passes."""
    require(arm in FOCUS.arms and 'robust_actor' not in update and 'paired_actor' not in update,
            'Unexpected actor treatment')
    if arm == 'control':
        require('decision_critic' not in update, 'Contaminated control')
        return standard_digest(update, arm)
    raw = update['baseline_behavior_sha256']
    sides = update['decision_critic']
    require(re.fullmatch('[0-9a-f]{64}', raw) and raw != update['behavior_sha256']
            and set(sides) == set(SIDES), 'Invalid decision critic baseline or seats')
    for seat, row in sides.items():
        n, q = row['rows'], row['quiet']
        require(set(row) == {'rows', 'quiet', 'scale', 'quiet_brier', 'other_brier'}
                and type(n) is int and type(q) is int and 0 <= q <= n and n >= update['games']
                and type(row['scale']) in (int, float) and row['scale'] == n / (n - .75*q),
                seat + ' invalid critic normalization')
        for count, metric in ((q, 'quiet_brier'), (n-q, 'other_brier')):
            score = row[metric]
            require((type(score) in (int, float) and 0 <= score <= 1) if count else score is None,
                    seat + ' invalid ' + metric)
    total = sum(r['rows'] for r in sides.values())
    # Every singleton menu is quiet. The remaining rows must be voluntary.
    require([e['steps'] for e in epochs] == [total, total]
            and total - sum(r['quiet'] for r in sides.values()) <= update['decisions'],
            'Inconsistent decision critic row coverage')
    return raw


def paired_digest(update, arm, epochs):
    """The intercept and own-value terms can change decisions even without a prior."""
    data = update.get('paired_actor')
    require(arm in PAIRED.arms and isinstance(data, dict) and set(data) == {'mode', *SIDES}
            and data['mode'] == arm and not {'robust_actor', 'decision_critic', 'uncertainty_gae'} & update.keys(),
            'Unexpected paired actor treatment')
    fields = {'rows', 'decisions', 'prior', 'changed', 'flips'}
    total = decisions = 0
    for seat in SIDES:
        row = data[seat]
        require(isinstance(row, dict) and set(row) == fields and all(type(n) is int for n in row.values())
                and 0 <= row['prior'] <= row['decisions'] <= row['rows']
                and 0 <= row['flips'] <= row['changed'] <= row['decisions']
                and row['rows'] >= update['games'] and (row['changed'] > 0) == (arm == 'joint'),
                seat + ' invalid paired actor population')
        total += row['rows']
        decisions += row['decisions']
    require(decisions == update['decisions'] and [(e['steps'], e['choices']) for e in epochs] ==
            [(total, decisions)] * 2, 'Inconsistent paired actor PPO coverage')
    actual = update.get('behavior_sha256')
    require(isinstance(actual, str) and re.fullmatch('[0-9a-f]{64}', actual), 'Invalid behavior digest')
    if arm == 'control':
        require('baseline_behavior_sha256' not in update, 'Contaminated paired control')
        return actual
    raw = update.get('baseline_behavior_sha256')
    require(isinstance(raw, str) and re.fullmatch('[0-9a-f]{64}', raw) and raw != actual,
            'Invalid joint baseline digest')
    return raw


def sustained_rate(root):
    if root == RANGE_ROOT:
        import range_rate
        return range_rate
    require(root == SPAN_ROOT, 'Unknown sustained study')
    import span_rate
    return span_rate


def check_boost_timer(timer, arm, i, protocol, *, seed=None, workload=None):
    if protocol.root in group_clock.ROOTS:
        if protocol.root in (group_clock.FORECAST, group_clock.TEMPO, group_clock.ANCHOR, group_clock.CONTEXT):
            assignment = protocol.course.assignment
        elif protocol.root == group_clock.FRONTIER:
            from frontier_rule import assignment
        elif protocol.root == group_clock.STREAM:
            from stream_rule import assignment
        elif protocol.root == group_clock.INTERACTION:
            from interaction_rule import assignment
        elif protocol.root == group_clock.MENU_COST:
            from menu_cost_rule import assignment
        elif protocol.root == group_clock.BALANCE:
            from balance_rule import assignment
        elif protocol.root == group_clock.MECHANICS:
            from mechanics_rule import assignment
        elif protocol.root in group_clock.SHARED_ROOTS:
            from shared_rule import assignment
        elif protocol.root == group_clock.TILING:
            from end_tiling import assignment
        elif protocol.root == group_clock.BASELINE:
            from runner_baseline import assignment
        elif protocol.root == group_clock.PHASE:
            from phase_actor import assignment
        else:
            from group_entropy import assignment
        expected = assignment(seed, arm, workload)
        if protocol.root == group_clock.ANCHOR:
            import anchor_rule
            anchor_rule.check_history(timer, anchor_rule._job(seed), anchor_rule.LANES.index(arm), i)
        rate = expected['rate'] if protocol.root == group_clock.TEMPO else 3e-6
        require(protocol.key == 'sample' and protocol.arms[arm] == {}
                and timer.get('warm_rate') == expected and timer.get('effective_lr') == rate
                and timer.get('effective_entropy') == expected['entropy']
                and timer.get('ppo_no_prefill') is True, 'Changed entropy treatment')
        if protocol.root == group_clock.MECHANICS:
            require(timer['warm_rate']['shared'] is True and type(timer['warm_rate']['mechanics']) is float
                    and type(timer.get('effective_mechanics')) is float
                    and timer['effective_mechanics'] == expected['mechanics'], 'Wrong mechanics supervision')
        else:
            require('effective_mechanics' not in timer, 'Unexpected mechanics supervision')
            if protocol.root in (group_clock.BALANCE, group_clock.MENU_COST, group_clock.INTERACTION):
                key = {group_clock.BALANCE: 'balanced', group_clock.MENU_COST: 'regularized',
                       group_clock.INTERACTION: 'diagonal'}[protocol.root]
                require(timer['warm_rate']['shared'] is True and type(timer['warm_rate'][key]) is bool
                        and 'mechanics' not in timer['warm_rate'] and timer['effective_entropy'] == .003,
                        'Wrong '+key+' treatment')
        return
    if protocol.root == 'cloud-switch-e546':
        from switch_results import assignment
        require(protocol.key == 'sample' and protocol.arms[arm] == {}
                and timer.get('warm_rate') == assignment(seed, arm, workload)
                and timer.get('effective_lr') == 3e-6 and timer.get('ppo_no_prefill') is True,
                'Wrong switch parent or rate')
        return
    if protocol.root in SUSTAINED_ROOTS:
        rate = sustained_rate(protocol.root)
        require(protocol.key == 'sample' and protocol.arms[arm] == {}
                and timer.get('warm_rate') == rate.assignment(seed, arm, workload)
                and timer.get('effective_lr') == 3e-6 and timer.get('ppo_no_prefill') is True,
                'Unexpected span parent, lane or rate')
        return
    if protocol.root in PEER_GROUPS:
        from peer_results import assignment
        require(protocol.key == 'sample' and protocol.arms[arm] == {}
                and timer.get('warm_rate') == assignment(seed, arm, workload)
                and timer.get('effective_lr') == 3e-6 and timer.get('ppo_no_prefill') is True,
                'Unexpected peer parent or effective rate')
        return
    if protocol.root == 'cloud-warm-e475':
        import warm_rate
        assignment = warm_rate.assignment(seed, arm, workload)
        require(protocol.key == 'sample' and protocol.arms[arm] == {}
                and timer.get('warm_rate') == assignment and timer.get('effective_lr') == assignment['rate']
                and timer.get('ppo_no_prefill') is True, 'Unexpected warm parent or effective rate')
        return
    require('warm_rate' not in timer, 'Unexpected warm start')
    if protocol.key not in ('boost', 'sample', 'horizon', 'encoder'):
        return
    fast = i < protocol.arms[arm].get('conversion_rounds', 0)
    require(timer.get('effective_lr') == (1e-5 if fast else 3e-6)
            and timer.get('ppo_no_prefill') is True, 'Unexpected conversion rate or memory prefill')


def horizon_digest(update, options, epochs):
    """The baseline includes unmodified actor credit and .95 returns, without weights.
    Even the .95 control's actual digest adds an explicit vector of ones."""
    info = update.get('runner_critic')
    baseline, actual = (update.get(k) for k in ('baseline_behavior_sha256', 'behavior_sha256'))
    require(isinstance(info, dict) and set(info) == {'value_lambda', 'weight', 'rows', 'decisions', 'changed'}
            and all(type(info[k]) is float for k in ('value_lambda', 'weight'))
            and [info['value_lambda'], info['weight']] == options
            and not {'decision_critic', 'paired_actor', 'robust_actor', 'uncertainty_gae'} & update.keys()
            and all(isinstance(h, str) and re.fullmatch('[0-9a-f]{64}', h) for h in (baseline, actual))
            and baseline != actual, 'Invalid Runner critic treatment or credit digest')
    n, d, changed = (info[k] for k in ('rows', 'decisions', 'changed'))
    games = update['games']
    # Every seat's last row still has the terminal target for either lambda.
    require(all(type(v) is int for v in (n, d, changed, games, update['decisions']))
            and len(epochs) == 2 and epochs[0]['steps'] == epochs[1]['steps']
            and games <= n <= epochs[0]['steps'] - games
            and 0 <= d <= n and 0 <= update['decisions'] - d <= epochs[0]['steps'] - n
            and 0 <= changed <= n - games and bool(changed) == (options[0] == .98),
            'Invalid Runner critic population or changed target count')
    return baseline


def raw_behavior(protocol, update, arm, epochs, *, job=None):
    if protocol.key == 'encoder':
        require(arm in protocol.arms and not {'runner_critic', 'decision_critic', 'uncertainty_gae',
                'paired_actor', 'rotation'} & update.keys(), 'Unexpected encoder credit change')
        return standard_digest(update, 'control')
    if protocol.key == 'recent':
        require(arm in protocol.arms and not {'runner_critic', 'decision_critic', 'uncertainty_gae',
                'paired_actor', 'robust_actor'} & update.keys(), 'Unexpected treatment in memory study')
        if arm == 'control':
            return standard_digest(update, arm)
        shared = update.get('baseline_behavior_sha256', '')
        require(re.fullmatch('[0-9a-f]{64}', shared) and shared != update['behavior_sha256'],
                'Missing shared GRU or augmented memory digest')
        return shared
    if protocol.key == 'horizon':
        return horizon_digest(update, protocol.arms[arm]['runner_critic'], epochs)
    if protocol.root in (group_clock.BALANCE, group_clock.MENU_COST):
        if protocol.root == group_clock.BALANCE:
            import balance_rule as rule
            field, changed = 'balance', ('changed',)
        else:
            import menu_cost_rule as rule
            field, changed = 'cost', ('changed', 'returns_changed')
        receipt = update.get(field)
        raw, actual = (update.get(k) for k in ('baseline_behavior_sha256', 'behavior_sha256'))
        require(protocol.key == 'sample' and arm in protocol.arms and arm in ('lane0', 'lane1')
                and not {'actor_mix', 'runner_trace', 'runner_critic', 'decision_critic', 'uncertainty_gae',
                         'paired_actor', 'robust_actor', 'rotation'} & update.keys()
                and all(isinstance(h, str) and re.fullmatch('[0-9a-f]{64}', h) for h in (raw, actual))
                and update.keys() & {'balance', 'cost'} == {field}
                and type(receipt) is dict and (job is None or job in rule.TREATMENT),
                'Invalid '+field+' treatment or behavior digest')
        enabled = receipt.get('enabled') if job is None else int(arm[-1]) == rule.TREATMENT[job]
        rule.check(receipt, enabled, update['games'], update['decisions'])
        require((raw != actual) == any(receipt[s][k] for s in SIDES for k in changed),
                'Wrong '+field+' behavior digest')
        return raw
    if protocol.key in ('boost', 'sample'):
        require(arm in protocol.arms and not {'decision_critic', 'paired_actor'} & update.keys(),
                'Unexpected conversion treatment')
        return standard_digest(update, 'control')
    if protocol.key == 'paired':
        return paired_digest(update, arm, epochs)
    if protocol.key == 'focus':
        return focus_digest(update, arm, epochs)
    require(protocol.key == 'bounded', 'Unexpected actor or critic protocol')
    return standard_digest(update, arm)


def first_round(proof, update, raw, recovery, schedule, protocol):
    opening = dict(proof, behavior=raw, decisions=update['decisions'], recovery=recovery)
    opening.pop('epochs')
    if protocol.key in ('focus', 'paired', 'boost', 'sample', 'horizon', 'recent', 'encoder'):
        opening['schedule'] = schedule
    if protocol.key == 'paired':
        opening['population'] = {seat: {k: update['paired_actor'][seat][k] for k in ('rows', 'decisions', 'prior')}
                                 for seat in SIDES}
    return opening


def valid_credit(timer, counts, protocol):
    if protocol.key == 'paired':
        # These two timer fields are emitted only for speculative credit.
        return not {'early_credit_s', 'reused_credit'} & timer.keys()
    return (0 <= timer['early_credit_s'] <= timer['credit_s'] and type(timer['reused_credit']) is bool
            and (not timer['reused_credit'] or timer['early_credit_s'] > 0 and not counts['replayed']))


def paired_summary(tallies):
    return {seat: {k: sum(row[seat][k] for row in tallies)
                   for k in ('rows', 'decisions', 'prior', 'changed', 'flips')} for seat in SIDES}


def focus_finish(files):
    """Bind the second restart to its failed rollout and the three original panels."""
    from queue_focus_finish import FAILED, SCHEDULE
    panels = {name: {f: digest(files[name+'/'+f]) for f in ('plan.json', *(o+'.jsonl' for o in FINAL))}
              for name in ('full', 'direct', 'control-after')}
    evidence = dict(replay_rejections=True, arm='focused', start=13, failed=FAILED, schedule=SCHEDULE,
                    wrapper='eedd0e9c0084d0f6373d0b2f9e652ba07f85830b9b178b9a7e1dac27231e4353',
                    panels=panels)
    require(digest(files['focused/0013.json']) == SCHEDULE and json.loads(files['rejections.json']) == evidence,
            'Changed Focus A rule-rejection handling or earlier panel')
    return evidence


def focus_recovery(files, key):
    """E282 used the TS simulator for one full primary rollout after a Rust abort."""
    from queue_focus_recovery import FAILED, SCHEDULE
    evidence = dict(arm='focused', iteration=11, games=432, simulator='policy.ts', audit='audit.ts',
                    schedule=SCHEDULE, failed=FAILED,
                    recovery='c315d476922cd4beaaf06bc621960040aa8a483aa8e0cf94aa84ead9bc27b2c8')
    schedule = files[key+'.json']
    require(digest(schedule) == SCHEDULE and json.loads(files['recovery.json']) == evidence,
            'Missing or changed Focus A TS recovery')
    require(json.loads(files['recovery-order.json']) == dict(json.loads(schedule), ordinals=list(range(432))),
            'Changed Focus A registration or recovery order')
    return evidence


def training(files, hashes, queue, arm, perf, rounds, seed, *, protocol=None, workload=None, omitted=None):
    protocol = protocol or BOUNDED
    if omitted is not None:
        count = 240 if protocol.root in SUSTAINED_ROOTS else 40
        require(queue['args'][1:3] == ['--window-curve', str(count)] and protocol.rounds == len(rounds) == count
                and arm in ('lane0', 'lane1'), 'Unexpected checkpoint omissions')
    identity, settings = worker(queue, hashes, arm, seed, protocol=protocol, workload=workload)
    require(json.loads(files[arm+'/args.json']) == settings, arm + ' training settings')
    mode = protocol.arms[arm].get('block_sample')
    if mode is not None:
        from sample_epochs import check_sample_epochs, validate_sample_passes
        require(protocol == SAMPLE and mode == arm, 'Unexpected sampled worker')
    logs, counts, second, segments = [], [], [], set()
    wall = 0.
    for i, spec in enumerate(rounds):
        key = f'{arm}/{i:04d}'
        row = json.loads(files[key+'.ready.json'])
        recorded = row['files'].copy()
        if omitted is not None and key+'.pt' in omitted:
            # E449 binds the historical digest to the original marker. It
            # cannot attest the bytes of a retired optimizer checkpoint.
            require(key+'.pt' not in hashes and recorded.pop('.pt', None) == omitted[key+'.pt'],
                    key+' retired checkpoint commitment mismatch')
            expected = {k: hashes[key+k] for k in check_handoff.REQUIRED if k != '.pt'}
            require(digest(b'') not in expected.values(), key+' empty round evidence')
        else:
            expected = check_handoff._files(hashes, key)
        recovery = {k: hashes[key+k] for k in (*check_handoff.OPTIONAL, *check_handoff.REPAIRS) if key+k in hashes}
        expected.update({(f'{i:04d}' if k in check_handoff.REPAIRS else '') + k: v for k, v in recovery.items()})
        expected['args.json'] = hashes[arm+'/args.json']
        require(row['identity'] == identity and recorded == expected, key + ' commit mismatch')
        check_handoff._resume(row, key, i, 'scratch')
        logs.extend(row['log'])
        segments.add(row['segment'])
        update, = [r for r in row['log'] if 'iteration' in r]
        verified, = [r for r in row['log'] if 'verified' in r]
        epochs = [r['ppo'] for r in row['log'] if 'ppo' in r]
        if protocol.root in PEER_GROUPS:
            from peer_results import checked_peer
            require(mode is None and spec['games'] == 432, 'Unexpected peer sampling or population')
            stats, proof, rows = checked_rollout(files, key, spec, update, verified)
            proof.update(checked_peer(row, seed, arm, i, proof['checked'], rows, games=432))
        elif mode is None:
            stats, proof = checked_round(files, key, spec, update, verified, epochs)
        else:
            stats, proof, rows = checked_rollout(files, key, spec, update, verified)
            validate_sample_passes(epochs, mode, steps=rows, choices=stats['decisions'])
            proof['epochs'] = epochs
        extra = set()
        if stats['replayed'] > stats['disputed']:
            extra.update(('.provisional.json', '.retry.json'))
        if stats['disputed']:
            extra.update(('.disputed.json', '.disputes.json', '.referee.json'))
        require(recovery.keys() == extra, key + ' incomplete or stale recovery evidence')
        if protocol.root == 'cloud-order-e521':
            import order_overlay
            import queue_order
            job = Path(queue['args'][0]).name
            require(protocol.key == 'sample' and arm in ('lane0', 'lane1') and job in queue_order.TREATMENT,
                    'Unexpected batch ordering job')
            order_overlay.check(row['log'], arm == f'lane{queue_order.TREATMENT[job]}', games=432)
        else:
            require(all('seat_order' not in e for e in epochs), 'Unexpected batch order treatment')
        if protocol.root in ('cloud-mix-e465', 'cloud-trace-e513'):
            if protocol.root == 'cloud-trace-e513':
                from runner_trace import check
                from queue_trace import TREATMENT
                require('actor_mix' not in update, 'Unexpected terminal mix')
            else:
                from actor_mix import check
                from queue_mix import TREATMENT
                require('runner_trace' not in update, 'Unexpected Runner trace')
            job = Path(queue['args'][0]).name
            require(protocol.key == 'sample' and arm in ('lane0', 'lane1') and job in TREATMENT,
                    'Unexpected Runner actor credit protocol')
            raw = check(update, arm == f'lane{TREATMENT[job]}')
        else:
            require(not {'actor_mix', 'runner_trace'} & update.keys(), 'Unexpected Runner credit treatment')
            bind = protocol.root in (group_clock.BALANCE, group_clock.MENU_COST)
            job = Path(queue['args'][0]).name if bind else None
            raw = raw_behavior(protocol, update, arm, epochs, job=job)
        if i == 0:
            opening = first_round(proof, update, raw, recovery, hashes[key+'.json'], protocol)
        timer = logs[-1]
        check_boost_timer(timer, arm, i, protocol, seed=seed, workload=identity['workload'])
        require(wall < row['wall_s'] <= perf['wall_s'] and valid_credit(timer, stats, protocol)
                and all(math.isfinite(e[k]) for e in epochs for k in
                        ('behavior_kl', 'clip_fraction', 'entropy', 'value_mse', 'change_loss', 'policy_loss')),
                key + ' inconsistent credit or PPO evidence')
        wall = row['wall_s']
        counts.append(stats)
        second.append(dict(iteration=i, **{k: epochs[1][k] for k in ('choices', 'behavior_kl', 'clip_fraction', 'entropy')}))
    recorded = [json.loads(line) for line in files[arm+'.log'].splitlines()]
    updates, times = check_epochs(logs, 2) if mode is None else check_sample_epochs(logs, mode)
    stats = cost(perf, updates, times, 2)
    require(logs == [r for r in recorded if set(r) != {'arena'}] and perf['timing_segments'] == len(segments)
            and perf['epoch2'] == second and all(perf[k] == sum(r[k] for r in counts) for k in counts[0])
            and same_time(perf['games_s'], stats['games']/stats['wall_s'])
            and same_time(perf['decisions_s'], stats['decisions_per_second'])
            and all(same_time(perf[k], sum(r[k] for r in logs if 'verified' in r))
                    for k in ('native_s', 'audit_s', 'recovery_s')), arm + ' inconsistent metrics')
    if protocol == SAMPLE or protocol.key == 'horizon':
        stats['coverage'] = [dict(steps=e['steps'], choices=e['choices'], receipt=e.get('block_sample'))
                             for e in (r['ppo'] for r in logs if 'ppo' in r)]
    if protocol.key == 'horizon':
        stats['runner_critic'] = [dict(u['runner_critic'], behavior_sha256=u['behavior_sha256'],
                                       baseline_behavior_sha256=u['baseline_behavior_sha256']) for u in updates]
    if arm == 'bounded':
        stats['actor'] = [r['robust_actor'] for r in updates]
    if protocol == FOCUS and arm == 'focused' and queue['args'][0] == '.neural/focus-a':
        stats['typescript_primary'] = focus_recovery(files, 'focused/0011')
        stats['restart'] = focus_finish(files)
    if arm == 'focused':
        stats['critic'] = [r['decision_critic'] for r in updates]
        stats['by_seat'] = {seat: critic_summary([d[seat] for d in stats['critic']]) for seat in SIDES}
    if protocol.key == 'paired':
        stats['paired_actor'] = [r['paired_actor'] for r in updates]
        stats['by_seat'] = paired_summary(stats['paired_actor'])
    return dict(stats, segments=len(segments), epoch2=second, replayed=perf['replayed'], disputed=perf['disputed'],
                reused_credit_rounds=sum(t.get('reused_credit', False) for t in times)), opening


def critic_summary(rows):
    """Aggregate each Brier score by its own row count across training updates."""
    n = sum(r['rows'] for r in rows)
    q = sum(r['quiet'] for r in rows)
    def mean(metric, count):
        return sum((r[metric] or 0.) * count(r) for r in rows) / sum(map(count, rows))
    return dict(rows=n, quiet=q, quiet_fraction=q/n,
                quiet_brier=mean('quiet_brier', lambda r: r['quiet']) if q else None,
                other_brier=mean('other_brier', lambda r: r['rows']-r['quiet']) if n > q else None)


def panels(files, cache, study, args, past, *, protocol=None, midpoints=None):
    protocol = protocol or BOUNDED
    require(len(cache) == len(FINAL), 'Expected four shared control caches')
    evaluated = {}
    for arm, sha in (study['checkpoints'] | (midpoints or {})).items():
        name = arm+'-after' if arm in protocol.arms else arm
        path = args['scratch'] if arm == 'full' else args['directory'] + '/' + (
            'scratch.pt' if arm == 'direct' else f'{arm}/{protocol.rounds-1:04d}.pt')
        if midpoints and arm in midpoints:
            path = f"{args['directory']}/{arm.removesuffix('-mid')}/{protocol.rounds//2-1:04d}.pt"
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
        evaluated[arm] = heads.panel(files, name, sha, past, args['deals'], protocol,
                                     profile=PROFILE, cache_hashes=cache)
    return evaluated


def results(evaluated, runs, order, recorded, *, protocol=None):
    # Trial B reverses execution order, never the direction of the endpoint contrast.
    protocol = protocol or BOUNDED
    pairs = [('full', 'direct'), *((a, b) for b in order for a in ('full', 'direct')), ('control', protocol.treatment)]
    contrasts = [dict(before=a, treatment=b, rows=list(heads.compare(evaluated[a], evaluated[b]))) for a, b in pairs]
    require(contrasts == recorded, 'Changed development contrasts')
    games = {k: p[1] for k, p in evaluated.items()}
    for start, end in zip(contrasts[0]['rows'], contrasts[-1]['rows'], strict=True):
        seat, rival = end['seat'], end['opponent']
        yield dict(seat=seat, opponent=rival, games=end['games'], full=start['before'], direct=start['after'],
                   control=end['before'], **{protocol.treatment: end['after']}, **points(end),
                   **heads.efficiency(games, runs, seat, rival, protocol))


def registration_pin(protocol):
    return BOOST_REGISTRATIONS if protocol.key == 'boost' else REGISTRATIONS


def trial(attempt, job, pins, sha, *, protocol=None):
    protocol = protocol or BOUNDED
    name, cache = job['name'], {}
    files, hashes = heads.read_archive(attempt / (name+'.tar.gz'), job, sha, cache_hashes=cache,
                                     extended=protocol.key == 'boost')
    queue, study, args, order = provenance(job, pins, files, hashes, protocol=protocol)
    rounds = heads.workload(files['workload.json'], name, protocol, links='current')
    ordered = json.dumps([r['pairs'] for r in rounds], separators=(',', ':')).encode()
    require(digest(ordered) == registration_pin(protocol), 'Changed registration order')
    runs, opening = {}, {}
    for arm in order:
        runs[arm], opening[arm] = training(files, hashes, queue, arm, study['performance'][arm],
                                           rounds, args['training_seed'], protocol=protocol)
    require(opening['control'] == opening[protocol.treatment], 'Unmatched initial rollout, recovery or standard credit')
    extra = {}
    if protocol.key == 'boost':
        mid = {a+'-mid': hashes[f'{a}/{protocol.rounds//2-1:04d}.pt'] for a in order}
        require(len(set(mid.values()) | set(study['checkpoints'].values()) | {queue['past']}) == 7,
                'Repeated conversion checkpoint')
        evaluated = panels(files, cache, study, args, queue['past'], protocol=protocol, midpoints=mid)
        extra = dict(midpoints=mid, curve=heads.rate_curve(evaluated, treatment='boost'))
    else:
        evaluated = panels(files, cache, study, args, queue['past'], protocol=protocol)
    return dict(**extra, name=name, seed=args['training_seed'], deals=args['deals'], archive=sha, device=queue['device'],
                order=order, checkpoints=study['checkpoints'], workload=study['workload'], past=queue['past'],
                controls=evaluated['full'][0]['controls'], training=runs,
                opening={k: opening['control'][k] for k in ('rollout', 'behavior', 'actions')},
                capped_nonwins={k: sum(len(d.capped) for d in games) for k, (_, games) in evaluated.items()},
                rows=list(results(evaluated, runs, order, study['comparisons'], protocol=protocol)))


def report(attempt, controller):
    protocol = next((s for s in (BOUNDED, *CREDIT_STUDIES) if attempt.parent.name == s.root), None)
    require(protocol is not None, 'Expected a registered actor or critic study')
    jobs, pins = heads.plan(attempt.parent, study=protocol)
    hashes = heads.receipts(controller, attempt, study=protocol)
    a, b = [trial(attempt, j, pins, hashes[j['name']], protocol=protocol) for j in jobs]
    require(a['checkpoints']['direct'] == b['checkpoints']['direct'] and a['workload'] != b['workload']
            and a['opening']['rollout'] != b['opening']['rollout'] and a['order'] == b['order'][::-1]
            and all(a['controls'][k] != b['controls'][k] for k in FINAL),
            'Expected shared initial weights, separate seeds and reversed order')
    summary = []
    for x, y in zip(a['rows'], b['rows'], strict=True):
        values = x['pp'], y['pp']
        summary.append(dict(seat=x['seat'], opponent=x['opponent'], mean_pp=fmean(values), range_pp=sorted(values)))
    return dict(repeats=[a, b], registrations=registration_pin(protocol), summary=summary)


def display(result):
    arm_name, = result['repeats'][0]['training'].keys() - {'control'}
    print(f'{arm_name.title()} minus control. Paired 95% intervals in pp condition on each training seed.')
    for run in result['repeats']:
        print(run['name'], run['seed'], run['device'], 'capped nonwins', run['capped_nonwins'])
        for arm, stats in run['training'].items():
            if 'typescript_primary' in stats:
                print('  Mixed timing includes 432 TS-produced games in update 0011. '
                      'The recovery count below covers individual retries only.')
            print(f"  {arm:7} {stats['games']} games, {stats['games_per_hour']:,.0f}/h,"
                  f" {stats['replayed']} recovered, {stats['disputed']} disputed")
        for seat in SIDES:
            if arm_name == 'boost':
                continue
            if arm_name == 'joint':
                for arm in ('control', 'joint'):
                    row = run['training'][arm]['by_seat'][seat]
                    print(f"  {seat} {arm} {row['rows']} rows, prior {row['prior']}/{row['decisions']} decisions,"
                          f" {row['changed']} changed, {row['flips']} sign flips")
                continue
            if arm_name == 'focused':
                row = run['training']['focused']['by_seat'][seat]
                print(f"  {seat} quiet {row['quiet']}/{row['rows']} ({row['quiet_fraction']:.2%}), "
                      f"quiet/other forecast Brier {row['quiet_brier']}/{row['other_brier']}")
                continue
            rows = [d[seat] for d in run['training']['bounded']['actor']]
            count = sum(r['clipped'] for r in rows)
            n = sum(r['decisions'] for r in rows)
            print(f'  {seat} clipped {count}/{n} ({count/n:.2%})')
        print(f'  Seat    Rival     Games Full Direct Control {arm_name.title()}    Diff  Paired interval')
        for r in run['rows']:
            ci = r['paired95_pp']
            bounds = f'[{ci[0]:+.2f}, {ci[1]:+.2f}]' if ci else 'inconclusive'
            print(f"  {r['seat']:7} {r['opponent']:9} {r['games']:4} {r['full']:4} {r['direct']:6}"
                  f" {r['control']:7} {r[arm_name]:7} {r['pp']:+7.2f}  {bounds}")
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
