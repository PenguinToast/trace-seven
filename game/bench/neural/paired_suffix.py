"""E718. Audit the ordinary PPO updates after each E686 opening save.

Only the 23 new rounds per arm enter the rates. The caller checks the
pooling operation separately against the raw checkpoint fingerprints.
"""
import json
from pathlib import Path
from statistics import mean

import continued_training as ordinary
from delivery_training import account_frames
from encoder_matched import digest, verify_passes
from encoder_overlap import _timing, release_timing
from native_resume import _receipt
from native_trial import records, summarize_updates
from ordered_actor import ROUTES
from pool_update import load as _state, MODES
from reciprocal import read_json
from reciprocal_training import _recipe, _steps
from stream_fixture import require

SOURCE = Path('.neural/continued-e686')
BASE = dict(dispatch=True, two_step=False)
ROUNDS, GAMES = 24, 432


def _lane(root, mode, slot, pin, plan, elapsed):
    arm = 'ab'[slot]
    home = root/'graph'/(arm+'-graph')
    source = SOURCE/'graph'/home.name
    workload = root/(arm+'.json')
    opener = source/'0000.pt'
    args = read_json(home/'args.json')
    require(_recipe(args) == _recipe(read_json(source/'args.json')) and args['seed'] == plan.seeds[arm]
            and Path(args['workload']).resolve() == workload.resolve() and Path(args['output']).resolve() == home.resolve()
            and args['workload_sha256'] == plan.pins[arm] == digest(SOURCE/workload.name)
            and args['initial_sha256'] == plan.fingerprints[arm] and args['iterations'] == ROUNDS
            and args['checkpoint'] is args['checkpoint_sha256'] is None and args['start_iteration'] == 1
            and Path(args['resume']).resolve() == opener.resolve() and args['resume_sha256'] == pin,
            'Wrong E686 resume or learner recipe')
    opening, origin = _state(opener)
    base = origin['metadata']
    require(opening == pin and base['resume']['next_iteration'] == 1 and base['teacher_free'] is True
            and base['shared_encoder'] is base['carry_adam'] is True, 'Wrong opening checkpoint')
    # Merge alternates Adam histories. Update 1 resumes the pre-opening age.
    ages = [_steps(origin), plan.ages[arm]] if mode == 'merge' else [_steps(origin)]
    recipe = dict(base['resume']['config'], pool=mode)
    specs = [dict(r, parallel=384) for r in read_json(workload)['rounds'][1:]]
    log = records(home)
    stats = summarize_updates(home, log, specs, 'scratch', elapsed, run_history=True,
                              access_links=True, current_links=True, start=1)
    timers = [r for r in log if 'total_s' in r]
    epochs = [r['ppo'] for r in log if 'ppo' in r]
    actors = [r for r in log if 'replays' in r]
    updates = [r for r in log if 'iteration' in r]
    arenas = [r['arena'] for r in log if 'arena' in r]
    proofs = read_json(home/'delivery.json')
    raw = {p.name for p in home.glob('*.pt')} - {'endpoint.pt'}
    require(len(specs) == ROUNDS-1 and raw == {f'{i:04d}.pt' for i in range(1, ROUNDS)} and len(epochs) == 2*len(specs)
            and 0 < stats['iterations_s'] <= elapsed, 'Missing updates, passes or invalid clock')
    frames, counts, primary, checks = [0]*3, [0]*3, [], [pin]
    cursor = observations = 0
    for i, (spec, update, timer, actor, proof) in enumerate(zip(specs, updates, timers, actors, proofs, strict=True), 1):
        path = home/f'{i:04d}.pt'
        audit = read_json(path.with_suffix('.audit.json'))
        moves = read_json(path.with_suffix('.choices.json'))
        receipt = dict(iteration=i, seed=spec['seed'], rollout_sha256=update['rollout_sha256'],
                       behavior_sha256=update['behavior_sha256'], **{k: audit[k] for k in ('checked', 'disputed', 'replayed')})
        _receipt(receipt, i, spec)
        require(all(len(m) == r['steps']-r['passes'] for m, r in zip(moves, audit['checked'], strict=True))
                and not {'reciprocal', 'two_step_credit'} & update.keys(), 'Wrong choices or credit')
        rows = sum(map(len, moves))
        observations += rows
        pair = epochs[2*i-2:2*i]
        verify_passes(pair, timer, rows, update['decisions'], True)
        ages[i % len(ages)] += sum(p['batches'] for p in pair)
        age = ages[i % len(ages)]
        fingerprint, state = _state(path)
        checks.append(fingerprint)
        meta = state['metadata']
        saved = meta['resume']
        require(saved['config'] == recipe and saved['audit'] == receipt and saved['next_iteration'] == i+1
                and saved['teacher_free'] is True and saved['initial_sha256'] == plan.fingerprints[arm]
                and saved['workload_sha256'] == plan.pins[arm] and saved['parameter_names'] == base['resume']['parameter_names']
                and state['step'] == 2*(i+1) and _steps(state) == age and type(meta['pool']) is dict
                and meta == dict(base, resume=saved, pool=meta['pool'], games=(i+1)*GAMES),
                'Changed raw checkpoint recipe, optimizer age or audit')
        start, pending = cursor, sum(proof['frames'])
        while cursor < len(arenas) and pending > 0:
            pending -= arenas[cursor]['batches']
            cursor += 1
        calls = arenas[start:cursor]
        account_frames(proof, audit, calls)
        delayed = ordinary.delayed(BASE, slot, i)
        for j, call in enumerate(calls):
            if delayed and not j:
                require(call['post_dispatch_batches'] == call['batches']
                        and 0 < call['post_dispatch_record_s'] <= call['sample_record_s'], 'Missing E686 dispatch')
            else:
                require(not {'post_dispatch_batches', 'post_dispatch_record_s'} & call.keys(), 'Unexpected dispatch')
        primary.append(dict(index=i, delayed=delayed, **{k: calls[0][k] for k in
                       ('seconds', 'batches', 'read_s', 'inference_s', 'sample_record_s', 'neural_steps')}))
        require(proof['before'] == frames and proof['guard_s'] > 0 and not actor['oom'] and proof['ordered'][1] > 0
                and sum(proof[k][0] for k in ROUTES) == rows and sum(proof[k][1] for k in ROUTES) == update['decisions'],
                'Invalid guarded actor coverage')
        frames = [a+b for a, b in zip(frames, proof['frames'], strict=True)]
        counts = [n+proof[k][1] for n, k in zip(counts, ROUTES, strict=True)]
        require(sum(frames[:2]) == actor['replays'] and frames[2] == actor['dynamic'], 'Missing actor calls')
    require(cursor == len(arenas), 'Unmatched repairs')
    return dict(stats, checkpoints=checks, observations=observations, final_step=int(age), primary=primary,
                delivery=dict(frames=frames, decisions=counts, guard_s=sum(p['guard_s'] for p in proofs)),
                graph={k: sum(t['encoder'][k] for t in timers) for k in timers[0]['encoder']},
                peak_mib=max(t['peak_MiB'] for t in timers), ppo_s=sum(sum(t['epochs_s']) for t in timers),
                warm_s=sum(t['total_s'] for t in timers[1:]),
                **{k: sum(t[k] for t in timers) for k in ('rollout_s', 'credit_s', 'staging_s', 'save_s')})


