"""Measure repeated compact 6-pass board work without running a neural model.

From game/, after trial_replay.py has verified the accepted transcripts:
python -B bench/neural/board_reuse.py .neural/e114-clock-s/control --exe .neural/progress-e112b.exe

Clock A uses seed 17, 16-step blocks, batches of 1,024 and two epochs. Replay
from round zero to preserve the block shuffle. Count only real board entries
within one seat block. An isolated row could share the piece and cross-attention
key/value projections, but must expand back to every original slot before
attention or pointer lookup. This measures opportunity, not speed or numerical
parity of any gradient reduction. No sharing across optimizer steps.
"""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import sys

if __name__ == '__main__':
    os.environ.update(CUDA_VISIBLE_DEVICES='-1', TRACE7_POLICY_THREADS='1',
                      OMP_NUM_THREADS='1', MKL_NUM_THREADS='1')

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import Sequence, batches
from native_replay import replay


LENGTH, BATCH, EPOCHS, SEED = 16, 1024, 2, 17


def layout(rows):
    """Build a candidate index and its inverse on live, unpadded wire rows."""
    counts = np.array([r[:2] for r in rows], dtype=np.int64)
    if not 0 < len(rows) <= LENGTH or counts.shape != (len(rows), 2) or (counts < 1).any():
        raise ValueError('Invalid recurrent block')
    sizes, menus = counts.T
    starts = np.cumsum(sizes) - sizes
    middle = 52 + sizes * 32
    if any(len(r) != end + 36*a + b for r, end, (b, a) in zip(rows, middle, counts)):
        raise ValueError('Invalid compact observation')
    board = np.concatenate([r[52:end] for r, end in zip(rows, middle)]).reshape(-1, 32)
    actions = np.concatenate([r[end:-b] for r, end, b in zip(rows, middle, sizes)]).reshape(-1, 36)
    if (board[:, 1] == 0).any() or (actions[:, 1] == 0).any():
        raise ValueError('Unexpected padding in live input')
    # Both directions matter. A host can receive a different aggregate even
    # when all 32 of its own projected words are unchanged.
    links = board[:, 20:22]
    pointers = actions[:, 2:4]
    if ((links < 0).any() or (links > np.repeat(sizes, sizes)[:, None]).any()
            or (pointers < 0).any() or (pointers > np.repeat(sizes, menus)[:, None]).any()):
        raise ValueError('Pointer leaves its observation')
    offsets = np.repeat(starts, sizes)
    senders = links.any(axis=1)
    recipients = np.zeros(len(board), dtype=bool)
    src, col = np.nonzero(links)
    recipients[offsets[src] + links[src, col] - 1] = True
    isolated = np.flatnonzero(~(senders | recipients))
    # Compare complete rows, including hidden zero IDs, explicit positions
    # and all history fields. No digest or card-name equality shortcut.
    keys = board[isolated].view(np.dtype((np.void, board.strides[0]))).ravel()
    _, first, groups = np.unique(keys, return_index=True, return_inverse=True)
    representatives = np.arange(len(board))
    representatives[isolated] = isolated[first[groups]]
    keep = np.flatnonzero(representatives == np.arange(len(board)))
    inverse = np.cumsum(representatives == np.arange(len(board)))[representatives] - 1
    if not np.array_equal(board[keep][inverse], board):
        raise ValueError('Inverse layout changed projected slots')
    slots = isolated - offsets[isolated]
    distinct_slots = len(np.unique(groups * sizes.max() + slots))
    moves, field = np.nonzero(pointers)
    referenced = np.repeat(starts, menus)[moves] + pointers[moves, field] - 1
    duplicate = representatives != np.arange(len(board))
    registration = (board[:, 1] == 1) | (board[:, 1] == 2)
    stats = Counter(blocks=1, steps=len(rows), live=len(board), isolated=len(isolated),
                    senders=int(senders.sum()), receiver_only=int((recipients & ~senders).sum()),
                    saved=len(board)-len(keep), saved_registration=int((registration & duplicate).sum()),
                    saved_same_slot=len(isolated)-distinct_slots, action_pointers=len(referenced),
                    pointers_to_duplicates=int(duplicate[referenced].sum()))
    return keep, inverse, stats


class Measure:
    """Stream blocks as they fill. Keep only menu and board sizes for shuffling."""
    def __init__(self):
        self.pending, self.seats = {}, {}
        self.counts = Counter()

    def observe(self, batch):
        for item in batch:
            key = item['i'], item['side']
            if key not in self.pending:
                self.pending[key], self.seats[key] = [], Sequence([], 0)
            row = np.frombuffer(item['row'], dtype='<i2')
            self.seats[key].rows.append((int(row[0]), int(row[1])))
            block = self.pending[key]
            block.append(row)
            if len(block) == LENGTH:
                self.counts.update(layout(block)[2])
                block.clear()

    def finish(self, proof, rng):
        if (proof['complete'] != proof['games'] or proof['mismatched'] or proof['unsupported']
                or set(self.seats) != {(i, side) for i in range(proof['games']) for side in ('corp', 'runner')}):
            raise ValueError('Expected full audited replay of both seats')
        for block in self.pending.values():
            if block:
                self.counts.update(layout(block)[2])
        if self.counts['steps'] != proof['rows']:
            raise ValueError('Incomplete replay rows')
        # Same sorted trajectory order as arena.play and native_audit.replace_games.
        seats = [self.seats[k] for k in sorted(self.seats)]
        epochs = []
        for _ in range(EPOCHS):
            allocated = blocks = batches_seen = 0
            for chunk in batches(seats, LENGTH, BATCH, rng, bucket=True):
                width = max(row[0] for seq, start in chunk for row in seq.rows[start:start+LENGTH])
                allocated += len(chunk) * LENGTH * width
                blocks += len(chunk)
                batches_seen += 1
            if blocks != self.counts['blocks'] or allocated < self.counts['live']:
                raise ValueError('PPO schedule lost observations')
            epochs.append(dict(batches=batches_seen, allocated=allocated,
                               padding=allocated-self.counts['live']))
        return self.counts, epochs


def measure(path, exe, rng):
    spec = json.loads(path.read_bytes())
    flags = ('live_ice', 'subroutines', 'captions', 'run_history', 'forced_passes')
    if (spec.get('mode') != 'policy' or any(spec.get(k) is not True for k in flags)
            or any(spec.get(k, False) is not False for k in ('corp_text', 'access_links'))):
        raise ValueError('Expected a compact 6-pass policy transcript')
    meter = Measure()
    proof = replay(path, exe, observe=meter.observe)
    counts, epochs = meter.finish(proof, rng)
    return dict(round=int(path.stem), games=proof['complete'], recovered=proof['recovered'],
                per_pass=counts, epochs=epochs)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path, help='Verified transcript directory for a single arm')
    parser.add_argument('--exe', type=Path, required=True, help='Local native simulator')
    parser.add_argument('--rounds', type=int, default=1, help='Number of consecutive rounds from zero')
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error('Expected a positive number of rounds')
    rng = np.random.default_rng(SEED)
    totals = Counter()
    rounds = []
    for ix in range(args.rounds):
        result = measure(args.run / f'{ix:04d}.json', args.exe, rng)
        totals.update(result['per_pass'])
        rounds.append(result)
    print(json.dumps(dict(run=str(args.run), rounds=rounds, length=LENGTH, batch=BATCH, seed=SEED,
                          per_pass=totals, saved_fraction=totals['saved']/totals['live'],
                          both_passes_saved=EPOCHS*totals['saved'],
                          live_inverse_bytes_int32=4*totals['live'])))


if __name__ == '__main__':
    main()
