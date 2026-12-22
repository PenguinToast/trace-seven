"""E1348. Run the bounded history collector on the pinned E1342 games.

Usage: fork_bounded.py EXE SHA256 in the E1342 CPU environment.
The live trajectories are held fixed. Extra choices use fresh seeded streams.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_epoch as epoch
from fork_history import History

pilot = epoch.pilot


def run(exe, pin):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and pilot.base.pin(exe) == pin, 'Expected CPU and pinned executable')
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1342)
    torch.set_num_threads(1)
    os.environ['TRACE7_POLICY_THREADS'] = '1'
    net, stamp, spec, _, _ = pilot.trial.load(0)
    spec.update(games=pilot.N, parallel=pilot.N, pairs=spec['pairs'][:pilot.N])
    evidence = History(pilot.N, 'ascent-a/lane0', 0)
    with TemporaryDirectory() as tmp:
        work = Path(tmp)/'work.json'
        pilot.base.save(work, spec)
        sequences, selected, stats, live, cuts = epoch.fork_batch.collect(
            net, exe, work, spec['seed'], evidence=evidence)
    require(evidence.closed and not any(evidence.menus)
            and sha256(json.dumps(live).encode()).hexdigest() == epoch.LIVE
            and pilot.base.pin(exe) == pin and pilot.base.pin(pilot.base.source.EXE) == stamp['actor'],
            'Unexpected deployment or original trajectories')
    staged = epoch.learner.stage(sequences, selected)
    require(0 < len(cuts) == len(selected) == int(staged.rows[:, 0].count_nonzero()),
            'Lost or duplicated targets')
    return dict(**stats, retained_options=sum(evidence.options), peak_options=max(evidence.options),
                cut_sha=sha256(json.dumps(cuts, sort_keys=True).encode()).hexdigest())


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('exe', type=Path)
    cli.add_argument('pin')
    print(json.dumps(run(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
