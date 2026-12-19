"""E416. Matched compact 9 Scratch PPO with and without a frozen board encoder.

Use E398's worker arguments for each sequential arm, with separate native
processes and the same transfer, training seed, deals and held-out controls.
Only the treatment removes the twelve encoder tensors from AdamW.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_catalogue
import queue_duplex
import queue_native as queue
import queue_panel_pair
from panel_pair_proof import _round
from queue_compact_recent import panel


ROUNDS = 16
ARMS = ('control', 'frozen')
SEEDS = {'encoder-a': 577, 'encoder-b': 587}
PAIRS = {name: (seed, ARMS if i == 0 else ARMS[::-1]) for i, (name, seed) in enumerate(SEEDS.items())}
SCRIPTS = {
    'native.py': '1b62ca3cf7acf4f531149e4d3868c73a94c72fb7369264929d245b5d75b6a5d1',
    'native_trial.py': '3ba9417cc6c0dd60f9f6b2e83c7c09dc3c0976362e6308ac639d51eb67177043',
    'learning.py': '59d051d132b32e4b7ab4e4f98623aa9a080b1cb3487d23be28a9f06d92aa962c',
    'horizon_inputs.py': 'ee63e8519f581869bd007c677750df1b75f1fb27dba07258d649f1d94c94716d',
}
BOARD = ('design.weight', 'text.weight', 'zone.weight', 'piece.weight', 'piece.bias', 'send.0.weight',
         'send.0.bias', 'receive.weight', 'local_norm.weight', 'local_norm.bias', 'input_norm.weight',
         'input_norm.bias')


def arguments(argv):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('trial', type=Path)
    p.add_argument('directory', type=Path)
    p.add_argument('--encoder-order', required=True)
    for key in ('scratch', 'past', 'exe'):
        p.add_argument('--'+key, type=Path, required=True)
    p.add_argument('--smoke', action='store_true')
    args = p.parse_args(argv)
    root = args.directory
    if (root.parent != Path('.neural') or root.resolve() != Path.cwd()/root or root.name not in PAIRS
            or args.trial.name != 'native_trial.py'
            or any(queue.digest(args.trial.with_name(f)) != sha for f, sha in SCRIPTS.items())):
        raise ValueError('Expected the pinned E416 learner')
    args.training_seed, args.order = PAIRS[root.name]
    if args.encoder_order != args.order[0]+'-first':
        raise ValueError('Changed encoder experiment order')
    args.control_cache = Path(str(root)+'-controls')
    args.seed, args.deals, args.runtime = root.name, root.name+'-dev', 'bun'
    args.iterations, args.slots, args.games, args.workers = (2, 2, 1, 2) if args.smoke else (ROUNDS, 384, 144, 12)
    args.parallel = args.games
    return args


def command(root, arm, seed, exe, smoke):
    if arm not in ARMS or SEEDS.get(root.name) != seed:
        raise ValueError('Unknown encoder arm or seed')
    argv = queue_duplex.command(root, 0, seed, exe, smoke)
    argv[:2] = [str(root/'workload.json'), str(root/arm)]
    argv[argv.index('--iterations')+1] = '2' if smoke else str(ROUNDS)
    return argv + (['--freeze-board'] if arm == 'frozen' else [])


class Encoder:
    """Reconstruct parameter positions independently of the trainer's filter."""
    def __init__(self, root, arm):
        import torch
        import model

        self.initial = root/'scratch.pt'
        if queue.digest(self.initial) != queue.read(root/'experiment.json')['initial']:
            raise ValueError('Changed compact anchor')
        self.frozen = arm == 'frozen'
        state = torch.load(self.initial, map_location='cpu', weights_only=True)
        self.parent = state['model']
        self.schema, self.config = state['schema'], state['config']
        if (self.schema.get('profile') != 'manual-compact-9-pass' or state['metadata']['teacher_free'] is not True
                or self.config != dict(width=192, depth=3, mechanics=True) or 'optimizer' in state):
            raise ValueError('Unexpected Scratch initialization')
        with torch.random.fork_rng(devices=[]):
            net = model.Policy(self.schema, **self.config)
        names = [k for k, v in net.named_parameters() if v.requires_grad]
        if len(names) != 104 or not set(BOARD) <= set(names):
            raise ValueError('Changed encoder parameter layout')
        self.trainable = [k for k in names if not self.frozen or k not in BOARD]
        self.previous = self.parent['state.weight']
        self.evidence = dict(checked=0, frozen=self.frozen, tensors=len(BOARD),
                             parameters=len(self.trainable), unchanged=[], adam_steps=[])

    def check(self, path, marker):
        import torch

        e = self.evidence
        i = e['checked']
        if path.name != f'{i:04d}.pt' or queue.digest(path) != marker['files']['.pt']:
            raise ValueError('Wrong checkpoint order or digest')
        state = torch.load(path, map_location='cpu', weights_only=True)
        meta, weights = state['metadata'], state['model']
        if (meta['teacher_free'] is not True or meta['source'] != str(self.initial)
                or state['step'] != (i+1)*2 or state['schema'] != self.schema or state['config'] != self.config
                or meta.get('freeze_board') is not (True if self.frozen else None)
                or weights.keys() != self.parent.keys()):
            raise ValueError('Changed encoder treatment or ancestry')
        same = sum(torch.equal(weights[k].view(torch.uint8), self.parent[k].view(torch.uint8)) for k in BOARD)
        if (same == len(BOARD)) != self.frozen or torch.equal(weights['state.weight'], self.previous):
            raise ValueError('Encoder freeze or active projection update failed')
        optimizer = state['optimizer']
        group, = optimizer['param_groups']
        if group['params'] != list(range(len(self.trainable))) or group['lr'] != 3e-6:
            raise ValueError('Wrong AdamW parameter group')
        slots = optimizer['state']
        expected = {j for j, k in enumerate(self.trainable) if not k.startswith('belief.')}
        if set(slots) != expected:
            raise ValueError('Unexpected active AdamW tensors')
        for j, key in enumerate(self.trainable):
            if j in expected and any(slots[j][k].shape != weights[key].shape for k in ('exp_avg', 'exp_avg_sq')):
                raise ValueError('AdamW state misaligned')
        active = slots[self.trainable.index('state.weight')]
        step = active['step'].item()
        if (not float(step).is_integer() or step <= (e['adam_steps'][-1] if i else 0)
                or not torch.isfinite(weights['state.weight']).all() or not active['exp_avg_sq'].gt(0).any()
                or not all(torch.isfinite(active[k]).all() for k in ('exp_avg', 'exp_avg_sq'))):
            raise ValueError('Inactive or invalid AdamW state')
        e['unchanged'].append(same)
        e['adam_steps'].append(int(step))
        e['checked'] += 1
        self.previous = weights['state.weight']


