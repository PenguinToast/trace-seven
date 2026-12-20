"""E769. Verify both audited prefixes and their exact continuation after OOM.

From game/ use scatter_readback.py with the training Python. CPU only.
The timed comparison uses only the uninterrupted, synchronized ABBA segment.
"""
from copy import copy
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from delivery_training import account_frames
from duplex_worker import PHASES, _timing
from encoder_matched import digest, verify_passes
from encoder_overlap import release_timing, same
import native
from native_resume import Boundary, _receipt
from native_trial import records, summarize_updates
from ordered_actor import ROUTES
from scatter_crossover import BASE, CONFIG, ROUNDS, lane, training
from scatter_resume import CAPS, HASHES, RESUME, ROOT, START, checkpoint
from stream_fixture import require


# No finish.json survives a failed child. Pin the observed last write of
# the launcher's failure log, including shutdown, before moving any files.
FAILURE_END = 1797770728.899984
FAILURE_LOG = 'f9d26c2be98229186cd0e5af1a5135b397207847a1da3b45dbc6b04f7bf09acd'
GAMES = 432


def read(path):
    return json.loads(path.read_bytes())


def clock(root, start):
    graph = root/'graph'
    info = read(graph/'clock.json')
    require(info['starts'] == [start]*2 and info['rounds'] == ROUNDS and info['serial'] is False
            and info['fresh'] == 'graph' and info['continuation'] == CONFIG
            and all(info[k] is True for k in ('early_release', 'tail_release', 'delivery')),
            'Unexpected paired run')
    events = [list(map(json.loads, (graph/f'{i}.jsonl').read_bytes().splitlines())) for i in (0, 1)]
    if start == 0:
        require(digest(root/'drive.err') == FAILURE_LOG and not (graph/'finish.json').exists()
                and 'scatter_resume' not in info and 'caps' not in info, 'Changed failure evidence')
        elapsed = FAILURE_END-info['unix_start']
        for slot, trace in enumerate(events):
            expected = [(2*i+slot, k) for i in range(START) for k in PHASES]
            expected += [(2*START+slot, k) for k in PHASES[:2-slot]]
            require([(e['index'], e['event']) for e in trace] == expected
                    and all(a['clock'] < b['clock'] for a, b in zip(trace, trace[1:]))
                    and info['start'] < trace[0]['clock'] < trace[-1]['clock'] <= info['start']+elapsed,
                    'Unexpected interrupted update')
        return dict(seconds=elapsed, unix_start=info['unix_start'], unix_end=FAILURE_END,
                    end_source='failure log last write', failure_sha256=FAILURE_LOG,
                    last_save_s=events[1][-2]['clock']-info['start'])
    require(info['scatter_resume'] == RESUME and info['caps'] == CAPS, 'Unexpected restart capacity')
    return completion(graph, info, events)


def completion(graph, info, events):
    """Join both learner clocks to the terminal and early-release observations."""
    finish = read(graph/'finish.json')
    require(len(finish['runs']) == 2 and abs(finish['end']-info['start']-(finish['unix_end']-info['unix_start'])) < .1,
            'Unexpected restart clock')
    for slot, run in enumerate(finish['runs']):
        run['events'] = events[slot]
        streams = read(graph/f'{slot}.streams.json')
        require(info['start'] <= run['spawn'] < run['finished'] <= finish['end']
                and set(streams) == {'actor', 'ppo'} and all(n > 1 and m == 1 for n, m in streams.values()),
                'Invalid learner lifetime or capture streams')
    result = _timing(info, **finish)
    result['handoff'] = release_timing(result, [read(graph/f'{i}.handoff.json') for i in (0, 1)], True)
    return result


def completed(log, count, tail=()):
    """A saved update has both PPO passes and a final timer. Reject any extra training."""
    chunks, first = [], 0
    for end, row in enumerate(log, 1):
        if 'total_s' in row:
            chunk = log[first:end]
            require(len(chunk) >= 7 and all('arena' in r for r in chunk[:-6])
                    and all(k in r for k, r in zip(('verified', 'replays', 'iteration', 'ppo', 'ppo', 'total_s'),
                                                    chunk[-6:], strict=True)), 'Invalid rollout or PPO order')
            chunks.append(chunk)
            first = end
    require(len(chunks) == count and len(log)-first == len(tail)
            and all(k in r for k, r in zip(tail, log[first:], strict=True)), 'Unexpected unfinished training')
    return chunks


