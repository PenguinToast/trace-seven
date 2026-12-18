"""Compare completed scale forks from a common anchor on matched development deals.

The intervention is specific to each independent learner. Compare every
scheduled evaluation by seat, separating Hard from the transfer opponents.
Intervals quantify uncertainty over deals for this pair of trained models.
They do not cover variation from repeating training with other seeds.
"""
import argparse
from dataclasses import replace
import json
import math
from pathlib import Path
import shutil
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import difference
from panel import digest
from scorecard import FINAL, SIDES, TRANSFER, digest as is_digest, evaluate, load, paired, read_rows


TREATMENTS = {'scratch': dict(archive_lag=0, terminal_mix=None, critic_share=1., runner_barrier=0., past_corp_temperature=1., scratch_style=0.,
                               scratch_hazard='none', scratch_gae=.8, scratch_milestones='none',
                               scratch_routes=False, latent_fork=None, depth_fork=None, relation_fork=None, memory_credit=None,
                               separate_value_context=False,
                               scratch_ice=0., scratch_pump_gae=False, scratch_main_credit=None),
              'imitation': dict(archive_lag=0, terminal_mix=None, critic_share=1., runner_barrier=0., past_corp_temperature=1., imitation_lr_scale=1.,
                                 imitation_hazard='none', imitation_gae=.8, imitation_milestones='none',
                                 imitation_routes=False, imitation_ice=0., imitation_pump_gae=False, imitation_main_credit=None)}


def read(path):
    return json.loads(path.read_text(encoding='utf8'))


def past_temperature(row):
    value = row.get('past_corp_temperature', 1.)
    if type(value) not in (float, int) or not math.isfinite(value) or value <= 0:
        raise ValueError('Frozen Corp temperature must be positive and finite')
    return value


def check_temperature(records, expected):
    meta = [r for r in records if 'teacher_free' in r]
    games = [r for r in records if 'ordinary_finishes' in r]
    if (any(past_temperature(r) != expected for r in meta + games)
            or (expected != 1. and (not games or len(meta) != 1
                                    or meta[0].get('used_past_corp_temperature') is not True))):
        raise ValueError('Unexpected frozen Corp temperature in training log')


def terminal_setting(row):
    value = row.get('terminal_mix')
    if value is not None and (type(value) not in (int, float) or not 0 <= value <= 1):
        raise ValueError('Terminal mixture must be a finite fraction')
    return value


def terminal_log(records, mix):
    """Check the critic setting and keep actor hashes and pre-action diagnostics."""
    meta = [r for r in records if 'teacher_free' in r]
    games = [r for r in records if 'ordinary_finishes' in r]
    if (any(terminal_setting(r) != mix for r in meta + games)
            or (mix is not None and (not games or len(meta) != 1))
            or (mix and meta[0].get('used_terminal_mix') is not True)):
        raise ValueError('Unexpected terminal mixture in training log')
    if mix is None:
        return []
    out = []
    for g in games:
        stats = g.get('terminal_stats', {})
        if (not is_digest(g.get('actor_sha256', '')) or set(stats) != set(SIDES)
                or any(set(bands) != {'0-19', '20-79', '80+'} for bands in stats.values())):
            raise ValueError('Missing terminal diagnostics or actor hash')
        out.append(dict(actor_sha256=g['actor_sha256'], stats=stats))
    return out


def critic_setting(row):
    share = row.get('critic_share', 1.)
    if type(share) not in (float, int) or not 0 <= share <= 1:
        raise ValueError('Expected a finite critic gradient share in [0, 1]')
    return share


def critic_log(records, share):
    meta = [r for r in records if 'teacher_free' in r]
    games = [r for r in records if 'ordinary_finishes' in r]
    if ((share != 1. and (len(meta) != 1 or meta[0].get('used_critic_share') is not True or not games))
            or any(critic_setting(r) != share for r in meta + games)):
        raise ValueError('Unexpected critic gradient share in training log')


def barrier_setting(row):
    value = row.get('runner_barrier', 0.)
    if type(value) not in (float, int) or not math.isfinite(value) or value < 0:
        raise ValueError('Runner barrier must be finite and nonnegative')
    return value


