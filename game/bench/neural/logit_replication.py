"""E962. Replicate current-score calibration on a disjoint E859 sample.

Run logit_replication.py E859_ATTEMPT with the original E916 CPU setup.
Reuse its authenticated histories, preserving the policy weights, the two
lessons omitted and the per-seat clocks. No table or checkpoint is saved.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import drift_capture as capture
from logit_credit import PIN, SIDES, measure, require, summarize


HOLDOUT = tuple(range(0, 430, 5))


def report(attempt):
    torch.set_num_threads(2)
    attempt = attempt.absolute()
    require(not torch.cuda.is_available() and attempt.parent == capture.relay_results.plan.TARGET.absolute()
            and attempt.resolve(strict=True) == attempt and capture.AGE == 120
            and set(HOLDOUT).isdisjoint(capture.GAMES), 'Expected CPU and independent E859 registrations')
    raw = Path('.neural/drift-e916.npz').read_bytes()
    require(sha256(raw).hexdigest() == PIN, 'Changed E916 evidence')
    with np.load(BytesIO(raw), allow_pickle=False) as data:
        previous = json.loads(data['receipts'].item())
    entries = capture.relay_referee.accepted(attempt, capture.AGE, with_policies=True)
    require(len(entries) == 4 and [entry[0] for entry in entries] == previous,
            'Changed checkpoints, schedules or verdicts')
    lanes = []
    with patch.object(capture, 'GAMES', HOLDOUT):
        for entry in entries:
            rows = capture.compare(entry)
            keys, starts = np.unique(rows[:, 0], return_index=True)
            require(np.array_equal(keys, HOLDOUT), 'Wrong replication sample')
            lanes.append([[measure(g, seat, recent=True, wide=True) for seat in range(2)]
                          for g in np.split(rows, starts[1:])])
            print('Checked', len(lanes), len(rows), flush=True)
    n = len(HOLDOUT)
    boot = np.random.default_rng(962).multinomial(n, [1/n]*n, size=4000)
    draws = np.vstack([np.ones(n), boot])
    return {seat: summarize(np.array(lanes)[:, :, i], draws) for i, seat in enumerate(SIDES)}


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    print(json.dumps(report(cli.parse_args().attempt), allow_nan=False))
