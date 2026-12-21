"""E1010. Preserve the E983 direct reference, changing only the paired chance prefix."""
from pathlib import Path

import tempo_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = '665c0cafacd4627300499db782d83aa8f4675c63bfc1581313654d0c01c200f9'
SCRIPTS = {'native_audit.py': 'c58b943cd6cd38a2d834b25186d84d6b680e64ecc4fad8ec3bc1c77693809f46'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected replay verifier or client')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.stage(folder, expected)
    delta = {k: replace(read(folder/k, original[k]), b'tempo-([ab])-0', b'anchor-([ab])-0')
             for k in (PRIVATE+AUDIT, NATIVE)}
    compile(delta[NATIVE], NATIVE, 'exec')
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
