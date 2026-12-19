"""E403. Explicit simulator exception for E392 B, older update 13 only.

The original E385 executor remains installed for every other update.
Run next to the original queue harness on the recovered worker. Preserve
this extra receipt alongside the original manifest for all later checks.
"""
from hashlib import sha256
import json
from pathlib import Path
import sys
from unittest.mock import patch


ROOT = Path('.neural/rotation-b')
ROUND = ROOT/'older/0013.json'
EXE = Path('.neural/access-e403')
RECORD = ROOT/'access-repair.json'
REPAIR = dict(
    arm='older', iteration=13, workload='b533c60f62ba7ab011d1ddd956db99e9f17c4677c159d19c29bd07d953a1dfb0',
    original='ec436033cb560eb6f5c8b5fc2d0d9b4c88f001bd1ecf0071640c2c0a842bd5b2',
    replacement='a03c6e152e7867cd2291d96db0b6cd125b5826bfce9421ff5dd13a40923df8be',
    sources='5876449e3b3d0e35feec49c769930f6dca32e1f49bb114cfb07eade13f1cfab4',
    failed='7844498821174b25d732409ad713366195af297e9a8f3d34b3e05d70328fef75',
)


def digest(path):
    if path.resolve(strict=True) != path.absolute() or not path.is_file():
        raise ValueError('Invalid repair input')
    return sha256(path.read_bytes()).hexdigest()


def evidence():
    return dict(REPAIR, launcher=sha256(Path(__file__).read_bytes().replace(b'\r\n', b'\n')).hexdigest())


def select(sim):
    """Only the initial Rust rollout changes. Retirements still go to TS."""
    if sim.workload != ROUND or sim.reference:
        return
    if (not sim.shadow or sim.audit is None or sim.retry is not None or sim.spec['games'] != 432
            or sim.spec['seed'] != 'rotation-b/13/0' or digest(ROUND) != REPAIR['workload']
            or digest(sim.exe) != REPAIR['original'] or digest(EXE) != REPAIR['replacement']
            or ROUND.with_suffix('.ready.json').exists()):
        raise ValueError('Unrecognized or already committed access repair')
    receipt = evidence()
    if RECORD.exists():
        if json.loads(RECORD.read_bytes()) != receipt:
            raise ValueError('Changed simulator exception')
    else:
        with RECORD.open('x') as out:
            json.dump(receipt, out, sort_keys=True)
    print('E403 simulator exception', receipt, file=sys.stderr, flush=True)
    sim.exe = EXE


def main(argv):
    import queue_lagged as queue
    part = argv[:2] if argv[0] in ('--train', '--panel') else []
    args = queue.arguments(argv[len(part):])
    if (args.smoke or args.directory != ROOT or not (ROOT/'older/0012.ready.json').is_file()
            or queue.SIM != REPAIR['original'] or digest(EXE) != REPAIR['replacement']):
        raise ValueError('Expected the original E392 B recovery')
    if not part:
        # Only this recovery uses the extra entry point for its children.
        with patch.object(queue, '__file__', __file__):
            queue.main(argv)
        if json.loads(RECORD.read_bytes()) != evidence():
            raise ValueError('Missing E403 provenance')
    elif part == ['--train', 'older']:
        sys.path.insert(0, str(args.trial.resolve().parent))
        import lagged_trial

        class Recovered(lagged_trial.Opponent):
            def play(self, *a, **kw):
                select(kw['simulator'])
                return super().play(*a, **kw)

        with patch.object(lagged_trial, 'Opponent', Recovered):
            queue.main(argv)
    else:
        queue.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
