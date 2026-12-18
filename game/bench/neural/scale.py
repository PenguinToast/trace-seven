"""Alternate equal self-play budgets. Retain a learning curve for each independent lane."""
import argparse
from collections import Counter
import hashlib
import io
import json
import math
from pathlib import Path
import re
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from controls import runtime_identity
from fork_curve import (barrier_log, barrier_setting, check_temperature, checkpoint_config, critic_log, critic_setting,
                        expansion, initial_panel, MEMORY_MODES, memory_log, memory_setting,
                        past_temperature, terminal_log, terminal_setting)
from hazard import MODES
from panel import digest
from model import Policy, load, save, schema
from relation_fork import RELATION_MODES
from train import fraction, reference_hash, rollout_jobs

HERE = Path(__file__).resolve().parent
LANES = ('scratch', 'imitation')
DEFAULT_EVAL_EVERY = 16384


def sources():
    fingerprint = hashlib.sha256(reference_hash().encode())
    for path in sorted(HERE.glob('*.py')):
        if not path.name.startswith('test_') and path.name != 'curve.py':
            fingerprint.update(path.read_bytes().replace(b'\r\n', b'\n'))
    return fingerprint.hexdigest()


def expected_past(start, block, at=0, archive_lag=0):
    """Even blocks use the usual lag. Odd blocks count from the fork point."""
    if archive_lag:
        if (type(archive_lag) is not int or archive_lag <= block or archive_lag % block
                or at < archive_lag or at % block):
            raise ValueError('Use a fork with a trained archive at a whole lag longer than one block')
        if start >= at and (start - at) // block % 2:
            return start - archive_lag
    return max(0, start - block)


def schedule(total, block, imitation_lr_scale=1., scratch_style=0., lane=None,
             scratch_hazard='none', imitation_hazard='none', scratch_gae=.8, imitation_gae=.8,
             scratch_milestones='none', imitation_milestones='none', scratch_routes=False, imitation_routes=False,
             scratch_ice=0., imitation_ice=0., scratch_pump_gae=False, imitation_pump_gae=False,
             scratch_main_credit=None, imitation_main_credit=None, *, at=0, archive_lag=0, runner_barrier=0.,
             past_corp_temperature=1., terminal_mix=None, critic_share=1., separate_value_context=False,
             latent_fork=None, depth_fork=None, relation_fork=None, memory_credit=None,
             eval_every=DEFAULT_EVAL_EVERY):
    """Freeze the curriculum and opponent before observing any game results."""
    if total % block:
        raise ValueError('Use complete training blocks')
    if type(eval_every) is not int or eval_every <= 0 or (eval_every != DEFAULT_EVAL_EVERY and eval_every % block):
        raise ValueError('--eval-every must be a positive multiple of the block size')
    forks = dict(latent_fork=latent_fork, depth_fork=depth_fork, relation_fork=relation_fork)
    fork_key, plan = expansion({k: v for k, v in forks.items() if v is not None})
    if memory_credit is not None and (memory_credit not in MEMORY_MODES or plan):
        raise ValueError('Use one memory credit arm on the original architecture')
    if plan or memory_credit:
        if (lane != 'scratch' or (plan and plan['at'] != at) or not 2 * block <= at < total or at % block
                or archive_lag or separate_value_context or critic_share != 1. or terminal_mix is not None
                or runner_barrier or past_corp_temperature != 1. or scratch_style or scratch_ice or scratch_routes
                or scratch_hazard != 'none' or scratch_milestones != 'none' or scratch_gae != .8
                or scratch_main_credit is not None or scratch_pump_gae):
            raise ValueError('Use a memory or architecture fork alone at a complete Scratch league boundary')
    if archive_lag and total < at + 2 * block:
        raise ValueError('Schedule at least one recent and one archived block')
    if not math.isfinite(imitation_lr_scale) or imitation_lr_scale <= 0:
        raise ValueError('Use a finite positive imitation learning rate scale')
    if not math.isfinite(scratch_style) or scratch_style < 0:
        raise ValueError('Use a finite nonnegative scratch style')
    barrier_setting(dict(runner_barrier=runner_barrier))
    critic_setting(dict(critic_share=critic_share))
    if type(separate_value_context) is not bool or (separate_value_context and (
            lane != 'scratch' or not 2 * block <= at < total or at % block
            or scratch_routes or imitation_routes or critic_share != 1.)):
        raise ValueError('Separate value context requires a Scratch fork with a prior snapshot, no routes and critic share 1')
    terminal_setting(dict(terminal_mix=terminal_mix))
    if (past_temperature(dict(past_corp_temperature=past_corp_temperature)) != 1.
            and (scratch_style or scratch_ice or imitation_ice)):
        raise ValueError('Do not mix frozen Corp temperature with other opponent interventions')
    if lane is not None and (lane not in LANES or (lane == 'scratch' and imitation_lr_scale != 1.)
                             or (lane == 'imitation' and scratch_style)):
        raise ValueError('Requested treatment does not apply to the selected lane')
    lanes = (lane,) if lane else LANES
    hazards = dict(scratch=scratch_hazard, imitation=imitation_hazard)
    if any(mode not in MODES or (key not in lanes and mode != 'none') for key, mode in hazards.items()):
        raise ValueError('Invalid hazard mode or learner')
    milestones = dict(scratch=scratch_milestones, imitation=imitation_milestones)
    if any(mode not in MODES or (mode != 'none' and (key not in lanes or hazards[key] != 'none'))
           for key, mode in milestones.items()):
        raise ValueError('Invalid milestone mode or learner, or incompatible hazard treatment')
    routes = dict(scratch=scratch_routes, imitation=imitation_routes)
    ice = dict(scratch=scratch_ice, imitation=imitation_ice)
    for key, amount in ice.items():
        if (not math.isfinite(amount) or amount < 0 or (amount and key == 'scratch' and scratch_style)
                or (key not in lanes and (amount or routes[key]))):
            raise ValueError('Invalid learner, ICE placement scale or simultaneous opponent styles')
    gae = dict(scratch=scratch_gae, imitation=imitation_gae)
    if any(not 0 <= value <= 1 or (key not in lanes and value != .8) for key, value in gae.items()):
        raise ValueError('Invalid actor GAE or learner')
    blends = dict(scratch=scratch_main_credit, imitation=imitation_main_credit)
    pumps = dict(scratch=scratch_pump_gae, imitation=imitation_pump_gae)
    if any(type(flag) is not bool or (flag and key not in lanes) for key, flag in pumps.items()):
        raise ValueError('Invalid pump GAE or learner')
    if any(v is not None and (type(v) not in (float, int) or not 0 <= v <= 1 or key not in lanes or pumps[key])
           for key, v in blends.items()):
        raise ValueError('Invalid main-action credit, pump credit conflict or learner')
    for start in range(0, total, block):
        end = start + block
        # Preserve the original absolute checkpoints unless the new run opts
        # into a regular interval measured from its own starting weights.
        evaluate = end == 4096 or end % DEFAULT_EVAL_EVERY == 0
        if eval_every != DEFAULT_EVAL_EVERY and start >= at:
            evaluate = (end - at) % eval_every == 0
        for lane in lanes:
            # A separate random start and the actual pretrained policy have
            # different safe step sizes. Keep all environment draws matched.
            rate = .00012 if lane == 'scratch' else .000008 * imitation_lr_scale
            step = dict(lane=lane, start=start, end=end,
                        curriculum=.5 if start < 4096 else .2 if start < 16384 else .1,
                        past=expected_past(start, block, at, archive_lag),
                        lr=rate * (1 + start / 16384) ** -.5,
                        evaluate=evaluate or end == total)
            if past_corp_temperature != 1. and step['past']:
                step['past_corp_temperature'] = past_corp_temperature
            if scratch_style and lane == 'scratch' and step['past']:
                step['past_style'] = scratch_style
            if separate_value_context and start >= at:
                step['separate_value_context'] = True
            if memory_credit and start >= at:
                step['memory_credit'] = memory_credit
            if plan and start >= at:
                step[fork_key] = plan
            if routes[lane]:
                step['route_features'] = True
            if ice[lane] and step['past']:
                step['past_ice_style'] = ice[lane]
            if hazards[lane] != 'none':
                step['hazard'] = hazards[lane]
            if milestones[lane] != 'none':
                step['milestones'] = milestones[lane]
            if gae[lane] != .8:
                step['gae'] = gae[lane]
            if pumps[lane]:
                step['pump_gae'] = True
            if blends[lane] is not None:
                step['main_credit'] = blends[lane]
            if runner_barrier:
                step['runner_barrier'] = runner_barrier
            if critic_share != 1.:
                step['critic_share'] = critic_share
            if terminal_mix is not None:
                step['terminal_mix'] = terminal_mix
            yield step


