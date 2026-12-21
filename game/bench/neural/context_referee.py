"""Use the E983 direct auditor for the two paired Runner title schedules.

Both arms replay the same deal seeds with their own signed registrations.
Only persistent verification uses this namespace. The original full E859
engine still checks one-shot recovery, evaluation and chunks.
"""
from pathlib import Path

import tempo_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = 'cfab20dd0323a0988ff10c8db50529e7eeb1707fb86fe8d4e77fc58834c61de1'
SCRIPTS = {'native_audit.py': 'fe1ba9542fbd9740496742a9dc17438af259670eba82f52ad65d9053335c69ca'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected paired registration verifier or client')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.stage(folder, expected)
    delta = {k: replace(read(folder/k, original[k]), b'tempo-([ab])-0', b'context-([ab])-0')
             for k in (PRIVATE+AUDIT, NATIVE)}
    compile(delta[NATIVE], NATIVE, 'exec')
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
