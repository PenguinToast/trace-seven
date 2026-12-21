"""E1031. Cross the Rust builder trial with a second TS projection trial.

Start with E1022's exact worker and E955's tested changes in a private
tree. Both verifier modes retain E991's direct tensor path. The client
and verifier independently derive a mode from the signed seed and check
it on every worker at open and seal. Recovery uses the full reference.
"""
from pathlib import Path

import cache_referee as previous
import compact_verifier
import verified_referee as base
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, reference, replace, require


CANDIDATE = '1b931c1ebdac58c6217bd02d449e041a933a4f37f3cbb10fb42c6bdea8ce8eec'
SCRIPTS = {'native_audit.py': 'cd7bb89fa5e3fa838516e50a3a25af1b7583408dd3e4a21ad9b8ee361abb4294'}


def changes(folder, files):
    previous.verify(files)
    baseline = {k: read(folder/base.BASE/k, sha) for k, sha in reference(files).items()}
    direct = base.project(baseline)
    compact = compact_verifier.project(direct)
    require(identity({k:digest(v) for k,v in compact.items()}) == compact_verifier.CANDIDATE,
            'Unexpected E955 input')
    match = compact['engine/match.ts']
    require(match.count(b'!auditLabels.render') == 3 and
            files[PRIVATE+'engine/match.ts'] == digest(direct['engine/match.ts']),
            'Unexpected projection gate')
    message = 'engine/messages.ts'
    labels = replace(read(folder/PRIVATE/message, files[PRIVATE+message]),
                     b'const auditLabels = { render: true }',
                     b'const auditLabels = { render: true, compact: false }')
    cli = read(folder/PRIVATE/AUDIT, files[PRIVATE+AUDIT])
    cli = replace(cli, b'        auditLabels.render = false', b"""        auditLabels.render = false
        const step = Number(m[2])
        const group = Math.floor((step - 16) / 16) % 4
        auditLabels.compact = (step < 16 ? step % 2 === 1 : group === 1 || group === 2) !== (m[1] === 'b')""")
    require(cli.count(b'direct: !auditLabels.render,') == 2, 'Expected two referee barriers')
    cli = cli.replace(b'direct: !auditLabels.render,',
                      b'direct: !auditLabels.render, compact: auditLabels.compact,')
    raw = read(folder/NATIVE, files[NATIVE])
    raw = replace(raw, b"                self.direct = projection(json.loads(self.raw)['seed'])", b"""
                seed = json.loads(self.raw)['seed']
                self.direct = projection(seed)
                step = int(seed.split('/')[1])
                use = step % 2 == 1 if step < 16 else (step-16)//8 % 8 in (2, 3, 4, 5)
                self.compact = use != seed.startswith('cache-b-')""")
    raw = replace(raw, b"                    expected['direct'] = self.direct",
                  b"                    expected.update(direct=self.direct, compact=self.compact)")
    raw = replace(raw, b'dict(direct=self.direct) if type(self) is _WholeGameAudit',
                  b'dict(direct=self.direct, compact=self.compact) if type(self) is _WholeGameAudit')
    compile(raw, NATIVE, 'exec')
    face = 'bench/rust/audit_faces.ts'
    require(PRIVATE+face not in files, 'Unexpected faces module')
    return {PRIVATE+'engine/match.ts': match.replace(b'!auditLabels.render', b'auditLabels.compact'),
            PRIVATE+face: compact[face], PRIVATE+message: labels, PRIVATE+AUDIT: cli, NATIVE: raw}


def verify(files):
    reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected combined verifier or client')


def stage(folder, expected):
    folder = Path(folder).absolute()
    original = previous.stage(folder, expected)
    delta = changes(folder, original)
    final = original | {k: digest(v) for k, v in delta.items()}
    verify(final)
    for name, data in delta.items():
        with (folder/name).open('wb' if name in original else 'xb') as stream:
            stream.write(data)
    return final
