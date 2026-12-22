"""E1268. Bind the two audited Reach verifier paths to the Ascent workload."""
from pathlib import Path

import reach_referee
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = '6dcb490b99ad9ed286d347942b1da819ae1e0bfcac3d23b3b0b0f086c0909dcf'
SCRIPTS = {'native_audit.py': '89ac372c4f8cd4b17e52a252165e479b00224584d7822418bf434e8f5aa1c576'}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected verifier for Ascent study')


def schedule(folder, original, label, check):
    """Rebind from the same authenticated reference for every unchanged course."""
    reach_referee.verify(original)
    require(label.isalpha() and label.islower() and label.isascii(), 'Invalid audit course')
    delta = {k: replace(read(folder/k, original[k]), b'reach-([ab])', label+b'-([ab])')
             for k in (PRIVATE+AUDIT, NATIVE)}
    delta[NATIVE] = replace(delta[NATIVE], b'reach-b-', label+b'-b-')
    compile(delta[NATIVE], NATIVE, 'exec')
    final = original | {k: digest(v) for k, v in delta.items()}
    check(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final


def stage(folder, expected):
    folder = Path(folder).absolute()
    return schedule(folder, reach_referee.stage(folder, expected), b'ascent', verify)
