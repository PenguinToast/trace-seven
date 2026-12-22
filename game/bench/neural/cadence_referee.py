"""E1304. Accept only the two new registration streams in the private referee."""
from pathlib import Path

import sequence_referee as prior
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = '6ea8d82b5f8cdc7b6ae17bf4d2004624c524cbfd4ec8d8772e6a021e9241fdbf'
SCRIPTS = {'native_audit.py': 'dc9e330f2f69b0c58d5239c0efde6b64ca25c023657a407f0f435bb0f51b7601'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected Cadence verifier or client')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = prior.stage(folder, expected)
    delta = {k: replace(read(folder/k, original[k]), b'sequence-([ab])-0', b'cadence-([ab])-0')
             for k in (PRIVATE+AUDIT, NATIVE)}
    compile(delta[NATIVE], NATIVE, 'exec')
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
