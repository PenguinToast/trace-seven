"""Restore visible inputs on matched TS trajectories with independent recurrent histories.

Read-only diagnostic. The teacher and every variant use one frozen full v2 policy.
The reference always observes every prompt. Only the student may bypass a sole
Continue. Captions are hashes from the acting player's projection, not actions
selected by the trace or labels from the omniscient verifier.
"""
import argparse
from collections import Counter
from dataclasses import dataclass
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from distill import check_pairs, epoch, targets
from input_probe import parts, replay, restore
from model import load, schema
from panel import digest
from train import reference_hash


ZONES = {18: 'focus', 19: 'known_top', 20: 'known_hand', 21: 'pick_order',
         22: 'previous_action', 23: 'turn_choice', 24: 'subroutine',
         25: 'run_source', 26: 'funding', 27: 'psi'}
OTHER = (19, 20, 21, 23, 25, 26, 27)
GROUPS = ('full', 'compact', 'subroutines', 'text', 'text_subroutines', 'text_substructure',
          'caption', 'previous_caption', 'prompt', 'state', 'preview', 'faces',
          'substructure', 'other_facts', 'board_links', 'state_subroutines',
          'successful_runs', 'server_history', 'root_age', 'run_history', 'funding_state')


@dataclass(frozen=True)
class Frame:
    full: np.ndarray
    small: np.ndarray
    prefix: int
    previous: np.ndarray | None
    skip: bool


def layout(full, small):
    """Validate one-based links before reusing any addresses across layouts."""
    f, b, a = parts(full)
    s, board, menu = parts(small)
    if not np.array_equal(f[:28], s[:28]):
        raise ValueError('Different seat or timing')
    for pieces, actions in ((b, a), (board, menu)):
        for pointers in (pieces[:, 20:22], actions[:, 2:4]):
            if (pointers < 0).any() or (pointers > len(pieces)).any():
                raise ValueError('Dangling observation link')
    n = int((board[:, 1] <= 17).sum())
    if not n or (board[:n, 1] > 17).any() or not np.array_equal(b[:n, 1:4], board[:n, 1:4]):
        raise ValueError('Different visible face order')
    # Remembered roots may have a known print only in the full observation.
    if ((b[:n, 0] != board[:n, 0]) & (board[:n, 1] != 16)).any():
        raise ValueError('Different visible prints')
    subs = b[b[:, 1] == 24]
    if len(subs):
        if (subs[:, 20:22] < 1).any() or (subs[:, 20:22] > n).any():
            raise ValueError('Unmatched subroutine links')
        ice, server = board[subs[:, 20] - 1], board[subs[:, 21] - 1]
        if ((ice[:, 1] != 15).any() or (server[:, 1] != 14).any() or (ice[:, 0] == 0).any()
                or not np.array_equal(ice[:, [0, 2, 3, 16, 21]], subs[:, [0, 2, 16, 17, 21]])
                or not np.array_equal(server[:, 2], ice[:, 2])):
            raise ValueError('Subroutine does not identify its visible ice and server')
    return n


def frames(pairs, forced_passes=False):
    """Read previous captions from the current projection, never a future step.

    If we skipped Continue, keep the last *observed* action's caption. The
    compact encoder already does this for its own mode hashes and ordinals.
    """
    check_pairs(pairs)
    previous, skipped = None, False
    for i, (full, small) in enumerate(pairs):
        n = layout(full, small)
        _, board, actions = parts(full)
        prior = board[board[:, 1] == 22]
        if len(prior) != int(i > 0):
            raise ValueError('Missing or duplicate full previous action')
        if not skipped and i:
            previous = prior[0]
        compact = parts(small)[1]
        last = compact[compact[:, 1] == 22]
        if len(last) != int(previous is not None) or (len(last) and last[0, 3] != previous[3]):
            raise ValueError('Different previous action history')
        skipped = forced_passes and len(actions) == 1 and actions[0, 1] == 12
        yield Frame(full, small, n, previous, bool(skipped))