def barrier_log(records, coefficient):
    """Return one Runner menu diagnostic per optimizer epoch, including zero eligible menus."""
    meta = [r for r in records if 'teacher_free' in r]
    games = [r for r in records if 'ordinary_finishes' in r]
    reports = [r['ppo'] for r in records if 'ppo' in r]
    if ((coefficient and (len(meta) != 1 or meta[0].get('used_runner_barrier') is not True
                          or not games or len(reports) < len(games)))
            or any(barrier_setting(r) != coefficient for r in meta + games)):
        raise ValueError('Unexpected Runner barrier setting in training log')
    summaries = [r['runner_exploration'] for r in reports if 'runner_exploration' in r]
    if len(summaries) != (len(reports) if coefficient else 0):
        raise ValueError('Missing or unexpected Runner exploration diagnostics')
    for s in summaries:
        if (not isinstance(s, dict) or set(s) != {'menus', 'ability_menus', 'cross_entropy', 'ability_mass', 'play_mass'}
                or type(s['menus']) is not int or type(s['ability_menus']) is not int
                or not 0 <= s['ability_menus'] <= s['menus']
                or any(type(s[k]) not in (float, int) or not math.isfinite(s[k]) or s[k] < 0
                       for k in ('cross_entropy', 'ability_mass', 'play_mass'))
                or max(s['ability_mass'], s['play_mass']) > 1):
            raise ValueError('Invalid Runner exploration diagnostics')
    return summaries


def context_setting(fixed):
    split = fixed.get('separate_value_context', False)
    cfg = fixed.get('config', {})
    if type(split) is not bool or (split and (
            fixed.get('lane') != 'scratch' or not fixed.get('anchor', {}).get('games')
            or fixed.get('scratch_routes') or fixed.get('imitation_routes') or critic_setting(fixed) != 1.
            or not cfg or any(cfg.get(k) for k in ('route_features', 'action_attention', 'separate_value_context')))):
        raise ValueError('Expected a Scratch value context fork from a shared parent without routes or critic scaling')
    return split


def validate_latent_fork(plan):
    """A reproducible expansion from one pinned eight-query Scratch ancestor."""
    if (type(plan) is not dict or set(plan) != {'at', 'parent', 'tokens', 'fraction', 'seed'}
            or type(plan['at']) is not int or plan['at'] <= 0 or not is_digest(plan['parent'])
            or type(plan['tokens']) is not int or plan['tokens'] not in (16, 32)
            or type(plan['fraction']) not in (int, float) or not 0 <= plan['fraction'] <= 1
            or type(plan['seed']) is not int or not 0 <= plan['seed'] < 2**63):
        raise ValueError('Invalid latent fork specification')
    return plan


MEMORY_MODES = ('detached', 'connected')


def memory_setting(row):
    if 'memory_credit' not in row:
        return None
    mode = row['memory_credit']
    if mode not in MEMORY_MODES:
        raise ValueError('Invalid memory credit arm')
    return mode


def memory_study(fixed):
    mode = memory_setting(fixed)
    if mode and (fixed.get('lane') != 'scratch' or fixed.get('ready_ms') is not None
                 or fixed.get('deterministic') is not True or fixed.get('progress', 0.)
                 or not fixed.get('anchor', {}).get('games')
                 or fixed.get('config') != dict(width=192, depth=3, mechanics=True)
                 or any(fixed.get(k, v) != v for k, v in TREATMENTS['scratch'].items() if k != 'memory_credit')):
        raise ValueError('Expected an isolated full v2 Scratch memory credit fork')
    return mode


def memory_log(records, mode):
    meta = [r for r in records if 'teacher_free' in r]
    if ((mode and (len(meta) != 1 or meta[0]['teacher_free'] is not True))
            or any(memory_setting(r) != mode for r in meta)):
        raise ValueError('Unexpected memory credit in training log')


