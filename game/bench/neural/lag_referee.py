"""E1165. Bind the paired E983 direct verifier to the shared lag labels."""
from pathlib import Path

import tempo_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = '57f93ffdb70fc86757ce82e4fbc230aa31267197f3de41deac98cfa380ab5542'
SCRIPTS = {'native_audit.py': '68ba6954c209d2ee93d0e304886f1c332da688880e60e95c4d0b921f6743286b'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected verifier for lag study')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.stage(folder, expected)
    delta = {k: replace(read(folder/k, original[k]), b'tempo-([ab])-0', b'lag-([ab])-0')
             for k in (PRIVATE+AUDIT, NATIVE)}
    compile(delta[NATIVE], NATIVE, 'exec')
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
