"""Alternate equal self-play budgets. Retain a learning curve for each independent lane."""
import argparse
from collections import Counter
import hashlib
import json
import math
from pathlib import Path
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from controls import runtime_identity
from hazard import MODES
from panel import digest
from model import Policy, load, save, schema
from train import fraction, reference_hash

HERE = Path(__file__).resolve().parent
LANES = ('scratch', 'imitation')


def sources():
    fingerprint = hashlib.sha256(reference_hash().encode())
    for path in sorted(HERE.glob('*.py')):
        if not path.name.startswith('test_') and path.name != 'curve.py':
            fingerprint.update(path.read_bytes().replace(b'\r\n', b'\n'))
    return fingerprint.hexdigest()


def schedule(total, block, imitation_lr_scale=1., scratch_style=0., lane=None,
             scratch_hazard='none', imitation_hazard='none', scratch_gae=.8, imitation_gae=.8,
             scratch_milestones='none', imitation_milestones='none', scratch_routes=False, imitation_routes=False,
             scratch_ice=0., imitation_ice=0., scratch_pump_gae=False, imitation_pump_gae=False,
             scratch_main_credit=None, imitation_main_credit=None):
    """Freeze the curriculum and opponent before observing any game results."""
    if total % block:
        raise ValueError('Use complete training blocks')
    if not math.isfinite(imitation_lr_scale) or imitation_lr_scale <= 0:
        raise ValueError('Use a finite positive imitation learning rate scale')
    if not math.isfinite(scratch_style) or scratch_style < 0:
        raise ValueError('Use a finite nonnegative scratch style')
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
        for lane in lanes:
            # A separate random start and the actual pretrained policy have
            # different safe step sizes. Keep all environment draws matched.
            rate = .00012 if lane == 'scratch' else .000008 * imitation_lr_scale
            step = dict(lane=lane, start=start, end=end,
                        curriculum=.5 if start < 4096 else .2 if start < 16384 else .1,
                        past=max(0, start - block), lr=rate * (1 + start / 16384) ** -.5,
                        evaluate=end == 4096 or end % 16384 == 0 or end == total)
            if scratch_style and lane == 'scratch' and step['past']:
                step['past_style'] = scratch_style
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
            yield step


def anchor(parent, at, block, fixed, spec, *, new_rival=False):
    """Pin the actual starting and lagged policies for a new paired experiment."""
    if at < 2 * block or at % block:
        raise ValueError('Branch at a complete league boundary with a prior snapshot')
    manifest = parent / 'experiment.json'
    origin = json.loads(manifest.read_text(encoding='utf8'))['fixed']
    if any(origin[k] != fixed[k] for k in ('imitation', 'config')):
        raise ValueError('Mismatched starting weights or architecture')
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


