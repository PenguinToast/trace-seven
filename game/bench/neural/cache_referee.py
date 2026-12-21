"""Pin the E991 direct independent referee to the new 240-round cache course.

Only the accepted training seed prefix changes. The evaluator and
fallback keep the original E859 tree. Stage in a fresh operator overlay.
"""
from pathlib import Path

import credit_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = 'c41b7cfff86a89d4ba0567e9cec5c0dcad3bb58539fd81e27254e73ea4b62d25'
SCRIPTS = {'native_audit.py': 'acd75e1ab1bbbe5f9fd4b8e877cd1b875a7c31aad9ef65b4f27bc1b6717d1f55'}


def changes(folder, manifest):
    previous.verify(manifest)
    result = {}
    for name in (NATIVE, PRIVATE+AUDIT):
        raw = read(folder/name, manifest[name])
        result[name] = replace(raw, b'(?:relay|stride|credit)-([ab])', b'cache-([ab])')
    compile(result[NATIVE], NATIVE, 'exec')
    return result


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected cache verifier or client')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.stage(folder, expected)
    delta = changes(folder, original)
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
