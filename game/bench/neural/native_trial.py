"""Paired, audited manual-window PPO pilots on independent policy lineages."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive, sim_command
from model import load, schema
from native import SCRIPT, schedules
from panel import digest
from profile_trial import ARMS, contrast, evaluate_candidate, transfer
from scorecard import SIDES

RATES = {'scratch': 3e-6, 'imitation': 6e-6}
MARGIN = .05
_HORIZON_QUEUE = False


def trial_lanes(args):
    if any(getattr(args, k, None) for k in ('link_order', 'run_order', 'bounded_order', 'decision_critic_order',
                                             'paired_actor_order', 'boost_order', 'sample_order', 'horizon_order')):
        return ('scratch',)
    lane = (args.study or args.adapt or args.reuse
            or getattr(args, 'catalogue', None) or getattr(args, 'rate', None)
            or getattr(args, 'uncertainty_gae', None) or getattr(args, 'heads', None))
    return (lane,) if lane else tuple(RATES)


def learning_arms(args):
    """Training treatments in comparison order, excluding equivalent scheduling mirrors."""
    if getattr(args, 'horizon_order', None):
        arms = {'control': {'runner_critic': [.95, 1.]}, 'longer': {'runner_critic': [.98, 1.]},
                'scaled': {'runner_critic': [.98, .66]}}
        return dict(reversed(arms.items())) if args.horizon_order == 'scaled-first' else arms
    if getattr(args, 'sample_order', None):
        arms = {'control': {}, 'uniform': {'block_sample': 'uniform'}, 'priority': {'block_sample': 'priority'}}
        return dict(reversed(arms.items())) if args.sample_order == 'priority-first' else arms
    if getattr(args, 'boost_order', None):
        arms = {'control': {}, 'boost': {'conversion_rounds': args.iterations // 2}}
        return dict(reversed(arms.items())) if args.boost_order == 'boost-first' else arms
    if getattr(args, 'paired_actor_order', None):
        arms = {name: {'paired_actor': name} for name in ('control', 'joint')}
        return dict(reversed(arms.items())) if args.paired_actor_order == 'joint-first' else arms
    if getattr(args, 'decision_critic_order', None):
        arms = {'control': {}, 'focused': {'decision_critic': True}}
        return dict(reversed(arms.items())) if args.decision_critic_order == 'focused-first' else arms
    if getattr(args, 'bounded_order', None):
        arms = {'control': {}, 'bounded': {'robust_actor': True}}
        return dict(reversed(arms.items())) if args.bounded_order == 'bounded-first' else arms
    if getattr(args, 'heads', None):
        return {'control': {}, 'attention': {'action_attention_lr': 3e-4}}
    if getattr(args, 'uncertainty_gae', None):
        return {'control': {}, 'uncertainty': {'uncertainty_gae': True}}
    if getattr(args, 'rate', None):
        return {'control': {'lr': 3e-6}, 'higher': {'lr': 1e-5}}
    if getattr(args, 'catalogue', None):
        return {'control': {}, 'embedding': {'catalogue_embedding': True}}
    if getattr(args, 'reuse', None):
        return {'control': {}, 'single': {'epochs': 1}}
    if getattr(args, 'study', None):
        return {'control': {}, 'no-mechanics': {'mechanics_weight': 0.},
                'attention': {'action_attention_lr': 3e-4}}
    return {}


def registration_rounds(raw, args, cards):
    """Check the complete TS schedule before selecting a two-deal smoke prefix."""
    manifest = json.loads(raw)
    rounds = schedules(manifest, args.iterations)
    for i, spec in enumerate(rounds):
        seen = {k for pair in spec['pairs'] for deck in pair for k in (deck['identity'], *deck['cards'])}
        if spec['seed'] != f'{args.seed}/{i}/0' or seen != set(cards):
            raise ValueError('Expected full-pool registration rounds')
        if spec['seed'] == args.deals:
            raise ValueError('Development and training chance streams overlap')
        if (getattr(args, 'sample_order', None) or getattr(args, 'horizon_order', None)) and spec['games'] != 432:
            raise ValueError('Expected 432 registrations per three-arm round')
        if args.smoke:
            spec.update(games=2, parallel=2, pairs=[spec['pairs'][0], spec['pairs'][-1]])
    if args.smoke:
        raw = json.dumps(manifest).encode()
    return raw, schedules(manifest, args.iterations, args.slots)


def noninferiority(rows):
    """Only paired transfer intervals count. A degenerate estimate is inconclusive."""
    bounds = {}
    for seat in SIDES:
        selected = [r for r in rows if r['seat'] == seat and r['opponent'] == 'transfer']
        if len(selected) != 1:
            raise ValueError('Expected one primary transfer comparison per seat')
        ci = selected[0].get('paired95')
        if ci and (len(ci) != 2 or not -1 <= ci[0] <= ci[1] <= 1):
            raise ValueError('Invalid paired interval')
        bounds[seat] = ci[0] if ci and ci[0] < ci[1] else None
    status = 'inconclusive' if None in bounds.values() else (
        'pass' if all(b > -MARGIN for b in bounds.values()) else 'not_met')
    return dict(exploratory=True, comparison='adapted_vs_full', opponent='transfer',
                margin=MARGIN, lower95=bounds, status=status)


def adaptation(lane, arm, panels, hashes, deals, past):
    """Estimate conversion, subsequent learning and the net change on the same openings."""
    for settings, _ in panels.values():
        if (settings['pool'] != 'dev' or settings['deals'] != deals or settings['past'] != past
                or not settings['manual'] or settings['selective'] or not settings['sample']
                or settings['temperature'] != .6 or settings['search'] or settings['refinement']
                or settings['routes'] or not settings['deterministic']):
            raise ValueError('Unexpected manual development protocol')
    comparisons = []
    for before, after in (('full', 'direct'), ('direct', 'adapted'), ('full', 'adapted')):
        rows = list(contrast(panels[before], panels[after]))
        comparisons.append(dict(before=before, after=after, rows=rows))
    return dict(lane=lane, arm=arm, checkpoints=hashes, past=past, deals=deals,
                comparisons=comparisons, screen=noninferiority(comparisons[-1]['rows']))


def summary(folder, rounds, lane, elapsed, run_history=False, corp_text=False, access_links=False,
            current_links=False, structured_runs=False, linked_choices=False, start=0):
    """Count each accepted game once. Include every retry and audit in elapsed time."""
    return summarize_updates(folder, records(folder), rounds, lane, elapsed, run_history, corp_text,
                             access_links, current_links, structured_runs, linked_choices, start)


def summarize_updates(folder, records, rounds, lane, elapsed, run_history=False, corp_text=False,
                      access_links=False, current_links=False, structured_runs=False, linked_choices=False, start=0):
    """Validate a single snapshot of the log against its corresponding saved rounds."""
    updates = [r for r in records if 'iteration' in r]
    times = [r['total_s'] for r in records if 'total_s' in r]
    if len(times) != len(rounds) or len(updates) != len(rounds):
        raise ValueError('Incomplete native output')
    totals = dict(games=0, steps=0, decisions=0, replayed=0, disputed=0,
                  native_s=0., recovery_s=0., audit_s=0.)
    for i, (spec, record) in enumerate(zip(rounds, updates, strict=True), start):
        file = folder / f'{i:04d}.json'
        snapshot = json.loads(file.read_bytes())
        audit = json.loads(file.with_suffix('.audit.json').read_bytes())
        evidence = audit['checked']
        n = spec['games']
        if (not audit['streamed'] or not snapshot['forced_passes'] or not snapshot['captions']
                or snapshot.get('run_history', False) is not run_history
                or snapshot.get('corp_text', False) is not corp_text
                or snapshot.get('access_links', False) is not access_links
                or snapshot.get('current_links', False) is not current_links
                or snapshot.get('structured_runs', False) is not structured_runs
                or snapshot.get('linked_choices', False) is not linked_choices
                or any(snapshot[k] != v for k, v in spec.items())
                or record['iteration'] != i or record['games'] != n
                or record['teacher_free'] is not (lane == 'scratch')
                or [row['deal'] for row in evidence] != list(range(n))
                or any(row['winner'] not in ('corp', 'runner') for row in evidence)
                or sum(row['winner'] == 'corp' for row in evidence) != record['corp_wins']):
            raise ValueError('Changed registration, ancestry or incomplete audit')
        totals['games'] += n
        totals['steps'] += sum(row['steps'] for row in evidence)
        totals['decisions'] += record['decisions']
        for k in ('replayed', 'disputed'):
            totals[k] += len(audit[k])
        for k in ('native_s', 'recovery_s', 'audit_s'):
            totals[k] += audit[k]
    return dict(**totals, wall_s=elapsed, iterations_s=sum(times), games_s=totals['games']/elapsed,
                decisions_s=totals['decisions']/elapsed)


def records(folder):
    return [json.loads(line) for line in folder.with_suffix('.log').read_bytes().splitlines()]


def signature(rows, *, standard_credit=False):
    behavior = 'baseline_behavior_sha256' if standard_credit else 'behavior_sha256'
    return [(r['rollout_sha256'], r[behavior], r['teacher_free'], r['decisions'])
            for r in rows if 'iteration' in r]


def check_prefix(left, right, n, *, identical_updates, standard_credit=False, baseline_control=False):
    """Learning forks share only round zero's data. Scheduling changes must also reproduce all updates."""
    if (standard_credit and identical_updates) or (baseline_control and not standard_credit):
        raise ValueError('Update parity requires actual actor credit')
    a = signature(records(left), standard_credit=standard_credit)[:n]
    # E367 control also uses explicit value weights, so compare the original
    # unweighted .95 returns on both sides of that fork.
    b = signature(records(right), standard_credit=baseline_control)[:n]
    if len(a) != n or a != b:
        raise ValueError('Rollout or PPO input mismatch')
    for i in range(n):
        file, other = (folder / f'{i:04d}.json' for folder in (left, right))
        for suffix in ('.json', '.choices.json', '.provisional.json', '.disputed.json'):
            x, y = file.with_suffix(suffix), other.with_suffix(suffix)
            if x.exists() != y.exists() or x.exists() and digest(x) != digest(y):
                raise ValueError(f'Different schedules or decisions at {x.name}')
        x, y = (json.loads(f.with_suffix('.audit.json').read_bytes()) for f in (file, other))
        if any(x[k] != y[k] for k in ('checked', 'replayed', 'disputed')):
            raise ValueError(f'Different audit at {file.name}')
        if identical_updates and digest(file.with_suffix('.pt')) != digest(other.with_suffix('.pt')):
            raise ValueError(f'Different checkpoint or optimizer at {file.name}')


