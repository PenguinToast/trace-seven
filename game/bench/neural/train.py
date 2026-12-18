"""Fit, improve and evaluate the full-pool open-decklist player."""
import argparse
from collections import Counter
from contextlib import nullcontext
import hashlib
import io
import json
import math
import os
import random
import statistics
import sys
import time
from pathlib import Path

import torch
import numpy as np

# Embedded Python distributions can disable the default script directory.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from collect import positive
from controls import ControlCache
import hazard as flatline
import milestones
from inference import RolloutGraphs
from learning import Sequence, credit, dataset, designs, epoch, main_advantage, main_credit, pump_advantage
from model import Policy, add_layout_options, checkpoint_profile, checkpoint_version, layout_options, load, save, schema
from progress import add_progress, advantage_rms, ordinary_stats, score_weight
from opportunities import opportunity_stats
from workers import WorkerPool
from ready import DispatchLog, training_identity


def report(**values):
    print(json.dumps(values, allow_nan=False), flush=True)


def reference_hash():
    """Fingerprint both pilots, search, rules and card inputs, independent of line endings."""
    root = Path(__file__).resolve().parents[2]
    digest = hashlib.sha256()
    for pattern in ('*.ts', 'ai/**/*.ts', 'engine/**/*.ts', 'data/**/*.json', 'bench/guarded.ts',
                    'bench/neural/*.ts', 'bench/rust/tensor.ts', 'bench/rust/live.ts',
                    'bench/rust/captions.ts', 'bench/rust/corp_text.ts',
                    'bench/rust/preview.json', 'bench/neural/arena.py', 'bench/neural/native_forward.py',
                    'bench/neural/model.py', 'bench/neural/ensemble.py', 'bench/neural/relations.py',
                    'bench/neural/recent.py',
                    'bench/neural/train.py', 'bench/neural/wire.py', 'bench/neural/controls.py',
                    'bench/neural/collect.py', 'bench/neural/workers.py', 'bench/neural/routes.py',
                    'bench/neural/styles.py', 'bench/worlds2026/swiss.json'):
        for file in sorted(root.glob(pattern)):
            digest.update(file.relative_to(root).as_posix().encode() + b'\0')
            digest.update(file.read_bytes().replace(b'\r\n', b'\n') + b'\0')
    return digest.hexdigest()


def fingerprints(args):
    checkpoint = hashlib.sha256(args.checkpoint.read_bytes()).hexdigest()
    refinement = None
    if args.generator and not args.refine_worlds:
        raise ValueError('A separate generator needs --refine-worlds')
    if args.refine_worlds:
        if (args.binary or args.search or args.pool != 'dev' or args.decks or
                args.refine_worlds > args.proposals or not args.control_cache):
            raise ValueError('Use development panels, JSON, isolated controls and sufficient proposals')
        generator = None
        if args.generator:
            raw = args.generator.read_bytes()
            generator = hashlib.sha256(raw).hexdigest()
            model = json.loads(raw)
            ancestry = model['training']
            if 'draws' in model and model['draws'] != args.refine_worlds:
                raise ValueError('Generator was fitted for a different number of search draws')
            metadata = torch.load(args.checkpoint, weights_only=True, map_location='cpu', mmap=True)['metadata']
            if (ancestry['checkpoint'] != checkpoint or ancestry['teacher_free'] is not metadata['teacher_free']
                    or ancestry['proposals'] != args.proposals):
                raise ValueError('Generator ancestry or sampler does not match the frozen policy')
        refinement = dict(count=args.refine_worlds, proposals=args.proposals, limit=args.refine_limit,
                          generator=generator)
    past = hashlib.sha256(args.past.read_bytes()).hexdigest() if args.past else None
    identity = dict(checkpoint=checkpoint)
    if getattr(args, 'ensemble', None):
        from controls import ensemble_identity
        if (args.pool != 'dev' or args.decks or args.search or refinement or args.compact
                or not args.control_cache or not args.sample):
            raise ValueError('Use sampled development panels with isolated controls for ensembles')
        method, partner = args.ensemble
        identity = ensemble_identity(method, checkpoint, hashlib.sha256(Path(partner).read_bytes()).hexdigest(), past)
    return dict(reference=reference_hash(), refinement=refinement, past=past, **identity)


def arena_config(args):
    config = dict(pool=args.pool, seed=args.deals, parallel=args.parallel, maxSteps=args.max_steps,
                  manual=args.manual, version=args.version, workers=args.workers, profile=args.profile,
                  runtime=args.runtime, binary=args.binary, groups=args.groups, headless=args.headless,
                  bf16=getattr(args, 'bf16', False),
                  pastStyle=getattr(args, 'past_style', 0.),
                  pastIceStyle=getattr(args, 'past_ice_style', 0.),
                  temperature=getattr(args, 'temperature', 1.),
                  deterministic=args.deterministic,
                  ordinaryBeliefs=getattr(args, 'ordinary_beliefs', False),
                  milestones=getattr(args, 'milestones', 'none') != 'none',
                  handicap=getattr(args, 'handicap', 0),
                  search=getattr(args, 'search', 0), selective=args.selective,
                  # Matched ablations collect the same labels in all arms.
                  # The baseline ignores them in the optimizer.
                  supervise=getattr(args, 'beliefs', False) or getattr(args, 'belief_mode', None) is not None,
                  routes=getattr(args, 'routes', False))
    if getattr(args, 'run_audit', False):
        if (args.mode != 'eval' or args.pool != 'dev' or args.decks or args.search or args.refine_worlds
                or not args.control_cache or not args.results):
            raise ValueError('Run audits require cached development games with exported results and no search')
        config['runAudit'] = True
    if getattr(args, 'past_corp_temperature', 1.) != 1.:
        if args.mode != 'ppo':
            raise ValueError('Frozen Corp temperature is for PPO training only')
        config['pastCorpTemperature'] = args.past_corp_temperature
    if getattr(args, 'registration_prefix', False):
        if not args.binary or args.version != 2:
            raise ValueError('Registration prefix transport requires full v2 binary observations')
        config['registrationPrefix'] = True
    if args.decks:
        config['decks'] = json.loads(args.decks.read_text(encoding='utf8'))
    return config