def compare_abort(slot):
    """The failed process recorded all of A's choices and only a prefix of B's."""
    before = checkpoint(slot).parent/'0008'
    after = ROOT/'graph'/before.parent.name/'0008'
    original = read(before.with_suffix('.failed.json' if slot else '.choices.json'))
    resumed = read(after.with_suffix('.choices.json'))
    require(read(before.with_suffix('.json')) == read(after.with_suffix('.json'))
            and len(original) == len(resumed) == GAMES and sum(map(len, original)) > 0
            and all(a == b[:len(a)] for a, b in zip(original, resumed, strict=True)),
            'Different actions after restore')
    if not slot:
        a, b = (read(p.with_suffix('.audit.json')) for p in (before, after))
        require(original == resumed and a['streamed'] and all(a[k] == b[k] for k in ('checked', 'replayed', 'disputed')),
                'Different full audit after restore')
    return dict(matched_actions=sum(map(len, original)), matched_audits=GAMES if not slot else 0)


def arguments(root, slot, plan):
    arm = 'ab'[slot]
    folder = root/'graph'/(arm+'-graph')
    args = native.arguments(training.command(root, slot, folder, CONFIG))
    resumed = root == ROOT
    if resumed:
        args.checkpoint = None
        args.resume, args.resume_sha256 = checkpoint(slot), HASHES[slot]
    expected = dict(vars(args), profile='manual-compact-9-pass', workload_sha256=plan.pins[arm],
                    initial_sha256=plan.fingerprints[arm], start_iteration=START if resumed else 0,
                    checkpoint_sha256=None if resumed else plan.fingerprints[arm])
    del expected['mechanics_weight'], expected['action_attention_lr']
    require(json.loads(json.dumps(expected, default=str)) == read(folder/'args.json'),
            'Changed parent, deal stream, continuation or PPO recipe')
    return args


def restore(args, raw, rounds, schema, *, start=START):
    """Independently exercise native checkpoint admission and AdamW restore on CPU."""
    cpu = copy(args)
    cpu.device = 'cpu'
    boundary = Boundary(cpu, raw)
    with torch.random.fork_rng(devices=[]):
        model, state = boundary.read(cpu, schema, rounds)
        opt = native.native_optimizer(model, args.lr)
        rng = np.random.default_rng()
        boundary.restore(model, state, opt, rng)
        same(dict(model.state_dict()), dict(state['model']))
        same(opt.state_dict(), state['optimizer'])
        streams = state['metadata']['resume']['rng']
        require(boundary.start == start and rng.bit_generator.state == streams['shuffle']
                and torch.equal(torch.get_rng_state(), streams['cpu'])
                and torch.equal(boundary.cuda_rng, streams['cuda']), 'Changed optimizer boundary or RNG')
    return dict(checkpoint=str(args.resume), sha256=args.resume_sha256, next_iteration=boundary.start,
                model_and_adam_restored_on_cpu=True, optimizer_slots=len(opt.state),
                saved_cuda_rng_bytes=streams['cuda'].numel(), shuffle_restored=True)


