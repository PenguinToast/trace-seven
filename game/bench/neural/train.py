"""Fit, improve and evaluate the full-pool open-decklist player."""
import argparse
import json
import math
import random
import statistics
import sys
import time
from pathlib import Path

import torch

# Embedded Python distributions can disable the default script directory.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from collect import positive
from learning import Sequence, dataset, designs, epoch
from model import Policy, load, save, schema


def report(**values):
    print(json.dumps(values, allow_nan=False), flush=True)


def arena_config(args):
    config = dict(pool=args.pool, seed=args.deals, parallel=args.parallel, maxSteps=args.max_steps,
                  manual=args.manual)
    if args.decks:
        config['decks'] = json.loads(args.decks.read_text(encoding='utf8'))
    return config


def compare(model, args):
    """Repeat the same opening, replacing just one baseline seat each time."""
    jobs = []
    for i in range(args.start, args.start + args.games):
        for side in ('corp', 'runner'):
            other = 'runner' if side == 'corp' else 'corp'
            for pilot in (args.baseline, 'net'):
                jobs.append({'index': i, side: pilot, other: args.opponent})
    results, _ = play(arena_config(args), jobs, {'net': model}, args.sample)
    for j, side in enumerate(('corp', 'runner')):
        baseline = results[2*j::4]
        neural = results[2*j+1::4]
        pairs = [(a, b) for a, b in zip(baseline, neural) if a.get('winner') and b.get('winner')]
        differences = [int(b['winner'] == side) - int(a['winner'] == side) for a, b in pairs]
        se = statistics.stdev(differences) / math.sqrt(len(pairs)) if len(pairs) > 1 else None
        report(side=side, opponent=args.opponent, baseline=args.baseline, pairs=len(pairs),
               excluded=args.games - len(pairs), neural_stalls=sum('winner' not in b for b in neural),
               wins=sum(b['winner'] == side for a, b in pairs),
               baseline_wins=sum(a['winner'] == side for a, b in pairs),
               delta=statistics.mean(differences) if pairs else None,
               paired_95_half_width=1.96 * se if se is not None else None)
    if args.results:
        with args.results.open('x', encoding='utf8') as f:
            for job, result in zip(jobs, results):
                print(json.dumps(dict(job, outcome=result)), file=f)


def improve(model, optimizer, step, args, rng):
    networks = {'net': model}
    if args.past:
        networks['past'], _ = load(args.past, model.spec, model.device)
    opponents = ['self', 'self', 'past' if args.past else 'self', 'hard']
    for iteration in range(args.iterations):
        jobs = []
        for i in range(args.games):
            index = args.start + args.games * iteration + i
            opponent = rng.choice(opponents) if args.opponent == 'league' else args.opponent
            job = dict(index=index, corp='net', runner='net')
            if opponent != 'self':
                job[rng.choice(['corp', 'runner'])] = opponent
            jobs.append(job)
        results, trajectories = play(arena_config(args), jobs, networks, sample=True, record=True)
        sequences = [Sequence([t[0] for t in seq], int(seq[-1][0][3]), [t[1:] for t in seq])
                     for seq in trajectories]
        report(iteration=iteration + 1, completed=sum('winner' in g for g in results),
               scheduled=len(jobs), trajectories=len(sequences))
        if not sequences:
            raise RuntimeError('No complete trajectories. Check stalled games.')
        # Reuse only the fresh batch. Discard opponent actions, including those
        # played by a frozen earlier version of this network.
        for _ in range(args.epochs):
            metrics = epoch(model, optimizer, sequences, args, rng, rl=True)
            report(ppo=metrics)
            step += metrics['choices']
        save(args.output, model, optimizer, step)