def evaluation_schema(args, base):
    """Only the challenger gets a compact schema. The opponent always keeps its full inputs."""
    facts = getattr(args, 'pass_facts', False)
    destinations = getattr(args, 'runner_destinations', False)
    if not getattr(args, 'compact', False):
        if destinations:
            raise ValueError('--runner-destinations requires --compact')
        if facts:
            raise ValueError('--pass-facts requires --compact')
        return base
    if (args.mode != 'eval' or base['version'] != 2 or args.pool != 'dev' or not args.control_cache
            or not args.manual or args.selective or args.search or args.refine_worlds or args.routes or args.decks):
        raise ValueError('Compact policies require cached manual development games without selective breaks or search')
    profile = checkpoint_profile(args.checkpoint)
    if destinations:
        from scorecard import validate_runner_destinations
        validate_runner_destinations({'net': profile}, vars(args))
    if facts and profile != 'manual-compact-8-pass':
        raise ValueError('--pass-facts needs the compact 8-pass checkpoint')
    if not profile:
        raise ValueError('--compact needs a compact policy checkpoint')
    return dict(base, profile=profile)


def compare(networks, args, frozen, pool=None):
    """Repeat the same opening, replacing just one baseline seat each time."""
    if args.routes and not args.search:
        raise ValueError('Route planning requires a search budget')
    jobs, positions = [], [[], []]
    if args.results and args.results.exists():
        raise FileExistsError('Choose a new evaluation file')
    for i in range(args.start, args.start + args.games):
        for j, side in enumerate(('corp', 'runner')):
            other = 'runner' if side == 'corp' else 'corp'
            if j and args.baseline == args.opponent:
                # Exactly the same control, including each policy's random stream.
                control = positions[0][-1][0]
            else:
                control = len(jobs)
                jobs.append({'index': i, side: args.baseline, other: args.opponent})
            positions[j].append((control, len(jobs)))
            jobs.append({'index': i, side: 'net', other: args.opponent})
    config = arena_config(args)
    profiles = {}
    if getattr(args, 'compact', False):
        profiles['net'] = networks['net'].spec['profile']
        config['profiles'] = profiles
    inference = None
    if args.past:
        device = networks['past'].device
        inference = dict(temperature=1., precision=torch.get_float32_matmul_precision(),
                         deterministic=torch.are_deterministic_algorithms_enabled(),
                         dtype=str(next(networks['past'].parameters()).dtype),
                         python=sys.version, torch=str(torch.__version__), numpy=np.__version__,
                         device=str(device), threads=torch.get_num_threads())
        if device.type == 'cuda':
            inference.update(gpu=torch.cuda.get_device_name(device), cuda=torch.version.cuda,
                             capability=torch.cuda.get_device_capability(device),
                             cudnn=torch.backends.cudnn.version(),
                             workspace=os.environ.get('CUBLAS_WORKSPACE_CONFIG'))
    cache = ControlCache(args.control_cache, config, jobs, frozen['reference'], args.seed, args.sample,
                         frozen['past'], inference)
    def evaluate(group):
        # Apply search only to isolated challenger batches. The generator
        # cannot influence the control sampler, transport or reference key.
        settings = config
        if frozen['refinement'] and any('net' in (j['corp'], j['runner']) for j in group):
            ref = dict(frozen['refinement'], model=str(args.generator.resolve()) if args.generator else None)
            settings = dict(config, refinement=ref)
        if getattr(args, 'runner_destinations', False) and any('net' in (j['corp'], j['runner']) for j in group):
            # Leave the cache key and every scripted or Past control batch unchanged.
            if not all('net' in (j['corp'], j['runner']) for j in group):
                raise ValueError('Runner destinations need isolated challenger batches')
            settings = dict(settings, runnerDestinations=True)
        if getattr(args, 'pass_facts', False) and any('net' in (j['corp'], j['runner']) for j in group):
            if profiles != {'net': 'manual-compact-8-pass'} or not all(
                    'net' in (j['corp'], j['runner']) for j in group):
                raise ValueError('Pass facts need isolated compact 8-pass challenger batches')
            settings = dict(settings, passFacts=True)
        return play(settings, group, networks, args.sample, pool=pool)[0]

    results = cache.run(evaluate)
    if config.get('runAudit') and any('opportunities' not in r.get('runAudit', {}) for r in results):
        raise RuntimeError('Missing run audit in control or challenger game')
    if frozen != fingerprints(args):
        raise RuntimeError('Code or a checkpoint changed during evaluation. Discard this run.')
    cache.commit()
    if args.control_cache:
        report(control_cache_hits=cache.hits, control_games=len(cache.controls),
               challenger_games=len(cache.live), control_reference=cache.checksum)
    for j, side in enumerate(('corp', 'runner')):
        baseline = [results[a] for a, b in positions[j]]
        neural = [results[b] for a, b in positions[j]]
        pairs = [(a, b) for a, b in zip(baseline, neural) if a.get('winner') and b.get('winner')]
        differences = [int(b['winner'] == side) - int(a['winner'] == side) for a, b in pairs]
        se = statistics.stdev(differences) / math.sqrt(len(pairs)) if len(pairs) > 1 else None
        report(side=side, opponent=args.opponent, baseline=args.baseline, pairs=len(pairs),
               excluded=args.games - len(pairs), neural_stalls=sum('winner' not in b for b in neural),
               wins=sum(b['winner'] == side for a, b in pairs),
               baseline_wins=sum(a['winner'] == side for a, b in pairs),
               finishes=dict(Counter(b['reason'] for a, b in pairs if b['winner'] == side)),
               delta=statistics.mean(differences) if pairs else None,
               paired_95_half_width=1.96 * se if se is not None else None)
    if args.results:
        meta = dict(pool=args.pool, deals=args.deals, seed=args.seed, sample=args.sample,
                    manual=args.manual, version=args.version, search=args.search, routes=args.routes,
                    selective=args.selective, runtime=args.runtime, groups=args.groups,
                    binary=args.binary and not args.search, workers=args.workers, parallel=args.parallel,
                    split_controls=bool(args.control_cache), headless=args.headless, max_steps=args.max_steps,
                    temperature=args.temperature, deterministic=args.deterministic,
                    control_key=cache.key, control_reference=cache.checksum, **frozen)
        if profiles:
            meta['profiles'] = profiles
        if getattr(args, 'pass_facts', False):
            meta['pass_facts'] = True
        if getattr(args, 'runner_destinations', False):
            meta['runner_destinations'] = True
        if config.get('runAudit'):
            meta['run_audit'] = True
        with args.results.open('x', encoding='utf8') as f:
            for job, result in zip(jobs, results):
                print(json.dumps(dict(job, **meta, outcome=result)), file=f)