def compare_rollouts(packed, control, rounds, *, overlap=False, readback=False, pipeline=False):
    """Compare sampled transcriptions and all saved updates from the same starting policy."""
    check_prefix(packed, control, rounds, identical_updates=True)
    a, b = records(packed), records(control)
    if len(signature(b)) != rounds:
        raise ValueError('Expected just the matched prefix in the control')

    def rates(records):
        times = [r for r in records if 'total_s' in r][:rounds]
        total = sum(r['total_s'] for r in times)
        if len(times) != rounds or total <= 0:
            raise ValueError('Expected timings for every matched update')
        return dict(total_s=total, decisions_s=sum(r[3] for r in signature(records)[:rounds])/total,
                    stages={k: sum(r[k] for r in times)
                            for k in ('rollout_s', 'credit_s', 'staging_s', 'save_s')},
                    ppo_s=sum(sum(r['epochs_s']) for r in times))
    if pipeline:
        return dict(exact_rounds=rounds, pipeline=rates(a), alternating=rates(b))
    if readback:
        return dict(exact_rounds=rounds, pinned=rates(a), blocking=rates(b))
    if overlap:
        return dict(exact_rounds=rounds, overlap=rates(a), packed=rates(b))
    return dict(exact_rounds=rounds, packed=rates(a), dense=rates(b))


def rate_diagnostics(folder, saved, state, rate, count, attention_rate=None):
    """Verify the actual optimizer and report voluntary-choice statistics for the second pass."""
    from selfplay_cost import check_epochs

    groups = state['optimizer']['param_groups']
    expected = [rate] if attention_rate is None else [rate, attention_rate]
    if (saved['lr'] != rate or saved['epochs'] != 2 or state['step'] != 2 * count
            or saved.get('action_attention_lr') != attention_rate or [g['lr'] for g in groups] != expected):
        raise ValueError('Wrong Scratch rate or update count')
    rows = records(folder)
    if 'block_sample' in saved:
        from sample_epochs import check_sample_epochs
        updates, _ = check_sample_epochs(rows, saved['block_sample'])
    else:
        if any('block_sample' in row['ppo'] for row in rows if 'ppo' in row):
            raise ValueError('Unexpected block sampling in ordinary PPO')
        updates, _ = check_epochs(rows, 2)
    if len(updates) != count or not (folder / '0000.choices.json').is_file():
        raise ValueError('Missing rate trial updates or opening trajectory')
    epochs = [row['ppo'] for row in rows if 'ppo' in row]
    keys = ('choices', 'behavior_kl', 'clip_fraction', 'entropy')
    return [dict(iteration=i, **{key: e[key] for key in keys}) for i, e in enumerate(epochs[1::2])]


