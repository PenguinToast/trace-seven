"""Clean-start three-way ablation of hand, agenda and ice belief supervision."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import time

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from controls import runtime_identity
from model import Policy, save, schema
from panel import digest
from scale import sources

HERE = Path(__file__).resolve().parent
ARMS = ('none', 'detached', 'shared')
LANES = ('imitation', 'scratch')


def part_hash(state, head=False):
    """Compare actual tensor bytes independently of checkpoint serialization."""
    h = hashlib.sha256()
    for name, weight in sorted(state['model'].items()):
        if name.startswith('belief.') == head:
            h.update(name.encode() + b'\0')
            h.update(weight.contiguous().view(torch.uint8).numpy().tobytes())
    return h.hexdigest()


def match(records, stage):
    reference = records['none']
    for name in ARMS:
        row = records[name]
        if (row['schedule'] != reference['schedule'] or row['fit'] != reference['fit']
                or row['initial'] != reference['initial']):
            raise ValueError('Unmatched initialization or training assignments')
        if name == 'detached':
            if (row['policy'] != reference['policy'] or row['rollouts'] != reference['rollouts']
                    or row['choices'] != reference['choices']):
                raise ValueError('Detached probe changed the baseline trajectory or policy')
            if (stage or row['fit']) and row['probe'] == reference['probe']:
                raise ValueError('Detached probe failed to learn')
    if (stage or reference['fit']) and records['shared']['policy'] == reference['policy']:
        raise ValueError('Shared supervision did not change the model')


def run(args):
    root = args.directory.resolve()
    root.mkdir(exist_ok=True, parents=True)
    if args.games % args.rollout or args.games < args.rollout * 2:
        raise ValueError('Use at least two complete PPO rollouts')
    spec = schema(2, args.runtime)
    cfg = dict(width=args.width, depth=args.depth, mechanics=True)
    torch.manual_seed(args.seed)
    initial = Policy(spec, **cfg)
    init_hash = part_hash({'model': initial.state_dict()})
    plan = dict(settings=vars(args), runtime=runtime_identity(args.runtime), source=sources(),
                initial=init_hash, rival=digest(args.rival), collection=digest(args.data / 'collection.json'),
                torch=str(torch.__version__), gpu=torch.cuda.get_device_name())
    manifest = root / 'plan.json'
    encoded = json.dumps(plan, indent=2, default=str)
    if manifest.exists():
        if manifest.read_text(encoding='utf8') != encoded:
            raise ValueError('Ablation plan changed. Use a fresh directory.')
    else:
        with manifest.open('x', encoding='utf8') as out:
            out.write(encoded)

    def invoke(script, options, log):
        cmd = [sys.executable, '-B', '-u', str(HERE / script), *map(str, options)]
        print(json.dumps(dict(time=time.time(), log=str(log), command=cmd)), flush=True)
        with log.open('x', encoding='utf8') as out:
            subprocess.run(cmd, stdout=out, stderr=subprocess.STDOUT, check=True)
        if sources() != plan['source']:
            raise RuntimeError('Training code changed during ablation')

    common = ['--runtime', args.runtime, '--deterministic']
    engine = [*common, '--binary', '--headless', '--selective', '--profile', '--workers', args.workers,
              '--parallel', args.parallel]

    def train(lane, mode, stage, folder):
        checkpoint = folder / f'{stage}.pt'
        meta = checkpoint.with_suffix('.json')
        if meta.exists():
            record = json.loads(meta.read_text(encoding='utf8'))
            if record['sha256'] != digest(checkpoint) or (record['lane'], record['mode'], record['stage']) != (lane, mode, stage):
                raise ValueError('Checkpoint changed')
            return record
        attempt = str(time.time_ns())
        temp = checkpoint.with_suffix('.' + attempt + '.pt')
        log = temp.with_suffix('.log')
        options = ['--belief-mode', mode, '--batch', 1024, '--bucket', '--seed', args.seed, '--output', temp]
        if stage:
            parent = folder / '0.pt'
            if digest(parent) != json.loads(parent.with_suffix('.json').read_text())['sha256']:
                raise ValueError('Starting checkpoint changed')
            settings = ['ppo', '--checkpoint', parent, '--reset-optimizer', '--games', args.rollout,
                        '--iterations', args.games // args.rollout, '--pool', 'varied', '--deals', args.deals,
                        '--curriculum', .5, '--matched', '--ordinary-beliefs', '--opponent', 'self',
                        '--persistent', '--bf16', '--cuda-graphs', '--gae', .8, '--value-lambda', .95,
                        '--kl-penalty', .2, '--entropy', .003, '--lr', .00012 if lane == 'scratch' else .000008]
            if lane == 'scratch':
                settings.append('--teacher-free')
            invoke('train.py', [*settings, *options, *engine], log)
        elif lane == 'imitation':
            invoke('train.py', ['fit', args.data, '--fit-games', args.fit_games, '--width', args.width,
                                '--depth', args.depth, *options, *common], log)
        else:
            save(temp, initial, torch.optim.AdamW(initial.parameters()), 0,
                 games=0, teacher_free=True, belief_mode=mode)
        state = torch.load(temp, map_location='cpu', weights_only=True)
        info = state['metadata']
        if (state['config'] != cfg or info['belief_mode'] != mode or info.get('games', 0) != stage
                or info['teacher_free'] is not (lane == 'scratch')):
            raise RuntimeError('Unexpected training ancestry')
        lines = ([json.loads(line) for line in log.read_text().splitlines() if line.startswith('{')]
                 if log.exists() else [])
        stats = [r for r in lines if 'schedule' in r]
        if stage and (sum(r['completed'] for r in stats) != stage or
                      len(stats) != args.games // args.rollout):
            raise RuntimeError('Incomplete PPO study')
        fit = next((r['fit_sha256'] for r in lines if 'fit_sha256' in r), None)
        if lane == 'imitation' and not stage:
            if (not fit or info['fit_games'] != args.fit_games
                    or not any(r.get('training_designs') == len(spec['cardIds']) for r in lines)):
                raise RuntimeError('Check training coverage')
        record = dict(stage=stage, mode=mode, lane=lane, initial=init_hash, fit=fit,
                      policy=part_hash(state), probe=part_hash(state, True), sha256=digest(temp),
                      schedule=[r['schedule'] for r in stats], choices=state['step'],
                      rollouts=[r['rollout_sha256'] for r in lines if 'rollout_sha256' in r],
                      log=log.name if lines else None, seconds=lines[-1]['seconds'] if lines else 0)
        if len(record['rollouts']) != len(stats):
            raise RuntimeError('Missing rollout digests')
        if checkpoint.exists():
            raise FileExistsError(checkpoint)
        temp.rename(checkpoint)
        with meta.open('x', encoding='utf8') as out:
            json.dump(record, out, indent=2)
        return record

    # Compare the control and probe before spending time on evaluation.
    # All three candidate panels run even when policies are identical.
    for stage in (0, args.games):
        schedules = []
        for lane in LANES:
            records = {}
            for mode in ARMS:
                folder = root / lane / mode
                folder.mkdir(exist_ok=True, parents=True)
                records[mode] = train(lane, mode, stage, folder)
            match(records, stage)
            schedules.append(records['none']['schedule'])
            print(json.dumps(dict(lane=lane, stage=stage, parity=True)), flush=True)
        if schedules[0] != schedules[1]:
            raise ValueError('Unmatched deals across lanes')
        for lane in LANES:
            for mode in ARMS:
                folder = root / lane / mode
                dest = folder / str(stage)
                if digest(args.rival) != plan['rival']:
                    raise ValueError('Frozen opponent changed')
                file = folder / f'{stage}.pt'
                if not (dest / 'report.json').exists():
                    attempt = folder / f'panel-{stage}-{time.time_ns()}'
                    invoke('panel.py', [attempt, '--checkpoint', file, '--past', args.rival, '--sample',
                                        '--deals', args.deals + '-dev', '--games', args.eval_games,
                                        '--control-cache', root / 'controls', *engine], attempt.with_suffix('.log'))
                    attempt.rename(dest)
                settings = json.loads((dest / 'report.json').read_text())['settings']
                if (settings['checkpoint'] != digest(file) or settings['past'] != plan['rival']
                        or settings['pool'] != 'dev' or settings['deals'] != args.deals + '-dev'):
                    raise ValueError('Wrong panel')
    print('Finished all ablation panels', flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--data', type=Path, required=True)
    parser.add_argument('--rival', type=Path, required=True)
    parser.add_argument('--deals', required=True)
    parser.add_argument('--seed', type=int, default=17)
    parser.add_argument('--fit-games', type=positive, default=1024)
    parser.add_argument('--games', type=positive, default=1024)
    parser.add_argument('--rollout', type=positive, default=256)
    parser.add_argument('--width', type=positive, default=192)
    parser.add_argument('--depth', type=positive, default=3)
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--workers', type=positive, default=5)
    parser.add_argument('--parallel', type=positive, default=160)
    parser.add_argument('--eval-games', type=positive, default=48)
    run(parser.parse_args())