def main(args):
    start = time.monotonic()
    torch.set_num_threads(2)
    torch.manual_seed(args.seed)
    torch.set_float32_matmul_precision('high')
    rng = random.Random(args.seed)
    device = torch.device(args.device)
    spec = schema()
    checkpoint = None
    if args.checkpoint:
        net, checkpoint = load(args.checkpoint, spec, device)
    else:
        net = Policy(spec, args.width, args.depth).to(device)
    step = checkpoint['step'] if checkpoint else 0
    report(device=torch.cuda.get_device_name(device) if device.type == 'cuda' else 'cpu',
           parameters=sum(p.numel() for p in net.parameters()), prints=len(spec['cardIds']), prior_choices=step)
    if args.mode == 'eval':
        compare(net, args)
    else:
        if args.output.exists():
            raise FileExistsError('Choose a new checkpoint output path')
        optimizer = torch.optim.AdamW(net.parameters(), lr=args.lr, fused=device.type == 'cuda')
        if checkpoint:
            optimizer.load_state_dict(checkpoint['optimizer'])
            for group in optimizer.param_groups:
                group['lr'] = args.lr
        if args.mode == 'ppo':
            improve(net, optimizer, step, args, rng)
        else:
            train, valid = dataset(args.data, spec)
            report(training_seats=len(train), validation_seats=len(valid),
                   training_designs=len(set().union(*(designs(s) for s in train[::2]))))
            for i in range(args.epochs):
                metrics = epoch(net, optimizer, train, args, rng)
                step += metrics['choices']
                report(epoch=i+1, train=metrics, validation=epoch(net, None, valid, args, rng) if valid else None)
                save(args.output, net, optimizer, step)
    report(seconds=round(time.monotonic() - start, 2),
           peak_MiB=torch.cuda.max_memory_allocated(device) // 2**20 if device.type == 'cuda' else None)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest='mode', required=True)
    for mode in ('fit', 'ppo', 'eval'):
        p = modes.add_parser(mode)
        p.add_argument('--device', choices=['cuda', 'cpu'], default='cuda' if torch.cuda.is_available() else 'cpu')
        p.add_argument('--seed', type=int, default=17)
        p.add_argument('--checkpoint', type=Path, required=mode == 'eval')
        if mode != 'eval':
            p.add_argument('--output', type=Path, required=True)
            p.add_argument('--epochs', type=positive, default=1 if mode == 'fit' else 2)
            p.add_argument('--batch', type=positive, default=512)
            p.add_argument('--length', type=positive, default=16)
            p.add_argument('--width', type=positive, default=256)
            p.add_argument('--depth', type=positive, default=4)
            p.add_argument('--lr', type=float, default=3e-4 if mode == 'fit' else 1e-5)
        if mode == 'fit':
            p.add_argument('data', type=Path)
        else:
            pools = ['all', 'standard', 'open', 'starter']
            p.add_argument('--games', type=positive, default=58 if mode == 'eval' else 32)
            p.add_argument('--pool', choices=pools + (['swiss'] if mode == 'eval' else []),
                           default='swiss' if mode == 'eval' else 'all')
            p.add_argument('--decks', type=Path, help='custom [Corp, Runner] deck pair')
            p.add_argument('--manual', action='store_true')
            p.add_argument('--deals', default=mode)
            p.add_argument('--start', type=int, default=0, help='first deal index')
            p.add_argument('--parallel', type=positive, default=64)
            p.add_argument('--max-steps', type=positive, default=3000)
            levels = ['easy', 'medium', 'hard']
            if mode == 'ppo':
                p.add_argument('--iterations', type=positive, default=1)
                p.add_argument('--opponent', choices=levels + ['self', 'league'], default='self')
                p.add_argument('--past', type=Path, help='frozen opponent for the league')
            else:
                p.add_argument('--opponent', choices=levels, default='hard')
                p.add_argument('--baseline', choices=levels, default='hard')
                p.add_argument('--sample', action='store_true', help='sample moves instead of greedy play')
                p.add_argument('--results', type=Path, help='new file for per-deal results')
    main(parser.parse_args())
