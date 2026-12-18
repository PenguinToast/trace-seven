"""Frozen-policy sensitivity to the Rust prompt resolver, on fixed trajectories.

Run on a Heads control archive with --checkpoint and --exe. Only the current
action's five linked fields may change. No extra history records are written.
A separate diagnostic restores all current links from the full projection.
"""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from focus_suite import predictions, SEATS, TRACE
from distill import epoch
from input_probe import paired_rows, parts
from memory_drift import fingerprint
from model import load, schema
from panel import digest
from restore import prepare, restored
from structure_probe import variant

COLUMNS = [0, 2, 3, 24, 25]


def apply_edits(small, edits):
    """Require the original compact tuple and a visible, on-board source.

    Reconstruct each change independently without using a full policy row.
    """
    dest = small.copy()
    _, board, menu = parts(dest)
    seen = set()
    for count, option, old, new in edits:
        if (count != len(menu) or not 0 <= option < count or option in seen
                or menu[option, COLUMNS].tolist() != old):
            raise ValueError('Changed compact action or duplicate edit')
        seen.add(option)
        source = new[1]
        if not 1 <= source <= len(board):
            raise ValueError('Invalid source')
        face, zone, site, position = map(int, board[source - 1, :4])
        if face <= 0 or not (3 <= zone <= 13 or 15 <= zone <= 17):
            raise ValueError('Expected a visible physical card')
        if old[1]:
            # Compact access actions initially point at the accessed card.
            # Only explicit, visible Runner tools can replace that link.
            if (not 1 <= old[1] <= len(board) or zone not in (12, 13, 17)
                    or board[old[1] - 1, 1] != 18 or board[old[1] - 1, 0] != old[0]
                    or old[0] <= 0 or menu[option, 1] not in (113, 115)):
                raise ValueError('Invalid explicit access tool')
        expected = [face if old[1] else old[0] or face, source, old[2], *(old[3:] if old[2] else [site, position])]
        if expected != new:
            raise ValueError('Changed explicit target, print or position')
        menu[option, COLUMNS] = expected
    return dest


def apply_targets(small, edits, combined=None):
    # Targets and sources are independently proposed on the *original*
    # compact row. Destination coordinates win when both are supplied.
    dest = small.copy() if combined is None else combined.copy()
    _, board, menu = parts(dest)
    original = parts(small)[2]
    seen = set()
    for count, option, old, new in edits:
        if (count != len(menu) or not 0 <= option < count or option in seen
                or original[option, COLUMNS].tolist() != old or old[2] != 0):
            raise ValueError('Changed target, explicit destination or duplicate edit')
        seen.add(option)
        slot = new[2]
        if not 1 <= slot <= len(board):
            raise ValueError('Invalid target')
        face, zone, site, position = map(int, board[slot - 1, :4])
        order = original[option, 1] == 43
        visible = (zone in (8, 15, 16) and face > 0) if order else (
            zone == 14 or zone in (7, 15) and face > 0)
        if not visible or new != [*old[:2], slot, site, position]:
            raise ValueError('Invalid visible destination or coordinates')
        menu[option, [3, 24, 25]] = [slot, site, position]
    return dest


def align(rows, result, *, targets=False):
    edits = defaultdict(list)
    fields = ['links', 'targets'] if targets else ['links']
    for side, seat in enumerate(SEATS):
        for field in fields:
            report = result[seat][field]
            if report['wrong_patch'] or report['regressed'] or report['patched'] != len(report['edits']):
                raise ValueError('Invalid prediction report')
            for deal, step, *edit in report['edits']:
                edits[deal, step, side, field].append(edit)
    seats, changes = defaultdict(list), {}
    steps, prompts, options, affected = Counter(), Counter(), Counter(), Counter()
    for key, full, small in rows:
        deal, side = key
        seat = SEATS[side]
        group = edits.pop((deal, steps[deal], side, 'links'), [])
        target = edits.pop((deal, steps[deal], side, 'targets'), [])
        steps[deal] += 1
        prompts[seat] += 1
        options[seat] += int(small[1])
        if group or target:
            views = changes[id(small)] = {}
            if group:
                if side != 1 and any(old[1] for _, _, old, _ in group):
                    raise ValueError('Unexpected Corp access edit')
                views['rust'] = apply_edits(small, group)
            if target:
                views['targets'] = apply_targets(small, target)
                if side != 1 and any(parts(small)[2][i, 1] != 43 for _, i, _, _ in target):
                    raise ValueError('Unexpected Corp target edit')
            if targets:
                views['both'] = (apply_targets(small, target, views['rust'])
                                 if group and target else views['rust' if group else 'targets'])
            for name in views:
                affected[name, seat] += int(small[1] > 1)
        seats[key].append((full, small))
    if (edits or len(steps) != result['games'] or sum(steps.values()) != result['steps']
            or any(prompts[s] != result[s]['steps'] or options[s] != result[s][field]['options']
                   for s in SEATS for field in fields)):
        raise ValueError('Unaligned verdict and seat replay')
    return seats, changes, {name: {s: affected[name, s] for s in SEATS}
                            for name in ('rust', 'targets', 'both') if targets or name == 'rust'}


@torch.inference_mode()
def run(args):
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)

    def inputs():
        return dict(**fingerprint(args.trace, args.checkpoint, iteration=args.iteration), exe=digest(args.exe),
                    experiment=digest(Path(__file__)), trace=digest(TRACE),
                    structural=digest(Path(__file__).with_name('structure_probe.py')),
                    verifier=digest(Path(__file__).with_name('focus_suite.py')))

    files = inputs()
    verdict = predictions(args)
    seats, changes, affected = align(paired_rows(args, iteration=args.iteration), verdict, targets=args.targets)
    net, _ = load(args.checkpoint, schema(2, args.runtime), 'cpu')
    net.eval().requires_grad_(False)
    data, counts = prepare(net, seats, False)

    def transform(frame, group):
        if group in affected:
            return changes.get(id(frame.small), {}).get(group, frame.small)
        return variant(frame, group)

    scores = {}
    for group in ('compact', *affected, 'links_now'):
        scores[group] = epoch(net, (restored(h, group, transform) for h in data))
        if any(scores[group][s]['decisions'] != counts[s]['voluntary'] for s in SEATS):
            raise ValueError('Incomplete decision count')
    if files != inputs():
        raise ValueError('Frozen inputs changed')
    print(json.dumps(dict(**files, games=args.games, prompts=verdict['steps'], edited_menus=len(changes),
                          edited_voluntary=affected if args.targets else affected['rust'], counts=counts, groups=scores,
                          torch=str(torch.__version__)), allow_nan=False))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('trace', type=Path)
    parser.add_argument('--checkpoint', type=Path, required=True)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--games', type=positive, default=12)
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--round', dest='iteration', type=int, default=0)
    parser.add_argument('--targets', action='store_true', help='Compare source, target and joint repairs')
    parser.set_defaults(access_links=True, forced_passes=False)
    run(parser.parse_args())