def stats(lines, gae=None, pump_gae=False, main_credit=None):
    records = [json.loads(line) for line in lines if line.startswith('{')]
    games = [row for row in records if 'ordinary_finishes' in row]
    reports = [row['ppo'] for row in records if 'ppo' in row]
    if not games or not reports or 'peak_MiB' not in records[-1]:
        raise RuntimeError('Malformed training log')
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
                **(dict(main_advantage=summaries) if summaries else {}),
                **(dict(pump_advantage=pumps) if pumps else {}))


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
    plan = schedule(args.total, args.block, args.imitation_lr_scale, args.scratch_style, args.lane,
                    args.scratch_hazard, args.imitation_hazard, args.scratch_gae, args.imitation_gae,
                    args.scratch_milestones, args.imitation_milestones, args.scratch_routes, args.imitation_routes,
                    args.scratch_ice, args.imitation_ice, args.scratch_pump_gae, args.imitation_pump_gae,
                    args.scratch_main_credit, args.imitation_main_credit)
    steps = [s for s in plan if s['start'] >= args.at]
    if args.scratch_style and not any('past_style' in step for step in steps):
        raise ValueError('Schedule at least one block against a frozen Scratch opponent')
    if (args.scratch_ice or args.imitation_ice) and not any('past_ice_style' in step for step in steps):
        raise ValueError('ICE diversity requires a league block with a trained frozen opponent')
    seed = args.imitation.resolve()
    rival = args.rival.resolve()
    import torch
    init = torch.load(seed, map_location='cpu', weights_only=True, mmap=True)
    if (init['schema']['version'] != 2 or init['metadata'].get('teacher_free') is not False
            or init['metadata'].get('games') or not init['config'].get('mechanics')):
        raise ValueError('Start imitation from supervised v2 weights with the effect head')
    cfg = init['config']
    spec = schema(2, args.runtime)
    load(seed, spec, 'cpu')
    load(rival, spec, 'cpu')
    fixed = dict(source=sources(), imitation=digest(seed), rival=digest(rival), config=cfg,
                 training=args.deals, games=args.games, workers=args.workers, parallel=args.parallel,
                 evaluation=args.eval_games, runtime=runtime_identity(args.runtime), groups=args.groups, binary=args.binary,
                 bf16=args.bf16, batch=args.batch, bucket=args.bucket, cuda_graphs=args.cuda_graphs,
                 headless=args.headless, persistent=args.persistent, progress=args.progress,
                 fade=args.fade, ordinary_beliefs=args.ordinary_beliefs, deterministic=args.deterministic,
                 temperature=args.temperature)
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
    if path.exists():
        old = json.loads(path.read_text(encoding='utf8'))
        if old['fixed'] != fixed or old['steps'] != steps:
            raise RuntimeError('Experiment configuration changed. Use a fresh directory.')
    else:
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
            from fork_curve import initial_panel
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

    initial = checkpoint('scratch', 0)
    if not args.at and 'scratch' in lanes:
        # Save the actual random initialization, before even one gradient.
        if not initial.exists():
            torch.manual_seed(17)
            model = Policy(spec, **cfg)
            save(initial, model, torch.optim.AdamW(model.parameters()), 0, teacher_free=True, games=0)
        initial_state = torch.load(initial, map_location='cpu', weights_only=True)
        if initial_state['step'] != 0 or not initial_state['metadata']['teacher_free']:
            raise ValueError('Expected a random initial policy')
    for lane in lanes:
        # Never combine measurements from the old runtime with new ones.
        model_file = verified(lane, args.at) if args.at else (initial if lane == 'scratch' else seed)
        panel(lane, args.at, model_file)
    for step in steps:
        lane, start, end = step['lane'], step['start'], step['end']
        if args.until and end > args.until:
            break
        output = checkpoint(lane, end)
        metrics = output.with_suffix('.json')
        if not metrics.exists():
            # Leave interrupted runs intact. A retry replays a whole block from
            # the last verified checkpoint, never from an uncertain partial one.
            attempt = str(time.time_ns())
            temp = output.with_suffix('.' + attempt + '.pt')
            log = temp.with_suffix('.log')
            train = ['ppo', '--output', temp, '--games', args.games, '--iterations', args.block // args.games,
                     '--pool', 'varied', '--curriculum', step['curriculum'], '--deals', args.deals,
                     '--start', start, '--seed', 17, '--matched', '--profile', '--beliefs', '--selective',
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
            if step.get('route_features'):
                train.append('--route-features')
            if 'main_credit' in step:
                train += ['--main-credit', step['main_credit']]
            if step.get('pump_gae'):
                train.append('--pump-gae')
            # The fade is relative to this experiment's starting weights.
            train += ['--progress', args.progress, '--progress-start', args.at, '--fade', args.at + args.fade]
            if lane == 'scratch':
                train.append('--teacher-free')
            if start:
                train += ['--checkpoint', verified(lane, start)]
            else:
                train += ['--checkpoint', seed if lane == 'imitation' else initial, '--reset-optimizer']
            if step['past']:
                train += ['--opponent', 'league', '--past', verified(lane, step['past'])]
                if 'past_style' in step:
                    train += ['--past-style', step['past_style']]
                if 'past_ice_style' in step:
                    train += ['--past-ice-style', step['past_ice_style']]
            invoke('train.py', train, log)
            result = stats(log.read_text(encoding='utf8').splitlines(), step.get('gae', .8),
                           step.get('pump_gae', False), step.get('main_credit'))
            if result['scheduled'] != args.block or result['incomplete'] > .005 * args.block:
                raise RuntimeError(f'Investigate incomplete training games in {log}')
            state = torch.load(temp, map_location='cpu', weights_only=True)
            for treatment in ('hazard', 'milestones'):
                mode = step.get(treatment, 'none')
                if (state.get(treatment, {}).get('mode', 'none') != mode
                        or state['metadata'].get(treatment + '_mode', 'none') != mode
                        or result['last'].get(treatment, {}).get('mode', 'none') != mode):
                    raise RuntimeError(f'Unexpected {treatment} supervision mode')
            expected = dict(cfg, route_features=True) if step.get('route_features') else cfg
            if (state['metadata']['teacher_free'] != (lane == 'scratch') or
                    state['metadata']['games'] != end or state['config'] != expected or
                    state['metadata'].get('main_credit') != step.get('main_credit') or
                    state['metadata'].get('pump_gae', False) is not step.get('pump_gae', False) or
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
    parser.add_argument('--lane', choices=LANES, help='run one learner only (default both)')
    parser.add_argument('--imitation-lr-scale', type=float, default=1.,
                        help='multiply only the imitation PPO learning rate')
    parser.add_argument('--scratch-style', type=float, default=0.,
                        help='vary the frozen Scratch Corp opponent during league training only')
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
    parser.add_argument('--block', type=positive, default=2048)
    parser.add_argument('--games', type=positive, default=512, help='deals per frozen rollout')
    parser.add_argument('--eval-games', type=positive, default=144)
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
    return parser.parse_args(argv)


if __name__ == '__main__':
    run(arguments())
