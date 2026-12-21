"""E1115. Bind the paired E983 direct verifier to the shared age labels."""
from pathlib import Path

import tempo_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = 'd8749025901369a59f9970a91d47726fbff640c0b7d06e09c6bfc2f3d7a8ca50'
SCRIPTS = {'native_audit.py': 'ed754b6bf50fadb4893f10291f7ad89c7aaf9d3e9ee645793584245f016ca49b'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected verifier for age study')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.stage(folder, expected)
    delta = {k: replace(read(folder/k, original[k]), b'tempo-([ab])-0', b'age-([ab])-0')
             for k in (PRIVATE+AUDIT, NATIVE)}
    compile(delta[NATIVE], NATIVE, 'exec')
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