def variant(frame, group):
    full, small = frame.full, frame.small
    if group == 'full':
        return full
    if group in ('compact', 'state', 'prompt', 'caption', 'preview', 'faces'):
        return restore(full, small, group)
    if group not in GROUPS:
        raise ValueError('Unknown input group')
    dest = small.copy()
    f, b, a = parts(full)
    s, board, actions = parts(dest)
    if group in ('successful_runs', 'run_history'):
        # Include the old model's remembered success bit as well as the
        # current central flags. This is an input sensitivity measurement.
        s[28:32] = f[28:32]
    if group in ('server_history', 'run_history'):
        servers = np.flatnonzero(board[:frame.prefix, 1] == 14)
        board[servers, 16:19] = b[servers, 16:19]
    if group in ('root_age', 'run_history'):
        roots = np.flatnonzero(board[:frame.prefix, 1] == 16)
        board[roots, 17] = b[roots, 17]
    if group == 'funding_state':
        s[32:38] = f[32:38]
    if group in ('successful_runs', 'server_history', 'root_age', 'run_history', 'funding_state'):
        return dest
    if group == 'board_links':
        # Use the full board and its own action pointers together. A student
        # that skipped passes may have no previous action yet. Zone 22 isn't
        # an addressable face, so it is safe to replace at the very end.
        facts = b[b[:, 1] != 22]
        if (facts[:, 20:22] > (b[:, 1] <= 18).sum()).any() or (a[:, 2:4] > (b[:, 1] <= 18).sum()).any():
            raise ValueError('Unexpected pointer outside the full face prefix')
        board = np.concatenate((facts, board[board[:, 1] == 22]))
        actions[:, [0, 2, 3, 24, 25]] = a[:, [0, 2, 3, 24, 25]]
    else:
        text = group in ('text', 'text_subroutines', 'text_substructure')
        if text:
            s[44:46] = f[44:46]
            actions[:, 22:24] = a[:, 22:24]
        if (text or group == 'previous_caption') and frame.previous is not None:
            board[board[:, 1] == 22, 15:17] = frame.previous[15:17]
        if group in ('text', 'previous_caption'):
            return dest
        if group == 'state_subroutines':
            s[:] = f
        selected = np.isin(b[:, 1], OTHER) if group == 'other_facts' else b[:, 1] == 24
        # An omitted focus may have the same numerical address as a
        # compact access or previous row. Never redirect a fact to it.
        extra = b[selected & (b[:, 20:22] <= frame.prefix).all(axis=1)]
        if group in ('substructure', 'text_substructure'):
            # Keep print, host, position, row number, broken/fired/granted.
            # Isolate those structural messages from the effect fields.
            extra[:, 7:16] = 0
        # V4 and V5 already include subroutine facts. Replace the existing
        # suffix to avoid counting the same visible row twice.
        if group != 'other_facts':
            board = board[board[:, 1] != 24]
        board = np.concatenate((board, extra))
    row = np.concatenate((dest[:52], board.ravel(), actions.ravel(), np.full(len(board), -1, np.int16)))
    row[0] = len(board)
    return row


def prepare(net, seats, forced_passes, size=96):
    histories, counts = [], {}
    for (deal, side), pairs in sorted(seats.items()):
        views = list(frames(pairs, forced_passes))
        if views[0].full[4] != side:
            raise ValueError(f'Wrong seat in deal {deal}')
        stats = counts.setdefault(('corp', 'runner')[side], Counter())
        for frame in views:
            stats['prompts'] += 1
            stats['skipped'] += int(frame.skip)
            stats['voluntary'] += int(frame.full[1] > 1)
            board = parts(frame.full)[1]
            for zone, count in zip(*np.unique(board[:, 1], return_counts=True)):
                if zone in ZONES:
                    stats[ZONES[zone]] += int(count)
            stats['unmatched_other_facts'] += int((np.isin(board[:, 1], OTHER)
                                                    & (board[:, 20:22] > frame.prefix).any(axis=1)).sum())
        # Compute the full reference once. Even bypassed passes advance it.
        teacher = targets(net, pairs, size=size)
        histories.append([(views[j*size:(j+1)*size], logits, value)
                          for j, (_, logits, value) in enumerate(teacher)])
    return histories, counts


def restored(history, group):
    for views, logits, value in history:
        keep = [i for i, frame in enumerate(views) if group == 'full' or not frame.skip]
        if keep:
            rows = tuple(variant(views[i], group) for i in keep)
            if len(rows) < len(views):
                logits, value = logits[keep, :max(int(r[1]) for r in rows)], value[keep]
            yield rows, logits, value


@torch.inference_mode()
def run(args):
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    source = digest(args.checkpoint)
    archive = json.loads((args.trace / 'args.json').read_bytes())
    if not archive.get('transfer') or archive.get('checkpoint_sha256') != source:
        raise ValueError('Expected a matched transfer archive with a verified checkpoint')
    net, _ = load(args.checkpoint, schema(2, args.runtime), 'cpu')
    net.eval().requires_grad_(False)
    data, counts = prepare(net, replay(args), args.forced_passes)
    profile = 'manual-compact-5' if args.captions else 'manual-compact-3'
    print(json.dumps(dict(checkpoint=source, games=args.games, profile=profile,
                          forced_passes=args.forced_passes, temperature=.6, source=reference_hash(),
                          counts=counts, zones=ZONES, groups=args.groups, torch=str(torch.__version__),
                          scripts={n: digest(Path(__file__).with_name(n)) for n in
                                   ('restore.py', 'distill.py', 'input_probe.py')},
                          inputs={n: digest(args.trace / n) for n in
                                  ('0000.json', '0000.choices.json', 'args.json')})), flush=True)
    for group in args.groups:
        # epoch() resets the GRU once per seat, carries it across batches
        # and evaluates without gradients or optimizer updates.
        score = epoch(net, (restored(history, group) for history in data))
        if any(score[seat]['decisions'] != c['voluntary'] for seat, c in counts.items()):
            raise ValueError('Lost voluntary decisions')
        print(json.dumps(dict(group=group, **score)), flush=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('trace', type=Path)
    p.add_argument('--checkpoint', type=Path, required=True)
    p.add_argument('--games', type=int, default=24)
    p.add_argument('--runtime', default='node')
    p.add_argument('--forced-passes', action='store_true', help='Bypass sole Continue on compact arms only')
    p.add_argument('--groups', nargs='+', choices=GROUPS, default=GROUPS)
    p.add_argument('--captions', action='store_true', help='Start from compact 5 instead of compact 3')
    p.set_defaults(live_ice=True)
    run(p.parse_args())
