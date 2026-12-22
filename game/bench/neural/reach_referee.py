"""E1239. Keep both independent auditors and the E1201 assignment."""
from pathlib import Path

import grow_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = '5908f3152797e8d790d182995749a22ff059f022a635e62ba9e670ecaad9fb2e'
SCRIPTS = {'native_audit.py': '4d6b3bd24f9733bd5f19a1648c8e285f830e7b1299dc433372534d1c10b9ae3f'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected verifier for Reach study')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.stage(folder, expected)
    delta = {k: replace(read(folder/k, original[k]), b'grow-([ab])', b'reach-([ab])')
             for k in (PRIVATE+AUDIT, NATIVE)}
    delta[NATIVE] = replace(delta[NATIVE], b'grow-b-', b'reach-b-')
    compile(delta[NATIVE], NATIVE, 'exec')
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