def rollout_jobs(args, iteration, rng):
    jobs = []
    for i in range(args.games):
        index = args.start + args.games * iteration + i
        # Epoch shuffling consumes different amounts of randomness when games
        # differ in length. A paired experiment needs its own deal stream.
        draws = random.Random(json.dumps([args.seed, args.deals, index, 'schedule'])) if args.matched else rng
        opponent = draws.choice(['self', 'past']) if args.opponent == 'league' else args.opponent
        job = dict(index=index, corp='net', runner='net')
        if args.curriculum and draws.random() < args.curriculum:
            job['practice'] = True
        if opponent != 'self':
            job[draws.choice(['corp', 'runner'])] = opponent
        jobs.append(job)
    return jobs


def memory_suffix(sequences):
    """Count real prompts and voluntary menus beyond the split, once per rollout."""
    seats = ('corp', 'runner')
    counts = {seat: dict(steps=0, choices=0) for seat in seats}
    for seq in sequences:
        total = counts[seats[int(seq.rows[0][4])]]
        for start in range(16, len(seq.rows), 32):
            suffix = seq.rows[start:start + 16]
            total['steps'] += len(suffix)
            total['choices'] += sum(int(row[1]) > 1 for row in suffix)
    return counts


def improve(networks, optimizer, step, args, rng, metadata, pool, hazard=None, events=None):
    model = networks['net']
    blend = getattr(args, 'main_credit', None)
    terminal_mix = getattr(args, 'terminal_mix', None)
    pump_spec = model.spec if getattr(args, 'pump_gae', False) else None
    graphs = {k: RolloutGraphs(net, args.bf16) for k, net in networks.items()} if args.cuda_graphs else None
    dispatch = None
    if args.ready_ms is not None or args.replay_dispatch is not None:
        dispatch = DispatchLog(args.output.with_suffix('.dispatch.jsonl'), args.iterations,
                               args.workers, args.ready_ms or 0., training_identity(args), args.replay_dispatch)
    # No scripted players in the league. Even on the imitation branch,
    # promote for transfer to unseen opponents and keep Hard out of PPO.
    for iteration in range(args.iterations):
        started = time.monotonic()
        jobs = rollout_jobs(args, iteration, rng)
        config = arena_config(args)
        plan = dispatch.plan(iteration, config, jobs) if dispatch else None
        results, trajectories = play(config, jobs, networks, sample=True, record=True, pool=pool,
                                     graphs=graphs, schedule=plan)
        if dispatch:
            report(dispatch=dispatch.verify(iteration, plan, results, trajectories))
        if args.profile and graphs:
            report(cumulative_graphs={k: dict(sizes=sorted(g.entries), replays=g.replays, fallback=g.fallback)
                                      for k, g in graphs.items()})
        sequences = [Sequence([t[0] for t in seq], int(seq[-1][0][3]), [t[1:] for t in seq])
                     for seq in trajectories]
        offset = metadata['games']
        weight = score_weight(args.progress, args.fade, offset, args.progress_start)
        indexed = [(t.job, seq) for t, seq in zip(trajectories, sequences, strict=True)]
        if hazard is not None:
            flatline.label(indexed, jobs, results)
        if events is not None:
            milestones.attach(indexed, jobs, results)
            for game in results:
                game.pop('milestones', None)  # hash gameplay identically across treatments
        pump_masks, main_masks = [], []
        for i, seq in indexed:
            windows = credit(seq, args.gae, args.value_lambda, pump_spec=pump_spec)
            if windows is not None:
                pump_masks.append((seq, windows))
            if blend is not None:
                main_masks.append((seq, main_credit(seq, model.spec, blend)))
            if weight and not jobs[i].get('practice'):
                add_progress(seq, results[i]['points'], weight)
        terminal_report = {}
        if terminal_mix is not None:
            import terminal
            ordinary = [s for i, s in indexed if not jobs[i].get('practice')]
            for seq in ordinary:
                terminal.blend(seq, terminal_mix)
            actor = hashlib.sha256()
            for seq in sequences:
                actor.update(seq.advantages)
            terminal_report = dict(terminal_mix=terminal_mix, actor_sha256=actor.hexdigest(),
                                   terminal_stats=terminal.diagnostics(ordinary))
        if args.profile:
            # In stable deal/seat order. Include every menu, action, end label
            # and winner so speed trials can detect changed trajectories.
            digest = hashlib.sha256(json.dumps(results, sort_keys=True).encode())
            for seq in sequences:
                for row in seq.rows:
                    digest.update(row)
            report(rollout_sha256=digest.hexdigest(), opportunities=opportunity_stats(indexed, jobs, model.spec))
            if args.past and (args.beliefs or args.belief_mode):
                from styles import prevalence
                report(past_style=args.past_style, remote_prevalence=prevalence(indexed, jobs, args.deals, model.spec))
            if args.past and model.spec['version'] == 2:
                from styles import ice_prevalence
                report(past_ice_style=args.past_ice_style, ice_prevalence=ice_prevalence(indexed, jobs, args.deals, model.spec))
        report(iteration=iteration + 1, completed=sum('winner' in g for g in results), **terminal_report,
               **(dict(memory_suffix=memory_suffix(sequences)) if hasattr(args, 'memory_credit') else {}),
               practice_handicap=args.handicap,
               **(dict(past_corp_temperature=config['pastCorpTemperature']) if 'pastCorpTemperature' in config else {}),
               **(dict(runner_barrier=args.runner_barrier) if getattr(args, 'runner_barrier', 0.) else {}),
               **(dict(critic_share=args.critic_share) if hasattr(args, 'critic_share') else {}),
               actor_gae=args.gae, value_lambda=args.value_lambda, advantage_rms=advantage_rms(sequences),
               **(dict(pump_gae=True, pump_advantage=pump_advantage(pump_masks)) if pump_spec is not None else {}),
               **(dict(main_credit=blend, main_advantage=main_advantage(main_masks)) if blend is not None else {}),
               progress_weight=weight, ordinary_stats=ordinary_stats(indexed, jobs, results),
               schedule=hashlib.sha256(json.dumps(jobs, sort_keys=True).encode()).hexdigest(),
               learner={side: sum(len(s.rows) for s in sequences if s.rows[0][4] == i)
                        for i, side in enumerate(('corp', 'runner'))},
               ordinary_by_pilot=dict(Counter('/'.join([j['corp'], j['runner'], g.get('winner', 'stall'),
                                                         g.get('reason', '')])
                                                for j, g in zip(jobs, results) if 'practice' not in j)),
               scheduled=len(jobs), trajectories=len(sequences), practice=sum('practice' in j for j in jobs),
               ordinary_finishes=dict(Counter(g.get('winner', 'stall') + '/' + g.get('reason', '')
                                              for j, g in zip(jobs, results) if 'practice' not in j)),
               finishes=dict(Counter(g.get('winner', 'stall') + '/' + g.get('reason', '') for g in results)),
               rollout_seconds=round(time.monotonic()-started, 2))
        if not sequences:
            raise RuntimeError('No complete trajectories. Check stalled games.')
        # Reuse only the fresh batch. Discard opponent actions, including those
        # played by a frozen earlier version of this network.
        training = time.monotonic()
        resident = None
        if getattr(args, 'resident', False):
            from resident import Resident
            resident = Resident(sequences, model.spec, args.length, model.device)
        for _ in range(args.epochs):
            metrics = epoch(model, optimizer, sequences, args, rng, rl=True, hazard=hazard or events, resident=resident)
            report(ppo=metrics)
            step += metrics['choices']
            if metrics['behavior_kl'] > args.target_kl:
                report(early_stop='behavior_kl', target=args.target_kl)
                break
        del resident
        if model.routes is not None:
            from routes import FEATURES
            report(route_offsets=dict(zip(FEATURES, (32 * model.routes.weight.detach()).tanh().tolist())))
        metadata['games'] += len(jobs)
        saving = time.monotonic()
        save(args.output, model, optimizer, step, hazard=hazard, milestones=events,
             before_publish=dispatch.before_publish if dispatch else None, **metadata)
        report(iteration_seconds=round(time.monotonic()-started, 2),
               ppo_seconds=round(saving-training, 3), save_seconds=round(time.monotonic()-saving, 3))


