"""E968. Keep the independently attested direct verifier fixed in both E966 arms.

Stage only on a new E859 overlay. The private TS worker and Python client
agree on valid course seeds and explicitly attest direct at open and seal.
Original evaluation, repair, chunked and one-shot replay stay unchanged.
"""
from pathlib import Path

import stride_referee as previous
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = '0873205ed8505e5099336155e11c833aab4a0026d3f742cf1e6f530c6ad8a76b'
SCRIPTS = {'native_audit.py': '4612bd6624eeb4dd88a9547179d9f1c2631118f41c2450dbf56b34d9dbae9a69'}


def changes(folder, manifest):
    previous.verify(manifest)
    cli = read(folder/PRIVATE/AUDIT, manifest[PRIVATE+AUDIT])
    # Retain E901's validation of schedule, timing and feature profiles.
    cli = replace(cli, b'(?:relay|stride)-([ab])', b'(?:relay|stride|credit)-([ab])')
    cli = replace(cli, b"""        const update = Number(m[2])
        const first = update < 16 ? update % 2 === 1 : (update - 16) % 32 >= 8 && (update - 16) % 32 < 24
        auditLabels.render = first === (m[1] === 'b')""", b'        auditLabels.render = false')
    raw = read(folder/NATIVE, manifest[NATIVE])
    raw = replace(raw, b'(?:relay|stride)-([ab])', b'(?:relay|stride|credit)-([ab])')
    raw = replace(raw, b"""    i = int(match[2])
    # Exercise both paths in warmup, then balance all four positions
    # within each group of four eight-update blocks across devices.
    switch = i % 2 == 1 if i < 16 else (i - 16)//8 % 4 in (1, 2)
    return switch != (match[1] == 'b')""", b'    return True')
    compile(raw, NATIVE, 'exec')
    return {PRIVATE+AUDIT: cli, NATIVE: raw}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected credit verifier or client')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.stage(folder, expected)
    delta = changes(folder, original)
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        (folder/name).write_bytes(data)
    return final
