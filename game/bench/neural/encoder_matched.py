"""E633. Compare complete local updates, including rollout, verification and saves.

From game/ use python -IB bench/neural/encoder_matched.py DIR --run once
in a fresh directory. Omit --run to verify saved evidence. Add --panels
after the four separate E570 development panels have completed.
"""
import argparse
from hashlib import sha256
import json
import math
from pathlib import Path
import statistics
import subprocess
import sys
from time import monotonic

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from choice_temperature import matched_panels, summary, timings
from native_resume import _receipt
from native_trial import check_prefix, records, summary as training
from query_panel import REFERENCE, PARENTS, check_base
from stream_fixture import require


BASE = Path('.neural/choice-e570')
EXE = Path('.neural/phase-e556/trace7-sim.exe')
WORKLOAD = {'a': 'a1642900dc3d946e0e80725eb1c564233fd83c5169bbfda373186e50b374a191',
            'b': '501938b4a6c1d9df98dcca1b1ac0daf74673189d7ee151247998ebcb9b1e8686'}
SEED = {'a': 941, 'b': 947}
ORDER = ('a-dense', 'a-graph', 'b-graph', 'b-dense')
FLAGS = ('--forced-passes --current-links --captions --stream-audit --repair-mismatches '
         '--joint-recovery --persistent-audit --overlap-credit --resident --catalogue-padding '
         '--queued-ppo --ppo-no-prefill --bf16 --cuda-graphs --compact-graphs --packed-rollout '
         '--pinned-readback --defer-hashes --resumable').split()


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def command(root, name, dest, *, seeds=SEED, iterations=3, zero_entropy=False, kl=.2):
    arm = name[0]
    argv = [root/(arm+'.json'), dest, '--runtime', 'bun', '--exe', EXE, *FLAGS, '--lr', '3e-6',
            '--kl-penalty', '.2' if kl == .2 else str(kl), '--entropy', '0' if zero_entropy else '.003', '--length', '16', '--batch', '1024',
            '--epochs', '2', '--device', 'cuda', '--checkpoint', BASE/(arm+'.pt'),
            '--seed', seeds[arm], '--audit-workers', '9', '--iterations', str(iterations), '--parallel', '384']
    if name.endswith('graph'):
        argv.append('--shared-encoder')
    return list(map(str, argv))


def collect(root):
    root.mkdir()
    require(digest(EXE) == '88b381ff711e6a88dfacf3a11562988a3fa7cb8c2ad02ddfa6ec6b8bca6a7191',
            'Different local simulator')
    for arm in 'ab':
        raw = subprocess.check_output(['bun', 'bench/rust/policy_probe.ts', '--seed', 'fresh-633-'+arm,
                                       '--rounds', '3', '--shards', '1', '--shard', '0'])
        require(sha256(raw).hexdigest() == WORKLOAD[arm] and
                digest(BASE/(arm+'.pt')) == PARENTS['span-'+arm]['checkpoint'], 'Changed parent or games')
        (root/(arm+'.json')).write_bytes(raw)
    for name in ORDER:
        run_one(root, name, command(root, name, root/name))


def run_one(root, name, argv):
    """Record a single fresh child process with the E633 clocks and GPU sampling."""
    cmd = [sys.executable, '-IB', 'bench/neural/native.py', *argv]
    with (root/(name+'.log')).open('xb') as out, (root/(name+'.timing')).open('x') as clock, \
            (root/(name+'.csv')).open('xb') as samples:
        monitor = subprocess.Popen(['nvidia-smi', '-i', '0', '--format=csv,noheader,nounits', '-lms', '500',
                                    '--query-gpu=timestamp,utilization.gpu,memory.used,power.draw'], stdout=samples)
        try:
            start = monotonic()
            with subprocess.Popen(cmd, stdout=subprocess.PIPE) as proc:
                for line in proc.stdout:
                    out.write(line)
                    out.flush()
                    print(monotonic()-start, file=clock, flush=True)
                require(proc.wait() == 0, 'Training failed for '+name)
                print(monotonic()-start, file=clock)
        finally:
            if monitor.poll() is None:
                monitor.terminate()
            monitor.wait()


