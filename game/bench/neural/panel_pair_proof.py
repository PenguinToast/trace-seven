"""E379 worker proof for the two committed E367 learner trajectories.

Compare independent audit contents only after checking each raw file against
its own commit. A restored pair can prove equivalence without a usable clock.
"""
import json
from math import isfinite, isclose, fsum
from pathlib import Path
import re

import queue_duplex
from queue_horizon import SCRIPTS
from queue_native import artifacts, digest, read


def _require(ok, message):
    if not ok:
        raise ValueError('Panel pair: '+message)


def _json(value):
    return json.dumps(value, allow_nan=False, default=str, separators=(',', ':'))


def _recovery(prefix, spec, choices, audit, files):
    """Bind each replay subset to the original deal order, before and after repair."""
    from native_audit import POLICY_LIMIT, _can_replace

    replayed, disputed = audit['replayed'], audit['disputed']
    n = spec['games']
    _require(all(type(i) is int and 0 <= i < n for i in replayed + disputed)
             and sorted(set(replayed)) == replayed and sorted(set(disputed)) == disputed
             and set(disputed) <= set(replayed), 'changed repair population')
    retired = sorted(set(replayed)-set(disputed))
    _require(not prefix.with_suffix('.combined.json').exists(), 'unexpected joint recovery')
    for tag, ext, ids in (('referee', '.disputed.json', disputed), ('retry', '.provisional.json', retired)):
        path = prefix.with_suffix('.'+tag+'.json')
        _require((ext in files) == bool(ids) == path.exists(), 'missing or stale repair tape')
        if not ids:
            continue
        expected = dict(spec, games=len(ids), parallel=min(spec['parallel'], len(ids)),
                        ordinals=ids, pairs=[spec['pairs'][i] for i in ids])
        _require(_json(read(path)) == _json(expected), 'wrong repair schedule')
        files[path.name] = digest(path)
        before = read(prefix.with_suffix(ext))
        _require(len(before) == n and all(before[i] == choices[i] for i in range(n) if i not in ids)
                 and all(isinstance(t, list) and len(t) <= POLICY_LIMIT and
                         all(type(a) is int and a >= 0 for a in t) for t in before), 'unrelated decisions changed')
        if tag == 'referee':
            details = read(prefix.with_suffix('.disputes.json'))
            _require(set(details) == set(map(str, ids)), 'wrong dispute evidence')
            for i in ids:
                d = details[str(i)]
                old = d['native']
                original = dict(deal=i, steps=old['steps'], passes=old['forced_passes'],
                                winner=old['winner'], digest=d['digest'])
                _require(old['i'] == i and _can_replace(i, original) and _can_replace(i, d['referee'])
                         and original != d['referee'] and len(before[i]) == original['steps']-original['passes'],
                         'missing original disagreement')
        choices = before
    _require(('.disputes.json' in files) == bool(disputed), 'stale dispute record')


def _round(folder, i, spec, marker):
    from native_audit import _can_replace

    prefix = folder/f'{i:04d}'
    actual = artifacts(folder, i)
    actual['args.json'] = digest(folder/'args.json')
    snapshot = read(prefix.with_suffix('.json'))
    expected = dict(spec, forced_passes=True, live_ice=True, subroutines=True, captions=True,
                    access_links=True, current_links=True, run_history=True, mode='policy', warmup=0)
    _require(_json(snapshot) == _json(expected), 'changed ordered training input')
    audit = read(prefix.with_suffix('.audit.json'))
    choices = read(prefix.with_suffix('.choices.json'))
    _recovery(prefix, snapshot, choices, audit, actual)
    _require(marker['files'] == actual, 'uncommitted files at '+str(prefix))
    checked = audit.pop('checked')
    n = spec['games']
    _require(len(checked) == len(choices) == n and audit['streamed'] is True and all(
        _can_replace(j, row) and 'mismatch' not in row and isinstance(trace, list)
        and len(trace) == row['steps']-row['passes'] and all(type(a) is int and a >= 0 for a in trace)
        for j, (row, trace) in enumerate(zip(checked, choices))), 'incomplete independent audit')
    log = marker['log']
    events = [r.keys() & {'verified', 'iteration', 'ppo', 'total_s'} for r in log]
    _require([e for e in events if e] == [{'verified'}, {'iteration'}, {'ppo'}, {'ppo'}, {'total_s'}],
             'invalid update order')
    verify, = (r for r in log if 'verified' in r)
    update, = (dict(r) for r in log if 'iteration' in r)
    epochs = [r['ppo'] for r in log if 'ppo' in r]
    timer = log[-1]
    steps = sum(map(len, choices))
    decisions = update['decisions']
    _require(verify == dict(audit, verified=n) and update['iteration'] == i
             and update['teacher_free'] is True and update['games'] == n
             and update['forced_passes'] == sum(r['passes'] for r in checked)
             and update['corp_wins'] == sum(r['winner'] == 'corp' for r in checked)
             and all(re.fullmatch('[a-f0-9]{64}', update[k]) for k in ('behavior_sha256', 'rollout_sha256'))
             and type(decisions) is int and 0 < decisions <= steps
             and all(e['steps'] == steps and e['choices'] == decisions and 'block_sample' not in e
                     and 0 <= e['clip_fraction'] <= 1 and isfinite(e['policy_loss'])
                     and min(e[k] for k in ('entropy', 'change_loss', 'value_mse', 'behavior_kl')) >= 0
                     for e in epochs),
             'wrong verified outcomes or PPO coverage')
    phases = {k: timer[k] for k in ('rollout_s', 'credit_s', 'staging_s', 'save_s')}
    times = [*phases.values(), *timer['epochs_s']]
    _require(len(timer['epochs_s']) == 2
             and all(type(t) in (int, float) and isfinite(t) and t > 0 for t in times)
             and isclose(timer['total_s'], fsum(times), rel_tol=1e-12)
             and 0 <= timer['early_credit_s'] <= timer['credit_s'] and type(timer['reused_credit']) is bool
             and (not timer['reused_credit'] or timer['early_credit_s'] > 0 and not audit['replayed'])
             and isclose(update.pop('decisions_per_second'), decisions/timer['rollout_s'])
             and isclose(timer['decisions_s'], decisions/timer['total_s'])
             and isclose(timer['games_s'], n/timer['total_s']), 'invalid iteration rates')
    for key in ('native_s', 'audit_s', 'recovery_s'):
        value = audit.pop(key)
        _require(type(value) in (int, float) and isfinite(value) and value >= 0, 'invalid audit clock')
    # Commit digests for args and the audit include different output paths and
    # timings. All other committed files, including repairs, must match exactly.
    del actual['args.json'], actual['.audit.json']
    proof = _json([actual, audit, checked, update, epochs, timer['reused_credit'],
                   marker['shuffle'], marker['cpu'], marker['cuda']])
    end = marker['segment']+marker['wall_s']
    timing = dict(i=i, start=end-timer['total_s'], end=end, games=n, decisions=decisions,
                  ppo_s=fsum(timer['epochs_s']), **phases)
    return proof, timing