def make_optimizer(net, checkpoint, args):
    # Other trainers also use this helper. Never let an unrelated training
    # path append heads to a relation policy or reset its restored moments.
    relation = getattr(args, 'relation_fork', None)
    if (relation is not None or 'relation_attention' in net.config
            or checkpoint and ('relation_fork' in checkpoint.get('metadata', {})
                               or 'relation_attention' in checkpoint.get('config', {}))):
        if (not relation or not checkpoint or args.reset_optimizer
                or checkpoint['metadata'].get('relation_fork') != relation
                or checkpoint['config'] != net.config or net.config.get('relation_attention') != relation['mode']):
            raise ValueError('Resume with the matching relation fork and optimizer')
        check_scratch_fork(args, net.spec)
    restore = bool(checkpoint and not args.reset_optimizer)
    split = len(checkpoint['optimizer']['param_groups']) == 2 if restore else args.belief_mode is not None
    params = net.parameters()
    if split:
        # Keep belief-only parameters independent in all probe conditions.
        trunk = [p for name, p in net.named_parameters() if not name.startswith('belief.')]
        params = [dict(params=trunk), dict(params=net.belief.parameters())]
    optimizer = torch.optim.AdamW(params, lr=args.lr, fused=net.device.type == 'cuda')
    if restore:
        optimizer.load_state_dict(checkpoint['optimizer'])
        for group in optimizer.param_groups:
            group['lr'] = args.lr
    if getattr(args, 'separate_value_context', False) and net.value_context is None:
        # Restore by parameter position before adding the new projection.
        # Its slots must also follow the trunk in constructor order on resume.
        from copy import deepcopy
        if net.routes is not None or net.action_attention is not None:
            raise ValueError('Fork the value projection before adding other optional heads')
        net.enable_value_context()
        for old, new in zip(net.context.parameters(), net.value_context.parameters(), strict=True):
            optimizer.param_groups[0]['params'].append(new)
            if old in optimizer.state:
                optimizer.state[new] = deepcopy(optimizer.state[old])
    if args.route_features and net.routes is None:
        # Attach only after restoring all moments by index. The head is
        # registered last and belongs to the trunk on subsequent resumes.
        net.enable_routes()
        optimizer.param_groups[0]['params'].extend(net.routes.parameters())
    return optimizer


def check_scratch_fork(args, spec):
    """Hold the league, timing rules, losses and ancestry fixed across forks."""
    if (args.mode != 'ppo' or not args.checkpoint or args.reset_optimizer or not args.teacher_free
            or not args.matched or args.opponent != 'league' or not args.past
            or spec['version'] != 2 or 'profile' in spec or args.pool != 'varied' or args.decks
            or not args.selective or args.manual or not args.beliefs or args.belief_mode
            or args.ready_ms is not None or args.replay_dispatch is not None or not args.deterministic
            or args.hazard != 'none' or args.milestones != 'none' or args.handicap or args.progress
            or args.past_style or args.past_ice_style or args.route_features or args.server_context
            or args.kind_balance or args.gae != .8 or args.value_lambda != .95
            or any(hasattr(args, k) for k in ('pump_gae', 'main_credit', 'critic_share', 'terminal_mix',
                                              'runner_barrier', 'separate_value_context', 'past_corp_temperature'))):
        raise ValueError('Forks require ordinary matched teacher-free full v2 Scratch PPO')


