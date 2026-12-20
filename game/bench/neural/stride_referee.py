"""E901. Compare E890 and full projection in the same persistent Bun workers.

Only the operator stages code. The client independently predicts the mode
from each signed schedule and requires every process to attest it twice.
Restarting the process pool cannot change the assigned treatment.
"""
import inspect
from pathlib import Path

import verified_referee as base
from verified_referee import AUDIT, NATIVE, PRIVATE, digest, identity, read, replace, require

CANDIDATE = '2f4504c72fb81bb2f8cbf5301293bced7dd4db1fef61553feb92832889bcbe0d'
SCRIPTS = {'native_audit.py': '073c7ae50288f60437c09d95924a2f7fbaa9697f042c2b2de87ca4164f43dd56'}


def projection(seed):
    import re
    match = re.fullmatch(r'(?:relay|stride)-([ab])-[01]/(0|[1-9][0-9]{0,2})/0', seed)
    if not match or int(match[2]) >= 240:
        raise ValueError('Invalid verifier course or update')
    i = int(match[2])
    # Exercise both paths in warmup, then balance all four positions
    # within each group of four eight-update blocks across devices.
    switch = i % 2 == 1 if i < 16 else (i - 16)//8 % 4 in (1, 2)
    return switch != (match[1] == 'b')


def client(raw):
    """Leave the original protocol intact for one-shot and chunk workers."""
    raw = replace(raw, b'class StreamAudit:', inspect.getsource(projection).replace('\r\n', '\n').encode()
                  + b'\n\nclass StreamAudit:')
    raw = replace(raw, b'                self.command[-2] = Path(__file__)',
                  b"                self.direct = projection(json.loads(self.raw)['seed'])\n"
                  b'                self.command[-2] = Path(__file__)')
    raw = replace(raw, b'                self._barrier(opening, lambda _: expected)',
                  b"""                if type(self) is StreamAudit:
                    expected['direct'] = self.direct
                self._barrier(opening, lambda _: expected)""")
    raw = replace(raw, b'lambda p: dict(sealed=self._generation, checked=self._counts[p])',
                  b'lambda p: dict(sealed=self._generation, checked=self._counts[p], '
                  b'**(dict(direct=self.direct) if type(self) is StreamAudit else {}))')
    # duplex_worker binds native_audit.StreamAudit to its gate-starting
    # factory for the whole training loop. Resolve the class once, before
    # that binding. ChunkAudit must keep its standard protocol.
    require(raw.count(b'type(self) is StreamAudit') == 3, 'Wrong verifier guards')
    raw = raw.replace(b'type(self) is StreamAudit', b'type(self) is _WholeGameAudit')
    raw += b'\n_WholeGameAudit = StreamAudit\n'
    compile(raw, NATIVE, 'exec')
    return raw


def trial(folder, files):
    """Require all E890 pins before constructing the three exact deltas."""
    base.verify(files)
    def original(key):
        return read(folder/key, files[key])

    header = PRIVATE+'bench/rust/tensor.ts'
    tensor = b"import { auditLabels } from '../../engine/messages.ts'\n" + replace(
        original(header), b'  if (profile.forced_passes && !profile.structured_runs &&',
        b'  if (!auditLabels.render && profile.forced_passes && !profile.structured_runs &&')
    cli = original(PRIVATE+AUDIT)
    cli = replace(cli, b"        auditLabels.render = !(spec.forced_passes && spec.current_links && !spec.structured_runs && !spec.linked_choices)",
                  b"""        const m = /^(?:relay|stride)-([ab])-[01]\\/(0|[1-9][0-9]{0,2})\\/0$/.exec(spec.seed)
        if (!m || m[0] !== spec.seed || Number(m[2]) >= 240 || !spec.forced_passes ||
            !spec.current_links || spec.structured_runs || spec.linked_choices) throw Error('Invalid verifier workload')
        const update = Number(m[2])
        const first = update < 16 ? update % 2 === 1 : (update - 16) % 32 >= 8 && (update - 16) % 32 < 24
        auditLabels.render = first === (m[1] === 'b')""")
    cli = replace(cli, b'opened: generation, schedule:', b'opened: generation, direct: !auditLabels.render, schedule:')
    cli = replace(cli, b'sealed: generation, checked', b'sealed: generation, direct: !auditLabels.render, checked')
    return {header: tensor, PRIVATE+AUDIT: cli, NATIVE: client(original(NATIVE))}


def verify(files):
    base.reference(files)
    tree = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(tree) == CANDIDATE and files[NATIVE] == SCRIPTS['native_audit.py'],
            'Unexpected verifier crossover')


def stage(folder, expected):
    folder = Path(folder).absolute()
    files = base.stage(folder, expected)
    changes = trial(folder, files)
    final = files | {k: digest(v) for k, v in changes.items()}
    verify(final)
    for name, data in changes.items():
        (folder/name).write_bytes(data)
    return final