def verify_training(trial, root: Path, specs: list, base: dict, runs: list):
    """Populate the caller's clock rows after both mode-specific evidence chains pass."""
    from horizon_inputs import ORIGINS, SCRATCH
    from native import arguments

    queue = read(root/'queue.json')
    exp = read(root/'experiment.json')
    options = queue['args']
    smoke = '--smoke' in options
    exe = Path(options[options.index('--exe')+1])
    anchor, workload = root/'scratch.pt', root/'workload.json'
    n = 2 if smoke else 4
    modes = ('serial', 'overlap')
    _require(len(runs) == 2 and {r['mode'] for r in runs} == set(modes)
             and queue['trial'] == SCRIPTS['native_trial.py'] and queue['worker'] == SCRIPTS['native.py']
             and queue['torch'] == str(trial.torch.__version__) and queue['simulator'] == digest(exe)
             and exp['parent'] == queue['parent'] == digest(options[options.index('--scratch')+1])
             and exp['teacher_free'] is True and exp['profile'] == 'v9-pass'
             and exp['initial'] == digest(anchor) and exp['workload'] == digest(workload)
             and type(exp['seed']) is int and len(specs) == n and all(
                 r['games'] == (2 if smoke else 432) for r in specs)
             and _json(trial.schedules(read(workload), n, 2 if smoke else 384)) == _json(specs),
             'invalid training pair, workload or parent')
    profile = trial.ARMS['v9-pass']
    schema = dict(base, profile=profile)
    _, initial = trial.load(anchor, schema, 'cpu')
    _require(initial['metadata']['teacher_free'] is True and initial['metadata']['profile'] == profile
             and initial['metadata']['transfer_from'] == ORIGINS[SCRATCH],
             'unverified compact Scratch transfer')
    perf, evidence, clocks = {}, {}, {}
    for mode in modes:
        folder = root/mode
        cmd = queue_duplex.command(root, 0, exp['seed'], exe, smoke)
        cmd[:2] = [str(workload), str(folder)]
        identity = dict(args=cmd, worker=queue['worker'], torch=queue['torch'],
                        experiment=digest(root/'experiment.json'), initial=exp['initial'], workload=exp['workload'])
        expected = dict(vars(arguments(cmd)), profile=profile, checkpoint_sha256=exp['initial'],
                        workload_sha256=exp['workload'])
        for k in ('action_attention_lr', 'mechanics_weight'):
            expected.pop(k, None)
        saved = read(folder/'args.json')
        _require(json.loads(_json(expected)) == saved, 'changed training settings')
        paths = [folder/f'{i:04d}.ready.json' for i in range(n)]
        _require(sorted(folder.glob('*.ready.json')) == paths, 'missing or stale commit')
        commits = list(map(read, paths))
        recorded = [r for r in trial.records(folder) if set(r) != {'arena'}]
        _require(all(m['identity'] == identity for m in commits)
                 and recorded == [r for m in commits for r in m['log']], 'changed commit identity or log')
        evidence[mode], clocks[mode] = zip(*(_round(folder, i, spec, commits[i]) for i, spec in enumerate(specs)))
        stats = trial.summary(folder, specs, 'scratch', commits[-1]['wall_s'],
                              run_history=True, access_links=True, current_links=True)
        stats['timing_segments'] = len({m['segment'] for m in commits})
        _, state = trial.load(folder/f'{n-1:04d}.pt', schema, 'cpu')
        meta = state['metadata']
        _require(meta['teacher_free'] is True and meta['games'] == stats['games']
                 and meta['source'] == str(anchor) and meta['profile'] == profile
                 and meta['catalogue_padding'] is True and state['config'] == initial['config'],
                 'changed final policy or ancestry')
        trial.check_conversion(folder, saved, meta, n, None)
        stats['epoch2'] = trial.rate_diagnostics(folder, saved, state, 3e-6, n)
        perf[mode] = stats
    trial.check_prefix(root/'serial', root/'overlap', n, identical_updates=True)
    _require(evidence['serial'] == evidence['overlap'], 'different accepted updates, RNG or recovery')
    for row in runs:
        row['updates'] = list(clocks[row['mode']])
    return perf
