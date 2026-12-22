"""E1442. Bind the two verified audit paths to Advance chance streams."""
from pathlib import Path

import ascent_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, require


CANDIDATE = 'ff4a2de51c070f4568b87f5cbe1d271b7a21aec18cd4ea8a4a3e4054f8ca93ce'
SCRIPTS = {'native_audit.py': '60351a20984a6b2e62908c8ac430666b6e5b80f9b1b35201c89a8a6c6e25ea4a'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected verifier for Advance')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.reach_referee.stage(folder, expected)
    return previous.schedule(folder, original, b'advance', verify)
