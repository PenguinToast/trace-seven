"""E423. Compare current and older Corp opponents with matched Runner exclusions."""
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from corp_lag_proof import verify_rotation
import queue_lagged as rotation
import queue_native as queue


PAIRS = {'corp-lag-a': (593, ('control', 'older')), 'corp-lag-b': (599, ('older', 'control'))}
WORKER = '5333fb3f30b405b8531030a78c83bb4eb1460a47adbfc8565c4716397bca918b'
SIM = '42e5f1f6fcb3fb9da43ffebbe16b44d438593761d13401a45d0a59ea9e8291c5'
WORKLOADS = {
    'corp-lag-a': '28fb1b31cffc48a322c8c94318dd55c825ef0e09df4144659c38b30a67ae7ff4',
    'corp-lag-b': 'ec3aa53ddc21712fbaf778bda17b0589e02aafb8c99a4824655e918bc15a0e33',
}

_arguments, _command, _validate = rotation.arguments, rotation.command, rotation.validate


def arguments(argv):
    if (argv[2::2][:4] != ['--corp-lag-order', '--scratch', '--past', '--exe']
            or (len(argv) != 10 and argv[10:] != ['--smoke'])):
        raise ValueError('Expected a Corp-only experiment')
    return _arguments([*argv[:2], '--rotation-order', *argv[3:]])


def command(args, label):
    return [*_command(args, label), '--corp-rival-only']


def validate(trial, args, label, specs, schema):
    stats, opening = _validate(trial, args, label, specs, schema)
    folder = args.directory/label
    saved = queue.read(folder/'args.json')
    stem = folder/f'{len(specs)-1:04d}'
    _, state = trial.load(stem.with_suffix('.pt'), schema, 'cpu')
    meta = state['metadata']
    # The base validator has just checked this exact marker with the
    # Corp-only proof, including the dispatch computed from the seed.
    final = queue.read(stem.with_suffix('.ready.json'))['log'][-4]['rotation']
    if (saved.get('corp_rival_only') is not True or meta.get('corp_rival_only') is not True
            or meta.get('dispatch_sha256') != final['dispatch_sha256']):
        raise ValueError('Changed Corp-only endpoint')
    return stats, opening


def main(argv):
    # Preserve E392's byte-pinned coordinator. Its children must re-enter
    # this driver, including on restart. Keep the original argv on disk.
    with patch.multiple(rotation, __file__=__file__, PAIRS=PAIRS, WORKER=WORKER,
                        SIM=SIM, WORKLOADS=WORKLOADS, arguments=arguments,
                        command=command, validate=validate, verify_rotation=verify_rotation):
        rotation.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
