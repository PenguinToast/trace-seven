"""E718. Compare weights pooled after each pair of rollouts against half steps.

From game/ use pool_training.py {merge,half} --stage then --run. On CPU
use --check then --evaluate. Use --panels and --direct for read-only scores.
After an interrupted publication use --finalize to verify and finish only.
"""
import argparse
from copy import copy
from dataclasses import dataclass
import json
from pathlib import Path
import sys
from uuid import uuid4

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import device_lock
import continued_training as ordinary
import delivery_training
from encoder_matched import digest
import encoder_overlap
from native_trial import records
import pool_update as step
from stream_fixture import require


BASE = Path('.neural/continued-e686')
ROOT = Path('.neural/pool-e718')
OPENINGS = ['aec3bfb8429bf2f0a270ae97ddbcaf49956b340da2a4ea772e80a8836cc86bd3',
            'a56741214b619db4b24dafed461d5cfdb7c4d0ff28ffd6272e36a9dce4ea12bb']
RECIPE = dict(dispatch=True, two_step=False)
PLAN = ordinary.schedule(RECIPE)


def opening(arm):
    return BASE/'graph'/(arm+'-graph')/'0000.pt'


def check(root, mode):
    require(mode in step.MODES and root.resolve() == (ROOT/mode).resolve(), 'Unexpected arm directory')
    ordinary.check(root, RECIPE)
    require([digest(opening(arm)) for arm in 'ab'] == OPENINGS, 'Changed common first updates')
    return PLAN.rounds


def command(root, slot, target, mode):
    check(root, mode)
    cmd = ordinary.command(root, slot, target, RECIPE)
    idx = cmd.index('--checkpoint')
    cmd[idx:idx+2] = ['--resume', str(opening('ab'[slot])), '--resume-sha256', OPENINGS[slot]]
    return cmd


def trial(slot, mode):
    arm = 'ab'[slot]
    return step.Trial(mode, PLAN.parents[arm], PLAN.fingerprints[arm], OPENINGS[slot])


class Dispatch(delivery_training.Actor):
    """E686 dispatch schedule on the original iteration numbers."""
    def __init__(self, args, play, slot):
        resumed = copy(args)
        resumed.checkpoint = args.resume
        super().__init__(resumed, play)
        self.slot = slot

    def __call__(self, *args, simulator, **kw):
        if simulator.shadow and ordinary.delayed(RECIPE, self.slot, 1+len(self.proofs)):
            kw['dispatch_before_record'] = True
        return super().__call__(*args, simulator=simulator, **kw)


def reference():
    baseline, _ = ordinary.report(BASE, RECIPE)
    require([baseline['learners'][a]['checkpoints'][0] for a in 'ab'] == OPENINGS,
            'Different reference updates')
    return baseline


def stage(root, mode):
    reference()
    root.mkdir(parents=True)
    for arm in 'ab':
        name = arm+'.json'
        (root/name).write_bytes((BASE/name).read_bytes())
    check(root, mode)


def age(opt):
    values = {float(s['step']) for s in opt['state'].values()}
    require(len(values) == 1 and len(opt['state']) == 100, 'Incomplete private AdamW history')
    value, = values
    require(value.is_integer() and value > 0, 'Invalid update age')
    return int(value)


