"""Time two independent copies of E310's audited Rust learner on one GPU.

The serialized and overlapping copies repeat the same four E288 updates.
Run from the frozen input bundle. Discard all duplicate weights and games.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from phase_bench import ORDERS, digest, evidence, rendezvous, require

ACTOR = .26
LEARNER = .66
REFEREE = '5586ad8b97ed406e02446feecb5686695054252050a021be7980cf623ae35356'
# Both no-prefill arms in E288. Includes model, AdamW, RNG and resume metadata.
REFERENCE = dict(games=1728, choices=612965,
                 historical='af26fd6a17207804d477409f149ca7272beb91aede68d44b36da5602833a70e8',
                 complete='837d87bd2fa485f1f4ec439f782fd268db994e990874b6f561392093432deebf')
SMOKE = 'b550f58c3e9caafafe98def02cd2bd3e7996ae4be379a5ac94d7a7eb62726116'


def signatures(folder, rows, smoke):
    """Bind training work to complete independent receipts, actions and tensor bytes."""
    runs = 2 if smoke else 4
    games = 2 if smoke else 432
    updates = [dict(r) for r in rows if 'iteration' in r]
    checks = [r for r in rows if 'verified' in r]
    epochs = [r['ppo'] for r in rows if 'ppo' in r]
    graphs = [{k: r[k] for k in ('graphs', 'oom', 'replays', 'dynamic')} for r in rows if 'graphs' in r]
    dispatch = [r['actor']['dispatch'] for r in rows if 'actor' in r]
    require(len(checks) == len(updates) == len(dispatch) == runs and len(epochs) == 2*runs
            and len(graphs) == (0 if smoke else runs) and all(g['oom'] == 0 for g in graphs)
            and [r['ppo_prefill'] for r in rows if 'ppo_prefill' in r] == [False]*(2*runs),
            'Changed PPO or graph coverage')
    proof = []
    for i, (update, check) in enumerate(zip(updates, checks, strict=True)):
        root = folder / f'{i:04d}'
        tape = root.with_suffix('.choices.json').read_bytes()
        audit = json.loads(root.with_suffix('.audit.json').read_bytes())
        checked = audit.pop('checked')
        pair = epochs[2*i:2*i+2]
        require(check == dict(audit, verified=games) and audit['streamed'] is True
                and audit['replayed'] == audit['disputed'] == []
                and update['games'] == games == len(checked) == len(json.loads(tape))
                and update['iteration'] == i and update['teacher_free'] is True
                and all(e['choices'] == update['decisions'] > 0 and
                        e['steps'] == sum(c['steps'] - c['passes'] for c in checked) for e in pair),
                'Incomplete or changed audit, teacher or update')
        del update['decisions_per_second']
        proof.append(dict(actions=sha256(tape).hexdigest(), audit=digest(checked),
                          schedule=sha256(root.with_suffix('.json').read_bytes()).hexdigest(),
                          update=update, metrics=digest(pair), dispatch=dispatch[i],
                          checkpoint=evidence(root.with_suffix('.pt'))))
    return dict(games=games*runs, choices=sum(r['decisions'] for r in updates),
                historical=digest([graphs, [dict(p, checkpoint=p['checkpoint'][0]) for p in proof]]),
                complete=digest(proof))


def command(output, smoke):
    workload = smoke / '.neural/e199-2.json' if smoke else Path('.neural/actor-a-source/workload.json')
    exe = smoke / '.neural/profile-e195c.exe' if smoke else Path('.neural/progress-e113b')
    checkpoint = '.neural/long-f/scratch-245760.pt'
    args = [str(workload), str(output), '--runtime', 'bun', '--exe', str(exe), '--checkpoint', checkpoint,
            '--audit-workers', '2' if smoke else '12', '--stream-audit', '--persistent-audit',
            '--repair-mismatches', '--captions', '--run-history', '--forced-passes', '--packed-rollout',
            '--defer-hashes', '--resident', '--resumable', '--parallel', '2' if smoke else '384',
            '--iterations', '2' if smoke else '4', '--seed', '53', '--lr', '3e-6', '--kl-penalty', '.2',
            '--entropy', '.003', '--length', '16', '--batch', '1024', '--epochs', '2',
            '--overlap-credit', '--catalogue-padding', '--transfer', '--device', 'cpu' if smoke else 'cuda']
    return args if smoke else args + ['--bf16', '--cuda-graphs', '--compact-graphs']


def child(root, slot, smoke):
    """Gate the next actor before opening its referee and the learner before staging."""
    import native
    import native_audit
    import referee_bench
    import resident
    import torch

    overlap = root.name == 'overlap'
    if not smoke:
        require(torch.cuda.device_count() == 1 and '4090' in torch.cuda.get_device_name(), 'Expected one 4090')
        torch.cuda.set_per_process_memory_fraction(ACTOR)
    index = slot - 2
    audit, stage, save = native_audit.StreamAudit, resident.Resident, native.save

    def mark(event):
        if not smoke:
            torch.cuda.synchronize()
        print(json.dumps(dict(event=event, index=index, clock=time.monotonic(),
                              reserved=0 if smoke else torch.cuda.memory_reserved())), flush=True)

    def begin(*args, **kwargs):
        nonlocal index
        index += 2
        if overlap:
            rendezvous(root, 'collected', index)
        mark('rollout')
        return audit(*args, **kwargs)

    def learn(*args, **kwargs):
        if not smoke:
            torch.cuda.synchronize()
            torch.cuda.empty_cache()
        mark('collected')
        if overlap:
            (root / f'collected-{index}').touch(exist_ok=False)
            rendezvous(root, 'saved', index)
        if not smoke:
            torch.cuda.set_per_process_memory_fraction(LEARNER)
        mark('learning')
        return stage(*args, **kwargs)

    def publish(*args, **kwargs):
        result = save(*args, **kwargs)
        if not smoke:
            torch.cuda.synchronize()
            torch.cuda.empty_cache()
            torch.cuda.set_per_process_memory_fraction(ACTOR)
        mark('saved')
        if overlap:
            (root / f'saved-{index}').touch(exist_ok=False)
        return result

    with patch.object(native_audit, 'StreamAudit', begin), patch.object(resident, 'Resident', learn), \
            patch.object(native, 'save', publish):
        referee_bench.run('referee', native.arguments(command(root / str(slot), smoke)))


def read(folder, slot, smoke):
    stem = folder / str(slot)
    rows = [json.loads(line) for line in stem.with_suffix('.log').read_bytes().splitlines() if line.startswith(b'{')]
    calls = 2 if smoke else 4
    require([r for r in rows if 'referee' in r] ==
            [dict(referee='audit_fast.ts', script_sha256=REFEREE)] * calls,
            'Missing E310 independent replay')
    totals = [r for r in rows if 'total_s' in r]
    require(len(totals) == calls and all(r['reused_credit'] is True and len(r['epochs_s']) == 2 for r in totals),
            'Incomplete epochs or overlapping credit')
    return dict(slot=slot, events=[r for r in rows if 'event' in r],
                peak_mib=max(r['peak_MiB'] for r in totals), proof=signatures(stem, rows, smoke))


def trial(root, mode, smoke):
    folder = root / mode
    folder.mkdir()
    procs = []
    unix_start, start = time.time(), time.monotonic()

    def wait():
        while True:
            codes = [p.poll() for p in procs]
            require(all(code in (0, None) for code in codes), 'Interleaved trainer failed')
            if None not in codes:
                return
            require(time.monotonic() - start < 1500, 'Training deadline exceeded')
            time.sleep(.02)

    try:
        for slot in range(2):
            cmd = [sys.executable, '-B', '-u', str(Path(__file__).resolve()), '--child', str(slot),
                   '--work', str(folder)]
            if smoke:
                cmd += ['--cpu-smoke', str(smoke)]
            with (folder / f'{slot}.log').open('xb') as log:
                procs.append(subprocess.Popen(cmd, stdout=log))
            if mode == 'serial':
                wait()
        wait()
        end, unix_end = time.monotonic(), time.time()
    finally:
        for p in procs:
            if p.poll() is None:
                p.kill()
            p.wait()
    return dict(mode=mode, unix_start=unix_start, unix_end=unix_end, start=start, end=end,
                runs=[read(folder, i, smoke) for i in range(2)])


def timeline(row, smoke=False):
    n = 2 if smoke else 4
    schedule = {}
    duration = row['end'] - row['start']
    require(0 < duration <= 1501 and row['unix_start'] > 0 and
            abs(row['unix_end'] - row['unix_start'] - duration) < .1, 'Inconsistent process timing')
    require([r['slot'] for r in row['runs']] == [0, 1], 'Missing trainer')
    for run in row['runs']:
        events = run['events']
        require([e['event'] for e in events] == ['rollout', 'collected', 'learning', 'saved'] * n and
                [e['index'] for e in events] == [run['slot']+2*i for i in range(n) for _ in range(4)],
                'Invalid update order')
        clocks = [e['clock'] for e in events]
        require(all(a < b for a, b in zip([row['start'], *clocks], [*clocks, row['end']])),
                'Invalid phase boundaries')
        if not smoke:
            require(0 < run['peak_mib'] <= 24576 * LEARNER and
                    all(0 < e['reserved'] <= 24576 * ACTOR * 2**20 for e in events),
                    'Unexpected memory envelope')
        for i in range(n):
            schedule[run['slot']+2*i] = clocks[4*i:4*i+4]
    if row['mode'] == 'serial':
        require(schedule[2*n-2][-1] <= schedule[1][0], 'Trainers overlapped in serial mode')
    else:
        require(row['mode'] == 'overlap', 'Unknown trial')
        for i in range(2*n-1):
            a, b = schedule[i], schedule[i+1]
            require(a[1] <= b[0] and a[3] <= b[2], 'Concurrent collectors or learners')
    common = sum(max(0., min(a[3], b[1]) - max(a[2], b[0]))
                 for a in schedule.values() for b in schedule.values())
    require(common > 0 if row['mode'] == 'overlap' else common == 0, 'Wrong overlap')
    rollout = sum(c-r for r, c, _, _ in schedule.values())
    learning = sum(s-p for _, _, p, s in schedule.values())
    outside = duration + common - rollout - learning
    require(outside >= -.001, 'Inconsistent wall clock')
    return dict(seconds=duration, rollout_s=rollout, learning_s=learning, overlap_s=common, outside_s=outside)


def compare(rows, order, smoke=False):
    require([r['mode'] for r in rows] == list(ORDERS[order]) and rows[0]['end'] <= rows[1]['start'],
            'Changed trial order')
    expected = rows[0]['runs'][0]['proof'] if smoke else REFERENCE
    if smoke:
        require(expected['historical'] == SMOKE, 'Changed CPU reference')
    for row in rows:
        timeline(row, smoke)
        require(all(run['proof'] == expected for run in row['runs']),
                'Changed teacher-free actions, receipts, epochs or checkpoint')
    return digest(expected)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument('--order', choices=ORDERS)
    group.add_argument('--child', type=int, choices=(0, 1))
    parser.add_argument('--work', type=Path)
    parser.add_argument('--cpu-smoke', type=Path, metavar='GAME')
    args = parser.parse_args()
    smoke = args.cpu_smoke.resolve(strict=True) if args.cpu_smoke else None
    if smoke:
        os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    os.environ['TRACE7_POLICY_THREADS'] = '1' if smoke else '6'
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    if args.child is not None:
        require(args.work.name in ('serial', 'overlap'), 'Unknown schedule')
        child(args.work, args.child, smoke)
    else:
        results = []
        with tempfile.TemporaryDirectory(dir=Path('.neural').resolve(), prefix='interleave-') as tmp:
            for mode in ORDERS[args.order]:
                results.append(trial(Path(tmp), mode, smoke))
                print(json.dumps(results[-1], allow_nan=False), flush=True)
            print(json.dumps(dict(order=args.order, cpu_smoke=bool(smoke),
                                  verified=compare(results, args.order, bool(smoke)))), flush=True)