def check_memory_credit(args, net, checkpoint):
    """A marked checkpoint must continue the same 32-step treatment."""
    from fork_curve import memory_setting
    from latent_fork import _optimizer, _validate

    mode = memory_setting(vars(args))
    if mode is None:
        raise ValueError('Resume with the original --memory-credit arm')
    check_scratch_fork(args, net.spec)
    if args.length != 32 or any(hasattr(args, key) for key in
                                ('latent_fork', 'depth_fork', 'relation_fork', 'latent_tokens', 'depth_layout')):
        raise ValueError('Use --memory-credit alone with --length 32')
    _validate(checkpoint)
    history = checkpoint['metadata']
    previous = memory_setting(history)
    if previous and previous != mode:
        raise ValueError('Resume with the original --memory-credit arm')
    # The historical scale protocol used 16 and did not save length. Only
    # the treatment arms carry a marker, which always implies 32.
    length = 32 if previous else 16
    if (history['games'] != args.start or history.get('length', length) != length
            or checkpoint['config'] != dict(width=192, depth=3, mechanics=True)
            or history.get('belief_mode', 'shared') != 'shared'
            or any(v for k, v in history.items() if k.startswith('used_'))):
        raise ValueError('Expected the ordinary Scratch parent or matching continuation at --start')
    # Use the architecture-fork checks for every AdamW slot. No model
    # reconstruction here, so loading consumes the same RNG as the control.
    checkpoint['optimizer'] = _optimizer(net, net, checkpoint['optimizer'], copies=1)


def expanded_learner(args, spec, device):
    """Expand the pinned CPU parent once. A resumed child must already match."""
    from depth_fork import depth_child, depth_config
    from fork_curve import expansion
    from latent_fork import fork
    from relation_fork import check_resume, relation_child

    key, plan = expansion(vars(args))
    check_scratch_fork(args, spec)
    if not plan or args.start < plan['at'] or hasattr(args, 'memory_credit'):
        raise ValueError('Expected a single architecture fork at or after the pinned boundary')
    relation = key == 'relation_fork'
    if relation and (args.seed != plan['seed'] or args.version != 2 or args.length != 16 or args.epochs != 2
                     or hasattr(args, 'latent_tokens') or hasattr(args, 'depth_layout')):
        raise ValueError('Relation forks require the planned seed and ordinary two-pass 16-step PPO')
    if args.start == plan['at']:
        # Check the exact bytes being expanded, including the ordered AdamW slots.
        raw = args.checkpoint.read_bytes()
        if hashlib.sha256(raw).hexdigest() != plan['parent']:
            raise ValueError('Architecture fork parent digest changed')
        state = torch.load(io.BytesIO(raw), map_location='cpu', weights_only=True)
        if (state['schema'] != spec or state['metadata'].get('games') != args.start
                or expansion(state['metadata'])[0]):
            raise ValueError('Architecture fork requires the original parent at the pinned boundary')
        if relation:
            child, state = relation_child(state, plan, match_parent_rng=True)
        elif key == 'depth_fork':
            child, state = depth_child(state, plan)
        else:
            child, state = fork(state, latent_tokens=plan['tokens'], seed=plan['seed'])
        return child.to(device), state

    # The relation constructor draws exactly what the ordinary parent draws.
    with nullcontext() if relation else torch.random.fork_rng(devices=[]):
        net, state = load(args.checkpoint, spec, device)
    meta = state['metadata']
    cfg = state['config']
    if (meta.get('games') != args.start or meta.get('teacher_free') is not True
            or expansion(meta) != (key, plan)
            or (key == 'depth_fork' and cfg != depth_config(dict(width=192, depth=3, mechanics=True), plan))
            or (key == 'latent_fork' and cfg.get('latent_tokens') != plan['tokens'])
            or not state.get('optimizer') or meta.get('inference_only') or 'average' in meta):
        raise ValueError('Incompatible resumed architecture fork checkpoint')
    if relation:
        check_resume(net, state, plan, args.start)
    return net, state


