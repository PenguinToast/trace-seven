"""Change only the frozen challenger's observation profile on common manual deals."""
import argparse
import json
from pathlib import Path
import sys
import time

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import panel
from collect import positive
from curve import difference
from model import (ACCESS_PROFILE, CURRENT_PROFILE, CORP_PROFILE, HISTORY_PROFILE, PROFILE,
                   CHOICE_PROFILE, LIVE_PROFILE, STRUCTURED_PROFILE, SUB_PROFILE, TEXT_PROFILE, load, schema)
from scorecard import FINAL, SIDES, TRANSFER, paired, read_rows, load as read_panel


ARMS = {'full': None, 'v2': PROFILE, 'v3': LIVE_PROFILE,
        'v2-pass': PROFILE + '-pass', 'v3-pass': LIVE_PROFILE + '-pass',
        'v4': SUB_PROFILE, 'v4-pass': SUB_PROFILE + '-pass',
        'v5': TEXT_PROFILE, 'v5-pass': TEXT_PROFILE + '-pass',
        'v6': HISTORY_PROFILE, 'v6-pass': HISTORY_PROFILE + '-pass',
        'v7': CORP_PROFILE, 'v7-pass': CORP_PROFILE + '-pass',
        'v8': ACCESS_PROFILE, 'v8-pass': ACCESS_PROFILE + '-pass',
        'v9': CURRENT_PROFILE, 'v9-pass': CURRENT_PROFILE + '-pass',
        'v10-pass': STRUCTURED_PROFILE + '-pass', 'v11-pass': CHOICE_PROFILE + '-pass'}
PAIRS = (('v2', 'full'), ('v3', 'v2'), ('v3-pass', 'v2-pass'), ('v3-pass', 'v3'), ('v3-pass', 'full'))


SUB_PAIRS = (('v4', 'full'), ('v4', 'v3'), ('v4-pass', 'v3-pass'), ('v4-pass', 'v4'), ('v4-pass', 'full'))


TEXT_PAIRS = (('v5', 'full'), ('v5', 'v4'), ('v5-pass', 'v4-pass'), ('v5-pass', 'v5'), ('v5-pass', 'full'))


def transfer(source, path, base, profile, teacher_free):
    """Make an evaluation copy. Never carry optimizer slots across schemas."""
    model, original = load(source, base, 'cpu')
    if (original['metadata'].get('teacher_free') is not teacher_free
            or original['config'].get('route_features') or original['config'].get('relation_attention')
            or profile not in set(ARMS.values()) - {None}):
        raise ValueError('Expected ordinary full v2 weights from the requested training lane')
    new = dict(base, profile=profile)
    data = {k: original[k] for k in ('step', 'catalog_hash', 'config', 'model')}
    data.update(schema=new, metadata=dict(teacher_free=teacher_free, transfer_from=panel.digest(source),
                                          profile=profile))
    with path.open('xb') as file:
        torch.save(data, file)
    copy, _ = load(path, new, 'cpu')
    weights = copy.state_dict()
    if any(not torch.equal(v, weights[k]) for k, v in model.state_dict().items()):
        raise ValueError('Policy weights changed during transfer')


def checked(rows, games, arm, checkpoint):
    settings, deals, opponents = read_panel(rows, 0, games, False)
    profile = ARMS[arm]
    expected = {'net': profile} if profile else None
    if (settings['pool'] != 'dev' or set(opponents) != set(FINAL) or settings['version'] != 2
            or not settings['manual'] or settings['selective'] or not settings['split_controls']
            or settings.get('profiles') != expected or settings['checkpoint'] != checkpoint
            or not all(settings['controls'].values())):
        raise ValueError('Invalid manual development panel')
    key = {k: v for k, v in settings.items() if k not in ('profiles', 'checkpoint')}
    return key, deals


def contrast(before, after):
    baseline, old = before
    settings, new = after
    if baseline != settings:
        raise ValueError('Changed development protocol or controls')
    for x, y in zip(old, new, strict=True):
        if ((x.lists, x.labels, x.identities) != (y.lists, y.labels, y.identities)
                or any(x.winners[k] != y.winners[k] for k in x.winners if 'net' not in k)):
            raise ValueError('Mismatched deal or control')
    for seat in SIDES:
        for group in (*TRANSFER, 'transfer', 'hard'):
            opponents = TRANSFER if group == 'transfer' else (group,)
            a, b = (paired(deals, seat, opponents) for deals in (old, new))
            yield dict(seat=seat, opponent=group, games=a['games'], before=a['wins'], after=b['wins'],
                       **difference(new, old, seat, opponents))


