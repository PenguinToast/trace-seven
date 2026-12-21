"""E1148. Keep both independent auditors and the E1100 assignment."""
from pathlib import Path

import sweep_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = '8e5683f89c2e630528a142d760f66d9862e29f46644486ccaaff930ff4218eb9'
SCRIPTS = {'native_audit.py': 'c63cafffc6d81cf35d7ec0ece7da1cbc2412fe8df6b73a4fc9189eb2755eaba2'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected verifier for Sustain study')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.stage(folder, expected)
    delta = {k: replace(read(folder/k, original[k]), b'sweep-([ab])', b'sustain-([ab])')
             for k in (PRIVATE+AUDIT, NATIVE)}
    delta[NATIVE] = replace(delta[NATIVE], b'sweep-b-', b'sustain-b-')
    compile(delta[NATIVE], NATIVE, 'exec')
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
