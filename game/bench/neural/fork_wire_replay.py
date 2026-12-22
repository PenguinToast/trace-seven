"""E1341. Compare the early stopping transport with E1340's complete games.

Run fork_wire_replay.py EXE PIN in operator game/ with CPU Torch and pinned Bun.
The Rust executable must be built with --features fork-policy.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_stop as full
import fork_wire as wire
from span_window import _bind

EXPECTED = '053fa9fb606b79cca8cabfd579a72d9e8579079828199aaf715c9451d8e17323'


def rejected(exe, work, plans):
    packets = [p.packet() for p in plans]
    # A bad final deal must fail before even the first valid suffix is released.
    last = packets[-1]
    for wrong in (dict(last, opening='0'*64), dict(last, choices=last['choices'][:-1]+[32767]),
                  packets[0]):
        with TemporaryDirectory() as d:
            path = Path(d)/'bad.json'
            full.base.save(path, packets[:-1]+[wrong])
            proc = subprocess.run([exe, 'fork-policy', work, path], input=b'', capture_output=True, timeout=30)
            require(proc.returncode and proc.stderr and not proc.stdout, 'Invalid prefix released a row')


def run(exe, pin):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and full.base.pin(exe) == pin
            and full.base.pin(full.base.source.EXE) == full.base.source.ACTOR, 'Wrong executable')
    folder = full.trial.directory(Path('.neural').resolve(), 0, True)
    proof = json.loads(full.trial.audit.checked(folder/'proof.json', full.PIN))

    def read(name):
        return json.loads(full.trial.audit.checked(folder/name, proof['files'][name]))

    roots = read('roots.json')
    spec = read('work.json')
    require(len(roots) == spec['games'] == full.N, 'Incomplete pilot')
    work = folder/'work.json'
    receipts = []
    encoded, original, sent = 0, 0, 0
    for lane in (0, 1):
        arm = read(f'arm-{lane}.json')
        _bind(full.trial.audit.verify_arm, N=full.N)(arm, read(f'audit-{lane}.json'))
        observed = {}
        reference = full.cut(work, spec['seed'], roots, arm, lane, observed=observed)
        plans, remaining = [], {}
        for r in reference:
            i, first = r['deal'], r['root']+1
            plans.append(wire.Prefix(i, tuple(r['choices'][:first]), roots[i]['turn'], observed[i]))
            remaining[i] = iter(r['choices'][first:])
            original += len(arm['trace'][i])
            sent += len(arm['trace'][i])-first
        if not lane:
            rejected(exe, work, plans)

        def answer(rows, pending):
            nonlocal encoded
            encoded += len(rows)
            return {i: next(remaining[i]) for i in pending}

        cuts = wire.drive(exe, work, plans, answer)
        require(all(next(t, None) is None for t in remaining.values())
                and [{k: c[k] for k in r} for c, r in zip(cuts, reference, strict=True)] == reference,
                'Different choices, ending or digest under early stopping')
        receipts.extend(dict(deal=c['deal'], root=c['root'], end=c['end'], steps=c['steps'],
                             passes=c['passes'], tick=len(c['choices']), digest=c['digest']) for c in cuts)
    require(sha256(json.dumps(receipts, sort_keys=True).encode()).hexdigest() == EXPECTED
            and full.base.pin(exe) == pin, 'Changed E1340 receipts or binary')
    return dict(receipts=len(receipts), full=original, suffix=sent, transmitted=encoded, rejected=3)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('exe', type=Path)
    cli.add_argument('pin')
    print(json.dumps(run(**vars(cli.parse_args())), sort_keys=True))