def verify(root, mode, opening_pins):
    graph = root/'graph'
    info, finish = read_json(graph/'clock.json'), read_json(graph/'finish.json')
    require(info['pool'] == mode and mode in MODES and len(opening_pins) == len(set(opening_pins)) == 2
            and info['starts'] == [1, 1] and info['rounds'] == ROUNDS and info['serial'] is False
            and info['fresh'] == 'graph' and info['early_release'] is info['tail_release'] is info['delivery'] is True
            and not {'continuation', 'exchange', 'reciprocal', 'audit_staging', 'cross_pilot'} & info.keys(),
            'Wrong E718 schedule')
    plan = ordinary.check(root, BASE)
    learners, windows = {}, []
    for slot, (arm, pin, run) in enumerate(zip('ab', opening_pins, finish['runs'], strict=True)):
        streams = read_json(graph/f'{slot}.streams.json')
        require(set(streams) == {'actor', 'ppo'} and all(n > 1 and m == 1 for n, m in streams.values())
                and info['start'] <= run['spawn'] < run['finished'] <= finish['end'], 'Wrong CUDA streams or clock')
        learners[arm] = _lane(root, mode, slot, pin, plan, run['finished']-run['spawn'])
        run['events'] = list(map(json.loads, (graph/f'{slot}.jsonl').read_bytes().splitlines()))
        windows.append(read_json(graph/f'{slot}.handoff.json'))
    timeline = _timing(info, **finish)
    timeline['handoff'] = release_timing(timeline, windows, True)
    seconds = timeline['seconds']
    saves = sorted(e['clock'] for r in timeline['runs'] for e in r['events'] if e['event'] == 'saved')
    interior = saves[-3]-saves[1]
    games, decisions = (sum(r[k] for r in learners.values()) for k in ('games', 'decisions'))
    require(timeline['overlap_s'] > 0 and 0 < interior < seconds and games == 2*(ROUNDS-1)*GAMES,
            'Incomplete overlap or game count')
    samples = [row.split(',') for row in (graph/'gpu.csv').read_text().splitlines() if row]
    activity = mean(float(r[1]) for r in samples)
    for learner in learners.values():
        learner.update(activity=activity, sample_count=len(samples))
    return dict(learners=learners, games=games, reused=2*GAMES, decisions=decisions, seconds=seconds, timeline=timeline,
                games_h=games*3600/seconds, decisions_s=decisions/seconds,
                interior_s=interior, interior_games_h=(games-4*GAMES)*3600/interior,
                activity=activity, peak_MiB=max(int(r[2]) for r in samples), samples=len(samples))
