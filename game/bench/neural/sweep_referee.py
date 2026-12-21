"""E1100. Reverse the E1027 client and TS verifier assignment for sweep-a/b.

Only change the seed namespace and the assignment polarity. Keep the E859
reference, E1031 open and seal checks and complete dispute recovery.
"""
from pathlib import Path

import cache_dual_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = 'deb245a84af6817bf6831b954f92f8eb80fd6e3a5670c50cb4f04e7cbe253a48'
SCRIPTS = {'native_audit.py': 'df67f022b0c226b44efb73e7717dcada7c40469307eb1cfea15fb1cf8c3421af'}


def verify(expected):
    reference(expected)
    tree = {k[len(PRIVATE):]: v for k, v in expected.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and expected.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected sweep verifier or client')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.stage(folder, expected)
    delta = {k: replace(read(folder/k, original[k]), b'cache-([ab])', b'sweep-([ab])')
             for k in (NATIVE, PRIVATE+AUDIT)}
    delta[NATIVE] = replace(delta[NATIVE], b"self.compact = use != seed.startswith('cache-b-')",
                            b"self.compact = use == seed.startswith('sweep-b-')")
    delta[PRIVATE+AUDIT] = replace(delta[PRIVATE+AUDIT], b"!== (m[1] === 'b')", b"=== (m[1] === 'b')")
    compile(delta[NATIVE], NATIVE, 'exec')
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