def check_conversion(folder, saved, meta, count, switch):
    """Check both halves independently of the optimizer's saved base rate."""
    if any(s.get('conversion_rounds') != switch or s.get('ppo_no_prefill') is not True
           for s in (saved, meta)):
        raise ValueError('Missing conversion settings')
    timers = [row for row in records(folder) if 'total_s' in row]
    if len(timers) != count or any(
            row.get('effective_lr') != (1e-5 if i < (switch or 0) else 3e-6)
            or row.get('ppo_no_prefill') is not True for i, row in enumerate(timers)):
        raise ValueError('Unexpected conversion learning rate or prefill')


def check_horizon(folder, options):
    """Verify the Runner target swap separately from the common actor credit."""
    logs = records(folder)
    epochs = [r['ppo'] for r in logs if 'ppo' in r]
    opening = None
    for i, row in enumerate(r for r in logs if 'iteration' in r):
        data = row.get('runner_critic')
        hashes = [row.get(k) for k in ('behavior_sha256', 'baseline_behavior_sha256', 'rollout_sha256')]
        if (not isinstance(data, dict) or set(data) != {'value_lambda', 'weight', 'rows', 'decisions', 'changed'}
                or [data['value_lambda'], data['weight']] != options
                or any(type(v) is not float for v in (data['value_lambda'], data['weight']))
                or any(not isinstance(v, str) or not re.fullmatch('[0-9a-f]{64}', v) for v in hashes)
                or hashes[0] == hashes[1]):
            raise ValueError('Missing Runner critic horizon evidence')
        n, decisions, changed = (data[k] for k in ('rows', 'decisions', 'changed'))
        steps = [e['steps'] for e in epochs[2*i:2*i+2]]
        if (any(type(v) is not int for v in (n, decisions, changed))
                or len(steps) != 2 or steps[0] != steps[1] or not row['games'] <= n <= steps[0]-row['games']
                or not 0 <= decisions <= n or not 0 <= row['decisions']-decisions <= steps[0]-n
                or not 0 <= changed <= n or bool(changed) != (options[0] == .98)):
            raise ValueError('Runner critic counts or PPO population mismatch')
        if i == 0:
            opening = ((n, decisions, steps[0]), changed, hashes[0])
    if opening is None:
        raise ValueError('Missing Runner critic updates')
    return opening


def check_decision_credit(folder, focused):
    """Check that both epochs used the same population as the frozen weights."""
    logs = records(folder)
    epochs = [r['ppo'] for r in logs if 'ppo' in r]
    for i, row in enumerate(r for r in logs if 'iteration' in r):
        if not focused:
            if 'decision_critic' in row or 'baseline_behavior_sha256' in row:
                raise ValueError('Unexpected treatment in critic control')
            continue
        seats = row.get('decision_critic', {})
        raw = row.get('baseline_behavior_sha256', '')
        if (set(seats) != set(SIDES) or not re.fullmatch('[0-9a-f]{64}', raw)
                or not re.fullmatch('[0-9a-f]{64}', row['behavior_sha256']) or raw == row['behavior_sha256']):
            raise ValueError('Missing decision critic evidence')
        for side in seats.values():
            n, q = side['rows'], side['quiet']
            if (type(n) is not int or type(q) is not int or not 0 <= q <= n or n < row['games']
                    or side['scale'] != n / (n - .75 * q)):
                raise ValueError('Invalid seat weight normalization')
            for count, metric in ((q, 'quiet_brier'), (n - q, 'other_brier')):
                score = side[metric]
                if not (type(score) in (int, float) and 0 <= score <= 1 if count else score is None):
                    raise ValueError('Invalid decision critic forecast diagnostics')
        expected = sum(s['rows'] for s in seats.values())
        if [e['steps'] for e in epochs[2*i:2*i+2]] != [expected, expected]:
            raise ValueError('Decision critic counts differ from PPO rows')


def check_paired_actor(folder, mode):
    """Check each seat's voluntary credit and return the shared opening population."""
    logs = records(folder)
    epochs = [r['ppo'] for r in logs if 'ppo' in r]
    populations = []
    for i, row in enumerate(r for r in logs if 'iteration' in r):
        data = row.get('paired_actor')
        actual = row.get('behavior_sha256')
        baseline = row.get('baseline_behavior_sha256')
        if (not isinstance(data, dict) or set(data) != {'mode', *SIDES} or data['mode'] != mode
                or not isinstance(actual, str) or not re.fullmatch('[0-9a-f]{64}', actual)
                or (mode == 'control' and 'baseline_behavior_sha256' in row)
                or (mode == 'joint' and (not isinstance(baseline, str)
                                         or not re.fullmatch('[0-9a-f]{64}', baseline) or baseline == actual))):
            raise ValueError('Missing or invalid paired actor evidence')
        population = {}
        changed = 0
        for seat in SIDES:
            side = data[seat]
            fields = ('rows', 'decisions', 'prior', 'changed', 'flips')
            if not isinstance(side, dict) or set(side) != set(fields) or any(type(v) is not int for v in side.values()):
                raise ValueError('Malformed paired actor counts')
            n, decisions, prior, edits, flips = (side[k] for k in fields)
            if (n < row['games'] or not 0 <= prior <= decisions <= n or not 0 <= flips <= edits <= decisions):
                raise ValueError('Invalid paired actor counts')
            population[seat] = n, decisions, prior
            changed += edits
        total = sum(x[0] for x in population.values())
        if (bool(changed) != (mode == 'joint') or sum(x[1] for x in population.values()) != row['decisions']
                or [e['steps'] for e in epochs[2*i:2*i+2]] != [total, total]):
            raise ValueError('Paired actor treatment or PPO population mismatch')
        populations.append(population)
    if not populations:
        raise ValueError('Missing paired actor updates')
    return populations[0]