def verify_passes(epochs, timer, steps, choices, shared):
    require(len(epochs) == len(timer['epochs_s']) == 2
            and all(p['steps'] == steps and p['choices'] == choices for p in epochs)
            and ('encoder' in timer) == shared, 'Missing observations or PPO pass')
    parts = [timer[k] for k in ('rollout_s', 'credit_s', 'staging_s', 'save_s')] + timer['epochs_s']
    require(all(math.isfinite(t) and t > 0 for t in parts) and math.isclose(sum(parts), timer['total_s']),
            'Invalid training clock')
    if shared:
        g = timer['encoder']
        require(g['eligible'] + g['dynamic'] == sum(p['batches'] for p in epochs)
                and 0 < g['captures'] <= min(3, g['eligible']) and 0 < g['capture_host_s'] <= sum(parts[-2:])
                and 0 < g['projected'] < g['dense'] == sum(p['padding'][k]['allocated']
                    for p in epochs for k in ('board', 'actions'))
                and g['readout'] >= sum(p['padding']['actions']['allocated'] for p in epochs),
                'Invalid graph coverage')


def result(folder, *, seeds=SEED, workload=WORKLOAD, iterations=3, concurrent_s=None, zero_entropy=False, kl=.2,
           gpu_csv=None, seat_critic=None, parent_sha=None):
    arm, mode = folder.name.split('-')
    shared = mode == 'graph'
    parent = PARENTS['span-'+arm]['checkpoint'] if parent_sha is None else parent_sha
    concurrent = concurrent_s is not None
    base = folder.parent.parent if concurrent else folder.parent
    raw = (base/(arm+'.json')).read_bytes()
    require(sha256(raw).hexdigest() == workload[arm], 'Wrong deal schedule')
    rounds = [dict(r, parallel=384) for r in json.loads(raw)['rounds']]
    args = json.loads((folder/'args.json').read_bytes())
    require(args['initial_sha256'] == args['checkpoint_sha256'] == parent and args['seed'] == seeds[arm]
            and args['workload_sha256'] == workload[arm] and args['start_iteration'] == 0
            and args.get('shared_encoder', False) is shared and args['iterations'] == len(rounds) == iterations
            and args['device'] == 'cuda' and args['audit_workers'] == 9 and args['runtime'] == 'bun'
            and all(args[k[2:].replace('-', '_')] is True for k in FLAGS)
            and args['batch'] == 1024 and args['length'] == 16 and args['lr'] == 3e-6
            and args.get('seat_critic') == seat_critic
            and args['kl_penalty'] == kl and args['entropy'] == (0. if zero_entropy else .003) and args['epochs'] == 2,
            'Wrong matched training protocol')
    log = records(folder)
    if concurrent:
        elapsed = concurrent_s
    else:
        times = list(map(float, folder.with_suffix('.timing').read_text().splitlines()))
        require(len(times) == len(log)+1 and all(0 < x < y for x, y in zip(times, times[1:])),
                'Missing process clock')
        elapsed = times[-1]
    data = training(folder, rounds, 'scratch', elapsed, run_history=True, access_links=True, current_links=True)
    require(0 < data['iterations_s'] <= data['wall_s'] and data['games'] == iterations*432, 'Invalid wall time')
    updates = [row for row in log if 'iteration' in row]
    timers = [row for row in log if 'total_s' in row]
    passes = [row['ppo'] for row in log if 'ppo' in row]
    require(len(passes) == 2*iterations and len(list(folder.glob('*.pt'))) == iterations, 'Incomplete training run')
    steps, checks, opening = [], [], None
    for i, (spec, update, timer) in enumerate(zip(rounds, updates, timers, strict=True)):
        path = folder/f'{i:04d}.pt'
        state = torch.load(path, weights_only=True, map_location='cpu')
        meta = state['metadata']
        saved = meta['resume']
        audit = json.loads(path.with_suffix('.audit.json').read_bytes())
        actions = json.loads(path.with_suffix('.choices.json').read_bytes())
        proof = dict(iteration=i, seed=spec['seed'], rollout_sha256=update['rollout_sha256'],
                     behavior_sha256=update['behavior_sha256'],
                     **{k: audit[k] for k in ('checked', 'disputed', 'replayed')})
        _receipt(proof, i, spec)
        require(saved['audit'] == proof and saved['initial_sha256'] == parent and meta['teacher_free'] is True
                and saved['teacher_free'] is True and saved['workload_sha256'] == workload[arm]
                and saved['next_iteration'] == i+1 and state['step'] == 2*(i+1) and meta['games'] == 432*(i+1)
                and meta.get('shared_encoder', False) is shared and saved['config'].get('shared_encoder', False) is shared
                and meta.get('seat_critic') == saved['config'].get('seat_critic') == seat_critic
                and saved['config']['entropy'] == args['entropy'] and saved['config']['kl_penalty'] == kl
                and all(len(m) == r['steps']-r['passes'] for m, r in zip(actions, audit['checked'], strict=True)),
                'Checkpoint does not match verified games')
        if i == 0:
            opening = saved['rng']['shuffle']
        n = sum(map(len, actions))
        verify_passes(passes[2*i:2*i+2], timer, n, update['decisions'], shared)
        steps.append(n)
        checks.append(digest(path))
    sample_file = gpu_csv or (folder.parent/'gpu.csv' if concurrent else folder.with_suffix('.csv'))
    samples = [float(line.split(',')[1]) for line in sample_file.read_text().splitlines() if line]
    data.update(checkpoints=checks, observations=sum(steps), sample_count=len(samples),
                activity=statistics.mean(samples), peak_mib=max(t['peak_MiB'] for t in timers),
                ppo_s=sum(sum(t['epochs_s']) for t in timers),
                warm_s=sum(t['total_s'] for t in timers[1:]),
                **{k: sum(t[k] for t in timers) for k in ('rollout_s', 'credit_s', 'staging_s', 'save_s')})
    if shared:
        data['graph'] = {k: sum(t['encoder'][k] for t in timers) for k in timers[0]['encoder']}
    return data, opening, {k: v for k, v in args.items() if k not in ('output', 'shared_encoder')}


