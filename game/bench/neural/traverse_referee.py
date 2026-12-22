"""E1343. Bind the two verified audit paths to Traverse chance streams."""
from pathlib import Path

import ascent_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, require


CANDIDATE = '610e493b54eaf75ec08282e59dc6531155c067912410eb316f1fcb5da5e85446'
SCRIPTS = {'native_audit.py': 'fbbc250c5ae5e2651cefce20653b5877144c47932b32ca53d26b20fffd2f139a'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected verifier for Traverse')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.reach_referee.stage(folder, expected)
    return previous.schedule(folder, original, b'traverse', verify)
