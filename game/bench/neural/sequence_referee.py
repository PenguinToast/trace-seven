"""E1275. Accept only the matched streams of the next two planning pairs."""
from pathlib import Path

import stitch_referee as prior
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = '23bb9dd3c1bef75a13c4575b7f5ae0ce1c7ff80e8166dd0e35434e34fd87d204'
SCRIPTS = {'native_audit.py': '687a6efcbea7572cb4d16ed913e09afe08be6d9a6511354e78f18b9f270ec81d'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected Sequence verifier or client')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = prior.stage(folder, expected)
    delta = {k: replace(read(folder/k, original[k]), b'stitch-([ab])-0', b'sequence-([ab])-0')
             for k in (PRIVATE+AUDIT, NATIVE)}
    compile(delta[NATIVE], NATIVE, 'exec')
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