def learning_forks(args, lane, opts, rounds, launch, verify, arm, base):
    """Change only one learning setting from the same transferred policy."""
    root = args.directory
    initial = root / (lane + '.pt')
    anchor = digest(initial)
    schedule = digest(root / 'workload.json')
    arms = learning_arms(args)
    panels, stats, changes = {}, {}, []
    budget = {}
    catalogue = getattr(args, 'catalogue', None)
    mirrors = catalogue and getattr(args, 'persistent_audit', False)
    focus = getattr(args, 'decision_critic_order', None)
    paired = getattr(args, 'paired_actor_order', None)
    boost = getattr(args, 'boost_order', None)
    sample = getattr(args, 'sample_order', None)
    horizon = getattr(args, 'horizon_order', None)
    ordered = ('scaled' if horizon else 'priority' if sample else 'boost' if boost else
               'joint' if paired else 'focused' if focus else
               'bounded' if getattr(args, 'bounded_order', None) else None)
    tracked = ordered or getattr(args, 'rate', None) or getattr(args, 'heads', None)
    settings_by_arm = {}
    opening_counts = {}
    if tracked:
        hashes = dict(full=digest(args.scratch), direct=anchor)
        panels['full'] = evaluate_candidate(args, 'full', args.scratch, 'full')
        verify()
        panels['direct'] = evaluate_candidate(args, 'direct', initial, arm)
        verify()
        changes.append(dict(before='full', treatment='direct', rows=list(contrast(panels['full'], panels['direct']))))
    elif args.reuse:
        from selfplay_cost import check_epochs, cost
        panels['initial'] = evaluate_candidate(args, 'initial', initial, arm)
        verify()
    for name, treatment in arms.items():
        folder = root / name
        command = opts.copy()
        command[command.index(root / lane)] = folder
        for k, v in treatment.items():
            flag = '--'+k.replace('_', '-')
            if v is True:
                command.append(flag)
            elif k == 'runner_critic':
                command.extend([flag, *v])
            elif flag in command:
                command[command.index(flag)+1] = v
            else:
                command.extend([flag, v])
        if digest(initial) != anchor:
            raise ValueError('Study initialization changed')
        runs = [(name, command)]
        if mirrors:
            # Alternate which referee runs first to reduce warm-cache bias.
            copy = command.copy()
            copy[copy.index(folder)] = root / (name + '-persistent')
            runs.append((name + '-persistent', [*copy, '--persistent-audit']))
            if name != 'control':
                runs.reverse()
        for label, cmd in runs:
            output = root / label
            stats[label] = launch(output, cmd, rounds)
            if catalogue:
                stats[label]['ppo_s'] = sum(sum(r['epochs_s']) for r in records(output) if 'total_s' in r)
        saved = json.loads((folder / 'args.json').read_bytes())
        after = folder / f'{len(rounds)-1:04d}.pt'
        model, state = load(after, dict(base, profile=ARMS[arm]), 'cpu')
        meta = state['metadata']
        if (digest(initial) != anchor or saved['checkpoint_sha256'] != anchor or saved['workload_sha256'] != schedule
                or meta['teacher_free'] is not (lane == 'scratch') or meta['games'] != stats[name]['games']
                or saved.get('robust_actor') is not treatment.get('robust_actor')
                or meta.get('robust_actor') is not treatment.get('robust_actor')
                or saved.get('uncertainty_gae') is not treatment.get('uncertainty_gae')
                or meta.get('uncertainty_gae') is not treatment.get('uncertainty_gae')
                or saved.get('catalogue_embedding') is not treatment.get('catalogue_embedding')
                or meta.get('catalogue_embedding') is not treatment.get('catalogue_embedding')
                or any(('block_sample' in s) != ('block_sample' in treatment)
                       or s.get('block_sample') != treatment.get('block_sample') for s in (saved, meta))
                or any(('runner_critic' in s) != bool(horizon)
                       or s.get('runner_critic') != treatment.get('runner_critic')
                       or any(type(v) is not float for v in s.get('runner_critic', ())) for s in (saved, meta))
                or meta.get('catalogue_padding') is not getattr(args, 'catalogue_padding', None)
                or bool(model.config.get('action_attention')) != ('action_attention_lr' in treatment)
                or not all(torch.isfinite(p).all() for p in model.parameters())
                or any(meta.get(k) != treatment.get(k) for k in ('mechanics_weight', 'action_attention_lr'))):
            raise ValueError('Changed policy inputs or missing treatment')
        if tracked:
            if saved['seed'] != getattr(args, 'training_seed', 17):
                raise ValueError('Changed training seed')
            if boost or sample or horizon:
                if (lane != 'scratch' or arm != 'v9-pass' or meta['source'] != str(initial)
                        or any(s['profile'] != ARMS[arm] for s in (saved, meta))):
                    raise ValueError('Wrong conversion profile or parent')
                check_conversion(folder, saved, meta, len(rounds), treatment.get('conversion_rounds'))
            if horizon:
                opening_counts[name] = check_horizon(folder, treatment['runner_critic'])
            if paired:
                if (lane != 'scratch' or arm != 'v9-pass' or meta['source'] != str(initial)
                        or not saved['stream_audit'] or not saved['audit_workers'] or saved.get('overlap_credit')
                        or any(s['profile'] != ARMS[arm] or s.get('paired_actor') != name
                               or s.get('decision_critic') for s in (saved, meta))):
                    raise ValueError('Wrong paired actor treatment or parent')
                opening_counts[name] = check_paired_actor(folder, name)
            if focus:
                if (lane != 'scratch' or arm != 'v9-pass' or saved['profile'] != ARMS[arm]
                        or meta['profile'] != ARMS[arm] or meta['source'] != str(initial)
                        or any(s.get('decision_critic') is not treatment.get('decision_critic')
                               for s in (saved, meta))):
                    raise ValueError('Wrong decision critic treatment or parent')
                check_decision_credit(folder, name == 'focused')
            stats[name]['epoch2'] = rate_diagnostics(folder, saved, state, treatment.get('lr', RATES[lane]),
                                                     len(rounds), treatment.get('action_attention_lr'))
            hashes[name] = digest(after)
        identical = False
        if catalogue:
            # Metadata pins the update rule, so even identical weights may
            # have different checkpoint hashes. Evaluate each policy once.
            if name == 'control':
                control = state['model']
            else:
                weights = state['model']
                identical = (control.keys() == weights.keys()
                             and all(torch.equal(v, weights[k]) for k, v in control.items()))
        del model, state
        settings = {k: v for k, v in saved.items() if k != 'output'}
        if ordered:
            settings_by_arm[name] = settings
            if len(settings_by_arm) == len(arms):
                for label, options in arms.items():
                    if label == 'control':
                        continue
                    if settings_by_arm[label] != dict(settings_by_arm['control'], **options):
                        raise ValueError('Unrelated learning or sampling settings changed')
                    check_prefix(root / label, root / 'control', 1, identical_updates=False,
                                 standard_credit=not (boost or sample), baseline_control=bool(horizon))
                if horizon and (len({r[0] for r in opening_counts.values()}) != 1
                                or opening_counts['longer'][1] != opening_counts['scaled'][1]
                                or len({r[2] for r in opening_counts.values()}) != 3):
                    raise ValueError('Unmatched opening Runner populations or critic inputs')
                if paired and opening_counts[ordered] != opening_counts['control']:
                    raise ValueError('Changed opening seat populations or prior forecasts')
        elif name == 'control':
            reference = settings
        else:
            if settings != dict(reference, **treatment):
                raise ValueError('Unrelated learning or sampling settings changed')
            check_prefix(folder, root / 'control', 1, identical_updates=False,
                         standard_credit=bool(treatment.get('uncertainty_gae')))
        if mirrors:
            mirror = root / (name + '-persistent')
            other = json.loads((mirror / 'args.json').read_bytes())
            if other != dict(saved, output=str(mirror), persistent_audit=True):
                raise ValueError('Unrelated settings changed for the persistent referee')
            check_prefix(mirror, folder, len(rounds), identical_updates=True)
        panels[name] = panels['control'] if identical else evaluate_candidate(args, name + '-after', after, arm)
        verify()
        if tracked:
            for before in ('full', 'direct'):
                changes.append(dict(before=before, treatment=name, rows=list(contrast(panels[before], panels[name]))))
        if args.reuse:
            epochs = treatment.get('epochs', 2)
            if saved['epochs'] != epochs:
                raise ValueError('Unexpected optimizer pass count')
            updates, timers = check_epochs(records(folder), epochs)
            budget[name] = cost(stats[name], updates, timers, epochs)
            changes.append(dict(before='initial', treatment=name,
                                rows=list(contrast(panels['initial'], panels[name]))))
            if name == 'control':
                # With about half of native-c2 wall time in PPO, a fixed
                # three-quarter prefix is a second, approximate time match.
                # Never pick a checkpoint after looking at its strength.
                prefix = 3 * len(rounds) // 4
                early = folder / f'{prefix-1:04d}.pt'
                budget['early'] = dict(games=sum(u['games'] for u in updates[:prefix]),
                                       iterations_s=sum(t['total_s'] for t in timers[:prefix]))
                panels['early'] = evaluate_candidate(args, 'control-early', early, arm)
                verify()
            else:
                changes.append(dict(before='early', treatment=name,
                                    rows=list(contrast(panels['early'], panels[name]))))
        if not ordered and name != 'control':
            changes.append(dict(treatment=name, rows=list(contrast(panels['control'], panels[name])),
                                **({'before': 'control'} if args.reuse or tracked else {})))
            print(json.dumps(changes[-1], allow_nan=False), flush=True)
        print(json.dumps(dict(arm=name, **stats[name])), flush=True)
    if ordered:
        if horizon:
            pairs = [('control', 'longer'), ('control', 'scaled'), ('longer', 'scaled')]
        elif sample:
            pairs = [('control', 'uniform'), ('control', 'priority'), ('uniform', 'priority')]
        else:
            pairs = [('control', ordered)]
        for before, after in pairs:
            changes.append(dict(before=before, treatment=after,
                                rows=list(contrast(panels[before], panels[after]))))
            print(json.dumps(changes[-1], allow_nan=False), flush=True)
    report = dict(lane=lane, initial=anchor, workload=schedule, treatments=arms.copy(), performance=stats, comparisons=changes)
    if tracked:
        report['checkpoints'] = hashes
    if catalogue:
        report['identical_weights'] = identical
        if mirrors:
            report['matched_referee_rounds'] = len(rounds)
            for name, treatment in arms.items():
                report['treatments'][name + '-persistent'] = dict(treatment, persistent_audit=True)
    if args.reuse:
        report['budget'] = budget
    (root / 'study.json').write_text(json.dumps(report, indent=2, allow_nan=False), encoding='utf8')


