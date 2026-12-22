"""E1290. Bind both verified paths to the new Summit chance streams."""
from pathlib import Path

import ascent_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, require


CANDIDATE = '44705464324801f7f44ce06889822f6727412fecf2cbde711508ba05759495d5'
SCRIPTS = {'native_audit.py': '5dbf32a364191d49821e4f9d3a9ffe6752b7feae03028190f83b99a18d4f60e0'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected verifier for Summit')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.reach_referee.stage(folder, expected)
    return previous.schedule(folder, original, b'summit', verify)
