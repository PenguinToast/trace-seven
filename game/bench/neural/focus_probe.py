"""Frozen-policy sensitivity to the Rust prompt resolver, on fixed trajectories.

Run on a Heads control archive with --checkpoint and --exe. Only the current
action's five linked fields may change. No extra history records are written.
A separate diagnostic restores all current links from the full projection.
"""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import subprocess
import sys
import tempfile

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive, sim_command
from distill import epoch
from input_probe import paired_rows, parts
from memory_drift import fingerprint
from model import load, schema
from panel import digest
from restore import prepare, restored
from structure_probe import variant

COLUMNS = [0, 2, 3, 24, 25]
SEATS = ('corp', 'runner')
TRACE = Path(__file__).resolve().parents[1] / 'rust' / 'focus_trace.ts'


def predictions(args):
    # Only read the successful verifier report. Neither the full state nor
    # the oracle's per-step labels are part of the offline model inputs.
    command = [*sim_command(args.runtime)[:-1], TRACE, args.trace, '--oracle', '--links',
               '--games', str(args.games)]
    with tempfile.TemporaryDirectory() as tmp:
        tape = Path(tmp) / 'trace.jsonl'
        with tape.open('wb') as out:
            subprocess.run(command, check=True, stdout=out)
        result = json.loads(subprocess.check_output([args.exe, 'focus', tape]))
    if result['passed'] is not True or result['games'] != args.games:
        raise ValueError('Incomplete verified trajectories')
    return result


def apply_edits(small, edits):
    """Require the original compact tuple and a visible, on-board source.

    Reconstruct each change independently without using a full policy row.
    """
    dest = small.copy()
    _, board, menu = parts(dest)
    seen = set()
    for count, option, old, new in edits:
        if (count != len(menu) or not 0 <= option < count or option in seen
                or menu[option, COLUMNS].tolist() != old or old[1] != 0):
            raise ValueError('Changed compact action or duplicate edit')
        seen.add(option)
        source = new[1]
        if not 1 <= source <= len(board):
            raise ValueError('Invalid source')
        face, zone, site, position = map(int, board[source - 1, :4])
        if face <= 0 or not (3 <= zone <= 13 or 15 <= zone <= 17):
            raise ValueError('Expected a visible physical card')
        expected = [old[0] or face, source, old[2], *(old[3:] if old[2] else [site, position])]
        if expected != new:
            raise ValueError('Changed explicit target, print or position')
        menu[option, COLUMNS] = expected
    return dest


def align(rows, result):
    edits = defaultdict(list)
    for side, seat in enumerate(SEATS):
        report = result[seat]['links']
        if report['wrong_patch'] or report['regressed'] or report['patched'] != len(report['edits']):
            raise ValueError('Invalid prediction report')
        for deal, step, *edit in report['edits']:
            edits[deal, step, side].append(edit)
    seats, changes = defaultdict(list), {}
    steps, prompts, options, affected = Counter(), Counter(), Counter(), Counter()
    for key, full, small in rows:
        deal, side = key
        seat = SEATS[side]
        group = edits.pop((deal, steps[deal], side), [])
        steps[deal] += 1
        prompts[seat] += 1
        options[seat] += int(small[1])
        if group:
            changes[id(small)] = apply_edits(small, group)
            affected[seat] += int(small[1] > 1)
        seats[key].append((full, small))
    if (edits or len(steps) != result['games'] or sum(steps.values()) != result['steps']
            or any(prompts[s] != result[s]['steps'] or options[s] != result[s]['links']['options']
                   for s in SEATS)):
        raise ValueError('Unaligned verdict and seat replay')
    return seats, changes, affected


@torch.inference_mode()
def run(args):
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)

    def inputs():
        return dict(**fingerprint(args.trace, args.checkpoint), exe=digest(args.exe),
                    experiment=digest(Path(__file__)), trace=digest(TRACE),
                    structural=digest(Path(__file__).with_name('structure_probe.py')))

    files = inputs()
    verdict = predictions(args)
    seats, changes, affected = align(paired_rows(args), verdict)
    net, _ = load(args.checkpoint, schema(2, args.runtime), 'cpu')
    net.eval().requires_grad_(False)
    data, counts = prepare(net, seats, False)

    def transform(frame, group):
        if group == 'rust':
            return changes.get(id(frame.small), frame.small)
        return variant(frame, group)

    scores = {}
    for group in ('compact', 'rust', 'links_now'):
        scores[group] = epoch(net, (restored(h, group, transform) for h in data))
        if any(scores[group][s]['decisions'] != counts[s]['voluntary'] for s in SEATS):
            raise ValueError('Incomplete decision count')
    if files != inputs():
        raise ValueError('Frozen inputs changed')
    print(json.dumps(dict(**files, games=args.games, prompts=verdict['steps'], edited_menus=len(changes),
                          edited_voluntary=affected, counts=counts, groups=scores,
                          torch=str(torch.__version__)), allow_nan=False))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('trace', type=Path)
    parser.add_argument('--checkpoint', type=Path, required=True)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--games', type=positive, default=12)
    parser.add_argument('--runtime', default='bun')
    parser.set_defaults(access_links=True, forced_passes=False)
    run(parser.parse_args())
