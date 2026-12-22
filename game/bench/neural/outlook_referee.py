"""E1351. Require the same direct lane-zero verification in both arms of each pair."""
from pathlib import Path

import sequence_referee as prior
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = '25c61d8007b5aa9844505741d5cbce3598b2b73dda331b41c2f35c17cd775398'
SCRIPTS = {'native_audit.py': 'f80883a2518e7885f055caf28111dfda76a4f562b3005d26dbf3cfff9d02c596'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected Outlook verifier or client')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = prior.stage(folder, expected)
    delta = {k: replace(read(folder/k, original[k]), b'sequence-([ab])-0', b'outlook-([ab])-0')
             for k in (PRIVATE+AUDIT, NATIVE)}
    compile(delta[NATIVE], NATIVE, 'exec')
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
