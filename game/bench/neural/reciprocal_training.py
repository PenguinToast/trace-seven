"""E690. Matched live reciprocal play from E689's verified first updates.

From game/ use reciprocal_training.py ROOT --stage before training.
Use --run after E689 completes, omit for readback. Use --evaluate on CPU
after the ordinary E689 panels to play only the new candidates.
"""
import argparse
import json
from pathlib import Path
import statistics
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import device_lock
from continued_source import PARENTS, PINS, ROUNDS, SEEDS
from ordered_actor import ROUTES
import continued_training as ordinary
import delivery_training
from duplex_worker import _timing
from encoder_matched import verify_passes, digest
import encoder_overlap
from native_resume import _receipt
from native_trial import records, summary
import reciprocal as league
from reciprocal import CONTROL, GAMES, ORDINARY, read_json, folder, opening, seal, roles
from stream_fixture import require


def stage(root):
    ordinary.check(CONTROL, ORDINARY)
    root.mkdir()
    for arm in 'ab':
        src = CONTROL/(arm+'.json')
        (root/src.name).write_bytes(src.read_bytes())
    ordinary.check(root, ORDINARY)


def _recipe(args):
    return {k: v for k, v in args.items() if k not in {
        'output', 'workload', 'checkpoint', 'checkpoint_sha256', 'resume', 'resume_sha256', 'start_iteration'}}


def _verify_input(root, slot, plan):
    arm = 'ab'[slot]
    args = read_json(folder(root/'graph', slot)/'args.json')
    control = read_json(folder(CONTROL/'graph', slot)/'args.json')
    require(_recipe(args) == _recipe(control) and args['seed'] == SEEDS[arm]
            and args['workload_sha256'] == PINS[arm] and Path(args['workload']).resolve() == (root/(arm+'.json')).resolve()
            and Path(args['resume']).resolve() == opening(slot).resolve()
            and args['resume_sha256'] == plan['opening'][slot] and args['start_iteration'] == 1
            and args['checkpoint'] is args['checkpoint_sha256'] is None
            and args['initial_sha256'] == PARENTS[arm]['checkpoint'], 'Different parent, seed or learning recipe')
    schedules = read_json(root/(arm+'.json'))['rounds']
    streams = read_json(root/'graph'/f'{slot}.streams.json')
    require(set(streams) == {'actor', 'ppo'} and all(n > 1 and m == 1 for n, m in streams.values())
            and len(schedules) == ROUNDS, 'Wrong CUDA capture or rounds')
    return [dict(s, parallel=384) for s in schedules[1:]]


def verify_exchange(entries, index, parents):
    """Rejoin both receipts by policy, seat assignment, chance stream and audit."""
    assignment = roles(index)
    for slot, entry in enumerate(entries):
        proof, home = entry['proof'], entry['folder']
        rows, decisions = entry['rows'], entry['decisions']
        stem = home/f'{index:04d}.pt'
        if not assignment:
            require(proof == dict(index=index, home=parents[slot]) and entry['physical'] == rows
                    and not stem.with_suffix('.offer.json').exists(), 'Wrong ordinary learner')
            continue
        other = entries[1-slot]
        sent, received = entry['offer'], other['offer']
        require(sent['binding'] == league.bind(slot, index, assignment, parents, entry['audit']['checked'])
                and sent['physical_rows'] == entry['physical'] and sent['receipt']['seats'] == GAMES
                and 0 < sent['receipt']['decisions'] <= sent['receipt']['rows'] <= entry['physical']
                and sent['receipt']['bytes'] > 0 and len(sent['receipt']['sha256']) == 64
                and read_json(stem.with_suffix('.paired.json')) == proof
                and proof == dict(index=index, policies=parents, sent=seal(sent), received=seal(received),
                                  rows=rows, decisions=decisions, behavior=entry['behavior']),
                'Changed actor identity or audit binding')
        for k, n in (('rows', rows), ('decisions', decisions)):
            require(n == sent['physical_'+k] - sent['receipt'][k] + received['receipt'][k],
                    'Invalid reciprocal accounting')