def anchor(parent, at, block, fixed, spec, *, new_rival=False):
    """Pin the actual starting and lagged policies for a new paired experiment."""
    if at < 2 * block or at % block:
        raise ValueError('Branch at a complete league boundary with a prior snapshot')
    manifest = parent / 'experiment.json'
    origin = json.loads(manifest.read_text(encoding='utf8'))['fixed']
    if any(origin[k] != fixed[k] for k in ('imitation', 'config')):
        raise ValueError('Mismatched starting weights or architecture')
    if fixed.get('separate_value_context') and (
            spec['version'] != 2 or 'profile' in spec or fixed.get('lane') != 'scratch'
            or origin.get('separate_value_context') or origin.get('scratch_routes') or critic_setting(origin) != 1.
            or any(origin['config'].get(k) for k in ('route_features', 'action_attention', 'separate_value_context'))):
        raise ValueError('Separate value context requires a full v2 parent with shared context and no routes')
    if new_rival != (origin['rival'] != fixed['rival']):
        raise ValueError('Use --new-rival exactly when changing the parent evaluation rival')
    if origin.get('lane') and origin['lane'] != fixed.get('lane'):
        raise ValueError('Single-lane parent cannot supply the requested lanes')
    lanes = (origin['lane'],) if origin.get('lane') else LANES
    result = dict(games=at, parent=digest(manifest), source=origin['source'])
    if new_rival:
        result['parent_rival'] = origin['rival']
    for kind, end in [('models', at), ('past', at - block)]:
        hashes, assignments = {}, None
        for lane in lanes:
            file = parent / f'{lane}-{end:06d}.pt'
            record = json.loads(file.with_suffix('.json').read_text(encoding='utf8'))
            hashes[lane] = digest(file)
            if origin.get('ready_ms') is not None:
                dispatch = file.with_suffix('.dispatch.jsonl')
                if not dispatch.is_file() or digest(dispatch) != record.get('dispatch_sha256'):
                    raise ValueError(f'Invalid parent dispatch log for {file}')
                result.setdefault('dispatch', {}).setdefault(kind, {})[lane] = record['dispatch_sha256']
            if (record['sha256'] != hashes[lane] or record['lane'] != lane or record['start'] != end - block
                    or record['end'] != end or record['scheduled'] != block
                    or not 0 <= record['incomplete'] <= .005 * block):
                raise ValueError(f'Invalid parent block for {file}')
            if (not record['assignments'] or len(record['assignments']) * origin['games'] != block
                    or (assignments is not None and record['assignments'] != assignments)):
                raise ValueError('Unmatched training assignments in parent')
            assignments = record['assignments']
            _, state = load(file, spec, 'cpu')
            metadata = state['metadata']
            if (metadata.get('teacher_free') is not (lane == 'scratch') or metadata.get('games') != end
                    or state['config'] != fixed['config'] or not state.get('optimizer')):
                raise ValueError(f'Invalid optimizer or learner ancestry for {file}')
        result[kind] = hashes
        if new_rival and fixed['rival'] in hashes.values():
            raise ValueError('Reserve a new evaluation rival distinct from the starting and lagged learners')
    return result


def stats(lines, gae=None, pump_gae=False, main_credit=None, runner_barrier=0., past_corp_temperature=1.,
          terminal_mix=None, critic_share=1., memory_credit=None):
    records = [json.loads(line) for line in lines if line.startswith('{')]
    games = [row for row in records if 'ordinary_finishes' in row]
    reports = [row['ppo'] for row in records if 'ppo' in row]
    if not games or not reports or 'peak_MiB' not in records[-1]:
        raise RuntimeError('Malformed training log')
    try:
        check_temperature(records, past_corp_temperature)
        exploration = barrier_log(records, runner_barrier)
        critic_log(records, critic_share)
        memory_log(records, memory_credit)
        targets = terminal_log(records, terminal_mix)
    except ValueError as exc:
        raise RuntimeError(str(exc)) from exc
    # Old logs predate these diagnostics. New invocations always pass gae.
    if gae is not None and any(g.get('actor_gae') != gae or g.get('value_lambda') != .95 for g in games):
        raise RuntimeError('Unexpected actor or critic credit horizon')
    rms = [g['advantage_rms'] for g in games if 'advantage_rms' in g]
    if (gae is not None or rms) and len(rms) != len(games):
        raise RuntimeError('Missing advantage summary')
    pumps = [g['pump_advantage'] for g in games if 'pump_advantage' in g]
    if (any(g.get('pump_gae', False) is not pump_gae for g in games)
            or len(pumps) != (len(games) if pump_gae else 0)
            or any(set(summary) != {'eligible', 'other'} for summary in pumps)):
        raise RuntimeError('Unexpected pump credit setting or missing Runner diagnostics')
    summaries = [g['main_advantage'] for g in games if 'main_advantage' in g]
    if (any(g.get('main_credit') != main_credit for g in games)
            or len(summaries) != (len(games) if main_credit is not None else 0)
            or any(set(s) != {'corp', 'runner'} or any(set(x) != {'main', 'other'} for x in s.values())
                   for s in summaries)):
        raise RuntimeError('Unexpected main-action credit setting or missing diagnostics')
    scheduled = sum(g['scheduled'] for g in games)
    ordinary = sum((Counter(g['ordinary_finishes']) for g in games), Counter())
    by_pilot = sum((Counter(g['ordinary_by_pilot']) for g in games), Counter())
    learner = sum((Counter(g['learner']) for g in games), Counter())
    # One observation count per rollout, independent of the number of PPO epochs.
    steps = sum(g['neural_steps'] for g in (r['arena'] for r in records if 'arena' in r))
    return dict(scheduled=scheduled, assignments=[g['schedule'] for g in games],
                incomplete=scheduled-sum(g['completed'] for g in games),
                ordinary=dict(ordinary), exercises=sum(g['practice'] for g in games),
                all_neural_steps=steps, learner_steps=dict(learner), ordinary_by_pilot=dict(by_pilot),
                seconds=records[-1]['seconds'], peak_MiB=records[-1]['peak_MiB'],
                max_kl=max(r['behavior_kl'] for r in reports), last=reports[-1],
                **(dict(advantage_rms=rms) if rms else {}),
                **(dict(runner_exploration=exploration) if exploration else {}),
                **(dict(main_advantage=summaries) if summaries else {}),
                **(dict(critic=targets) if targets else {}),
                **(dict(pump_advantage=pumps) if pumps else {}))