def report(root, panels=False):
    output = {}
    old, new = [], []
    if panels:
        check_base(BASE)
    for arm in 'ab':
        dense, graph = (root/f'{arm}-{kind}' for kind in ('dense', 'graph'))
        before, after = result(dense), result(graph)
        check_prefix(dense, graph, 1, identical_updates=False)
        require(before[1:] == after[1:], 'Different options or opening shuffle')
        row = output[arm] = dict(dense=before[0], graph=after[0])
        if panels:
            base = BASE/(arm+'-0.6')
            groups = []
            for key in ('dense', 'graph'):
                folder = root/'panels'/f'{arm}-{key}'
                change, test, ref, current, prior = matched_panels(folder, base)
                require(change == 'checkpoint' and test['checkpoint'] == row[key]['checkpoints'][-1]
                        and ref['checkpoint'] == PARENTS['span-'+arm]['checkpoint']
                        and ref['reference'] == REFERENCE and ref['deals'] == 'choice-e570-'+arm+'-dev'
                        and ref['pool'] == 'dev' and len(current) == len(prior) == 144
                        and ref['past'] == digest(BASE/'past.pt') and ref['temperature'] == .6
                        and ref['manual'] and ref['sample'] and ref['search'] == 0 and ref['refinement'] is None
                        and ref['runtime'] == 'bun' and ref['deterministic'] and ref['split_controls']
                        and ref['profiles'] == {'net': 'manual-compact-9-pass'},
                        'Different opponent, endpoint or evaluation grid')
                row[key]['panel_s'] = timings(folder, True, ref['controls'])
                groups.append(current)
            row['performance'] = summary(*groups)
            old.extend(groups[0])
            new.extend(groups[1])
    if panels:
        output['combined'] = summary(old, new)
    return output


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('root', type=Path)
    p.add_argument('--run', action='store_true')
    p.add_argument('--panels', action='store_true')
    args = p.parse_args()
    if args.run:
        collect(args.root)
    print(json.dumps(report(args.root, args.panels), allow_nan=False))
