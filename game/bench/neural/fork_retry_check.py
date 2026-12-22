"""E1364. Inject auxiliary disputes at the wire and referee boundaries.

Use the E1348 CPU environment with fork_retry_check.py EXE SHA256.
No updates. A simulated disagreement must never survive as a label.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_batch
import fork_epoch
from fork_history import History
import fork_resume
import fork_update
import fork_wire

pilot = fork_batch.pilot
EXPECTED = '425b86a08401aab417d65b2db6521588dee4e2adead926a49227412e6b698ecb'


def digest(cuts):
    return sha256(json.dumps(cuts, sort_keys=True).encode()).hexdigest()


def exercise(net, exe, work, live, capture):
    def targets(values):
        chosen = capture.align(live, values)
        return sha256(fork_update.stage(capture.sequences, chosen).rows.numpy()).hexdigest()

    values, cuts, clean = fork_resume.supplement(net, exe, work, live, workers=2)
    reference = targets(values)
    require(not clean['replayed'] and digest(cuts) == EXPECTED, 'Different initial branches')
    terminal, = [c['deal'] for c in cuts if c['end'] != 'bootstrap']
    boot = [c['deal'] for c in cuts if c['end'] == 'bootstrap']
    decode, referee = fork_wire.decode, fork_wire.referee

    def retire(*args, **kwargs):
        rows, stops = decode(*args, **kwargs)
        if kwargs['recover'] and terminal in stops:
            require(stops[terminal]['end'] in fork_wire.SEATS, 'Missing terminal for injection')
            stops[terminal]['end'] = 'retired'
        return rows, stops

    def dispute(work, group, **kwargs):
        if kwargs['report']:
            # All native bytes have already passed the operator's hash check.
            # Perturb only the input of the separate rules referee.
            group = [dict(c, digest='0'*64) if c['deal'] in disagree else c for c in group]
        return referee(work, group, **kwargs)

    result = {}
    for mode, known, disagree in [('all', [], boot), ('mixed', boot[:1], boot[1:3])]:
        with patch.object(fork_wire, 'decode', retire), patch.object(fork_wire, 'referee', dispute):
            replaced, final, stats = fork_resume.supplement(
                net, exe, work, dict(live, replayed=known), workers=2)
        require(stats['ordinary'] == known and set(stats['retired']) == {terminal}
                and sorted(stats['disputed']) == disagree
                and stats['replayed'] == sorted([terminal, *known, *disagree])
                and final == cuts, 'Wrong replacement scope or moves')
        label = targets(replaced)
        if mode == 'all':
            require(replaced == values and label == reference, 'Changed equal-shape targets')
        result[mode] = dict(replay=stats, targets=label,
                            max_shift=max(abs(replaced[i]-values[i]) for i in replaced))
    # Original clocks still untouched. Compare with the strict E1342 path.
    initial, original, count = fork_batch.supplement(net, exe, work, live)
    require(initial == values and original == cuts and targets(initial) == reference
            and count == clean['native']['rows'], 'Changed reference behavior')
    return dict(targets=reference, terminal=terminal, clean=clean, **result)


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
    capture = fork_batch.Capture(pilot.N)
    with TemporaryDirectory() as folder:
        work = Path(folder)/'ordinary.json'
        pilot.base.save(work, spec)
        live = pilot.rollout(net, work, spec['seed'], record=capture.append, evidence=evidence)
        capture.credit(live)
        live['replayed'] = []
        require(sha256(json.dumps(live['digests']).encode()).hexdigest() == fork_epoch.LIVE,
                'Unexpected ordinary games')
        results = exercise(net, exe, work, live, capture)
    require(pilot.base.pin(exe) == pin and pilot.base.pin(pilot.base.source.EXE) == stamp['actor'],
            'Changed actors')
    return results


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('exe', type=Path)
    cli.add_argument('pin')
    print(json.dumps(run(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