def sha(data):
    return hashlib.sha256(data).hexdigest()


def window(experiment, lane, end, count):
    fixed = experiment['fixed']
    steps = [s for s in experiment['steps'] if s['lane'] == lane]
    if lane not in LANES or fixed.get('lane', lane) != lane or not steps or count < 1:
        raise ValueError('Expected a single available lane and a positive checkpoint count')
    anchor = fixed.get('anchor', {})
    origin = anchor.get('games', 0)
    hashes = [fixed['source'], fixed['imitation'], fixed['rival']]
    if anchor:
        hashes.extend([anchor['source'], anchor['parent'], anchor['models'][lane], anchor['past'][lane]])
    if not all(re.fullmatch('[0-9a-f]{64}', h) for h in hashes):
        raise ValueError('Missing source or ancestry fingerprint')
    # fixed.games is the rollout size. Infer the promotion interval from the plan.
    block = steps[0]['end'] - steps[0]['start']
    if (block < 1 or fixed['games'] < 1 or block % fixed['games'] or origin % block
            or end % block or end - count * block < origin):
        raise ValueError('Expected a complete window on scale block boundaries')
    for i, s in enumerate(steps):
        start = origin + i * block
        if s['start'] != start or s['end'] != start + block or s['past'] != expected_past(
                start, block, origin, fixed.get('archive_lag', 0)):
            raise ValueError('Noncontiguous scale lane or incorrect lagged opponent')
    stop = (end - origin) // block
    if stop > len(steps):
        raise ValueError('Endpoint outside experiment')
    return steps[stop - count:stop]


