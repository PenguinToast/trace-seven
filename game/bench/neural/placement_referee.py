"""E1056. Bind the E983 direct verifier to the shared chance label."""
from pathlib import Path

import tempo_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = 'bac390d264afc5240f83d2b2afb600b45d2abcac28cf4ca17dbedbee54f7b9f5'
SCRIPTS = {'native_audit.py': '9c5f4c93197970fd13b9792be57fefa3d6b1047184bf11d09ac02a99b29a532b'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected verifier for placement study')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.stage(folder, expected)
    delta = {k: replace(read(folder/k, original[k]), b'tempo-([ab])-0', b'placement-([ab])-0')
             for k in (PRIVATE+AUDIT, NATIVE)}
    compile(delta[NATIVE], NATIVE, 'exec')
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
