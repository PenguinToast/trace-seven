"""E983. Attest direct verification on both arms of each Tempo pair.

Start with the E968 client and private tree. Both lanes must use the
lane-zero chance stream, including after restarts. Keep the unmodified
E859 reference for one-shot recovery, evaluation and chunk workers.
"""
from pathlib import Path

import credit_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = 'cbaf5859086738de3477f6eab025155040c7aa441be3941d5b66c1d07af97bd9'
SCRIPTS = {'native_audit.py': 'e271a8b1011fd2c2d01070b42bdaf57958124ccfc386a0d2392454452bc747d3'}


def _restrict(raw, *, typescript):
    before = rb'(?:relay|stride|credit)-([ab])-[01]/(0|[1-9][0-9]{0,2})/0'
    after = rb'tempo-([ab])-0/(0|[1-9][0-9]?)/0'
    if typescript:
        before, after = (pattern.replace(b'/', rb'\/') for pattern in (before, after))
    return replace(replace(raw, before, after), b'>= 240', b'>= 40')


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected Tempo verifier or client')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.stage(folder, expected)
    delta = {k: _restrict(read(folder/k, original[k]), typescript=k == PRIVATE+AUDIT)
             for k in (PRIVATE+AUDIT, NATIVE)}
    compile(delta[NATIVE], NATIVE, 'exec')
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