def main(args, eval_pool=None):
    start = time.monotonic()
    if args.deterministic:
        # cuBLAS reads this at handle creation, before the first CUDA tensor.
        os.environ['CUBLAS_WORKSPACE_CONFIG'] = ':4096:8'
    torch.use_deterministic_algorithms(args.deterministic)
    torch.set_num_threads(2)
    torch.manual_seed(args.seed)
    torch.set_float32_matmul_precision('high')
    rng = random.Random(args.seed)
    device = torch.device(args.device)
    frozen = fingerprints(args) if args.mode == 'eval' else None
    if frozen and frozen['past'] == frozen['checkpoint']:
        raise ValueError('Pick a separate frozen neural opponent')
    from fork_curve import expansion
    fork_key, treatment = expansion(vars(args))
    if treatment:
        args.version = 2
    elif args.checkpoint:
        args.version = checkpoint_version(args.checkpoint)
    elif args.mode == 'fit':
        args.version = json.loads((args.data / 'collection.json').read_text(encoding='utf8')).get('version', 1)
    if getattr(args, 'registration_prefix', False) and args.version != 2:
        raise ValueError('Registration prefix transport requires a v2 checkpoint')
    if getattr(args, 'bf16', False) and (device.type != 'cuda' or not torch.cuda.is_bf16_supported()):
        raise ValueError('Mixed precision PPO requires CUDA with bfloat16')
    spec = schema(args.version, args.runtime)
    checkpoint = None
    if treatment or args.checkpoint:
        if treatment:
            net, checkpoint = expanded_learner(args, spec, device)
        else:
            net, checkpoint = load(args.checkpoint, evaluation_schema(args, spec), device)
            if args.mode == 'ppo' and expansion(checkpoint['metadata'])[0]:
                raise ValueError('Resume with the original architecture fork schedule')
        layout_options(args, net.config)
    else:
        net = Policy(spec, args.width, args.depth, mechanics=args.version == 2, **layout_options(args)).to(device)
    if args.mode != 'eval':
        if hasattr(args, 'memory_credit') or (checkpoint and 'memory_credit' in checkpoint['metadata']):
            check_memory_credit(args, net, checkpoint)
        net.configure_actions(args.server_context, args.kind_balance)
    if getattr(args, 'separate_value_context', False) and not net.linked:
        raise ValueError('Separate value context requires version two PPO')
    step = checkpoint['step'] if checkpoint else 0
    if args.mode == 'eval' and getattr(args, 'ensemble', None):
        from ensemble import Ensemble
        method, partner = args.ensemble
        other, _ = load(Path(partner), spec, device)
        net = Ensemble(net, other, method, args.temperature)
    parameters = sum(p.numel() for p in net.parameters())
    if getattr(args, 'separate_value_context', False) and net.value_context is None:
        # The fork is attached after restoring the parent's optimizer below.
        parameters += sum(p.numel() for p in net.context.parameters())
    report(device=torch.cuda.get_device_name(device) if device.type == 'cuda' else 'cpu',
           parameters=parameters, prints=len(spec['cardIds']), prior_choices=step)
    networks = {'net': net}
    past = None
    if args.mode != 'fit':
        if args.opponent in ('league', 'past'):
            if not args.past:
                raise ValueError('Supply --past for a frozen opponent')
            networks['past'], past = load(args.past, spec, device)
        elif args.past:
            raise ValueError('Specify --opponent league or past to use --past')
    if args.mode == 'eval':
        compare(networks, args, frozen, eval_pool)
        if getattr(args, 'ensemble', None):
            report(disagreement=net.disagreement())
    else:
        if args.output.exists():
            raise FileExistsError('Choose a new checkpoint output path')
        optimizer = make_optimizer(net, checkpoint, args)
        if args.mode == 'ppo':
            if args.past_ice_style:
                from styles import check_ice_style
                check_ice_style(args.past_ice_style, args.past_style, args.opponent, checkpoint, past)
            if args.past_style and (not args.past or not math.isfinite(args.past_style) or args.past_style < 0):
                raise ValueError('--past-style needs a frozen opponent and a nonnegative finite scale')
            if args.curriculum and (args.decks or args.pool not in ('varied', 'standard')):
                raise ValueError('Curriculum uses the varied or standard training pool')
            if args.handicap and (not args.curriculum or args.opponent not in ('self', 'past', 'league')):
                raise ValueError('Use a nonzero curriculum and neural self-play for handicapped starts')
            pure = args.opponent in ('self', 'past', 'league') and all(
                c is None or c.get('metadata', {}).get('teacher_free') is True for c in [checkpoint, past])
            if args.teacher_free and not pure:
                raise ValueError('Teacher-free training requires self-play and verified teacher-free checkpoints')
            if args.milestones != 'none' and (args.hazard != 'none' or not args.selective):
                raise ValueError('Milestones require --selective and cannot be combined with --hazard')
            hazard = flatline.configure(net, args.hazard, args.opponent, checkpoint, args.reset_optimizer, past)
            events = milestones.configure(net, args.milestones, args.opponent, checkpoint, args.reset_optimizer, past)
            history = checkpoint.get('metadata', {}) if checkpoint else {}
            if args.ordinary_beliefs and not (args.beliefs or args.belief_mode):
                raise ValueError('--ordinary-beliefs requires --beliefs or --belief-mode')
            metadata = dict(teacher_free=pure, games=history.get('games', 0),
                            used_past_style=bool(history.get('used_past_style') or args.past_style),
                            used_past_ice_style=bool(history.get('used_past_ice_style') or args.past_ice_style),
                            belief_mode=args.belief_mode or ('shared' if args.beliefs else 'none'),
                            progress_schedule=dict(initial=args.progress, fade=args.fade, start=args.progress_start),
                            used_progress=bool(history.get('used_progress') or args.progress),
                            used_handicap=bool(history.get('used_handicap') or args.handicap))
            if hazard is not None or history.get('used_hazard'):
                metadata.update(hazard_mode=args.hazard, used_hazard=True)
            if events is not None or history.get('used_milestones'):
                metadata.update(milestones_mode=args.milestones, used_milestones=True)
            past_temp = getattr(args, 'past_corp_temperature', 1.)
            if past_temp != 1. or history.get('used_past_corp_temperature'):
                metadata.update(past_corp_temperature=past_temp, used_past_corp_temperature=True)
            blend = getattr(args, 'main_credit', None)
            if blend is not None and (getattr(args, 'pump_gae', False) or args.progress != 0.):
                raise ValueError('Use main-action credit separately from pump credit and shaping')
            if blend is not None or history.get('used_main_credit'):
                metadata.update(main_credit=blend, used_main_credit=bool(blend or history.get('used_main_credit')))
            terminal_mix = getattr(args, 'terminal_mix', None)
            if terminal_mix is not None and args.progress:
                raise ValueError('Use terminal critic targets separately from shaping')
            if terminal_mix is not None or history.get('used_terminal_mix'):
                metadata.update(terminal_mix=terminal_mix,
                                used_terminal_mix=bool(terminal_mix or history.get('used_terminal_mix')))
            if getattr(args, 'runner_barrier', 0.) or history.get('used_runner_barrier'):
                metadata.update(runner_barrier=getattr(args, 'runner_barrier', 0.), used_runner_barrier=True)
            if hasattr(args, 'critic_share') or history.get('used_critic_share'):
                share = getattr(args, 'critic_share', 1.)
                metadata.update(critic_share=share, used_critic_share=share != 1. or bool(history.get('used_critic_share')))
            if getattr(args, 'pump_gae', False) or history.get('used_pump_gae'):
                metadata.update(pump_gae=getattr(args, 'pump_gae', False), used_pump_gae=True)
            if hasattr(args, 'memory_credit'):
                metadata['memory_credit'] = args.memory_credit
            if treatment:
                metadata[fork_key] = treatment
                if fork_key == 'latent_fork' and args.start == treatment['at'] and treatment['fraction']:
                    # The first full rollout still sees identical replicas.
                    # The hook removes itself before the first checkpoint save.
                    from latent_fork import split_after_step
                    split_after_step(net, optimizer, fraction=treatment['fraction'], seed=treatment['seed'])
            report(**metadata)
            with (WorkerPool() if args.persistent else nullcontext()) as pool:
                improve(networks, optimizer, step, args, rng, metadata, pool, hazard, events)
        else:
            train, valid = dataset(args.data, spec)
            for extra in args.include:
                extra_train, extra_valid = dataset(extra, spec)
                train.extend(extra_train)
                valid.extend(extra_valid)
            if args.fit_games:
                from ablation_data import balanced_subset
                train = balanced_subset(train, spec, args.fit_games, args.seed)
                fingerprint = hashlib.sha256()
                for s in train:
                    for row in s.rows:
                        fingerprint.update(row)
                report(fit_sha256=fingerprint.hexdigest())
            report(training_seats=len(train), validation_seats=len(valid),
                   training_designs=len(set().union(*(designs(s, spec) for s in train[::2]))))
            for i in range(args.epochs):
                metrics = epoch(net, optimizer, train, args, rng)
                step += metrics['choices']
                report(epoch=i+1, train=metrics, validation=epoch(net, None, valid, args, rng) if valid else None)
                save(args.output, net, optimizer, step, teacher_free=False,
                     belief_mode=args.belief_mode or 'shared', fit_games=len(train) // 2)
    report(seconds=round(time.monotonic() - start, 2),
           peak_MiB=torch.cuda.max_memory_allocated(device) // 2**20 if device.type == 'cuda' else None)


def fraction(s):
    x = float(s)
    if not 0 <= x <= 1:
        raise argparse.ArgumentTypeError('Expected a fraction between 0 and 1')
    return x


def arguments(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest='mode', required=True)
    for mode in ('fit', 'ppo', 'eval'):
        p = modes.add_parser(mode)
        p.add_argument('--device', choices=['cuda', 'cpu'], default='cuda' if torch.cuda.is_available() else 'cpu')
        p.add_argument('--seed', type=int, default=17)
        p.add_argument('--runtime', default='node', help='node or bun executable')
        p.add_argument('--deterministic', action='store_true', help='require deterministic PyTorch kernels')
        p.add_argument('--checkpoint', type=Path, required=mode == 'eval')
        if mode != 'eval':
            p.add_argument('--output', type=Path, required=True)
            p.add_argument('--reset-optimizer', action='store_true')
            p.add_argument('--belief-mode', choices=['none', 'shared', 'detached'],
                           help='use no belief loss, joint training, or an isolated probe on the same labels')
            p.add_argument('--epochs', type=positive, default=1 if mode == 'fit' else 2)
            p.add_argument('--batch', type=positive, default=512)
            p.add_argument('--bucket', action='store_true', help='group similar-size history blocks')
            p.add_argument('--length', type=positive, default=16)
            p.add_argument('--width', type=positive, default=256)
            p.add_argument('--depth', type=positive, default=4)
            add_layout_options(p)
            p.add_argument('--route-features', action='store_true',
                           help='learn a bounded Runner logit adjustment from visible ICE and breaker types')
            p.add_argument('--server-context', action='store_true', help='link advances, scoring and rezzing to their server')
            p.add_argument('--kind-balance', type=fraction, help='subtract a fraction of log options per action kind')
            p.add_argument('--lr', type=float, default=3e-4 if mode == 'fit' else 1e-5)
        if mode == 'fit':
            p.add_argument('data', type=Path)
            p.add_argument('--fit-games', type=positive, help='sample complete training deals preserving design coverage')
            p.add_argument('--include', type=Path, action='append', default=[], help='additional training corpus')
        else:
            pools = ['all', 'standard', 'open', 'starter', 'varied']
            p.add_argument('--games', type=positive, default=58 if mode == 'eval' else 32)
            p.add_argument('--pool', choices=pools + (['swiss', 'dev', 'confirm'] if mode == 'eval' else []),
                           default='swiss' if mode == 'eval' else 'all')
            p.add_argument('--decks', type=Path, help='custom [Corp, Runner] deck pair')
            p.add_argument('--manual', action='store_true')
            p.add_argument('--selective', action='store_true', help='offer selective breaks to neural pilots')
            p.add_argument('--deals', default=mode)
            p.add_argument('--start', type=int, default=0, help='first deal index')
            p.add_argument('--parallel', type=positive, default=64)
            p.add_argument('--workers', type=positive, default=1)
            p.add_argument('--profile', action='store_true')
            p.add_argument('--groups', type=positive, default=1, help='interleaved groups of simulator workers')
            p.add_argument('--binary', action='store_true', help='binary observations outside search')
            p.add_argument('--headless', action='store_true', help='omit display-only explanations and stat deltas')
            p.add_argument('--past', type=Path, help='frozen neural opponent')
            p.add_argument('--max-steps', type=positive, default=3000)
            levels = ['easy', 'medium', 'hard', 'guarded']
            if mode == 'ppo':
                dispatch = p.add_mutually_exclusive_group()
                dispatch.add_argument('--ready-ms', type=float,
                                      help='batch available workers after at most this many extra milliseconds')
                dispatch.add_argument('--replay-dispatch', type=Path, help='replay and check a recorded PPO worker order')
                p.add_argument('--registration-prefix', action='store_true',
                               help='send the two deck registrations once per job with --binary and v2')
                p.add_argument('--resident', action='store_true', help='stage the frozen PPO rollout once per update')
                p.add_argument('--cuda-graphs', action='store_true', help='reuse fixed-shape rollout inference graphs')
                p.add_argument('--version', type=int, choices=[1, 2], default=2, help='when starting from scratch')
                p.add_argument('--iterations', type=positive, default=1)
                p.add_argument('--curriculum', type=fraction, default=0., help='fraction of late-game training positions')
                # The varied rotation includes six-point starter decks.
                p.add_argument('--handicap', type=int, choices=range(1, 6), default=0,
                               help='replace exercises with openings giving the Corp public starting points')
                p.add_argument('--beliefs', action='store_true', help='train on hidden labels released after each game')
                p.add_argument('--ordinary-beliefs', action='store_true', help='exclude exercises from belief training')
                p.add_argument('--hazard', choices=flatline.MODES, default='none',
                               help='learn an auxiliary flatline forecast on ordinary Runner choices')
                p.add_argument('--milestones', choices=milestones.MODES, default='none',
                               help='predict agenda outcomes and basic run accesses and steals in self-play')
                p.add_argument('--progress', type=fraction, default=0., help='initial ordinary-game point incentive')
                p.add_argument('--fade', type=positive, default=8192, help='learner game count at zero incentive')
                p.add_argument('--progress-start', type=int, default=0, help='first learner game with incentive')
                p.add_argument('--persistent', action='store_true', help='reuse drained workers across updates')
                p.add_argument('--opponent', choices=levels + ['self', 'past', 'league'], default='self')
                p.add_argument('--teacher-free', action='store_true', help='require pure self-play ancestry')
                p.add_argument('--past-ice-style', type=float, default=0.,
                               help='vary ICE destinations for same-lineage frozen Corp opponents')
                p.add_argument('--past-style', type=float, default=0.,
                               help='vary the frozen Corp install distribution on ordinary training deals')
                p.add_argument('--past-corp-temperature', type=float, default=argparse.SUPPRESS,
                               help='sample only the frozen Corp opponent at this temperature (default 1)')
                p.add_argument('--bf16', action='store_true', help='mixed precision for both rollout and PPO')
                p.add_argument('--matched', action='store_true', help='fix training assignments per deal')
                p.add_argument('--gae', type=fraction, default=1.)
                # Omit a disabled flag from vars(args) to preserve legacy dispatch hashes.
                p.add_argument('--main-credit', type=fraction, default=argparse.SUPPRESS,
                               help='blend next main-action value into voluntary main advantages (zero logs control)')
                p.add_argument('--terminal-mix', type=fraction, default=argparse.SUPPRESS,
                               help='blend the game result into ordinary critic targets (zero logs the control)')
                p.add_argument('--runner-barrier', type=float, default=argparse.SUPPRESS,
                               help='regularize Runner main actions toward equal mass per legal kind')
                p.add_argument('--critic-share', type=fraction, default=argparse.SUPPRESS,
                               help='scale the critic gradient entering the shared network, keeping value targets fixed')
                p.add_argument('--separate-value-context', action='store_true', default=argparse.SUPPRESS,
                               help='give the value head a private copy of the context projection and AdamW history')
                architecture = p.add_mutually_exclusive_group()
                architecture.add_argument('--memory-credit', choices=['detached', 'connected'], default=argparse.SUPPRESS,
                                          help='truncate or carry gradients across the middle of a 32-step history')
                architecture.add_argument('--depth-fork', type=json.loads, default=argparse.SUPPRESS,
                                           help='pinned depth expansion plan supplied by scale.py')
                architecture.add_argument('--latent-fork', type=json.loads, default=argparse.SUPPRESS,
                                           help='pinned latent expansion plan supplied by scale.py')
                architecture.add_argument('--relation-fork', type=json.loads, default=argparse.SUPPRESS,
                                           help='pinned relation attention plan supplied by scale.py')
                p.add_argument('--pump-gae', action='store_true', default=argparse.SUPPRESS,
                               help='carry full actor credit across Runner pump/Continue menus outside encounters')
                p.add_argument('--value-lambda', type=fraction, default=1.)
                p.add_argument('--target-kl', type=fraction, default=.02)
                p.add_argument('--kl-penalty', type=float, default=0.)
                p.add_argument('--entropy', type=float, default=.005)
            else:
                p.add_argument('--opponent', choices=levels + ['past'], default='hard')
                p.add_argument('--baseline', choices=levels, default='hard')
                p.add_argument('--ensemble', nargs=2, metavar=('METHOD', 'CHECKPOINT'))
                p.add_argument('--run-audit', action='store_true', help='export development run diagnostics')
                p.add_argument('--pass-facts', action='store_true', default=argparse.SUPPRESS,
                               help='keep the last Continue and run facts without a GRU step on compact 8-pass')
                p.add_argument('--runner-destinations', action='store_true', default=argparse.SUPPRESS,
                               help='evaluate visible Runner destinations on a compact 8 or 8-pass challenger')
                p.add_argument('--compact', action='store_true',
                               help='evaluate a compact challenger with --manual and cached development controls')
                p.add_argument('--search', type=positive, default=0, help='hybrid pilot with N sampled worlds')
                p.add_argument('--refine-worlds', type=positive, help='frozen-policy search on paired worlds')
                p.add_argument('--refine-limit', type=positive, default=6, help='per-game decision budget')
                p.add_argument('--proposals', type=positive, default=8)
                p.add_argument('--generator', type=Path, help='joint proposal scorer for --refine-worlds')
                p.add_argument('--routes', action='store_true', help='reserve Runner search for a run or last click')
                p.add_argument('--sample', action='store_true', help='sample moves instead of greedy play')
                p.add_argument('--temperature', type=float, default=1., help='challenger only, with --sample')
                p.add_argument('--results', type=Path, help='new file for per-deal results')
                p.add_argument('--control-cache', type=Path, help='fixed reference store for dev or confirm')
    args = parser.parse_args(argv)
    for key in ('latent_fork', 'depth_fork', 'relation_fork'):
        if hasattr(args, key) and not isinstance(getattr(args, key), dict):
            parser.error(f'{key} requires a scale experiment JSON object')
    if args.mode == 'ppo' and hasattr(args, 'past_corp_temperature'):
        temp = args.past_corp_temperature
        if not math.isfinite(temp) or temp <= 0:
            parser.error('--past-corp-temperature must be finite and positive')
        if not args.past or args.opponent not in ('past', 'league'):
            parser.error('--past-corp-temperature requires --past and --opponent past or league')
        if temp == 1.:
            del args.past_corp_temperature  # Keep the existing ready-dispatch hash.
        elif args.past_style or args.past_ice_style:
            parser.error('--past-corp-temperature cannot be combined with a past style')
    if args.mode == 'ppo' and hasattr(args, 'runner_barrier'):
        if not math.isfinite(args.runner_barrier) or args.runner_barrier < 0:
            parser.error('--runner-barrier must be finite and nonnegative')
    if args.mode == 'ppo' and (args.ready_ms is not None or args.replay_dispatch):
        if min(args.workers, args.parallel, args.games) < 2 or args.groups != 1:
            parser.error('Ready dispatch requires multiple workers, games and slots in a single group')
        if args.ready_ms is not None and (not math.isfinite(args.ready_ms) or args.ready_ms < 0):
            parser.error('Expected a finite nonnegative delay')
    if args.mode == 'ppo' and args.registration_prefix and (not args.binary or args.version != 2):
        parser.error('--registration-prefix requires --binary and --version 2')
    if args.mode == 'ppo' and args.beliefs and args.belief_mode:
        parser.error('Use --belief-mode alone. --beliefs means --belief-mode shared.')
    return args


if __name__ == '__main__':
    main(arguments())
