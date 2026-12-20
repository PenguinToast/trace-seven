"""E709. Compare the first simultaneous crossed pair with E690's saved pair.

Use cross_trial.py ROOT --stage during E690. --run acquires the local
GPU lock. Omit the flag to check the pilot on CPU. Zero learning games.
"""
import argparse
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import device_lock
from encoder_matched import digest
import encoder_overlap
import engine_release
from native_trial import records
import reciprocal as league
from reciprocal import folder, read_json, GAMES
import reciprocal_training as training
from stream_fixture import require


REFERENCE = Path('.neural/reciprocal-e690/graph')
OPENING = ['9bf1b5974f78b98639c598d117169cf4e5bbfa92e19e8543e09f30faa3da6b79',
           '3f0e69d0e0a90e98e5b6b8cb4f9a1ffe7a07f94c9cb04f69a0ceaff4b24fa68b']
SAVED = ['4a43d5c03273d69498b80ab1a87492c3d0ec69c80338d9691d2147d52e382355',
         'a1099d57a1ee35a4d88c507d4d39cc1e97e8a11693534edceff74e60032dfc79']


def source(root):
    plan = dict(protocol=league.PROTOCOL, opening=OPENING)
    info = read_json(REFERENCE/'clock.json')
    require(info['reciprocal'] == plan and info['starts'] == [1, 1] and not info.get('cross_pilot')
            and info['tail_release'] and not info['serial'] and league.roles(1)
            and league.check(root, plan) == info['rounds']
            and digest(engine_release.EXE) == engine_release.EXE_SHA256, 'Expected E690 and E678')
    for slot, sha in enumerate(SAVED):
        home = folder(REFERENCE, slot)
        require(digest(home/'0001.pt') == sha == read_json(home/'0001.published.json')['sha256'],
                'Wrong E690 update')
    return plan


def compare(original, current):
    """Match the physical actions, both halves of the exchange and the entire update."""
    for ext in ('json', 'choices.json', 'offer.json', 'paired.json'):
        require(read_json(original/('0001.'+ext)) == read_json(current/('0001.'+ext)),
                'Different input or exchange '+ext)
    before, after = [read_json(home/'0001.audit.json') for home in (original, current)]
    require(all(before[k] == after[k] for k in ('checked','replayed','disputed','streamed')),
            'Different audit')
    old, new = [records(home) for home in (original, current)]
    def first(log):
        row = next(r for r in log if 'iteration' in r)
        return ({k: v for k, v in row.items() if k != 'decisions_per_second'},
                [r['ppo'] for r in log if 'ppo' in r][:2])
    require(first(old) == first(new), 'Different PPO inputs or losses')
    encoder_overlap.same(*(torch.load(home/'0001.pt', map_location='cpu', weights_only=True)
                           for home in (original, current)))


def reference_clock():
    info = read_json(REFERENCE/'clock.json')
    lanes = [[json.loads(s) for s in (REFERENCE/f'{slot}.jsonl').read_bytes().splitlines()[:4]]
             for slot in range(2)]
    for i, events in enumerate(lanes):
        require([(e['index'], e['event']) for e in events] ==
                [(2+i, label) for label in ('rollout', 'collected', 'learning', 'saved')]
                and all(a['clock'] < b['clock'] for a,b in zip(events, events[1:])),
                'Invalid reference prefix')
    a, b = lanes
    require(info['start'] <= a[0]['clock'] and a[1]['clock'] <= b[0]['clock']
            and b[1]['clock'] <= a[2]['clock'] and a[3]['clock'] <= b[2]['clock'],
            'Changed reference ordering')
    return dict(launch_to_second_save_s=b[3]['clock']-info['start'],
                rollout_to_second_save_s=b[3]['clock']-a[0]['clock'])


def report(root):
    from cross_gate import timing
    plan = source(root)
    graph = root/'graph'
    clock = read_json(graph/'clock.json')
    require(clock['reciprocal'] == plan and clock['cross_pilot'] is True and clock['delivery'] is True
            and clock['tail_release'] is True and clock['early_release'] is True, 'Wrong protocol')
    finish = read_json(graph/'finish.json')
    proofs, windows = [], []
    games = decisions = 0
    for slot, run in enumerate(finish['runs']):
        stats, [entry] = training._lane(root, slot, plan, run['finished']-run['spawn'], pilot=True)
        proofs.append(entry)
        compare(folder(REFERENCE, slot), folder(graph, slot))
        games += stats['games']
        decisions += stats['decisions']
        windows.append(read_json(graph/f'{slot}.handoff.json'))
        run['events'] = list(map(json.loads, (graph/f'{slot}.jsonl').read_bytes().splitlines()))
        run['streams'] = read_json(graph/f'{slot}.streams.json')
    require(games == 2*GAMES, 'Missing reciprocal pair')
    training.verify_exchange(proofs, 1, plan['opening'])
    measured = timing(clock, **finish, windows=windows)
    return dict(games=games, new_games=0, decisions=decisions, reference=reference_clock(), pilot=measured)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('root', type=Path)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument('--stage', action='store_true')
    mode.add_argument('--run', action='store_true')
    args = p.parse_args()
    if args.stage:
        training.stage(args.root)
        source(args.root)
        print(json.dumps(reference_clock()))
    else:
        if args.run:
            with device_lock():
                encoder_overlap.launch(args.root, args.root/'graph', tail_release=True, fresh='graph',
                                       delivery=True, league=source(args.root), cross_pilot=True)
        print(json.dumps(report(args.root), allow_nan=False))
