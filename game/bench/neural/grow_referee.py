"""E1201. Keep both independent auditors and the E1148 assignment."""
from pathlib import Path

import sustain_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = '75d83d25a907c576299c3a0e55cbf3910eede1410ced563ee7b28cda1da4dcf9'
SCRIPTS = {'native_audit.py': 'ce5cfa8cb3cb5d70c408d4fb561d728ce9808dd387eaf5ff4203c7d3c1f201c0'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected verifier for Grow study')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.stage(folder, expected)
    delta = {k: replace(read(folder/k, original[k]), b'sustain-([ab])', b'grow-([ab])')
             for k in (PRIVATE+AUDIT, NATIVE)}
    delta[NATIVE] = replace(delta[NATIVE], b'sustain-b-', b'grow-b-')
    compile(delta[NATIVE], NATIVE, 'exec')
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