def memory_budget(records, mode):
    """Count actual observations once, excluding tails padded for recurrent PPO."""
    by_seat = {seat: dict(steps=0, suffix=0, suffix_choices=0) for seat in SIDES}
    decisions = passes = rollouts = 0
    previous = None
    for row in records:
        if 'ordinary_finishes' in row:
            if passes != 2 * rollouts:
                raise ValueError('Memory comparison requires exactly two epochs per rollout')
            rollouts += 1
            learner = row['learner']
            suffix = row.get('memory_suffix')
            if (set(learner) != set(SIDES) or (mode and (not isinstance(suffix, dict) or set(suffix) != set(SIDES)))
                    or (not mode and suffix is not None)):
                raise ValueError('Missing or unexpected memory suffix counts')
            steps = choices = 0
            for seat in SIDES:
                counts = suffix[seat] if mode else dict(steps=0, choices=0)
                if (set(counts) != {'steps', 'choices'}
                        or any(type(v) is not int for v in [learner[seat], *counts.values()])
                        or not 0 <= counts['choices'] <= counts['steps'] <= learner[seat] // 2):
                    raise ValueError('Invalid memory suffix counts')
                by_seat[seat]['steps'] += learner[seat]
                by_seat[seat]['suffix'] += counts['steps']
                by_seat[seat]['suffix_choices'] += counts['choices']
                steps += learner[seat]
                choices += counts['choices']
        if 'ppo' in row:
            if not rollouts or passes >= 2 * rollouts:
                raise ValueError('Unexpected PPO update in memory comparison')
            batch = row['ppo']
            if (batch['steps'] != steps or type(batch['choices']) is not int
                    or not choices <= batch['choices'] <= steps
                    or passes % 2 and previous != batch['choices']):
                raise ValueError('Memory counts disagree with PPO')
            previous = batch['choices']
            if passes % 2 == 0:
                decisions += previous
            passes += 1
    if not rollouts or passes != 2 * rollouts:
        raise ValueError('Memory comparison requires exactly two epochs per rollout')
    return dict(rollouts=rollouts, choices=decisions, seats=by_seat if mode else
                {k: dict(steps=v['steps']) for k, v in by_seat.items()})


EXPANSIONS = ('latent_fork', 'depth_fork', 'relation_fork')


def expansion(row):
    """Normalize a single architecture change, including in a saved checkpoint."""
    active = [key for key in EXPANSIONS if key in row]
    if not active:
        return None, None
    if len(active) != 1:
        raise ValueError('Change one architecture setting at a time')
    key, = active
    if key == 'relation_fork':
        from relation_fork import validate_relation_fork
        return key, validate_relation_fork(row[key])
    if key == 'depth_fork':
        from depth_fork import validate_depth_fork
        return key, validate_depth_fork(row[key])
    return key, validate_latent_fork(row[key])


def architecture_setting(fixed):
    key, plan = expansion(fixed)
    if not plan:
        return key, plan
    anchor = fixed.get('anchor', {})
    cfg = fixed.get('config', {})
    if (fixed.get('lane') != 'scratch' or fixed.get('ready_ms') is not None
            or plan['at'] != anchor.get('games')
            or plan['parent'] != anchor.get('models', {}).get('scratch')
            or not cfg or cfg.get('latent_tokens', 8) != 8
            or set(cfg) - {'width', 'depth', 'mechanics', 'latent_tokens', 'depth_layout'}
            or any(fixed.get(k, v) != v for k, v in TREATMENTS['scratch'].items() if k != key)):
        raise ValueError(f'Expected a synchronous Scratch {key} from the pinned eight-token parent')
    if key == 'depth_fork':
        from depth_fork import depth_config
        depth_config(cfg, plan)
    elif key == 'relation_fork':
        from relation_fork import relation_config
        relation_config(cfg, plan)
        if plan['seed'] != fixed.get('training_seed', 17):
            raise ValueError('Relation fork seed must match the training seed')
    return key, plan


def checkpoint_config(fixed, step):
    """Only post-anchor checkpoints acquire the new architecture."""
    cfg = fixed['config']
    mode = memory_study(fixed)
    expected = mode if mode and step['start'] >= fixed['anchor']['games'] else None
    if memory_setting(step) != expected:
        raise ValueError('Unexpected memory credit in the training schedule')
    key, plan = architecture_setting(fixed)
    active = plan and step['start'] >= plan['at']
    if expansion(step) != ((key, plan) if active else (None, None)) or active and (
            step['lane'] != 'scratch' or step.get('route_features') or critic_setting(step) != 1.):
        raise ValueError('Unexpected architecture fork in the training schedule')
    split = context_setting(fixed) and step['start'] >= fixed['anchor']['games']
    if step.get('separate_value_context', False) is not split or (split and (
            step['lane'] != 'scratch' or step.get('route_features') or critic_setting(step) != 1.)):
        raise ValueError('Unexpected value context in the training schedule')
    if active:
        if key == 'depth_fork':
            from depth_fork import depth_config
            return depth_config(cfg, plan)
        if key == 'relation_fork':
            from relation_fork import relation_config
            return relation_config(cfg, plan)
        return dict(cfg, latent_tokens=plan['tokens'])
    if split:
        return dict(cfg, separate_value_context=True)
    return dict(cfg, route_features=True) if step.get('route_features') else cfg


def common(fixed):
    memory_study(fixed)
    architecture_setting(fixed)
    context_setting(fixed)
    critic_setting(fixed)
    barrier_setting(fixed)
    past_temperature(fixed)
    if ('archive_lag' in fixed) != ('archive' in fixed):
        raise ValueError('Missing archive setting or pinned opponents')
    options = {'lane', 'archive', *TREATMENTS['scratch'], *TREATMENTS['imitation']}
    return {k: v for k, v in fixed.items() if k not in options}


def panel(root, fixed, lane, end, checkpoint):
    name = f'{lane}-{end:06d}'
    info = read(root / (name + '-dev.json'))
    if ((info['lane'], info['end']) != (lane, end) or Path(info['report']).name != info['report']
            or not info['report'].startswith(name + '-panel-')
            or ('initial_from' in info and end != fixed['anchor']['games'])):
        raise ValueError(f'Mislabeled panel for {name}')
    folder = root / info['report']
    rows = list(read_rows([folder / (o + '.jsonl') for o in FINAL]))
    settings, deals, opponents = load(rows, 0, fixed['evaluation'], False)
    expected = dict(checkpoint=checkpoint, past=fixed['rival'], pool='dev', seed=17,
                    deals=fixed['training'] + '-development', sample=True, selective=True, manual=False,
                    version=2, search=0, refinement=None, routes=False, split_controls=True)
    for key in ('workers', 'parallel', 'groups', 'binary', 'headless', 'deterministic', 'temperature'):
        expected[key] = fixed[key]
    if (set(opponents) != set(FINAL) or any(settings[k] != v for k, v in expected.items())
            or not all(row.get('control_key') for row in rows)):
        raise ValueError(f'Unexpected field, controls or checkpoint for {name}')
    settings.pop('checkpoint')
    # The control checksums in settings include complete outcomes and step
    # counts. Also bind every candidate to the original list assignment.
    field = settings, [(d.identities, d.lists, d.labels) for d in deals]
    return folder, rows, field, deals


def initial_panel(source, destination, fixed, lane, checkpoint):
    """Copy only a verified pre-training measurement into a second fork."""
    origin = read(source / 'experiment.json')['fixed']
    if (common(origin) != common(fixed) or origin.get('lane', lane) != lane
            or checkpoint != fixed['anchor']['models'][lane]):
        raise ValueError('Starting panels require the same anchor, inputs and settings')
    folder, rows, _, _ = panel(source, fixed, lane, fixed['anchor']['games'], checkpoint)
    report = evaluate(rows, games=fixed['evaluation'], details=True)
    if read(folder / 'report.json') != report:
        raise ValueError('Starting report differs from recorded games')
    shutil.copytree(folder, destination)
    return report


def history(root, plan, lane, *, archive=None, verify_context=False):
    """Verify every block, including intermediate checkpoints without panels."""
    fixed = plan['fixed']
    start = first = fixed['anchor']['games']
    steps = [s for s in plan['steps'] if s['lane'] == lane]
    if not steps or not steps[-1]['evaluate']:
        raise ValueError('Expected a complete planned fork ending in evaluation')
    block = steps[0]['end'] - first
    if block <= 0 or first < 2 * block or first % block or block % fixed['games']:
        raise ValueError('Invalid anchor or block size')
    panels = {first: fixed['anchor']['models'][lane]}
    if not all(is_digest(v) for v in (panels[first], fixed['anchor']['past'][lane], fixed['anchor']['parent'])):
        raise ValueError('Unverified anchor')
    if archive:
        from scale import Policy, expected_past, sha, verified_block
        config = checkpoint_config(fixed, steps[0])
        catalog_hash = None if config.get('route_features') else archive['catalog_hash']
        previous = archive['inputs'][f'{lane}-{first:06d}.pt']['step']
        hashes = {}
    split = context_setting(fixed)
    setting = architecture_setting(fixed)
    memory = memory_study(fixed)
    if verify_context:
        import torch
        opponents = {first: panels[first], first - block: fixed['anchor']['past'][lane]}
    protocol = []
    for step in steps:
        end = step['end']
        file = root / f'{lane}-{end:06d}.pt'
        record = read(file.with_suffix('.json'))
        past = expected_past(start, block, first, fixed.get('archive_lag', 0)) if archive else start - block
        if (step['start'] != start or end != start + block or step['past'] != past
                or any(k not in record or record[k] != v for k, v in step.items())
                or record.get('past_style', 0.) != step.get('past_style', 0.)
                or record['scheduled'] != block or record['incomplete'] != 0
                or record['sha256'] != digest(file)):
            raise ValueError(f'Unverified or incomplete training block {file}')
        if any(row.get('separate_value_context', False) is not split for row in (step, record)):
            raise ValueError(f'Unexpected value context setting in {file}')
        if any(memory_setting(row) != memory for row in (step, record)):
            raise ValueError(f'Unexpected memory credit in {file}')
        if any(expansion(row) != setting for row in (step, record)):
            raise ValueError(f'Unexpected architecture setting in {file}')
        if verify_context:
            state = torch.load(file, map_location='cpu', weights_only=True, mmap=True)
            if (state['config'] != checkpoint_config(fixed, step)
                    or state['schema']['version'] != 2 or 'profile' in state['schema']
                    or state['metadata'].get('teacher_free') is not True or state['metadata'].get('games') != end
                    or memory_setting(state['metadata']) != memory
                    or expansion(state['metadata']) != setting
                    or critic_setting(state['metadata']) != 1. or not state.get('optimizer')
                    or record.get('past_sha256') != opponents[past]):
                kind = setting[0].removesuffix('_fork') if setting[0] else 'value context'
                if memory:
                    kind = 'memory credit'
                raise ValueError(f'Unverified Scratch {kind} checkpoint or past opponent in {file}')
            del state
            opponents[end] = record['sha256']
        if archive:
            # Authenticate the actual opponent before masking this one planned
            # schedule difference. Both arms have the same verified start.
            state, info = verified_block(file, fixed, step, previous)
            if catalog_hash is None:
                catalog_hash = Policy(state['schema'], **config).catalog_hash
            if (state['config'] != config or state['catalog_hash'] != catalog_hash
                    or sha(json.dumps(state['schema'], sort_keys=True).encode()) != archive['schema_sha256']):
                raise ValueError(f'Changed learner architecture for {file}')
            del state
            previous = info['step']
            expected = hashes[past] if past > first else archive['inputs'][f'{lane}-{past:06d}.pt']['sha256']
            if record.get('past_sha256') != expected:
                raise ValueError(f'Incorrect frozen opponent for {file}')
            hashes[end] = info['sha256']
        assignments = record['assignments']
        if len(assignments) * fixed['games'] != block or not all(is_digest(a) for a in assignments):
            raise ValueError(f'Incomplete assignments in {file}')
        scale = fixed.get('imitation_lr_scale', 1.) if lane == 'imitation' else 1.
        style = fixed.get('scratch_style', 0.) if lane == 'scratch' else 0.
        for name in ('hazard', 'milestones'):
            mode = fixed.get(lane + '_' + name, 'none')
            if (mode not in ('none', 'detached', 'shared') or step.get(name, 'none') != mode
                    or record.get(name, 'none') != mode
                    or record.get('last', {}).get(name, {}).get('mode', 'none') != mode):
                raise ValueError(f'Incorrect treatment in {file}')
        routes, ice = fixed.get(lane + '_routes', False), fixed.get(lane + '_ice', 0.)
        if (type(routes) is not bool or not math.isfinite(ice) or ice < 0 or (ice and style)
                or any(row.get('route_features', False) is not routes or row.get('past_ice_style', 0.) != ice
                       for row in (step, record))):
            raise ValueError(f'Incorrect route or opponent intervention in {file}')
        gae = fixed.get(lane + '_gae', .8)
        blend = fixed.get(lane + '_main_credit')
        pumps = fixed.get(lane + '_pump_gae', False)
        barrier = barrier_setting(fixed)
        mix = terminal_setting(fixed)
        if (any(terminal_setting(row) != mix for row in (step, record))
                or len(record.get('critic', [])) != (len(assignments) if mix is not None else 0)):
            raise ValueError(f'Unexpected terminal mixture in {file}')
        rate = (.00012 if lane == 'scratch' else .000008 * scale) * (1 + start / 16384) ** -.5
        if (not math.isfinite(rate) or rate <= 0 or not math.isfinite(style) or style < 0
                or not 0 <= gae <= 1 or step.get('gae', .8) != gae or record.get('gae', .8) != gae
                or (blend is not None and (type(blend) not in (int, float) or not 0 <= blend <= 1 or pumps))
                or any(row.get('main_credit') != blend for row in (step, record))
                or len(record.get('main_advantage', [])) != (len(assignments) if blend is not None else 0)
                or type(pumps) is not bool or any(row.get('pump_gae', False) is not pumps for row in (step, record))
                or len(record.get('pump_advantage', [])) != (len(assignments) if pumps else 0)
                or any(past_temperature(row) != past_temperature(fixed) for row in (step, record))
                or any(barrier_setting(row) != barrier for row in (step, record))
                or any(critic_setting(row) != critic_setting(fixed) for row in (step, record))
                or bool(record.get('runner_exploration')) != bool(barrier)
                or (step.get('hazard', 'none') != 'none' and step.get('milestones', 'none') != 'none')
                or step['lr'] != rate or step.get('past_style', 0.) != style):
            raise ValueError(f'Incorrect treatment in {file}')
        schedule = {k: v for k, v in step.items() if k not in ('separate_value_context', 'memory_credit', *EXPANSIONS)}
        protocol.append((dict(schedule, past=start - block, lr=0., past_style=0., hazard='none', milestones='none', gae=.8,
                              pump_gae=False, main_credit=None, route_features=False, past_ice_style=0.,
                              terminal_mix=None, critic_share=1., runner_barrier=0., past_corp_temperature=1.), assignments))
        if step['evaluate']:
            panels[end] = record['sha256']
        start = end
    return protocol, panels


def flatlines(rows, deals):
    """Code the event as a binary indicator for the paired Runner estimator."""
    events = [{} for _ in deals]
    for row in rows:
        if row['runner'] == 'net':
            outcome = row['outcome']
            if not outcome.get('reason') or outcome['reason'] == 'flatline' and outcome['winner'] != 'corp':
                raise ValueError('Missing or inconsistent Runner loss reason')
            events[row['index']][row['corp'], 'net'] = 'runner' if outcome['reason'] == 'flatline' else 'corp'
    return [replace(d, winners={**d.winners, **e}) for d, e in zip(deals, events, strict=True)]


def rollouts(root, plan, learner, *, verify_context=False, budgets=None):
    hashes = []
    for step in plan['steps']:
        if step['lane'] != learner:
            continue
        record = read(root / f"{learner}-{step['end']:06d}.json")
        lines = (root / record['log']).read_text(encoding='utf8').splitlines()
        records = [json.loads(s) for s in lines if s.startswith('{')]
        memory_log(records, memory_setting(step))
        if budgets is not None:
            budgets.append(memory_budget(records, memory_setting(step)))
        check_temperature(records, past_temperature(step))
        targets = terminal_log(records, terminal_setting(plan['fixed']))
        if (record.get('critic', []) != targets or
                (targets and [r['schedule'] for r in records if 'ordinary_finishes' in r] != record['assignments'])):
            raise ValueError('Terminal diagnostics or assignments differ from training log')
        share = critic_setting(plan['fixed'])
        critic_log(records, share)
        if ((verify_context or share != 1.)
                and [r.get('schedule') for r in records if 'ordinary_finishes' in r] != record['assignments']):
            raise ValueError('Critic training log differs from scheduled assignments')
        diagnostics = barrier_log(records, barrier_setting(plan['fixed']))
        if diagnostics and [r.get('schedule') for r in records if 'ordinary_finishes' in r] != record['assignments']:
            raise ValueError('Runner barrier training log differs from scheduled assignments')
        if (record.get('runner_exploration', []) != diagnostics
                or record.get('last', {}).get('runner_exploration') != (diagnostics[-1] if diagnostics else None)):
            raise ValueError('Runner exploration summaries differ from training log')
        batch = [row['rollout_sha256'] for row in records if 'rollout_sha256' in row]
        if len(batch) != len(record['assignments']) or not all(is_digest(v) for v in batch):
            raise ValueError('Missing training rollout hashes')
        hashes.extend(batch)
    return hashes


def compare(base, fork, lane=None):
    roots = base, fork
    plans = [read(root / 'experiment.json') for root in roots]
    a, b = [p['fixed'] for p in plans]
    if not a.get('anchor') or common(a) != common(b) or not a['deterministic']:
        raise ValueError('Require matching deterministic forks with the same anchor and settings')
    verify_context = context_setting(a) != context_setting(b)
    if verify_context:
        controls = [{k: v for k, v in fixed.items() if k != 'separate_value_context'} for fixed in (a, b)]
        if controls[0] != controls[1] or 'archive' in a or 'archive' in b:
            raise ValueError('Vary only the Scratch value context on the normal league schedule')
    if memory_study(a) != memory_study(b):
        controls = [{k: v for k, v in fixed.items() if k != 'memory_credit'} for fixed in (a, b)]
        if controls[0] != controls[1] or 'archive' in a or 'archive' in b:
            raise ValueError('Vary only the memory credit arm')
        verify_context = True
    if architecture_setting(a) != architecture_setting(b):
        key = architecture_setting(a)[0] or architecture_setting(b)[0]
        controls = [{k: v for k, v in fixed.items() if k != key} for fixed in (a, b)]
        if controls[0] != controls[1] or 'archive' in a or 'archive' in b:
            raise ValueError(f'Vary only the Scratch {key}')
        if key in a and key in b:
            changes = {k for k, v in a[key].items() if b[key][k] != v}
            if key == 'latent_fork' and changes not in ({'tokens'}, {'fraction'}):
                raise ValueError('Vary token count or split fraction with a fixed split seed')
            if key == 'relation_fork' and changes != {'mode'}:
                raise ValueError('Vary only the relation mode with the same attention seed')
            if key == 'depth_fork' and changes != {'layout'}:
                raise ValueError('Vary only the extra board read with a fixed depth seed')
        verify_context = True
    if terminal_setting(a) != terminal_setting(b):
        controls = [{k: v for k, v in fixed.items() if k != 'terminal_mix'} for fixed in (a, b)]
        if None in (terminal_setting(a), terminal_setting(b)) or controls[0] != controls[1]:
            raise ValueError('Vary only the terminal mixture and log both arms including zero')
    if critic_setting(a) != critic_setting(b):
        controls = [{k: v for k, v in fixed.items() if k != 'critic_share'} for fixed in (a, b)]
        if controls[0] != controls[1]:
            raise ValueError('Vary only the critic gradient share')
    if barrier_setting(a) != barrier_setting(b):
        controls = [{k: v for k, v in fixed.items() if k not in ('runner_barrier', 'lane')} for fixed in (a, b)]
        if controls[0] != controls[1]:
            raise ValueError('Vary only the Runner barrier, with all other training settings equal')
    archive = None
    if 'archive' in a or 'archive' in b:
        from scale import validate_archive
        recent, older = plans if 'archive' in b else reversed(plans)
        if recent['fixed'] != {k: v for k, v in older['fixed'].items() if k not in ('archive', 'archive_lag')}:
            raise ValueError('Compare recent vs archive lag with all other settings equal')
        validate_archive(older)
        if recent['steps'] != [dict(s, past=2 * s['start'] - s['end']) for s in older['steps']]:
            raise ValueError('Only the frozen opponent age may differ between archive and control')
        archive = older['fixed']['archive']
    lanes = [s for s in TREATMENTS if all(f.get('lane', s) == s for f in (a, b))]
    if lane:
        if lane not in lanes:
            raise ValueError('Missing requested learner in at least one fork')
        lanes = [lane]
    first = a['anchor']['games']
    report = dict(start=first, deals=a['evaluation'], lanes={})
    for learner in lanes:
        changes = [(k, a.get(k, v), b.get(k, v)) for k, v in TREATMENTS[learner].items()
                   if a.get(k, v) != b.get(k, v)]
        if not changes:
            continue
        if len(changes) > 1:
            raise ValueError(f'Vary one intervention at a time for {learner}')
        key, before, after = changes[0]
        left, right = [history(root, p, learner, archive=archive, verify_context=verify_context)
                       for root, p in zip(roots, plans)]
        if left[0] != right[0]:
            raise ValueError('Mismatched schedules or training assignments')
        comparisons = []
        report['lanes'][learner] = dict(treatment=key, before=before, after=after, rows=comparisons)
        if key == 'past_corp_temperature':
            # Sampling differs from the first rollout. Both frozen opponents
            # must have the exact same weights throughout a paired fork.
            opponents = []
            for root, plan in zip(roots, plans):
                rollouts(root, plan, learner)
                opponent_list = []
                for s in plan['steps']:
                    if s['lane'] != learner:
                        continue
                    saved = read(root / f"{learner}-{s['end']:06d}.json")
                    digest_expected = a['anchor']['models' if s['past'] == first else 'past'][learner]
                    if s['past'] not in (first, first - (s['end'] - s['start'])) or saved.get('past_sha256') != digest_expected:
                        raise ValueError('Require the same pinned Corp for both temperature arms')
                    opponent_list.append(digest_expected)
                opponents.append(opponent_list)
            if opponents[0] != opponents[1]:
                raise ValueError('Frozen Corp checkpoints differ between arms')
            report['lanes'][learner]['opponents'] = opponents[0]
        if key in EXPANSIONS:
            # A changed latent count can change BF16 reductions before PPO.
            # With equal counts the split acts only after the first update.
            first_pair = [rollouts(root, p, learner, verify_context=True)[0]
                          for root, p in zip(roots, plans)]
            if key == 'relation_fork' and first_pair[0] != first_pair[1]:
                raise ValueError('Initial rollout changed before updating relation attention')
            if key == 'depth_fork' and first_pair[0] != first_pair[1]:
                raise ValueError('Initial rollout changed before updating the identity blocks')
            if (key == 'latent_fork' and before and after and before['tokens'] == after['tokens']
                    and first_pair[0] != first_pair[1]):
                raise ValueError('Initial rollout changed before splitting latent queries')
            report['lanes'][learner]['initial_rollouts'] = first_pair
            report['lanes'][learner]['same_initial_rollout'] = first_pair[0] == first_pair[1]
        if key == 'archive_lag':
            # The first entire block uses the same recent opponent, including
            # every rollout after its first optimizer update.
            count = len(left[0][0][1])
            x, y = [rollouts(root, p, learner)[:count] for root, p in zip(roots, plans)]
            if x != y:
                raise ValueError('Rollouts changed before the first archived opponent')
            report['lanes'][learner]['initial_rollouts'] = x
        detached = key.endswith(('_hazard', '_milestones')) and {before, after} == {'none', 'detached'}
        if detached:
            first_run, second_run = [rollouts(root, p, learner) for root, p in zip(roots, plans)]
            if first_run != second_run:
                raise ValueError('Rollouts changed in detached control')
            report['lanes'][learner]['identical_rollouts'] = len(first_run)
        if key == 'terminal_mix':
            initial = []
            for root, plan in zip(roots, plans):
                step = next(s for s in plan['steps'] if s['lane'] == learner)
                first_block = read(root / f"{learner}-{step['end']:06d}.json")
                initial.append(first_block['critic'][0])
            if initial[0] != initial[1]:
                raise ValueError('Actor advantages or pre-action diagnostics changed before the first update')
            report['lanes'][learner]['initial_actor'] = initial[0]['actor_sha256']
        if (key in ('runner_barrier', 'terminal_mix', 'critic_share', 'separate_value_context', 'memory_credit')
                or key.endswith(('_gae', '_milestones', '_routes', '_main_credit'))):
            # These are first applied after a complete rollout. Only later games
            # may change when this is the sole training intervention.
            evidence = [[], []] if key == 'memory_credit' else [None, None]
            initial_hashes = [rollouts(root, p, learner, verify_context=verify_context, budgets=budget)[0]
                              for root, p, budget in zip(roots, plans, evidence, strict=True)]
            if key == 'memory_credit':
                report['lanes'][learner]['training_blocks'] = dict(baseline=evidence[0], fork=evidence[1])
            if initial_hashes[0] != initial_hashes[1]:
                raise ValueError(f'Initial rollout changed before {key} was applied')
            report['lanes'][learner]['initial_rollout'] = initial_hashes[0]
        for end in left[1]:
            _, old_rows, old_field, old = panel(base, a, learner, end, left[1][end])
            _, new_rows, new_field, new = panel(fork, b, learner, end, right[1][end])
            if end == first:
                if old_rows != new_rows:
                    raise ValueError('Initial evaluation games differ')
                initial, field = old, old_field
                continue
            if field != old_field or field != new_field:
                raise ValueError('Development settings, controls or lineups changed')
            if detached and any((x['index'], x['corp'], x['runner'], x['outcome']) !=
                                (y['index'], y['corp'], y['runner'], y['outcome'])
                                for x, y in zip(old_rows, new_rows, strict=True)):
                raise ValueError('Evaluation games changed in detached control')
            hazard = key.endswith('_hazard')
            if hazard:
                old_fatal, new_fatal = flatlines(old_rows, old), flatlines(new_rows, new)
            for seat in SIDES:
                groups = {'transfer': TRANSFER}
                if key == 'terminal_mix':
                    groups['scripted'] = ('medium', 'guarded')
                groups.update({opponent: (opponent,) for opponent in (*TRANSFER, 'hard')})
                for group, rivals in groups.items():
                    start, control, treatment = [paired(games, seat, rivals) for games in (initial, old, new)]
                    comparisons.append(dict(end=end, seat=seat, group=group, games=control['games'],
                                            initial=start['wins'], baseline=control['wins'], fork=treatment['wins'],
                                            baseline_rate=control['rate'], fork_rate=treatment['rate'],
                                            **difference(new, old, seat, rivals)))
                    if hazard and seat == 'runner':
                        comparisons[-1]['flatline_losses'] = dict(
                            baseline=paired(old_fatal, seat, rivals)['wins'],
                            fork=paired(new_fatal, seat, rivals)['wins'],
                            **difference(new_fatal, old_fatal, seat, rivals))
    if not report['lanes']:
        raise ValueError('No common learner with a changed treatment')
    return report


def display(report):
    def setting(value):
        if isinstance(value, dict):
            return f"{value['tokens']} tokens (split {value['fraction']:g})"
        if value is None:
            return 'default'
        return value if isinstance(value, str) else f'{value:g}'

    def change(row):
        bounds = row['paired95']
        interval = f' [{100*bounds[0]:+.1f}, {100*bounds[1]:+.1f}]' if bounds else ''
        return f"{100*row['delta']:+6.1f}{interval}"

    print(f"Start at {report['start']:,} games. Matched development deals per opponent: {report['deals']}")
    print('Changes in percentage points, paired 95% intervals clustered by deal.')
    for lane, trial in report['lanes'].items():
        print(f"{lane}  {trial['treatment']}  {setting(trial['before'])} to {setting(trial['after'])}")
        if 'identical_rollouts' in trial:
            print(f"Matched {trial['identical_rollouts']} rollouts and all panel outcomes exactly.")
        print(' End   Seat    Group     Games Start  Base  Fork  Change [95%]')
        for r in trial['rows']:
            print(f"{r['end']:6} {r['seat']:7} {r['group']:9} {r['games']:5} {r['initial']:5} "
                  f"{r['baseline']:5} {r['fork']:5} {change(r)}")
            if f := r.get('flatline_losses'):
                print(f"       Runner flatline losses    {f['baseline']:5} {f['fork']:5} {change(f)}")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('baseline', type=Path)
    parser.add_argument('fork', type=Path)
    parser.add_argument('--lane', choices=TREATMENTS)
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    try:
        output = compare(args.baseline, args.fork, args.lane)
    except (ValueError, TypeError, KeyError, OSError) as exc:
        parser.error(str(exc))
    if args.json:
        print(json.dumps(output, allow_nan=False))
    else:
        display(output)