def _steps(state):
    moments = state['optimizer']['state']
    steps = {float(s['step']) for s in moments.values()}
    require(len(moments) == 100 and len(steps) == 1, 'Different optimizer ages')
    return steps.pop()


def _lane(root, slot, plan, elapsed, *, pilot=False):
    arm = 'ab'[slot]
    home = folder(root/'graph', slot)
    schedules = _verify_input(root, slot, plan)
    if pilot:
        schedules = schedules[:1]
    stats = summary(home, schedules, 'scratch', elapsed, run_history=True, access_links=True,
                    current_links=True, start=1)
    logs = records(home)
    timers = [r for r in logs if 'total_s' in r]
    passes = [r['ppo'] for r in logs if 'ppo' in r]
    updates = [r for r in logs if 'iteration' in r]
    deliveries = read_json(home/'delivery.json')
    activations = [r for r in logs if 'replays' in r]
    arenas = [r['arena'] for r in logs if 'arena' in r]
    require(len(passes) == 2*len(schedules) and len(list(home.glob('*.pt'))) == len(schedules)
            and not list(home.glob('*.away.bin')) and 0 < stats['iterations_s'] <= elapsed,
            'Missing passes, leaked transfers, or invalid wall time')
    origin = torch.load(opening(slot), map_location='cpu', weights_only=True)
    age = _steps(origin)
    recipe = origin['metadata']['resume']['config']
    steps = [plan['opening'][slot]]
    rows = []
    cursor = 0
    previous = [0, 0, 0]
    rival = [0, 0]
    for i, (spec, update, timer, delivery, actor) in enumerate(zip(
            schedules, updates, timers, deliveries, activations, strict=True), 1):
        stem = home/f'{i:04d}.pt'
        audit = read_json(stem.with_suffix('.audit.json'))
        moves = read_json(stem.with_suffix('.choices.json'))
        proof = update['reciprocal']
        require(all(len(t) == c['steps']-c['passes'] for t, c in zip(moves, audit['checked'], strict=True))
                and delivery['proof'] == proof and actor['oom'] == 0, 'Wrong physical choices or actor')
        physical = sum(map(len, moves))
        epoch = passes[2*i-2:2*i]
        observed = proof.get('rows', physical)
        verify_passes(epoch, timer, observed, update['decisions'], True)
        age += sum(p['batches'] for p in epoch)
        state = torch.load(stem, map_location='cpu', weights_only=True)
        meta = state['metadata']
        boundary = meta['resume']
        receipt = dict(iteration=i, seed=spec['seed'], rollout_sha256=update['rollout_sha256'],
                       behavior_sha256=update['behavior_sha256'],
                       **{k: audit[k] for k in ('checked', 'replayed', 'disputed')})
        _receipt(receipt, i, spec)
        pin = digest(stem)
        require(meta['reciprocal'] == proof and boundary['audit'] == receipt
                and boundary['initial_sha256'] == PARENTS[arm]['checkpoint']
                and meta['teacher_free'] is boundary['teacher_free'] is True
                and boundary['config'] == recipe and boundary['workload_sha256'] == PINS[arm]
                and meta['games'] == (i+1)*GAMES and boundary['next_iteration'] == i+1
                and state['step'] == 2*(i+1) and _steps(state) == age
                and read_json(stem.with_suffix('.published.json')) == dict(sha256=pin),
                'Changed checkpoint, learning recipe or audit')
        steps.append(pin)
        start = cursor
        cursor += 1
        while cursor < len(arenas) and arenas[cursor]['games'] != GAMES:
            cursor += 1
        calls = arenas[start:cursor]
        require(calls and calls[0]['games'] == GAMES and sum(c['games'] for c in calls[1:]) == len(audit['replayed']),
                'Incomplete collection or repairs')
        p = delivery['delivery']
        offer = None
        transition = i+1 < ROUNDS and bool(roles(i)) != bool(roles(i+1))
        require(('retired' in delivery) == transition, 'Unrecorded graph transition')
        if transition:
            retired = delivery['retired']
            require(len(retired) == 3 and all(type(v) is int and v >= 0 for v in retired)
                    and sum(retired) > 0 and retired[0 if roles(i) else 2] == 0, 'Wrong graph set')
        if roles(i):
            offer = read_json(stem.with_suffix('.offer.json'))
            live = p['live']
            changes = [b-a for a, b in zip(previous+rival, live+p['rival'], strict=True)]
            batches = sum(c['batches'] for c in calls)
            collected = sum(c['neural_steps'] for c in calls)
            require(changes[0] == 0 and min(changes) >= 0 and batches <= sum(changes) <= 2*batches
                    and collected >= physical and (collected == physical or audit['replayed']),
                    'Invalid split graph or discarded rows')
            previous, rival = live, p['rival']
        else:
            delivery_training.account_frames(p, audit, calls)
            require(p['before'] == previous and sum(p[k][1] for k in ROUTES)
                    == update['decisions'], 'Incomplete ordered delivery')
            previous = [a+b for a, b in zip(previous, p['frames'], strict=True)]
        require(sum(previous[:2]) == actor['replays'] and previous[2] == actor['dynamic'],
                'Wrong actor graph counts')
        rows.append(dict(folder=home, audit=audit, offer=offer, proof=proof, physical=physical,
                         rows=observed, decisions=update['decisions'], behavior=update['behavior_sha256']))
    require(cursor == len(arenas), 'Unaccounted actor output')
    return dict(stats, checkpoints=steps, final_step=int(age)), rows


