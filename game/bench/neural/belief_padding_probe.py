"""Check both CPU FP32 updates on the same real games. No checkpoint writes."""
import argparse
from copy import deepcopy
import hashlib
import json
import os
from pathlib import Path
import random
import sys

if __name__ == '__main__':
    os.environ.update(CUDA_VISIBLE_DEVICES='-1', TRACE7_POLICY_THREADS='1',
                      OMP_NUM_THREADS='1', MKL_NUM_THREADS='1')

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from belief_padding import capture_update
from collect import positive
from learning import Sequence, batches, credit
from model import load, schema
from resident import Resident


def check(checkpoint, runtime, games):
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(194)
    net, saved = load(checkpoint, schema(2, runtime), 'cpu')
    config = dict(pool='standard', seed='belief-padding-194', parallel=4, maxSteps=6000,
                  manual=False, version=2, workers=1, profile=False, runtime=runtime,
                  binary=True, groups=1, headless=True, bf16=False, deterministic=True, supervise=True)
    jobs = [dict(corp='net', runner='net', index=i) for i in range(games)]
    results, trajectories = play(config, jobs, {'net': net.eval()}, sample=True, record=True)
    if (len(results) != games or len(trajectories) != 2 * games
            or any(g.get('winner') not in ('corp', 'runner') for g in results)):
        raise ValueError('Incomplete self-play prefix')
    sequences = [Sequence([t[0] for t in seq], int(seq[-1][0][3]), [t[1:] for t in seq])
                 for seq in trajectories]
    digest = hashlib.sha256()
    for seq in sequences:
        credit(seq, .95, 1.)
        for row in seq.rows:
            digest.update(row)
    resident = Resident(sequences, net.spec, 16, 'cpu')
    net.train()
    other = deepcopy(net)
    opt, trial = [torch.optim.AdamW(m.parameters(), lr=1e-5) for m in (net, other)]
    for optimizer in (opt, trial):
        optimizer.load_state_dict(deepcopy(saved['optimizer']))
    rng = random.Random(194)
    count = 0

    def exact(left, right):
        torch.testing.assert_close(left, right, rtol=0, atol=0)

    for _ in range(2):
        for block in batches(sequences, 16, 256, rng):
            ref, _ = capture_update(net, opt, block, resident, candidate=False)
            result, _ = capture_update(other, trial, block, resident, candidate=True)
            exact(ref, result)
            exact(net.state_dict(), other.state_dict())
            exact(opt.state_dict(), trial.state_dict())
            for left, right in zip(net.parameters(), other.parameters(), strict=True):
                exact(left.grad, right.grad)
            count += 1
    if count < 2:
        raise ValueError('Need both passes')
    return dict(games=games, seats=len(sequences), rows=sum(len(s.rows) for s in sequences),
                choices=sum(int(r[1]) > 1 for s in sequences for r in s.rows), exact_updates=count,
                rollout=digest.hexdigest(), parent=hashlib.sha256(checkpoint.read_bytes()).hexdigest())


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('checkpoint', type=Path, help='Trusted full-v2 Scratch checkpoint with optimizer')
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--games', type=positive, default=4)
    args = parser.parse_args()
    print(json.dumps(check(args.checkpoint, args.runtime, args.games)))