def assignments(fixed, step):
    # Recreate only the public scale schedule. This never instantiates a game.
    args = argparse.Namespace(start=step['start'], games=fixed['games'],
                              seed=fixed.get('training_seed', 17), matched=True,
                              deals=fixed['training'], curriculum=step['curriculum'],
                              opponent='league' if step['past'] else 'self')
    return [sha(json.dumps(rollout_jobs(args, i, None), sort_keys=True).encode())
            for i in range((step['end'] - step['start']) // args.games)]


def verified_block(path, fixed, step, previous):
    """Validate a complete scale checkpoint, its sidecars and the actual optimizer history."""
    import torch
    metrics_bytes = path.with_suffix('.json').read_bytes()
    metrics = json.loads(metrics_bytes)
    name = metrics['log']
    if not re.fullmatch(re.escape(path.stem) + r'\.[0-9]+\.log', name):
        raise ValueError(f'Unexpected log name for {path}')
    log = path.with_name(name).read_bytes()
    lines = log.decode().splitlines()
    barrier = barrier_setting(fixed)
    share = critic_setting(fixed)
    if metrics.get('separate_value_context', False) is not step.get('separate_value_context', False):
        raise ValueError(f'Unexpected value context for {path}')
    if any(critic_setting(r) != share for r in (step, metrics)):
        raise ValueError(f'Unexpected critic gradient share for {path}')
    if any(barrier_setting(r) != barrier for r in (step, metrics)):
        raise ValueError(f'Unexpected Runner barrier for {path}')
    mix = terminal_setting(fixed)
    if any(terminal_setting(row) != mix for row in (step, metrics)):
        raise ValueError(f'Unexpected terminal mixture for {path}')
    expected_temp = past_temperature(fixed) if step['past'] else 1.
    if any(past_temperature(row) != expected_temp for row in (step, metrics)):
        raise ValueError(f'Unexpected frozen Corp temperature for {path}')
    summary = stats(lines, step.get('gae', .8), step.get('pump_gae', False), step.get('main_credit'),
                    barrier, expected_temp, mix, share)
    block = step['end'] - step['start']
    if (any(metrics.get(k) != v for k, v in {**step, **summary}.items())
            or summary['scheduled'] != block or not 0 <= summary['incomplete'] <= .005 * block
            or assignments(fixed, step) != summary['assignments']):
        raise ValueError(f'Unverified training metrics or assignments for {path}')
    info = dict(checkpoint=path.name, games=step['end'], sha256=metrics['sha256'],
                metrics_sha256=sha(metrics_bytes), log_sha256=sha(log))
    if 'archive_lag' in fixed:
        _, expected = archive_opponent(path.parent, fixed, step)
        if metrics.get('past_sha256') != expected:
            raise ValueError(f'Wrong frozen opponent for {path}')
        info.update(past=step['past'], past_sha256=expected)
    if fixed.get('ready_ms') is not None:
        info['dispatch_sha256'] = digest(path.with_suffix('.dispatch.jsonl'))
        if info['dispatch_sha256'] != metrics.get('dispatch_sha256'):
            raise ValueError(f'Dispatch digest mismatch for {path}')
    raw = path.read_bytes()
    if sha(raw) != info['sha256']:
        raise ValueError(f'Checkpoint digest mismatch for {path}')
    state = torch.load(io.BytesIO(raw), map_location='cpu', weights_only=True)
    metadata = state['metadata']
    start = fixed.get('anchor', {}).get('games', 0)
    progress = dict(initial=fixed['progress'], fade=start + fixed['fade'], start=start)
    if (state['config'] != checkpoint_config(fixed, step)
            or memory_setting(metadata) != memory_setting(step)
            or expansion(metadata) != expansion(step)
            or metadata.get('teacher_free') is not (step['lane'] == 'scratch')
            or metadata.get('games') != step['end'] or not state.get('optimizer')
            or past_temperature(metadata) != expected_temp
            or 'average' in metadata or metadata.get('inference_only')
            or metadata.get('progress_schedule') != progress or metadata.get('belief_mode') != 'shared'
            or (step.get('past_style') and not metadata.get('used_past_style'))
            or (step.get('past_ice_style') and not metadata.get('used_past_ice_style'))
            or metadata.get('pump_gae', False) is not step.get('pump_gae', False)
            or barrier_setting(metadata) != barrier or (barrier and metadata.get('used_runner_barrier') is not True)
            or critic_setting(metadata) != share or (share != 1. and metadata.get('used_critic_share') is not True)
            or terminal_setting(metadata) != mix or (mix and metadata.get('used_terminal_mix') is not True)
            or metadata.get('main_credit') != step.get('main_credit')):
        raise ValueError(f'Unexpected learner ancestry for {path}')
    records = [json.loads(line) for line in lines if line.startswith('{')]
    prior = records[0]['prior_choices']
    choices = sum(r['ppo']['choices'] for r in records if 'ppo' in r)
    if ([r for r in records if 'teacher_free' in r] != [dict(metadata, games=step['start'])]
            or choices <= 0 or state['step'] != prior + choices
            or (previous is not None and prior != previous)):
        raise ValueError(f'Inconsistent learner history for {path}')
    info['step'] = state['step']
    return state, info


def archive_inputs(parent, fixed, steps, spec=None):
    """Pin only scheduled, same-lane snapshots. The archive is never an evaluation field."""
    parent = Path(parent).resolve()
    manifest = parent / 'experiment.json'
    origin_plan = json.loads(manifest.read_bytes())
    origin, start = origin_plan['fixed'], fixed['anchor']
    at, lag = start['games'], fixed['archive_lag']
    if (digest(manifest) != start['parent'] or origin['source'] != start['source']
            or any(origin[k] != fixed[k] for k in ('imitation', 'config'))
            or origin['rival'] != start.get('parent_rival', fixed['rival'])
            or (origin.get('lane') and origin['lane'] != fixed.get('lane'))):
        raise ValueError('Archive must be part of the pinned parent study')
    lanes = (fixed['lane'],) if fixed.get('lane') else LANES
    if not steps or type(lag) is not int or lag <= 0:
        raise ValueError('Missing archive schedule or invalid lag')
    block = steps[0]['end'] - at
    if block <= 0 or steps[-1]['end'] < at + 2 * block:
        raise ValueError('Missing recent and historical blocks')
    expected = [(lane, n, n + block, expected_past(n, block, at, lag))
                for n in range(at, steps[-1]['end'], block) for lane in lanes]
    if [(s['lane'], s['start'], s['end'], s['past']) for s in steps] != expected:
        raise ValueError('Incorrect alternating archive schedule')
    # Also verify the initial models and the ordinary lag used in block one.
    ends = sorted({at, *(s['past'] for s in steps if s['past'] <= at)})
    excluded = {fixed['imitation'], fixed['rival'], origin['rival'], origin.get('anchor', {}).get('parent_rival')}
    pins, histories = {}, {}
    net = None
    for end in ends:
        for lane in lanes:
            file = parent / f'{lane}-{end:06d}.pt'
            previous, = window(origin_plan, lane, end, 1)
            if previous['start'] != end - block:
                raise ValueError('Parent and archive block sizes differ')
            prior = pins.get(f'{lane}-{end - block:06d}.pt', {}).get('step')
            state, info = verified_block(file, origin, previous, prior)
            if spec is None:
                spec = state['schema']
            if spec.get('version') != 2 or 'profile' in spec:
                raise ValueError('Archive opponents require full v2 observations')
            if net is None:
                net = Policy(spec, **fixed['config'])
            history = {k: v for k, v in state['metadata'].items() if k != 'games'}
            if (state['schema'] != spec or state['catalog_hash'] != net.catalog_hash
                    or state['config'] != fixed['config'] or info['sha256'] in excluded
                    or histories.setdefault(lane, history) != history):
                raise ValueError(f'Incompatible, repeated or reserved archive checkpoint {file}')
            net.load_state_dict(state['model'], strict=True)
            if end in (at, at - block):
                kind = 'models' if end == at else 'past'
                dispatch = start.get('dispatch', {}).get(kind, {}).get(lane)
                if info['sha256'] != start[kind][lane] or dispatch != info.get('dispatch_sha256'):
                    raise ValueError(f'Archive differs from anchor {file}')
            excluded.add(info['sha256'])
            pins[file.name] = info
    return dict(directory=str(parent), inputs=pins, catalog_hash=net.catalog_hash,
                schema_sha256=sha(json.dumps(spec, sort_keys=True).encode()))


def validate_archive(plan, spec=None):
    fixed = plan['fixed']
    if 'archive' in fixed or 'archive_lag' in fixed:
        pins = fixed.get('archive', {})
        if ('archive_lag' not in fixed or not pins.get('directory')
                or pins != archive_inputs(pins['directory'], fixed, plan['steps'], spec)):
            raise ValueError('Archive provenance or checkpoint hashes changed')


def archive_opponent(root, fixed, step):
    """Resolve and recheck the actual frozen input at a training or reporting boundary."""
    start, end = step['start'], step['past']
    block, lane = step['end'] - start, step['lane']
    anchor = fixed['anchor']
    at = anchor['games']
    if (end != expected_past(start, block, at, fixed['archive_lag'])
            or start < at or (start - at) % block):
        raise ValueError('Wrong archive opponent age')
    name = f'{lane}-{end:06d}.pt'
    if end <= at:
        archive = fixed['archive']
        file = Path(archive['directory']) / name
        pin = archive['inputs'][name]
        metrics = file.with_suffix('.json').read_bytes()
        if (digest(file.parent / 'experiment.json') != anchor['parent']
                or sha(metrics) != pin['metrics_sha256']
                or digest(file.with_name(json.loads(metrics)['log'])) != pin['log_sha256']
                or ('dispatch_sha256' in pin and digest(file.with_suffix('.dispatch.jsonl')) != pin['dispatch_sha256'])):
            raise ValueError(f'Changed archive sidecar for {file}')
    else:
        file = root / name
        pin = json.loads(file.with_suffix('.json').read_bytes())
        if (pin['lane'] != lane or pin['start'] != end-block or pin['end'] != end
                or pin['scheduled'] != block or not 0 <= pin['incomplete'] <= .005 * block
                or (fixed.get('ready_ms') is not None
                    and digest(file.with_suffix('.dispatch.jsonl')) != pin['dispatch_sha256'])):
            raise ValueError(f'Invalid fork opponent {file}')
    if digest(file) != pin['sha256'] or pin['sha256'] in (fixed['rival'], fixed['imitation']):
        raise ValueError(f'Changed or reserved frozen opponent {file}')
    return file, pin['sha256']


def run(args):
    root = args.directory.resolve()
    if bool(args.from_run) != bool(args.at) or (args.from_run and args.from_run.resolve() == root):
        raise ValueError('Branch with --from-run and --at into a separate directory')
    if args.ready_ms is not None and (not math.isfinite(args.ready_ms) or args.ready_ms < 0
                                      or min(args.workers, args.parallel, args.games) < 2 or args.groups != 1):
        raise ValueError('Ready dispatch requires a nonnegative finite wait and multiple workers in one group')
    if args.registration_prefix and not args.binary:
        raise ValueError('--registration-prefix requires --binary')
    if args.new_rival and not args.from_run:
        raise ValueError('Use --new-rival only when branching from a parent study')
    if args.archive_lag and not args.from_run:
        raise ValueError('An archive comparison requires --from-run and --at')
    if args.initial_panels and (not args.at or args.initial_panels.resolve() == root):
        raise ValueError('Reuse initial panels only from a separate study at the same anchor')
    if args.at >= (args.until or args.total):
        raise ValueError('Schedule at least one new paired block')
    if not math.isfinite(args.temperature) or args.temperature <= 0:
        raise ValueError('Use a positive evaluation temperature')
    if args.block % args.games:
        raise ValueError('The block size must be a multiple of games per update')
    if args.until and (args.until > args.total or args.until % args.block):
        raise ValueError('Stop only on a block boundary within the planned schedule')
    lanes = (args.lane,) if args.lane else LANES
    if args.memory_credit and (not args.from_run or args.progress or args.ready_ms is not None
                               or not args.deterministic or args.batch % 32):
        raise ValueError('Use deterministic synchronous memory forks with an anchor and a batch divisible by 32')
    fork = {}
    if args.fork_latents or args.fork_depth or args.fork_relation:
        if (not args.from_run or args.lane != 'scratch' or args.progress
                or args.ready_ms is not None or not args.deterministic):
            raise ValueError('Use a synchronous deterministic Scratch fork from a parent without shaping')
        parent = digest(args.from_run / f'scratch-{args.at:06d}.pt')
        if args.fork_relation:
            fork['relation_fork'] = dict(mode=args.fork_relation, seed=args.training_seed,
                                         at=args.at, parent=parent)
        elif args.fork_depth:
            fork['depth_fork'] = dict(depth=5, layout=args.fork_depth, seed=args.training_seed,
                                      at=args.at, parent=parent)
        else:
            fork['latent_fork'] = dict(tokens=args.fork_latents, fraction=args.split_fraction,
                                       seed=args.split_seed, at=args.at, parent=parent)
    plan = schedule(args.total, args.block, args.imitation_lr_scale, args.scratch_style, args.lane,
                    args.scratch_hazard, args.imitation_hazard, args.scratch_gae, args.imitation_gae,
                    args.scratch_milestones, args.imitation_milestones, args.scratch_routes, args.imitation_routes,
                    args.scratch_ice, args.imitation_ice, args.scratch_pump_gae, args.imitation_pump_gae,
                    args.scratch_main_credit, args.imitation_main_credit,
                    at=args.at, archive_lag=args.archive_lag, runner_barrier=args.runner_barrier,
                    past_corp_temperature=args.past_corp_temperature, terminal_mix=args.terminal_mix,
                    critic_share=args.critic_share, separate_value_context=args.separate_value_context,
                    memory_credit=args.memory_credit, eval_every=args.eval_every, **fork)
    steps = [s for s in plan if s['start'] >= args.at]
    if args.scratch_width and (
            args.lane != 'scratch' or args.from_run or args.progress or not args.ordinary_beliefs
            or not args.deterministic or args.ready_ms is not None or args.groups != 1 or args.batch % 16
            or steps != list(schedule(args.total, args.block, lane='scratch', eval_every=args.eval_every))):
        raise ValueError('Use a fresh, deterministic Scratch width with ordinary beliefs and no other treatment')
    if args.past_corp_temperature != 1. and not any('past_corp_temperature' in step for step in steps):
        raise ValueError('Temperature requires scheduled games with a frozen Corp opponent')
    if args.scratch_style and not any('past_style' in step for step in steps):
        raise ValueError('Schedule at least one block against a frozen Scratch opponent')
    if (args.scratch_ice or args.imitation_ice) and not any('past_ice_style' in step for step in steps):
        raise ValueError('ICE diversity requires a league block with a trained frozen opponent')
    seed = args.imitation.resolve()
    rival = args.rival.resolve()
    import torch
    spec = schema(2, args.runtime)
    width = None
    if args.scratch_width:
        from width_start import WidthStart
        # Retain the imitation file fingerprint only. It contributes no tensors or config.
        width = WidthStart(spec, args.scratch_width, args.training_seed)
        cfg = width.net.config
    else:
        init = torch.load(seed, map_location='cpu', weights_only=True, mmap=True)
        if (init['schema']['version'] != 2 or init['metadata'].get('teacher_free') is not False
                or init['metadata'].get('games') or not init['config'].get('mechanics')):
            raise ValueError('Start imitation from supervised v2 weights with the effect head')
        cfg = init['config']
        load(seed, spec, 'cpu')
    load(rival, spec, 'cpu')
    fixed = dict(source=sources(), imitation=digest(seed), rival=digest(rival), config=cfg,
                 training=args.deals, games=args.games, workers=args.workers, parallel=args.parallel,
                 evaluation=args.eval_games, runtime=runtime_identity(args.runtime), groups=args.groups, binary=args.binary,
                 bf16=args.bf16, batch=args.batch, bucket=args.bucket, cuda_graphs=args.cuda_graphs,
                 headless=args.headless, persistent=args.persistent, progress=args.progress,
                 fade=args.fade, ordinary_beliefs=args.ordinary_beliefs, deterministic=args.deterministic,
                 temperature=args.temperature)
    if args.training_seed != 17:
        fixed['training_seed'] = args.training_seed
    if width:
        fixed['width_start'] = width.pin
    if args.eval_every != DEFAULT_EVAL_EVERY:
        fixed['eval_every'] = args.eval_every
    if args.lane:
        fixed['lane'] = args.lane
    if args.resident:
        fixed['resident'] = True
    if args.registration_prefix:
        fixed['registration_prefix'] = True
    if args.ready_ms is not None:
        fixed['ready_ms'] = args.ready_ms
    if args.imitation_lr_scale != 1.:
        fixed['imitation_lr_scale'] = args.imitation_lr_scale
    if args.scratch_style:
        fixed['scratch_style'] = args.scratch_style
    if args.past_corp_temperature != 1.:
        fixed['past_corp_temperature'] = args.past_corp_temperature
    if args.runner_barrier:
        fixed['runner_barrier'] = args.runner_barrier
    if args.memory_credit:
        fixed['memory_credit'] = args.memory_credit
    if args.separate_value_context:
        fixed['separate_value_context'] = True
    if args.critic_share != 1.:
        fixed['critic_share'] = args.critic_share
    if args.terminal_mix is not None:
        if args.progress:
            raise ValueError('Use terminal critic targets separately from shaping')
        fixed['terminal_mix'] = args.terminal_mix
    for lane in lanes:
        for key in (lane + '_hazard', lane + '_milestones'):
            if getattr(args, key) != 'none':
                fixed[key] = getattr(args, key)
        for key in (lane + '_routes', lane + '_ice', lane + '_pump_gae'):
            if getattr(args, key):
                fixed[key] = getattr(args, key)
        key = lane + '_main_credit'
        if getattr(args, key) is not None:
            if args.progress != 0.:
                raise ValueError('Use main-action credit separately from shaping')
            fixed[key] = getattr(args, key)
        key = lane + '_gae'
        if getattr(args, key) != .8:
            fixed[key] = getattr(args, key)
    if args.from_run:
        fixed['anchor'] = anchor(args.from_run, args.at, args.block, fixed, spec, new_rival=args.new_rival)
    if args.memory_credit:
        checkpoint_config(fixed, steps[0])
    if fork:
        fixed.update(fork)
        if expansion(fork)[1]['parent'] != fixed['anchor']['models']['scratch']:
            raise RuntimeError('Scratch parent changed during fork setup')
        checkpoint_config(fixed, steps[0])
    if args.archive_lag:
        fixed['archive_lag'] = args.archive_lag
        fixed['archive'] = archive_inputs(args.from_run, fixed, steps, spec)
    engine = ['--runtime', args.runtime, '--groups', args.groups]
    if args.binary:
        engine.append('--binary')
    if args.headless:
        engine.append('--headless')
    if args.deterministic:
        engine.append('--deterministic')
    if fixed['rival'] == fixed['imitation']:
        raise ValueError('Reserve a separate evaluation opponent')
    root.mkdir(parents=True, exist_ok=True)
    path = root / 'experiment.json'
    initial = root / 'scratch-000000.pt'
    if path.exists():
        old = json.loads(path.read_text(encoding='utf8'))
        if old['fixed'] != fixed or old['steps'] != steps:
            raise RuntimeError('Experiment configuration changed. Use a fresh directory.')
        if width:
            width.install(initial, old['fixed']['width_start'])
    else:
        if width:
            if any(root.glob('scratch-*.json')):
                raise ValueError('Missing original width study manifest')
            width.install(initial, fixed['width_start'])
        with path.open('x', encoding='utf8') as f:
            json.dump(dict(fixed=fixed, steps=steps), f, indent=2)

    def checkpoint(lane, end):
        return root / f'{lane}-{end:06d}.pt'

    def verify_inputs():
        if runtime_identity(args.runtime) != fixed['runtime']:
            raise RuntimeError('Simulator changed since launch')
        if sources() != fixed['source'] or digest(seed) != fixed['imitation'] or digest(rival) != fixed['rival']:
            raise RuntimeError('Inputs changed since launch')

    def verified(lane, end):
        if args.from_run and end <= args.at:
            file = args.from_run / f'{lane}-{end:06d}.pt'
            kind = 'models' if end == args.at else 'past'
            if end not in (args.at, args.at - args.block) or digest(file) != fixed['anchor'][kind][lane]:
                raise RuntimeError(f'Parent checkpoint changed: {file}')
            if 'dispatch' in fixed['anchor']:
                if digest(file.with_suffix('.dispatch.jsonl')) != fixed['anchor']['dispatch'][kind][lane]:
                    raise RuntimeError(f'Parent dispatch log changed: {file}')
            return file
        file = checkpoint(lane, end)
        metrics = json.loads(file.with_suffix('.json').read_text(encoding='utf8'))
        if digest(file) != metrics['sha256']:
            raise RuntimeError(f'Checkpoint changed: {file}')
        if args.ready_ms is not None and digest(file.with_suffix('.dispatch.jsonl')) != metrics['dispatch_sha256']:
            raise RuntimeError(f'Dispatch log changed: {file}')
        return file

    def invoke(script, options, log):
        verify_inputs()
        cmd = [sys.executable, '-B', '-u', str(HERE / script), *map(str, options)]
        print(json.dumps(dict(time=time.time(), log=str(log), command=cmd)), flush=True)
        with log.open('x', encoding='utf8') as out:
            subprocess.run(cmd, stdout=out, stderr=subprocess.STDOUT, check=True)
        verify_inputs()

    def panel(lane, end, file):
        summary = root / f'{lane}-{end:06d}-dev.json'
        if summary.exists():
            return
        folder = root / f'{lane}-{end:06d}-panel-{time.time_ns()}'
        reuse = args.initial_panels and end == args.at
        if reuse:
            verify_inputs()
            report = initial_panel(args.initial_panels, folder, fixed, lane, digest(file))
        else:
            invoke('panel.py', [folder, '--checkpoint', file, '--past', rival,
                                '--games', args.eval_games, '--deals', args.deals + '-development',
                                '--workers', args.workers, '--parallel', args.parallel,
                                '--sample', '--selective', '--profile', *engine,
                                '--temperature', args.temperature,
                                '--control-cache', args.control_cache or root / 'controls'], folder.with_suffix('.log'))
            report = json.loads((folder / 'report.json').read_text(encoding='utf8'))
        overview = dict(lane=lane, end=end, report=folder.name, seats={
            side: dict(hard=seat['by_opponent']['hard'], transfer=seat['transfer'])
            for side, seat in report['seats'].items()})
        if report.get('capped_nonwins'):
            overview['capped_nonwins'] = report['capped_nonwins']
        if reuse:
            overview['initial_from'] = str(args.initial_panels.resolve())
        with summary.open('x', encoding='utf8') as f:
            json.dump(overview, f, indent=2, allow_nan=False)
        print(json.dumps(overview), flush=True)

    if not args.at and 'scratch' in lanes and not width:
        # Save the actual random initialization, before even one gradient.
        if not initial.exists():
            torch.manual_seed(args.training_seed)
            model = Policy(spec, **cfg)
            save(initial, model, torch.optim.AdamW(model.parameters()), 0, teacher_free=True, games=0)
        initial_state = torch.load(initial, map_location='cpu', weights_only=True)
        if initial_state['step'] != 0 or not initial_state['metadata']['teacher_free']:
            raise ValueError('Expected a random initial policy')
    for lane in lanes:
        # Never combine measurements from the old runtime with new ones.
        model_file = verified(lane, args.at) if args.at else (initial if lane == 'scratch' else seed)
        panel(lane, args.at, model_file)
    if args.archive_lag:
        previous = {lane: fixed['archive']['inputs'][checkpoint(lane, args.at).name]['step'] for lane in lanes}
        catalogs = {lane: (Policy(spec, **dict(cfg, route_features=True)).catalog_hash
                           if fixed.get(lane + '_routes') else init['catalog_hash']) for lane in lanes}
    for step in steps:
        lane, start, end = step['lane'], step['start'], step['end']
        if args.until and end > args.until:
            break
        output = checkpoint(lane, end)
        metrics = output.with_suffix('.json')
        resumed = metrics.exists()
        if not resumed:
            # Leave interrupted runs intact. A retry replays a whole block from
            # the last verified checkpoint, never from an uncertain partial one.
            attempt = str(time.time_ns())
            temp = output.with_suffix('.' + attempt + '.pt')
            log = temp.with_suffix('.log')
            train = ['ppo', '--output', temp, '--games', args.games, '--iterations', args.block // args.games,
                     '--pool', 'varied', '--curriculum', step['curriculum'], '--deals', args.deals,
                     '--start', start, '--seed', args.training_seed, '--matched', '--profile', '--beliefs', '--selective',
                     '--width', cfg['width'], '--depth', cfg['depth'], '--workers', args.workers,
                     '--parallel', args.parallel, '--batch', args.batch, '--lr', step['lr'], '--entropy', .003,
                     '--gae', step.get('gae', .8), '--value-lambda', .95, '--kl-penalty', .2, *engine]
            if args.bf16:
                train.append('--bf16')
            if args.cuda_graphs:
                train.append('--cuda-graphs')
            if args.resident:
                train.append('--resident')
            if args.registration_prefix:
                train.append('--registration-prefix')
            if args.ready_ms is not None:
                train += ['--ready-ms', args.ready_ms]
            if args.bucket:
                train.append('--bucket')
            if args.persistent:
                train.append('--persistent')
            if args.ordinary_beliefs:
                train.append('--ordinary-beliefs')
            for treatment in ('hazard', 'milestones'):
                if treatment in step:
                    train += ['--' + treatment, step[treatment]]
            if 'memory_credit' in step:
                train += ['--memory-credit', step['memory_credit'], '--length', 32]
            if step.get('separate_value_context'):
                train.append('--separate-value-context')
            fork_key, treatment = expansion(step)
            if treatment:
                train += ['--' + fork_key.replace('_', '-'), json.dumps(treatment, sort_keys=True)]
            if step.get('route_features'):
                train.append('--route-features')
            if 'main_credit' in step:
                train += ['--main-credit', step['main_credit']]
            if step.get('pump_gae'):
                train.append('--pump-gae')
            if 'runner_barrier' in step:
                train += ['--runner-barrier', step['runner_barrier']]
            if 'critic_share' in step:
                train += ['--critic-share', step['critic_share']]
            if 'terminal_mix' in step:
                train += ['--terminal-mix', step['terminal_mix']]
            # The fade is relative to this experiment's starting weights.
            train += ['--progress', args.progress, '--progress-start', args.at, '--fade', args.at + args.fade]
            if lane == 'scratch':
                train.append('--teacher-free')
            if start:
                train += ['--checkpoint', verified(lane, start)]
            else:
                train += ['--checkpoint', seed if lane == 'imitation' else initial, '--reset-optimizer']
            if step['past']:
                if args.archive_lag:
                    past_file, past_hash = archive_opponent(root, fixed, step)
                else:
                    past_file = verified(lane, step['past'])
                    if args.from_run:
                        past_hash = digest(past_file)
                train += ['--opponent', 'league', '--past', past_file]
                if 'past_corp_temperature' in step:
                    train += ['--past-corp-temperature', step['past_corp_temperature']]
                if 'past_style' in step:
                    train += ['--past-style', step['past_style']]
                if 'past_ice_style' in step:
                    train += ['--past-ice-style', step['past_ice_style']]
            if width:
                width.inputs(root, step)
            invoke('train.py', train, log)
            result = stats(log.read_text(encoding='utf8').splitlines(), step.get('gae', .8),
                           step.get('pump_gae', False), step.get('main_credit'), args.runner_barrier,
                           past_temperature(step), args.terminal_mix, args.critic_share, args.memory_credit)
            if width:
                result.update(width.inputs(root, step))
            if args.from_run:
                if digest(past_file) != past_hash:
                    raise RuntimeError(f'Frozen opponent changed during training: {past_file}')
                result['past_sha256'] = past_hash
            if result['scheduled'] != args.block or result['incomplete'] > .005 * args.block:
                raise RuntimeError(f'Investigate incomplete training games in {log}')
            state = torch.load(temp, map_location='cpu', weights_only=True)
            for treatment in ('hazard', 'milestones'):
                mode = step.get(treatment, 'none')
                if (state.get(treatment, {}).get('mode', 'none') != mode
                        or state['metadata'].get(treatment + '_mode', 'none') != mode
                        or result['last'].get(treatment, {}).get('mode', 'none') != mode):
                    raise RuntimeError(f'Unexpected {treatment} supervision mode')
            expected = checkpoint_config(fixed, step)
            if (state['metadata']['teacher_free'] != (lane == 'scratch') or
                    state['metadata']['games'] != end or state['config'] != expected or
                    memory_setting(state['metadata']) != memory_setting(step) or
                    expansion(state['metadata']) != expansion(step) or
                    state['metadata'].get('main_credit') != step.get('main_credit') or
                    terminal_setting(state['metadata']) != args.terminal_mix or
                    (args.terminal_mix and state['metadata'].get('used_terminal_mix') is not True) or
                    state['metadata'].get('pump_gae', False) is not step.get('pump_gae', False) or
                    past_temperature(state['metadata']) != past_temperature(step) or
                    barrier_setting(state['metadata']) != args.runner_barrier or
                    critic_setting(state['metadata']) != args.critic_share or
                    (args.critic_share != 1. and state['metadata'].get('used_critic_share') is not True) or
                    (args.runner_barrier and state['metadata'].get('used_runner_barrier') is not True) or
                    (step.get('past_ice_style') and not state['metadata'].get('used_past_ice_style'))):
                raise RuntimeError('Unexpected learner ancestry or training budget')
            del state
            if output.exists():
                raise FileExistsError(f'Unverified output already exists: {output}')
            if args.ready_ms is not None:
                dispatch = output.with_suffix('.dispatch.jsonl')
                if dispatch.exists():
                    raise FileExistsError(f'Unverified dispatch already exists: {dispatch}')
                temp.with_suffix('.dispatch.jsonl').rename(dispatch)
                result['dispatch_sha256'] = digest(dispatch)
            temp.rename(output)
            result.update(sha256=digest(output), log=log.name, **step)
            with metrics.open('x', encoding='utf8') as f:
                json.dump(result, f, indent=2, allow_nan=False)
            print(json.dumps(result), flush=True)
        verified(lane, end)
        if width:
            state, _ = verified_block(output, fixed, step, width.choices)
            width.verify(output, state, fixed, step)
            del state
        if resumed and (args.separate_value_context or fork or args.memory_credit):
            # A resumed block must already include the switched architecture.
            # Never accept a baseline and silently split it one block late.
            record = json.loads(metrics.read_bytes())
            state = torch.load(output, map_location='cpu', weights_only=True, mmap=True)
            if (record.get('separate_value_context', False) is not args.separate_value_context or state['schema'] != spec
                    or any(memory_setting(row) != args.memory_credit for row in (record, state['metadata']))
                    or expansion(record) != expansion(fork) or expansion(state['metadata']) != expansion(fork)
                    or state['config'] != checkpoint_config(fixed, step)
                    or state['metadata'].get('teacher_free') is not True or state['metadata'].get('games') != end
                    or not state.get('optimizer') or any(record.get(k) != v for k, v in step.items())):
                raise ValueError(f'Incompatible fork checkpoint {output}')
            del state
        if args.archive_lag:
            state, info = verified_block(output, fixed, step, previous[lane])
            expected = checkpoint_config(fixed, step)
            if state['schema'] != spec or state['config'] != expected or state['catalog_hash'] != catalogs[lane]:
                raise ValueError(f'Incompatible learner checkpoint {output}')
            previous[lane] = info['step']
            del state
        if lane == lanes[-1]:
            if len(lanes) == 2:
                left, right = [json.loads(checkpoint(s, end).with_suffix('.json').read_text(encoding='utf8'))
                               for s in lanes]
                if left['assignments'] != right['assignments']:
                    raise RuntimeError('Training schedules differ between lanes')
            if step['evaluate']:
                # Evaluation never supplies gradients, opponent choices or
                # checkpoint selection to the predeclared training schedule.
                for s in lanes:
                    panel(s, end, verified(s, end))


def arguments(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--imitation', type=Path, required=True)
    parser.add_argument('--rival', type=Path, required=True)
    parser.add_argument('--new-rival', action='store_true',
                        help='use a different evaluation-only rival from the parent study')
    parser.add_argument('--deals', required=True)
    parser.add_argument('--training-seed', type=int, default=17,
                        help='seed initialization, training assignments, policy draws and PPO shuffling independently of evaluation')
    parser.add_argument('--lane', choices=LANES, help='run one learner only (default both)')
    parser.add_argument('--scratch-width', type=int, choices=(192, 256),
                        help='fresh full-v2 Scratch, depth three, initially uniform actions and zero value')
    parser.add_argument('--imitation-lr-scale', type=float, default=1.,
                        help='multiply only the imitation PPO learning rate')
    parser.add_argument('--scratch-style', type=float, default=0.,
                        help='vary the frozen Scratch Corp opponent during league training only')
    parser.add_argument('--past-corp-temperature', type=float, default=1.,
                        help='temperature of the frozen training opponent in its Corp games')
    parser.add_argument('--terminal-mix', type=fraction, help='ordinary critic outcome weight, zero logs control')
    parser.add_argument('--critic-share', type=fraction, default=1.,
                        help='scale the critic gradient entering the shared network in each trained lane')
    parser.add_argument('--separate-value-context', action='store_true',
                        help='split the critic projection after branching from full v2 Scratch weights')
    architecture = parser.add_mutually_exclusive_group()
    architecture.add_argument('--memory-credit', choices=MEMORY_MODES,
                              help='train on 32 seat observations with or without gradients through the midpoint')
    architecture.add_argument('--fork-relation', choices=RELATION_MODES,
                              help='add neutral board, deck or recent decision context to the Scratch parent')
    architecture.add_argument('--fork-depth', choices=('alternating', 'two-read'),
                              help='add two identity blocks to the Scratch parent using the training seed')
    architecture.add_argument('--fork-latents', type=int, choices=(16, 32),
                              help='expand the Scratch parent query bank once at the league boundary')
    parser.add_argument('--split-fraction', type=fraction, help='split sibling queries after the first optimizer step (default 0)')
    parser.add_argument('--split-seed', type=int, help='independent split direction seed (default 29)')
    parser.add_argument('--runner-barrier', type=float, default=0.,
                        help='legal-move log-barrier loss on Runner main actions in each trained lane')
    for lane in LANES:
        parser.add_argument(f'--{lane}-routes', action='store_true',
                            help=f'learn visible ICE and breaker logit adjustments in {lane}')
        parser.add_argument(f'--{lane}-ice', type=float, default=0.,
                            help=f'vary ICE destinations of the frozen {lane} Corp')
        parser.add_argument(f'--{lane}-hazard', choices=MODES, default='none',
                            help=f'auxiliary flatline supervision for {lane} only')
        parser.add_argument(f'--{lane}-milestones', choices=MODES, default='none',
                            help=f'auxiliary agenda and run supervision for {lane} only')
        parser.add_argument(f'--{lane}-gae', type=fraction, default=.8,
                            help=f'actor GAE lambda for {lane} (default .8, critic stays .95)')
        parser.add_argument(f'--{lane}-main-credit', type=fraction, help='weight on next main decision or terminal')
        parser.add_argument(f'--{lane}-pump-gae', action='store_true',
                            help=f'carry full actor credit through non-encounter pump/Continue menus in {lane}')
    parser.add_argument('--control-cache', type=Path, help='share non-challenger controls between forks')
    parser.add_argument('--initial-panels', type=Path, help='reuse only identical starting panels from another fork')
    parser.add_argument('--total', type=positive, default=65536, help='planned PPO games per lane')
    parser.add_argument('--until', type=positive, help='stop after both learners reach this block boundary')
    parser.add_argument('--from-run', type=Path, help='parent study with verified, matched league snapshots')
    parser.add_argument('--at', type=positive, default=0, help='cumulative games at the parent boundary')
    parser.add_argument('--archive-lag', type=positive, default=0,
                        help='alternate recent and older same-lane opponents, lag measured from each block start')
    parser.add_argument('--block', type=positive, default=2048)
    parser.add_argument('--games', type=positive, default=512, help='deals per frozen rollout')
    parser.add_argument('--eval-games', type=positive, default=144)
    parser.add_argument('--eval-every', type=positive, default=DEFAULT_EVAL_EVERY,
                        help='games per lane between development panels from the anchor, in whole blocks '
                             '(default 16384 keeps the original absolute schedule and 4096 panel)')
    parser.add_argument('--temperature', type=float, default=1., help='evaluation challenger only')
    parser.add_argument('--workers', type=positive, default=6)
    parser.add_argument('--parallel', type=positive, default=192)
    parser.add_argument('--runtime', default='node')
    parser.add_argument('--binary', action='store_true')
    parser.add_argument('--registration-prefix', action='store_true',
                        help='send each registered pair once during training only (requires --binary)')
    parser.add_argument('--groups', type=positive, default=1)
    parser.add_argument('--ready-ms', type=float, help='log asynchronous PPO dispatches, keeping evaluation fixed')
    parser.add_argument('--bf16', action='store_true')
    parser.add_argument('--cuda-graphs', action='store_true')
    parser.add_argument('--resident', action='store_true')
    parser.add_argument('--batch', type=positive, default=1024)
    parser.add_argument('--bucket', action='store_true')
    parser.add_argument('--headless', action='store_true')
    parser.add_argument('--persistent', action='store_true')
    parser.add_argument('--deterministic', action='store_true')
    parser.add_argument('--ordinary-beliefs', action='store_true')
    parser.add_argument('--progress', type=fraction, default=0.)
    parser.add_argument('--fade', type=positive, default=8192, help='games to fade progress after the starting checkpoint')
    args = parser.parse_args(argv)
    if not args.fork_latents and (args.split_fraction is not None or args.split_seed is not None):
        parser.error('Use --fork-latents with a split fraction or seed')
    if args.split_fraction is None:
        args.split_fraction = 0.
    if args.split_seed is None:
        args.split_seed = 29
    if not math.isfinite(args.runner_barrier) or args.runner_barrier < 0:
        parser.error('--runner-barrier must be finite and nonnegative')
    return args


if __name__ == '__main__':
    run(arguments())