LINK_ARMS = {'access': 'v8-pass', 'current': 'v9-pass'}
RUN_ARMS = {'current': 'v9-pass', 'structured': 'v10-pass'}


def link_forks(args, base, opts, rounds, launch, verify, plan):
    """Compare two representations from the same full weights and a fresh optimizer per arm."""
    root = args.directory
    profiles = RUN_ARMS if getattr(args, 'run_order', None) else LINK_ARMS
    first = (getattr(args, 'run_order', None) or args.link_order).removesuffix('-first')
    order = sorted(profiles, key=lambda arm: arm != first)
    runs, panels, hashes = {}, {}, {}

    def evaluate(name, weights, profile):
        verify()
        hashes[name] = digest(weights)
        panels[name] = evaluate_candidate(args, name, weights, profile)
        verify()
        if digest(weights) != hashes[name]:
            raise ValueError('Changed link candidate during evaluation')

    evaluate('full', args.scratch, 'full')
    for arm in order:
        evaluate(arm + '-before', root / (arm + '.pt'), profiles[arm])

    common = None
    for arm in order:
        folder = root / arm
        cmd = opts.copy()
        cmd[cmd.index(root / 'scratch')] = folder
        cmd[cmd.index('--checkpoint') + 1] = root / (arm + '.pt')
        cmd.append('--structured-runs' if arm == 'structured' else '--' + arm + '-links')
        runs[arm] = launch(folder, cmd, rounds)
        saved = json.loads((folder / 'args.json').read_bytes())
        key = ARMS[profiles[arm]]
        after = folder / f'{len(rounds)-1:04d}.pt'
        model, state = load(after, dict(base, profile=key), 'cpu')
        meta = state['metadata']
        if (saved['checkpoint_sha256'] != plan['transferred'][arm] or saved['workload_sha256'] != plan['workload']
                or saved['profile'] != key or meta['profile'] != key or saved['seed'] != args.training_seed
                or not saved['access_links'] or saved.get('current_links', False) is not (arm != 'access')
                or saved.get('structured_runs', False) is not (arm == 'structured')
                or meta['teacher_free'] is not True or meta['games'] != runs[arm]['games']
                or meta['source'] != str(root / (arm + '.pt')) or not all(torch.isfinite(p).all() for p in model.parameters())):
            raise ValueError('Wrong observation profile, schedule, ancestry or link checkpoint')
        training = {k: v for k, v in saved.items()
                    if k not in ('output', 'checkpoint', 'checkpoint_sha256', 'profile', 'current_links', 'structured_runs')}
        if common is not None and training != common:
            raise ValueError('Unmatched link training settings')
        common = training
        runs[arm]['epoch2'] = rate_diagnostics(folder, saved, state, RATES['scratch'], len(rounds))
        del model, state
        print(json.dumps(dict(arm=arm, **runs[arm]), allow_nan=False), flush=True)
        evaluate(arm + '-after', after, profiles[arm])

    # Menus can differ on the first decision, so pair the *assignments*
    # and the referee settings, never require identical actions or results.
    control, treatment = profiles
    pairs = [('full', name + suffix) for name in profiles for suffix in ('-before', '-after')]
    pairs += [(name + '-before', name + '-after') for name in profiles]
    pairs += [(control + suffix, treatment + suffix) for suffix in ('-before', '-after')]
    changes = [dict(before=a, treatment=b, rows=list(contrast(panels[a], panels[b]))) for a, b in pairs]
    report = dict(lane='scratch', order=order, workload=plan['workload'], profiles=profiles,
                  checkpoints=hashes, performance=runs, comparisons=changes)
    (root / 'study.json').write_text(json.dumps(report, indent=2, allow_nan=False), encoding='utf8')