def report(root):
    graph = root/'graph'
    info = read_json(graph/'clock.json')
    finish = read_json(graph/'finish.json')
    plan = info['reciprocal']
    require(league.check(root, plan) == info['rounds'] and info['starts'] == [1, 1]
            and info['serial'] is False and info['delivery'] and info['tail_release']
            and len(finish['runs']) == 2, 'Invalid league clock')
    learners, evidence, windows = {}, [], []
    for slot, run in enumerate(finish['runs']):
        stats, rows = _lane(root, slot, plan, run['finished']-run['spawn'])
        learners['ab'[slot]] = stats
        evidence.append(rows)
        run['events'] = list(map(json.loads, (graph/f'{slot}.jsonl').read_bytes().splitlines()))
        windows.append(read_json(graph/f'{slot}.handoff.json'))
    timing = encoder_overlap._timing(info, **finish)
    encoder_overlap.release_timing(timing, windows, True)
    for i, entries in enumerate(zip(*evidence, strict=True), 1):
        verify_exchange(entries, i, [learners[a]['checkpoints'][i-1] for a in 'ab'])
    seconds = timing['seconds']
    samples = [r.split(',') for r in (graph/'gpu.csv').read_text().splitlines() if r]
    games, decisions = [sum(r[k] for r in learners.values()) for k in ('games', 'decisions')]
    require(games == (ROUNDS-1)*GAMES*2, 'Count new games only')
    crossed = sum(bool(roles(i)) for i in range(ROUNDS))
    return dict(learners=learners, games=games, decisions=decisions, seconds=seconds,
                games_h=games*3600/seconds, decisions_s=decisions/seconds, reused=2*GAMES,
                crossed=crossed*GAMES*2, exchanged_seats=crossed*GAMES*2,
                activity=statistics.mean(float(r[1]) for r in samples), peak_MiB=max(int(r[2]) for r in samples))


def main(root, run, evaluate, check):
    if run:
        with device_lock():
            plan = league.assignment()
            encoder_overlap.launch(root, root/'graph', tail_release=True, fresh='graph', delivery=True, league=plan)
    result = report(root)
    if evaluate or check:
        from exchange_panels import Endpoint, suite
        baseline, _ = ordinary.report(CONTROL, ORDINARY)
        control = Endpoint(CONTROL/'graph', ROUNDS-1, baseline['learners'])
        candidate = Endpoint(root/'graph', ROUNDS-1, result['learners'])
        result['panel'] = suite('reciprocal', dict(control=control, reciprocal=candidate),
                                check=check, play=evaluate)
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    mode = parser.add_mutually_exclusive_group()
    for command in ('stage', 'run', 'check', 'evaluate'):
        mode.add_argument('--'+command, action='store_true')
    args = parser.parse_args()
    if args.stage:
        stage(args.root)
    else:
        print(json.dumps(main(args.root, args.run, args.evaluate, args.check), allow_nan=False))