def evaluate_candidate(args, name, candidate, arm):
    path = args.directory / name
    cache = getattr(args, 'control_cache', None) or args.directory / 'controls'
    command = [path, '--checkpoint', candidate, '--past', args.past, '--control-cache', cache,
               '--games', args.games, '--workers', args.workers, '--parallel', args.parallel,
               '--runtime', args.runtime, '--deals', args.deals, '--temperature', '.6', '--manual',
               '--sample', '--deterministic', '--binary', '--headless', '--profile']
    if ARMS[arm]:
        command.append('--compact')
    start = time.monotonic()
    if panel.run(panel.arguments(list(map(str, command)))):
        raise RuntimeError('Incomplete development panel')
    rows = read_rows([path / (o + '.jsonl') for o in FINAL])
    current = checked(rows, args.games, arm, panel.digest(candidate))
    print(json.dumps(dict(panel=name, seconds=round(time.monotonic()-start, 2))), flush=True)
    return current


def run(args):
    torch.set_num_threads(2)
    base = schema(2, args.runtime)
    root = args.directory
    root.mkdir(parents=True, exist_ok=False)
    access = getattr(args, 'access_links', False)
    lanes = ('scratch',) if access else ('scratch', 'imitation')
    frozen = {key: panel.digest(getattr(args, key)) for key in (*lanes, 'past')}
    if access:
        pairs = (('v6-pass', 'full'), ('v8-pass', 'v6-pass'), ('v8-pass', 'full'))
    elif args.corp_text:
        pairs = (('v7-pass', 'v6-pass'),)
    elif args.run_history:
        pairs = (('v6-pass', 'v5-pass'),)
    elif args.native_transfer:
        pairs = (('v5-pass', 'full'),)
    else:
        pairs = TEXT_PAIRS if args.captions else SUB_PAIRS if args.subroutines else PAIRS
    arms = {k: p for k, p in ARMS.items() if any(k in pair for pair in pairs)}
    plan = dict(arguments=vars(args), frozen=frozen, arms=arms, pairs=pairs)
    (root / 'experiment.json').write_text(json.dumps(plan, default=str, indent=2), encoding='utf8')
    panels, results = {}, []
    for arm, profile in arms.items():
        for lane in lanes:
            source = getattr(args, lane)
            name = lane + '-' + arm
            if panel.digest(source) != frozen[lane] or panel.digest(args.past) != frozen['past']:
                raise ValueError('Input checkpoint changed')
            candidate = source
            if profile:
                candidate = root / (name + '.pt')
                transfer(source, candidate, base, profile, lane == 'scratch')
            elif load(source, base, 'cpu')[1]['metadata'].get('teacher_free') is not (lane == 'scratch'):
                raise ValueError('Incorrect policy ancestry')
            current = evaluate_candidate(args, name, candidate, arm)
            if panels and next(iter(panels.values()))[0] != current[0]:
                raise ValueError('Reference changed during observation study')
            panels[lane, arm] = current
            for new, old in pairs:
                if new != arm:
                    continue
                rows = list(contrast(panels[lane, old], current))
                results.append(dict(lane=lane, before=old, after=new, rows=rows))
                print(json.dumps(dict(comparison=name, against=old,
                                      paired=[r for r in rows if r['opponent'] in ('transfer', 'hard')])), flush=True)
    (root / 'comparisons.json').write_text(json.dumps(results, indent=2, allow_nan=False), encoding='utf8')


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory', type=Path)
    for role in ('scratch', 'past'):
        p.add_argument('--' + role, type=Path, required=True)
    p.add_argument('--imitation', type=Path, default=argparse.SUPPRESS)
    p.add_argument('--runtime', default='node')
    p.add_argument('--deals', required=True)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument('--subroutines', action='store_true', help='Compare v4 against v3 and full')
    mode.add_argument('--captions', action='store_true', help='Compare v5 against v4 and full')
    mode.add_argument('--corp-text', action='store_true', help='Compare v7 and v6 with sole Continue bypass')
    mode.add_argument('--access-links', action='store_true', default=argparse.SUPPRESS,
                      help='Compare Scratch v8 and v6 with the full parent on manual development games')
    mode.add_argument('--run-history', action='store_true',
                      help='Compare compact 6 with compact 5 holding forced Continue bypass fixed')
    mode.add_argument('--native-transfer', action='store_true',
                      help='Compare compact 5 with forced passes bypassed to the full model on manual timing')
    p.add_argument('--games', type=positive, default=24)
    p.add_argument('--workers', type=positive, default=3)
    p.add_argument('--parallel', type=positive, default=96)
    options = p.parse_args()
    if getattr(options, 'access_links', False) == hasattr(options, 'imitation'):
        p.error('Supply --imitation for the historical two-lane studies only, omit it with --access-links')
    run(options)