def run(args):
    # The full E367 parent is an evaluation-only reference. The pinned queue
    # adapter transfers the original teacher-free weights to compact 9.
    if getattr(args, 'horizon_order', None) and not _HORIZON_QUEUE:
        raise ValueError('Use queue_horizon.py for the original Scratch transfer')
    torch.set_num_threads(2)
    root = args.directory
    lanes = trial_lanes(args)
    frozen = {k: digest(getattr(args, k)) for k in (*lanes, 'past', 'exe')}
    if any(frozen[lane] == frozen['past'] for lane in lanes):
        raise ValueError('Reserve a distinct frozen Past opponent, separate from the full parent')
    current = getattr(args, 'current_links', False)
    links = getattr(args, 'access_links', False)
    history = args.run_history or args.corp_text or links
    arm = ('v9-pass' if current else 'v8-pass' if links else 'v7-pass' if args.corp_text
           else 'v6-pass' if history else 'v5-pass')
    base = schema(2, args.runtime)
    paired_runs = getattr(args, 'run_order', None)
    paired_links = getattr(args, 'link_order', None) or paired_runs
    if paired_runs:
        arm = 'paired-runs'
    elif paired_links:
        arm = 'paired-links'
    if paired_links or args.adapt or any(getattr(args, mode, None) for mode in (
            'rate', 'heads', 'uncertainty_gae', 'bounded_order', 'decision_critic_order', 'paired_actor_order',
            'boost_order', 'sample_order', 'horizon_order')):
        load(args.past, base, 'cpu')  # Reject compact or incompatible controls before training.
    command = [*sim_command(args.runtime)[:-1], SCRIPT.with_name('policy_probe.ts'), '--seed', args.seed,
               '--rounds', str(args.iterations), '--shards', '1', '--shard', '0']
    raw, rounds = registration_rounds(subprocess.check_output(command), args, base['cardIds'])
    root.mkdir(parents=True, exist_ok=False)
    schedule = root / 'workload.json'
    schedule.write_bytes(raw)
    pinned = {}
    plan = dict(arguments={k: v for k, v in vars(args).items() if k not in RATES or k in lanes},
                rates={k: RATES[k] for k in lanes}, frozen=frozen, workload=digest(schedule), arm=arm)

    def verify():
        if (digest(schedule) != plan['workload']
                or any(digest(getattr(args, k)) != v for k, v in frozen.items())
                or any(digest(path) != sha for path, sha in pinned.items())):
            raise ValueError('A frozen input changed during the trial')

    starts = RUN_ARMS if paired_runs else LINK_ARMS if paired_links else {lane: arm for lane in lanes}
    for name, profile in starts.items():
        lane = 'scratch' if paired_links else name
        initial = root / (name + '.pt')
        if paired_runs:
            from horizon_inputs import transfer_runs
            transfer_runs(args.scratch, args.past, initial, base, ARMS[profile])
        else:
            transfer(getattr(args, lane), initial, base, ARMS[profile], lane == 'scratch')
        pinned[initial] = digest(initial)
        if pinned[initial] == frozen['past']:
            raise ValueError('The transferred policy cannot serve as Past')
    verify()
    plan['transferred'] = {name: pinned[root / (name + '.pt')] for name in starts}
    (root / 'experiment.json').write_text(json.dumps(plan, default=str, indent=2), encoding='utf8')
    if args.validate:
        print('Validated', ', '.join(lanes), 'and', sum(r['games'] for r in rounds), 'registrations per lane')
        return
    performance, candidates = {}, {}
    for lane in lanes:
        rate = RATES[lane]
        folder = root / lane
        opts = [sys.executable, '-B', '-u', Path(__file__).with_name('native.py'), schedule, folder,
                '--checkpoint', root / (lane + '.pt'), '--runtime', args.runtime, '--exe', args.exe,
                '--captions', '--forced-passes', '--stream-audit', '--repair-mismatches',
                '--audit-workers', args.workers, '--parallel', args.slots, '--iterations', args.iterations,
                '--lr', rate, '--kl-penalty', .2, '--entropy', .003, '--length', 16, '--batch', 1024,
                '--seed', getattr(args, 'training_seed', 17), '--epochs', 2, '--resident', '--device', args.device]
        if getattr(args, 'persistent_audit', False) and not getattr(args, 'catalogue', None):
            opts.append('--persistent-audit')
        for field in ('overlap_credit', 'catalogue_padding'):
            if getattr(args, field, False):
                opts.append('--' + field.replace('_', '-'))
        if args.pinned_readback:
            opts.append('--pinned-readback')
        if args.split_cohorts:
            opts.append('--split-cohorts')
        if args.pipeline:
            opts.append('--pipeline')
        if args.defer_hashes:
            opts.append('--defer-hashes')
        if args.packed_rollout:
            opts.append('--packed-rollout')
        if current:
            opts.append('--current-links')
        elif links:
            opts.append('--access-links')
        elif args.corp_text:
            opts.append('--corp-text')
        elif history:
            opts.append('--run-history')
        if args.device == 'cuda':
            opts.extend(['--bf16', '--cuda-graphs', '--compact-graphs'])
        if any(getattr(args, k, None) for k in ('boost_order', 'sample_order', 'horizon_order')):
            opts.append('--ppo-no-prefill')
        env = dict(os.environ, TRACE7_POLICY_THREADS=str(args.threads))
        def launch(output, command, workload):
            verify()
            start = time.monotonic()
            with output.with_suffix('.log').open('xb') as f:
                subprocess.run(list(map(str, command)), stdout=f, check=True, env=env)
            elapsed = time.monotonic()-start
            verify()
            saved = json.loads((output / 'args.json').read_bytes())
            for field in ('persistent_audit', 'overlap_credit', 'catalogue_padding'):
                if saved.get(field, False) is not ('--' + field.replace('_', '-') in command):
                    raise ValueError(f'Unexpected {field.replace("_", " ")} setting')
            if paired_links:
                structured = '--structured-runs' in command
                current_flag = structured or '--current-links' in command
                return summary(output, workload, lane, elapsed, True, False, True, current_flag, structured)
            return summary(output, workload, lane, elapsed, history, args.corp_text, links, current)

        if paired_links:
            return link_forks(args, base, opts, rounds, launch, verify, plan)
        if learning_arms(args):
            return learning_forks(args, lane, opts, rounds, launch, verify, arm, base)

        # Both drivers read the same initial checkpoint. The control
        # has no effect on the subsequent optimizer state.
        n = args.compare_dense or args.compare_packed or args.compare_blocking or args.compare_alternating
        if n:
            if args.compare_alternating:
                suffix, flag = '-alternating', '--pipeline'
            elif args.compare_blocking:
                suffix, flag = '-blocking', '--pinned-readback'
            elif args.compare_packed:
                suffix, flag = '-packed', '--defer-hashes'
            else:
                suffix, flag = '-dense', '--packed-rollout'
            baseline = root / (lane + suffix)
            prefix = root / (lane + '-prefix.json')
            prefix.write_text(json.dumps(dict(rounds=rounds[:n])), encoding='utf8')
            control = opts.copy()
            control.remove(flag)
            control[control.index(schedule)] = prefix
            control[control.index(folder)] = baseline
            control[control.index('--iterations')+1] = n
            if lane == 'scratch':
                launch(baseline, control, rounds[:n])
        performance[lane] = launch(folder, opts, rounds)
        if n:
            if lane != 'scratch':
                launch(baseline, control, rounds[:n])
            comparison = compare_rollouts(folder, baseline, n, overlap=bool(args.compare_packed),
                                          readback=bool(args.compare_blocking), pipeline=bool(args.compare_alternating))
            (root / (lane + '-packing.json')).write_text(json.dumps(comparison, indent=2), encoding='utf8')
            print(json.dumps(dict(lane=lane, **comparison)), flush=True)
        print(json.dumps(dict(lane=lane, **performance[lane])), flush=True)
        before = root / (lane + '.pt')
        after = folder / f'{len(rounds)-1:04d}.pt'
        pinned[after] = digest(after)
        saved = json.loads((folder / 'args.json').read_bytes())
        model, state = load(after, dict(base, profile=ARMS[arm]), 'cpu')
        if (saved['packed_rollout'] is not args.packed_rollout or saved['defer_hashes'] is not args.defer_hashes
                or saved['pinned_readback'] is not args.pinned_readback
                or saved['split_cohorts'] is not args.split_cohorts or saved['pipeline'] is not args.pipeline
                or saved['checkpoint_sha256'] != pinned[before] or saved['workload_sha256'] != plan['workload']
                or pinned[after] == frozen['past']
                or state['metadata']['teacher_free'] is not (lane == 'scratch')
                or state['metadata']['games'] != performance[lane]['games']
                or not all(torch.isfinite(p).all() for p in model.parameters())):
            raise ValueError('Invalid native weights or checkpoint ancestry')
        candidates[lane] = before, after
    (root / 'performance.json').write_text(json.dumps(performance, indent=2), encoding='utf8')

    baseline, comparisons = None, []
    for lane, (before, after) in candidates.items():
        verify()
        if args.adapt:
            full = evaluate_candidate(args, lane + '-full', getattr(args, lane), 'full')
            verify()
        old = evaluate_candidate(args, lane + '-before', before, arm)
        verify()
        new = evaluate_candidate(args, lane + '-after', after, arm)
        verify()
        if baseline is not None:
            list(contrast(baseline, old))
        baseline = old
        if args.adapt:
            report = adaptation(lane, arm, dict(full=full, direct=old, adapted=new),
                                dict(full=frozen[lane], direct=pinned[before], adapted=pinned[after]),
                                args.deals, frozen['past'])
            (root / 'adaptation.json').write_text(json.dumps(report, indent=2, allow_nan=False), encoding='utf8')
            print(json.dumps(report, allow_nan=False), flush=True)
            # Keep the ordinary before/after result readable by existing tools.
            result = dict(lane=lane, rows=report['comparisons'][1]['rows'])
        else:
            result = dict(lane=lane, rows=list(contrast(old, new)))
        comparisons.append(result)
        print(json.dumps(result, allow_nan=False), flush=True)
    (root / 'comparisons.json').write_text(json.dumps(comparisons, indent=2, allow_nan=False), encoding='utf8')


