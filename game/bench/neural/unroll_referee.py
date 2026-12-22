"""E1278. Restrict the private referee and client to the paired unroll streams."""
from pathlib import Path

import sequence_referee as prior
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = 'e127f0c6a6451e5d953a7b030809007759e2db08863661bca452e53f00c1bb0e'
SCRIPTS = {'native_audit.py': 'b3659280b2e1dd5b7350df9c0a26c5bc32972603311b0d09112f04c5b36df089'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected Unroll verifier or client')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = prior.stage(folder, expected)
    delta = {k: replace(read(folder/k, original[k]), b'sequence-([ab])-0', b'unroll-([ab])-0')
             for k in (PRIVATE+AUDIT, NATIVE)}
    compile(delta[NATIVE], NATIVE, 'exec')
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
