"""E809. Exercise the optional streaming path through one ordinary audited save.

From game/ use --run once with the E769 fixtures, E627 and E807 libraries.
Without --run only compare the saved CPU results. No evaluation or promotion.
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
import streaming_resident


ROOT = Path('.neural/streaming-e809')
OLD = source.ROOT/'graph/a-graph'
LIVE = ROOT/'live'


def opening():
    plan = source.plan()
    raw = (source.ROOT/'a.json').read_bytes()
    require(digest(raw) == plan.pins['a'] and digest(plan.parents['a'].read_bytes()) == plan.fingerprints['a']
            and digest(plan.exe.read_bytes()) == plan.exe_sha256, 'Changed policy, engine or deals')
    return dict(rounds=json.loads(raw)['rounds'][:1])


def run():
    plan = source.plan()
    args = encoder_matched.command(source.ROOT, OLD.name, OLD, seeds=plan.seeds, iterations=plan.rounds)
    args[:2] = [str(ROOT/'open.json'), str(LIVE)]
    for k, v in (('--checkpoint', plan.parents['a']), ('--exe', plan.exe), ('--iterations', 1)):
        args[args.index(k)+1] = str(v)
    args.extend(['--carry-adam', '--streaming-encoder', digest(streaming_resident.LIBRARY.read_bytes())])
    source_data = opening()
    with device_lock():
        ROOT.mkdir()
        (ROOT/'open.json').write_text(json.dumps(source_data))
        with LIVE.with_suffix('.log').open('xb') as out, LIVE.with_suffix('.err').open('xb') as err:
            subprocess.run([sys.executable, '-IB', 'bench/neural/native.py', *args],
                           stdout=out, stderr=err, check=True)


def same(left, right):
    if type(left) is not type(right):
        return False
    if torch.is_tensor(left):
        return left.dtype == right.dtype and torch.equal(left, right)
    if isinstance(left, dict):
        return left.keys() == right.keys() and all(same(left[k], right[k]) for k in left)
    if isinstance(left, (tuple, list)):
        return len(left) == len(right) and all(same(a, b) for a, b in zip(left, right))
    return left == right


def report():
    require(opening() == json.loads((ROOT/'open.json').read_bytes()), 'Wrong opening')
    old, new = [torch.load(p/'0000.pt', map_location='cpu', weights_only=True) for p in (OLD, LIVE)]
    key = digest(streaming_resident.LIBRARY.read_bytes())
    require(new['metadata']['streaming_encoder'] == key and 'streaming_encoder' not in old['metadata']
            and all(x['metadata']['teacher_free'] is True for x in (old, new)), 'Wrong streaming comparison')
    for k in ('schema', 'config', 'catalog_hash', 'model', 'optimizer', 'step'):
        require(same(old[k], new[k]), 'Changed '+k)
    a, b = (x['metadata']['resume'] for x in (old, new))
    require(a['initial_sha256'] == b['initial_sha256'] == source.HASHES['a']
            and a['next_iteration'] == b['next_iteration'] == 1 and same(a['rng'], b['rng'])
            and same(a['audit'], b['audit']), 'Changed resume evidence')
    for suffix in ('choices', 'audit'):
        left, right = (json.loads((folder/f'0000.{suffix}.json').read_bytes()) for folder in (OLD, LIVE))
        if suffix == 'choices':
            require(left == right, 'Different sampled moves')
        else:
            require(len(right['checked']) == 432 and right['checked'] == left['checked']
                    and not right['disputed'] and not right['replayed'], 'Changed independent audits')
    rows = list(map(json.loads, LIVE.with_suffix('.log').read_bytes().splitlines()))
    require(sum('ppo' in row for row in rows) == 2 and rows[-1]['total_s'] > 0, 'Expected two PPO passes')
    return dict(games=432, decisions=next(row['decisions'] for row in rows if 'rollout_sha256' in row),
                seconds=rows[-1]['total_s'], streaming_encoder=key, matches=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--run', action='store_true')
    if parser.parse_args().run:
        run()
    print(json.dumps(report()))