def arguments(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory', type=Path)
    for key in (*RATES, 'past', 'exe'):
        p.add_argument('--' + key, type=Path, required=key not in RATES)
    p.add_argument('--runtime', default='node')
    p.add_argument('--control-cache', type=Path, help='Share locked development controls across trials and lanes')
    p.add_argument('--defer-hashes', action='store_true', help='Overlap hash and row copies with packed inference')
    p.add_argument('--pinned-readback', action='store_true', help='Test packed pinned readback on all rollouts')
    p.add_argument('--split-cohorts', action='store_true', help='split one update across two Rust processes')
    p.add_argument('--pipeline', action='store_true', help='launch both cohorts before waiting on replies')
    p.add_argument('--persistent-audit', action='store_true', default=argparse.SUPPRESS,
                   help='Reuse audit workers between rounds. With --catalogue, also keep fresh controls')
    p.add_argument('--overlap-credit', action='store_true', default=argparse.SUPPRESS,
                   help='Prepare credit during verification, still requiring acceptance before PPO')
    p.add_argument('--catalogue-padding', action='store_true', default=argparse.SUPPRESS,
                   help='Skip padding gradients in both PPO passes of every training arm')
    comparison = p.add_mutually_exclusive_group()
    comparison.add_argument('--horizon-order', choices=('control-first', 'scaled-first'), default=argparse.SUPPRESS,
                            help='Compare Runner critic horizon and loss weight on compact 9 Scratch')
    comparison.add_argument('--sample-order', choices=('control-first', 'priority-first'), default=argparse.SUPPRESS,
                            help='Compare ordinary, uniform and priority block sampling on compact 9 Scratch')
    comparison.add_argument('--boost-order', choices=('control-first', 'boost-first'), default=argparse.SUPPRESS,
                            help='Test a higher learning rate during the first half of compact Scratch training')
    comparison.add_argument('--paired-actor-order', choices=('control-first', 'joint-first'), default=argparse.SUPPRESS,
                            help='Compare ordinary and joint-forecast actor credit on compact 9 Scratch')
    comparison.add_argument('--decision-critic-order', choices=('control-first', 'focused-first'), default=argparse.SUPPRESS,
                            help='Compare standard and decision-weighted value loss on compact 9 Scratch')
    comparison.add_argument('--bounded-order', choices=('control-first', 'bounded-first'), default=argparse.SUPPRESS,
                            help='Compare standard and seat-rescaled bounded actor credit on compact 9 Scratch')
    comparison.add_argument('--link-order', choices=('access-first', 'current-first'), default=argparse.SUPPRESS,
                            help='Pair compact 8 and 9 Scratch transfers with equal audited PPO budgets')
    comparison.add_argument('--run-order', choices=('current-first', 'structured-first'), default=argparse.SUPPRESS,
                            help='Pair compact 9 and 10 with E367 Scratch weights and equal audited PPO budgets')
    comparison.add_argument('--heads', choices=('scratch',), default=argparse.SUPPRESS,
                            help='Replicate direct action attention against ordinary Scratch PPO')
    comparison.add_argument('--uncertainty-gae', choices=tuple(RATES), default=argparse.SUPPRESS,
                            help='Compare ordinary and policy-uncertainty actor clocks on one lane')
    comparison.add_argument('--rate', choices=('scratch',), default=argparse.SUPPRESS,
                            help='Compare Scratch PPO rates 3e-6 and 1e-5 with full and direct manual controls')
    comparison.add_argument('--catalogue', choices=tuple(RATES), default=argparse.SUPPRESS,
                            help='Compare dense and embedding catalogue indexing for PPO only, on one lane')
    comparison.add_argument('--study', choices=tuple(RATES),
                            help='Compare ordinary PPO, zero mechanics loss and direct action attention on one lane')
    comparison.add_argument('--reuse', choices=tuple(RATES),
                            help='Compare one and two PPO epochs on matched games and a fixed 75%% control prefix')
    comparison.add_argument('--adapt', choices=tuple(RATES),
                            help='Compare full, transferred and adapted policies on one lane in manual development games')
    comparison.add_argument('--compare-alternating', type=positive, metavar='ROUNDS',
                            help='compare pipelined and blocking answers on identical split schedules')
    comparison.add_argument('--compare-blocking', type=positive, metavar='ROUNDS',
                            help='Repeat with synchronous readback and require exact parity')
    comparison.add_argument('--compare-packed', type=positive, metavar='ROUNDS',
                   help='Repeat the prefix with packed transfer and immediate hashes, requiring exact parity')
    comparison.add_argument('--compare-dense', type=positive, metavar='ROUNDS',
                   help='Repeat this prefix from initialization with dense staging and require exact parity')
    p.add_argument('--packed-rollout', action='store_true', help='Use packed staging for every self-play attempt')
    p.add_argument('--corp-text', action='store_true', help='Use compact 7 with extra Corp captions')
    p.add_argument('--access-links', action='store_true', default=argparse.SUPPRESS,
                   help='Use compact 8 with projected Runner access sources')
    p.add_argument('--current-links', action='store_true', default=argparse.SUPPRESS,
                   help='Use compact 9 with current projected references and compact 8 history')
    p.add_argument('--run-history', action='store_true',
                   help='Use compact 6 for training and both matched evaluation checkpoints')
    p.add_argument('--seed', required=True, help='Training deal prefix')
    p.add_argument('--training-seed', type=positive, default=argparse.SUPPRESS,
                   help='Shared torch and PPO shuffle seed, independent of the training deals (default 17)')
    p.add_argument('--deals', required=True, help='Separate development deal prefix')
    p.add_argument('--workers', type=positive, default=12)
    p.add_argument('--threads', type=positive, default=6)
    p.add_argument('--iterations', type=positive, default=8)
    p.add_argument('--slots', type=positive, default=384)
    p.add_argument('--smoke', action='store_true', help='Use the first and last deals of each round')
    p.add_argument('--games', type=positive, default=144)
    p.add_argument('--parallel', type=positive, default=144)
    p.add_argument('--device', choices=('cuda', 'cpu'), default='cuda')
    p.add_argument('--validate', action='store_true', help='Only prepare and verify the initial policies')
    args = p.parse_args(argv)
    if getattr(args, 'catalogue_padding', False) and getattr(args, 'catalogue', None):
        p.error('Keep the dense versus embedding catalogue comparison unchanged')
    if getattr(args, 'sample_order', None) or getattr(args, 'horizon_order', None):
        if (args.imitation or args.iterations != (2 if args.smoke else 16)
                or args.pinned_readback or args.split_cohorts or args.pipeline
                or not all(getattr(args, key, None) for key in (
                    'training_seed', 'current_links', 'catalogue_padding', 'overlap_credit',
                    'persistent_audit', 'packed_rollout', 'defer_hashes'))):
            p.error('Three-arm trials require the audited compact 9 Scratch recipe for 16 rounds (2 with --smoke)')
    if getattr(args, 'boost_order', None):
        if (args.imitation or args.iterations % 2 or not getattr(args, 'current_links', False)
                or not getattr(args, 'catalogue_padding', False) or not getattr(args, 'training_seed', None)):
            p.error('Conversion pairs require even rounds, current links, catalogue padding and a Scratch seed')
    if getattr(args, 'link_order', None) or getattr(args, 'run_order', None):
        if (args.imitation or args.corp_text or args.run_history or not getattr(args, 'training_seed', None)
                or getattr(args, 'current_links', False) or getattr(args, 'access_links', False)):
            p.error('Link pairs require a training seed and select both Scratch profiles automatically')
    if getattr(args, 'bounded_order', None):
        if (args.imitation or not getattr(args, 'current_links', False) or not getattr(args, 'training_seed', None)):
            p.error('Bounded actor pairs require --current-links and --training-seed on Scratch')
    if getattr(args, 'decision_critic_order', None):
        if args.imitation or not getattr(args, 'current_links', False) or not getattr(args, 'training_seed', None):
            p.error('Decision critic pairs require --current-links and --training-seed on Scratch')
    if getattr(args, 'paired_actor_order', None):
        if (args.imitation or not getattr(args, 'current_links', False) or not getattr(args, 'training_seed', None)
                or getattr(args, 'overlap_credit', False)):
            p.error('Paired actor requires --current-links and --training-seed on Scratch without --overlap-credit')
    if getattr(args, 'current_links', False):
        args.access_links = True
    if getattr(args, 'access_links', False) and (args.corp_text or getattr(args, 'heads', None)):
        p.error('Access links are separate from Corp text and the locked Heads studies')
    if getattr(args, 'heads', None) and (not args.run_history or args.corp_text):
        p.error('Use --run-history without --corp-text for the compact 6 Heads replication')
    if args.reuse and args.iterations % 4:
        p.error('Use a multiple of four rounds for the 75% control checkpoint')
    for lane in trial_lanes(args):
        if getattr(args, lane) is None:
            p.error('Missing --' + lane + ' full parent checkpoint')
    if args.compare_packed and not args.defer_hashes or args.compare_dense and args.defer_hashes:
        p.error('Use --compare-packed only with --defer-hashes and --compare-dense only without it')
    if args.compare_blocking and not args.pinned_readback or args.compare_dense and args.pinned_readback:
        p.error('Pinned readback requires packed input in both arms of a comparison')
    if (args.defer_hashes or args.compare_dense or args.pinned_readback) and not args.packed_rollout:
        p.error('Use --packed-rollout with deferred hashes, pinned readback or staging comparisons')
    if args.split_cohorts and (not args.packed_rollout or args.threads % 2 or args.threads > 64
                               or not args.smoke and args.slots % 2 or args.compare_dense):
        p.error('Split cohorts need packed input, even slots and an even number of Rust threads up to 64')
    if args.pipeline and (not args.split_cohorts or not args.pinned_readback or args.compare_blocking):
        p.error('Pipelining requires two cohorts and pinned readback in both arms')
    if args.compare_alternating and not args.pipeline:
        p.error('Use --compare-alternating with --pipeline')
    if (args.compare_dense or args.compare_packed or args.compare_blocking or args.compare_alternating or 0) > args.iterations:
        p.error('Keep the comparison prefix no longer than --iterations')
    if not args.deals or not args.seed or args.seed == args.deals:
        p.error('Choose different training and development deal prefixes')
    if args.smoke:
        args.slots = 2
    return args


if __name__ == '__main__':
    run(arguments())
