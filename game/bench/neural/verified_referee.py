"""E890. Stage the E886 fast referee inside a fresh successor overlay.

Use stage(overlay, expected) on the unpacked E859 inputs before packaging.
Merge SCRIPTS into the new learner pins and use verify(files) at readback.
The frozen engine and policy used for evaluation, dispute recovery, chunks
and one-shot verification stay byte identical. The extra TS tree serves
only persistent whole-game auditors, with the original wire contract.

From game/ run python -IB bench/neural/test_verified_referee.py E859_ROOT
to prove staging and exercise the actual worker on two archived repairs.
"""
from hashlib import sha256
import json
import os
from pathlib import Path


GAME = Path(__file__).resolve().parents[2]
BASE = '.neural/bounded-ab-source/'
PRIVATE = '.neural/referee-source/'
AUDIT = 'bench/rust/audit.ts'
NATIVE = BASE+'bench/neural/native_audit.py'
# Neither the course table nor its list of Python pins is imported by the
# independent referee. Both change with every subsequent training package.
EXCLUDE = {'bench/neural/circuit_pins.json', 'bench/rust/range.json'}
SOURCE = '7edb9b8550e93cf14a48213cd6518169982cf6b6c8df5cec553a44b2cf6aea98'
ORIGINAL = 'f9be811774b9c6d4906aff593014d41278b0fdc7d1c527ad1691132d169710ff'
TENSOR = 'aaee027b305c029be09b29d3af338498ae9658c24ebb864c4cfdf76919e17770'
CANDIDATE = 'b2b5f334beccf07b58736e138dfe268cd2e5d53982cefcd0ad0830d95f77001c'
SCRIPTS = {'native_audit.py': '1e8abfedc389954ce9b8307b0668ec63df1278ffa266b8633ba26f277557cfa1'}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(data):
    return sha256(data).hexdigest()


def identity(files):
    return digest(json.dumps(files, sort_keys=True, separators=(',', ':')).encode())


def read(path, expected=None):
    require(path.is_file() and path.resolve(strict=True) == path.absolute()
            and path.stat().st_nlink == 1, 'Unexpected verifier input '+str(path))
    raw = path.read_bytes()
    require(expected is None or digest(raw) == expected, 'Changed verifier input '+str(path))
    return raw


def reference(files):
    source = {k[len(BASE):]: v for k, v in files.items()
              if k.startswith(BASE) and k.endswith(('.ts', '.json')) and k[len(BASE):] not in EXCLUDE}
    require(identity(source) == SOURCE, 'Changed E859 engine, rules or policy projection')
    return source


def replace(raw, before, after):
    require(raw.count(before) == 1, 'Changed verifier hook')
    return raw.replace(before, after)


def project(source):
    """Reproduce E880's direct tensor exactly from the authenticated production inputs."""
    files = dict(source)
    for name in ('audit_link_rows.ts', 'audit_compact_source.ts'):
        key = 'bench/rust/'+name
        files[key] = read(GAME/key).replace(b'\r\n', b'\n')
    files['bench/neural/audit_vocabulary.ts'] = source['bench/neural/encode.ts'] + b'\nexport { kind, phase }\n'
    key = 'bench/rust/tensor.ts'
    tensor = replace(source[key], b'export function auditObservation(',
                     b'const source = compactSource(ids, phase, kind)\nexport function auditObservation(')
    anchor = (b'  const full = encode(v, opponent, {}, previous)\n'
              b'  const compact = reduce(v, { state: full.state, board: full.board.map(b => b.slice()),')
    files[key] = (b"""import { kind, phase } from '../neural/audit_vocabulary.ts'
import { compactSource } from './audit_compact_source.ts'
import { linkedRows } from './audit_link_rows.ts'
""" + replace(tensor, anchor, b"""  if (profile.forced_passes && !profile.structured_runs && !profile.linked_choices && !v.accessing?.id)
 {
    const full = source(v, opponent, previous)
    return linkedRows(v, full, paths(v, full.board), ids, input =>
      complete(v, reduce(v, input, previous), true, true, true, history, false, true))
  }
""" + anchor))
    require(digest(files[key]) == TENSOR, 'Changed E880 direct projection')
    # The original CLI still authenticates each schedule and seals each
    # generation. Choose rendering from its validated workload. There is
    # no new switch on the wire and no change to transcript validation.
    key = 'engine/messages.ts'
    files[key] = replace(source[key],
                         b'export function labeled(labelMessage: Message) { return { label: english(labelMessage), labelMessage } }',
                         b"""export const auditLabels = { render: true }
export function labeled(labelMessage: Message) {
  return { label: auditLabels.render ? english(labelMessage) : '', labelMessage }
}""")
    files[AUDIT] = (b"import { auditLabels } from '../../engine/messages.ts'\n" +
                    replace(source[AUDIT], b'      else check = auditor(load(raw))', b"""      else {
        const spec = load(raw)
        check = auditor(spec)
        auditLabels.render = !(spec.forced_passes && spec.current_links && !spec.structured_runs && !spec.linked_choices)
      }"""))
    return files


def route(raw):
    require(digest(raw) == ORIGINAL, 'Changed E859 audit scheduler')
    # No changes to the generic _schedule(), ChunkAudit or audit_games().
    # In particular finish() always replays replacements with the original.
    before = b"            self.command[-1] = '--persistent'"
    candidate = replace(raw, before, before+b"""
            if type(self) is StreamAudit:
                self.command[-2] = Path(__file__).resolve().parents[3]/'referee-source/bench/rust/audit.ts'""")
    compile(candidate, NATIVE, 'exec')
    return candidate


def verify(files):
    reference(files)
    private = {k[len(PRIVATE):]: v for k, v in files.items() if k.startswith(PRIVATE)}
    require(identity(private) == CANDIDATE and files.get(NATIVE) == SCRIPTS['native_audit.py'],
            'Unexpected persistent audit package')


def stage(folder, expected):
    """Only build under a fresh private overlay. Return the updated package manifest."""
    folder = Path(folder).absolute()
    require(folder.name == 'overlay' and folder.resolve(strict=True) == folder and folder.is_dir()
            and not os.path.lexists(folder/PRIVATE) and not any(k.startswith(PRIVATE) for k in expected)
            and expected.get(NATIVE) == ORIGINAL, 'Expected a fresh E859 overlay')
    source = {k: read(folder/BASE/k, sha) for k, sha in reference(expected).items()}
    private = project(source)
    native = route(read(folder/NATIVE))
    result = expected | {PRIVATE+k: digest(v) for k, v in private.items()} | {NATIVE: digest(native)}
    verify(result)
    (folder/PRIVATE).mkdir()
    for k, v in private.items():
        path = folder/PRIVATE/k
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as stream:
            stream.write(v)
    (folder/NATIVE).write_bytes(native)
    return result
