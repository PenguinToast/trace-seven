"""Verify a neutral actor opening and the first nonzero diagonal PPO update.

Use --run once with the E809 inputs. Read back on CPU without that option.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import device_lock
from dual_report import digest, require
import e769_inputs as source
import encoder_matched
from model import load
import streaming_check as control
import streaming_resident


ROOT = Path('.neural/interaction-e814')


def run():
    plan = source.plan()
    opened = control.opening()
    args = encoder_matched.command(source.ROOT, control.OLD.name, ROOT/'fork', seeds=plan.seeds,
                                   iterations=plan.rounds)
    args[0] = str(ROOT/'opening.json')
    for k, v in (('--checkpoint', plan.parents['a']), ('--exe', plan.exe), ('--iterations', 1)):
        args[args.index(k)+1] = str(v)
    args.extend(['--carry-adam', '--streaming-encoder', digest(streaming_resident.LIBRARY.read_bytes()),
                 '--interaction-gain', '1.0'])
    with device_lock():
        ROOT.mkdir()
        (ROOT/'opening.json').write_text(json.dumps(opened))
        with (ROOT/'fork.log').open('xb') as out, (ROOT/'fork.err').open('xb') as err:
            subprocess.run([sys.executable, '-IB', 'bench/neural/native.py', *args],
                           stdout=out, stderr=err, check=True)


def check():
    control.report()
    require(control.opening() == json.loads((ROOT/'opening.json').read_bytes()), 'Different opening')
    old = torch.load(control.LIVE/'0000.pt', map_location='cpu', weights_only=True)
    net, state = load(ROOT/'fork/0000.pt', old['schema'], 'cpu')
    meta = state['metadata']
    resume = meta['resume']
    other = old['metadata']['resume']
    require(net.config == dict(old['config'], interaction_gain=1.) and meta['teacher_free'] is True
            and meta['interaction_gain'] == resume['config']['interaction_gain'] == 1.
            and resume['initial_sha256'] == other['initial_sha256'] == source.HASHES['a']
            and control.same(resume['rng'], other['rng']) and control.same(resume['audit'], other['audit'])
            and dict(other['config'], interaction_gain=1.) == resume['config'], 'Different treatment')
    for suffix in ('choices', 'audit'):
        left, right = (json.loads((root/f'0000.{suffix}.json').read_bytes()) for root in (control.LIVE, ROOT/'fork'))
        if suffix == 'choices':
            require(left == right, 'Different sampled moves')
        else:
            require(len(right['checked']) == 432 and right['checked'] == left['checked']
                    and not right['disputed'] and not right['replayed'], 'Different independent audits')
    names, = resume['parameter_names']
    require(names == other['parameter_names'][0]+['interaction.weight'], 'Changed parameter order')
    steps = {item['step'].item() for item in state['optimizer']['state'].values()}
    clock = {item['step'].item() for item in old['optimizer']['state'].values()}
    require(steps == clock and len(clock) == 1 and next(iter(clock)) > source.AGES['a'], 'AdamW age')
    norms = net.interaction.weight.detach().norm(dim=1).tolist()
    require(all(0. < x < float('inf') for x in norms), 'Inactive interaction')
    logs = [list(map(json.loads, path.read_bytes().splitlines()))
            for path in (control.LIVE.with_suffix('.log'), ROOT/'fork.log')]
    rows = [next(row for row in log if 'rollout_sha256' in row) for log in logs]
    require(all(rows[0][key] == rows[1][key] for key in ('rollout_sha256', 'behavior_sha256', 'decisions'))
            and all(sum('ppo' in row for row in log) == 2 for log in logs), 'Changed raw inputs')
    return dict(games=432, decisions=rows[1]['decisions'], norms=norms, age=next(iter(clock)),
                seconds=logs[1][-1]['total_s'])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--run', action='store_true')
    if parser.parse_args().run:
        run()
    print(json.dumps(check()))