def worker(args, arm):
    """Verify restored checkpoints before training and every new one before its marker."""
    import torch

    started = time.monotonic()
    torch.set_num_threads(2)
    root = args.directory
    guard = Encoder(root, arm)
    prefix, receipt = queue.prefix, queue.receipt

    def restore(folder, identity, count):
        rows = prefix(folder, identity, count)
        for i, row in enumerate(rows):
            guard.check(folder/f'{i:04d}.pt', row)
        return rows

    def publish(path, marker):
        guard.check(path.with_suffix('').with_suffix('.pt'), marker)
        receipt(path, marker)

    cmd = command(root, arm, args.training_seed, args.exe, args.smoke)
    with patch.multiple(queue, prefix=restore, receipt=publish):
        queue_catalogue.worker(args.trial.with_name('native.py'), cmd, started)
    if guard.evidence['checked'] != args.iterations:
        raise ValueError('Incomplete encoder verification')


def train(trial, args, arm, argv, specs, schema):
    root, folder = args.directory, args.directory/arm
    started = time.monotonic()
    with folder.with_suffix('.log').open('wb') as out:
        subprocess.run([sys.executable, '-B', '-u', __file__, '--train', arm, *argv], check=True, stdout=out)
    guard = Encoder(root, arm)
    commits = [queue.read(folder/f'{i:04d}.ready.json') for i in range(len(specs))]
    for i, marker in enumerate(commits):
        _round(folder, i, specs[i], marker)
        guard.check(folder/f'{i:04d}.pt', marker)
    saved = queue.read(folder/'args.json')
    stats = trial.summary(folder, specs, 'scratch', commits[-1]['wall_s'],
                          run_history=True, access_links=True, current_links=True)
    _, state = trial.load(folder/f'{len(specs)-1:04d}.pt', schema, 'cpu')
    meta = state['metadata']
    if (meta['games'] != stats['games'] or saved.get('freeze_board') is not (True if arm == 'frozen' else None)
            or saved.get('overlap_credit') is not True or saved['checkpoint_sha256'] != queue.digest(root/'scratch.pt')
            or saved['workload_sha256'] != queue.digest(root/'workload.json')):
        raise ValueError('Changed encoder population or training settings')
    trial.check_conversion(folder, saved, meta, len(specs), None)
    stats.update(timing_segments=len({m['segment'] for m in commits}), encoder=guard.evidence,
                 epoch2=trial.rate_diagnostics(folder, saved, state, 3e-6, len(specs)),
                 process_and_checks_s=time.monotonic()-started)
    print(json.dumps(dict(arm=arm, games=stats['games'], wall_s=stats['wall_s'])), flush=True)
    return stats


def compare(args, argv):
    import native_trial as trial
    trial.torch.set_num_threads(2)
    root = args.directory
    base = trial.schema(2, 'bun')
    with patch.object(queue_panel_pair, 'SCRIPTS', SCRIPTS):
        specs = queue_panel_pair.prepare(trial, args, argv[1:], base)
    schema = dict(base, profile=trial.ARMS['v9-pass'])
    resumed = any(root.glob('*/*.ready.json'))
    perf = {arm: train(trial, args, arm, argv, specs, schema) for arm in args.order}
    trial.check_prefix(root/'control', root/'frozen', 1, identical_updates=False)
    direct = panel(args, 'direct', root/'scratch.pt', queue.read(root/'experiment.json')['initial'], warm=False)
    changes = {}
    for count in (args.iterations, args.iterations//2):
        results = {}
        for arm in args.order:
            stem = root/arm/f'{count-1:04d}'
            expected = queue.read(stem.with_suffix('.ready.json'))['files']['.pt']
            results[arm] = panel(args, f'{arm}-{count}', stem.with_suffix('.pt'), expected, warm=True)
        changes[str(count)] = {arm: list(trial.contrast(direct, results[arm])) for arm in args.order}
        changes[str(count)]['paired'] = list(trial.contrast(results['control'], results['frozen']))
    result = dict(performance=perf, resumed=resumed, changes=changes)
    queue.receipt(root/'study.json', result)
    print(json.dumps(result, allow_nan=False), flush=True)


def main(argv):
    arm = argv[1] if argv[0] == '--train' else None
    argv = argv[2:] if arm else argv
    args = arguments(argv)
    os.environ['TRACE7_POLICY_THREADS'] = '2' if args.smoke else '6'
    sys.path.insert(0, str(args.trial.resolve().parent))
    if arm:
        worker(args, arm)
    else:
        compare(args, argv)


if __name__ == '__main__':
    main(sys.argv[1:])