def advance(rng, epochs):
    """Reproduce learning.batches RNG consumption from padded 16-step block counts."""
    for p in epochs:
        blocks, rem = divmod(p['padding']['steps']['allocated'], 16)
        require(not rem and p['batches'] == (blocks+63)//64, 'Changed block or batch coverage')
        rng.shuffle(list(range(blocks)))
        order = copy(rng)
        for start in range(0, blocks//64, 16):
            order.shuffle(list(range(min(16, blocks//64-start))))


def check_delivery(proof, audit, arenas, graph, choices, before):
    account_frames(proof, audit, arenas)
    after = [a+b for a, b in zip(before, proof['frames'], strict=True)]
    require(proof['before'] == before and proof['guard_s'] > 0 and proof['ordered'][1] > 0
            and after[0]+after[1] == graph['replays'] and after[2] == graph['dynamic']
            and sum(proof[k][0] for k in ROUTES) == sum(d['steps']-d['passes'] for d in audit['checked'])
            and sum(proof[k][1] for k in ROUTES) == choices, 'Incorrect resumed delivery')
    return after


def segment(args, raw, rounds, start, end, seconds, rng, age, plan, *, trailing=None,
            delivery=None, validate_update=None):
    slot = 'ab'.index(args.output.name[0])
    arm, folder = 'ab'[slot], args.output
    paths = [folder/f'{i:04d}.pt' for i in range(start, end)]
    require(sorted(folder.glob('*.pt')) == paths, 'Missing or duplicate weights')
    log = records(folder)
    if trailing is None:
        trailing = ('arena', 'verified', 'replays') if not start and not slot else ()
    chunks = completed(log, end-start, trailing)
    result = summarize_updates(folder, [r for chunk in chunks for r in chunk], rounds[start:end], 'scratch',
                               seconds, run_history=True, access_links=True, current_links=True, start=start)
    require(result['games'] == (end-start)*GAMES and 0 < result['iterations_s'] <= seconds,
            'Invalid committed game count or learner wall')
    proofs = read(folder/'delivery.json') if start else []
    if delivery is None:
        rows = lane(log, proofs, **RESUME) if start else []
    else:
        rows = delivery(log, proofs, start, end)
    config = Boundary(args, raw).config
    before = [0, 0, 0]
    checkpoints, observations, frames = [], 0, 0
    witness = sha256()
    initial_age = age
    for i, (path, chunk) in enumerate(zip(paths, chunks, strict=True), start):
        verified, graph, update, first, second, timer = chunk[-6:]
        epochs = [first['ppo'], second['ppo']]
        arenas = [r['arena'] for r in chunk[:-6]]
        evidence = [path.with_suffix(k).read_bytes() for k in ('.audit.json', '.choices.json')]
        for data in evidence:
            witness.update(sha256(data).digest())
        audit, actions = map(json.loads, evidence)
        proof = dict(iteration=i, seed=rounds[i]['seed'], rollout_sha256=update['rollout_sha256'],
                     behavior_sha256=update['behavior_sha256'],
                     **{k: audit[k] for k in ('checked', 'replayed', 'disputed')})
        _receipt(proof, i, rounds[i])
        require(verified == dict(verified=GAMES, **{k: v for k, v in audit.items() if k != 'checked'})
                and audit['streamed'] is True and not audit['disputed'] and not graph['oom']
                and update['forced_passes'] == sum(d['passes'] for d in audit['checked'])
                and 0 < update['decisions'] and 'two_step_credit' not in update
                and timer['effective_lr'] == 3e-6 and timer['ppo_no_prefill'] is True
                and all('frame_storage_rows' not in a and 'post_dispatch_batches' not in a for a in arenas)
                and all(len(t) == d['steps']-d['passes'] and all(type(n) is int and n >= 0 for n in t)
                        for t, d in zip(actions, audit['checked'], strict=True)), 'Inconsistent audit or tape')
        n = sum(map(len, actions))
        observations += n
        frames += sum(a['batches'] for a in arenas)
        require(frames == graph['replays']+graph['dynamic'], 'Missing actor frames')
        if start:
            before = check_delivery(proofs[i-start], audit, arenas, graph, update['decisions'], before)
        else:
            # The failed run did not publish a delivery ledger. Require all
            # committed primaries in each lane to have no repairs.
            require(not audit['replayed'] and len(arenas) == 1 and arenas[0]['games'] == GAMES
                    and arenas[0]['neural_steps'] == n
                    and arenas[0]['steps'] == n+update['forced_passes'], 'Unverified prefix frames')
        verify_passes(epochs, timer, n, update['decisions'], True)
        advance(rng, epochs)
        age += sum(p['batches'] for p in epochs)
        if i == start:
            result.update(initial_step=initial_age, first_step=age, first_pass_batches=[p['batches'] for p in epochs])
        data = path.read_bytes()
        state = torch.load(BytesIO(data), map_location='cpu', weights_only=True)
        meta, moments = state['metadata'], state['optimizer']['state']
        saved = meta['resume']
        require(meta['teacher_free'] is saved['teacher_free'] is True and saved['audit'] == proof
                and saved['initial_sha256'] == plan.fingerprints[arm] and saved['workload_sha256'] == plan.pins[arm]
                and Path(meta['source']) == plan.parents[arm] and saved['next_iteration'] == i+1
                and meta['games'] == GAMES*(i+1) and state['step'] == 2*(i+1)
                and all(meta[k] is True for k in ('shared_encoder', 'carry_adam', 'ppo_no_prefill', 'queued_ppo'))
                and saved['config'] == config and saved['rng']['shuffle'] == rng.bit_generator.state
                and len(moments) == 100 and {float(s['step']) for s in moments.values()} == {age},
                'Changed checkpoint ancestry, audit, PPO shuffle or optimizer steps')
        if validate_update:
            validate_update(i, meta, update, timer, n)
        checkpoints.append(sha256(data).hexdigest())
    result.update(observations=observations, checkpoints=checkpoints, final_step=age, passes=2*len(paths),
                  actor_frames=frames, audit_and_choices_sha256=witness.hexdigest())
    return result, state['schema'], rows


def learner(slot, failed_s, resumed_s):
    arm = 'ab'[slot]
    plan = training.check(BASE, CONFIG)
    old, new = (arguments(root, slot, plan) for root in (BASE, ROOT))
    raw = old.workload.read_bytes()
    require(raw == new.workload.read_bytes(), 'Changed deals after restart')
    rounds = native.schedules(json.loads(raw), ROUNDS, old.parallel)
    rng = np.random.default_rng(plan.seeds[arm])
    prefix, schema, _ = segment(old, raw, rounds, 0, START, failed_s, rng, plan.ages[arm], plan)
    require(prefix['checkpoints'][-1] == HASHES[slot], 'Changed restore boundary')
    boundary = dict(restore(new, raw, rounds, schema), adam_steps=prefix['final_step'], **compare_abort(slot))
    suffix, _, rows = segment(new, raw, rounds, START, ROUNDS, resumed_s, rng, prefix['final_step'], plan)
    totals = {k: prefix[k]+suffix[k] for k in ('games', 'decisions', 'observations', 'passes',
                                              'replayed', 'disputed', 'checkpoints')}
    return dict(totals, prefix=prefix, resume=boundary, suffix=suffix, final_step=suffix['final_step']), rows


def measure(trace, lanes):
    """Time three complete update pairs per block from the second learner's save clock."""
    saves = [e for e in trace if e['event'] == 'saved']
    order, block = RESUME['order'], RESUME['block']
    stamps = [e['clock'] for e in saves]
    require([e['index'] for e in saves] == list(range(2*START+1, 2*ROUNDS, 2))
            and all(a < b for a, b in zip(stamps, stamps[1:]))
            and len(lanes) == 2 and all(len(v) == len(order)*block == len(saves) for v in lanes),
            'Incomplete paired save clock')
    blocks = []
    for j, mode in enumerate(order):
        first, last = j*block, (j+1)*block-1
        rows = [r for v in lanes for r in v[first+1:last+1]]
        blocks.append(dict(actor='ordinary' if mode == 'A' else 'scatter', first=START+first+1, last=START+last,
                           games=GAMES*len(rows), seconds=stamps[last]-stamps[first],
                           **{k: sum(r[k] for r in rows) for k in rows[0]}))
    results = dict(blocks=blocks)
    for mode in ('ordinary', 'scatter'):
        group = [b for b in blocks if b['actor'] == mode]
        totals = {k: sum(b[k] for b in group) for k in group[0] if k not in ('actor', 'first', 'last')}
        seconds = totals['seconds']
        results[mode] = dict(totals, games_h=totals['games']*3600/seconds, decisions_s=totals['voluntary']/seconds)
    return results


def report():
    failed = clock(BASE, 0)
    timeline = clock(ROOT, START)
    idle = timeline['unix_start']-failed['unix_end']
    require(idle >= 0, 'Overlapping launches')
    seconds = failed['seconds'] + timeline['seconds']
    learners, lanes = {}, []
    for slot, arm in enumerate('ab'):
        learners[arm], rows = learner(slot, failed['seconds'], timeline['seconds'])
        lanes.append(rows)
    games, choices = (sum(v[k] for v in learners.values()) for k in ('games', 'decisions'))
    trained = sum(v['suffix']['games'] for v in learners.values())
    timeline.update(games=trained, games_h=trained*3600/timeline['seconds'])
    require(games == 20736 and len({h for v in learners.values() for h in v['checkpoints']}) == 2*ROUNDS,
            'Repeated checkpoint or missing games')
    return dict(games=games, decisions=choices, seconds=seconds, games_h=games*3600/seconds,
                decisions_s=choices/seconds, idle_excluded_s=idle, failed=failed, timeline=timeline,
                learners=learners, scatter=measure(timeline['runs'][1]['events'], lanes),
                note='Both process intervals include startup and shutdown. Failure end uses the launcher error '
                     'log timestamp. Original delivery and handoff ledgers were lost. Checkpoints, audit records, '
                     'tape lengths, optimizer steps and both PPO shuffles cover every saved update. '
                     'Only the restarted ABBA blocks contribute to the delivery comparison.')


if __name__ == '__main__':
    torch.set_num_threads(1)
    print(json.dumps(report(), allow_nan=False))