def reduce_arm(directory, arm, mode, checks, *, publish=False):
    """Reconstruct each actual rollout policy from authenticated raw updates.

    Readback derives the source optimizer from the round indices, without
    trusting the trainer's history selection logic. Final artifacts are for
    inference only. The raw branch checkpoints retain both private histories.
    """
    from native_resume import Boundary
    require(len(checks) == PLAN.rounds and checks[0] == OPENINGS['ab'.index(arm)], 'Wrong population')
    parent_pin, parent = step.load(PLAN.parents[arm], PLAN.fingerprints[arm])
    weights = parent['model']
    home = directory/(arm+'-graph')
    passes = [r['ppo']['batches'] for r in records(home) if 'ppo' in r]
    require(len(passes) == 2*(len(checks)-1), 'Wrong PPO count')
    previous = []
    for i, expected in enumerate(checks):
        _, raw = step.load(home/f'{i:04d}.pt' if i else opening(arm), expected)
        require(raw['config'] == parent['config'] and raw['schema'] == parent['schema']
                and raw['catalog_hash'] == parent['catalog_hash']
                and raw['optimizer']['param_groups'] == parent['optimizer']['param_groups'],
                'Unexpected architecture or optimizer')
        if i:
            index = i-(2 if mode == 'merge' else 1)
            origin = previous[-(i-index)] if index >= 0 else parent
            tag = checks[index] if index >= 0 else parent_pin
            proof = dict(mode=mode, index=i, previous=checks[i-1], optimizer=tag,
                         **step.signature(weights, origin['optimizer']))
            require(raw['metadata']['pool'] == proof and
                    age(raw['optimizer']) == age(origin['optimizer']) + sum(passes[2*i-2:2*i]),
                    'Wrong input weights, optimizer, private age or prior save')
        if mode == 'half' or i % 2:
            left = weights if mode == 'half' else previous[-1]['model']
            weights = step.midpoint(left, raw['model'])
        previous = [*previous[-1:], raw]

    metadata = dict(teacher_free=True, profile=parent['schema']['profile'], games=432*len(checks),
                    pool=dict(mode=mode, parent=parent_pin, raw=checks, weights=step.tensors(weights.items())))
    final = home/'endpoint.pt'
    if publish and not final.exists():
        temp = final.with_suffix('.'+uuid4().hex+'.partial')
        with temp.open('xb') as stream:
            torch.save(dict(schema=parent['schema'], config=parent['config'], catalog_hash=parent['catalog_hash'],
                            model=weights, metadata=metadata, step=2*len(checks)), stream)
        Boundary.sync(temp)
        temp.rename(final)
    pin, finished = step.load(final)
    require(finished['metadata'] == metadata and finished['schema'] == parent['schema']
            and finished['catalog_hash'] == parent['catalog_hash'] and finished['config'] == parent['config']
            and finished['step'] == 2*len(checks) and 'optimizer' not in finished
            and step.tensors(finished['model'].items()) == metadata['pool']['weights'],
            'Unexpected pooled policy')
    return pin


def report(mode, *, publish=False):
    import paired_suffix
    root = ROOT/mode
    check(root, mode)
    result = paired_suffix.verify(root, mode, OPENINGS)
    result['mode'] = mode
    for arm, data in result['learners'].items():
        data['endpoint'] = reduce_arm(root/'graph', arm, mode, data['checkpoints'], publish=publish)
    return result


@dataclass(frozen=True)
class Evaluated:
    mode: str
    data: dict

    def panel(self, arm):
        return ROOT/self.mode/'graph/panels'/(arm+'-graph')

    def checkpoint(self, arm):
        return ROOT/self.mode/'graph'/(arm+'-graph')/'endpoint.pt'

    def fingerprint(self, arm):
        return self.data['learners'][arm]['endpoint']


def panels(mode, *, direct=False, play=False, check_only=False):
    from exchange_panels import Endpoint, suite
    require(not direct or (mode == 'merge' and not play and not check_only), 'Direct is readback only')
    control = (Evaluated('half', report('half')) if direct else
               Endpoint(BASE/'graph', PLAN.rounds-1, reference()['learners']))
    output = suite(mode, {'control': control, mode: Evaluated(mode, report(mode))},
                   check=check_only, play=play)
    output['baseline'] = 'half' if direct else 'ordinary'
    return output


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('mode', choices=step.MODES)
    cmd = parser.add_mutually_exclusive_group()
    for flag in ('stage', 'run', 'panels', 'direct', 'check', 'evaluate', 'finalize'):
        cmd.add_argument('--'+flag, action='store_true')
    opt = parser.parse_args()
    root = ROOT/opt.mode
    if opt.stage:
        stage(root, opt.mode)
    elif opt.panels or opt.direct or opt.evaluate or opt.check:
        print(json.dumps(panels(opt.mode, direct=opt.direct, play=opt.evaluate,
                                check_only=opt.check), allow_nan=False))
    else:
        if opt.run:
            with device_lock():
                reference()
                encoder_overlap.launch(root, root/'graph', tail_release=True, fresh='graph',
                                       delivery=True, pool=opt.mode)
        print(json.dumps(report(opt.mode, publish=opt.run or opt.finalize), allow_nan=False))
