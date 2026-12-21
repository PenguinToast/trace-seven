"""E968. Replay four complete E900 updates and test fail-closed repairs.

From operator game/, Linux, -IB credit_rehearsal.py E900_ATTEMPT --round 187.
Only temporary files. No training, remote access or GPU.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
import json
from multiprocessing import get_context
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import credit_referee as ref
from persistent_load import RUNTIME
from relay_referee import encode
from test_verified_referee import unpack
from verified_referee import AUDIT, BASE, NATIVE, PRIVATE, digest, read, require


def archived(attempt, index):
    # Keep operator-side imports out of the interpreter loading the
    # independently pinned client and collect module.
    from mapped_transport import batches
    return batches(attempt, index)


def accepted(audit, checked, choices, *, corrupt=False):
    require(audit.direct and audit.width == 4, 'Expected direct persistent audit')
    results = [dict(i=r['deal'], winner=r['winner'], steps=r['steps'], forced_passes=r['passes'])
               for r in checked]
    digests = [r['digest'] for r in checked]
    first, repairs = choices[0], []
    if corrupt:
        choices[0] = [999999]

    def repair(disputed):
        require(corrupt and not repairs and disputed == {0: dict(deal=0, mismatch=0)},
                'Unexpected independent disagreement')
        repairs.append(0)
        choices[0] = first

    for i, moves in enumerate(choices):
        audit.submit(i, moves)
    verdict = audit.finish(results, choices, digests, repair=repair)
    require(audit._finished and encode(verdict) == encode(checked) and len(repairs) == int(corrupt),
            'Different accepted verdict')
    return digest(encode(verdict))


def run(attempt, index):
    root = Path.cwd()/'.neural'
    bun = root/'cloud-a/bun'
    require(sys.platform == 'linux' and attempt.resolve(strict=True) == attempt
            and attempt.parent == root/'cloud-stride-e900' and 0 <= index < 240
            and digest(bun.read_bytes()) == RUNTIME and subprocess.check_output(
                [bun, '--version']).strip() == b'1.4.4', 'Expected pinned Linux runtime and E900')
    require('collect' not in sys.modules and 'native_audit' not in sys.modules, 'Preloaded audit client')
    with ProcessPoolExecutor(1, mp_context=get_context('spawn')) as pool:
        inputs = pool.submit(archived, attempt, index).result()
    with TemporaryDirectory() as tmp:
        folder = Path(tmp).resolve()/'overlay'
        folder.mkdir()
        base = unpack(root/'cloud-relay-e859', folder)
        manifest = ref.stage(folder, base)
        ref.verify({k: digest(read(folder/k, sha)) for k, sha in manifest.items() if (folder/k).is_file()})
        sys.path.insert(0, str((folder/NATIVE).parent))
        import native_audit as module
        require(Path(module.__file__) == folder/NATIVE and Path(sys.modules['collect'].__file__)
                == (folder/NATIVE).with_name('collect.py'), 'Wrong client')
        ctor = module.StreamAudit
        # Match duplex_worker's constructor binding. Both projections are
        # authenticated by the client at every opening and every seal.
        with patch.object(module, 'StreamAudit', lambda *a, **kw: ctor(*a, **kw)), module.AuditWorkers() as pool:
            for i, (proof, data, moves, checked) in enumerate(inputs):
                path = folder/f'{i}.json'
                path.write_bytes(data)
                require(len(checked) == len(moves) == 432 and module._schedule(path, str(bun), 4)[3][-2]
                        == folder/BASE/AUDIT, 'Changed original recovery path')
                with module.StreamAudit(path, str(bun), 4, session=pool, report_mismatch=True) as audit:
                    require(audit.command[-3] == folder/PRIVATE/AUDIT, 'Wrong persistent referee')
                    result = accepted(audit, checked, moves)
                print(json.dumps(dict(**proof, verdict=result)), flush=True)
            # Exercise recovery on a duplicate of the last tape. A bogus
            # first move must be reported and replaced via the original CLI.
            with module.StreamAudit(path, str(bun), 4, session=pool, report_mismatch=True) as audit:
                require(accepted(audit, checked, moves, corrupt=True) == result, 'Different repair')
            print('Verified one forced disagreement and original recovery', flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--round', required=True, type=int)
    args = cli.parse_args()
    run(args.attempt.absolute(), args.round)
