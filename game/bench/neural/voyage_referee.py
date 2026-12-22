"""E1505. Bind the two verified audit paths to Voyage chance streams."""
from pathlib import Path

import ascent_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, require


CANDIDATE = 'e309243a52bd4aa1c954d41b75c1ea17b23315deaedff01708c52d9487736351'
SCRIPTS = {'native_audit.py': 'c84480eb1714d95a5e0926e9f0e4d1c27ded60ae97ac5eb73025353a7535e4b7'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected verifier for Voyage')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.reach_referee.stage(folder, expected)
    return previous.schedule(folder, original, b'voyage', verify)
