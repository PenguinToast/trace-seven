"""E884. Stage a standalone persistent referee without touching E880 or E859.

From game/ run python -IB bench/neural/persistent_inputs.py, then --check.
The CLI accepts whole-game streaming audit generations only. The ordinary
one-shot referee remains separate for diagnostics and replacement tapes.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory


GAME = Path(__file__).resolve().parents[2]
INPUT = GAME/'.neural/audit-e880/source'
ROOT = GAME/'.neural/audit-e884'
REFERENCE = '8bbfb4eedb2d6d69255034c50a2af72b3266b9bfe55f8c315bb44956b4659883'
RUST = 'bench/rust/'
SCRIPT = RUST+'audit.ts'
CONFIG = dict(extends='../../tsconfig.json', include=['source/'+SCRIPT])


def require(condition, message):
    if not condition:
        raise ValueError(message)


def encoded(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':')).encode()


def digest(files):
    return sha256(encoded({k: sha256(v).hexdigest() for k, v in files.items()})).hexdigest()


def contents(folder, *, inputs=False):
    require(folder.is_dir() and folder.resolve(strict=True) == folder, 'Unexpected verifier tree')
    files = {}
    for path in folder.rglob('*'):
        require(path.resolve(strict=True) == path and not path.is_symlink(), 'Unexpected verifier link')
        if path.is_dir() or (inputs and path.suffix not in ('.ts', '.json')):
            continue
        require(path.is_file() and path.stat().st_nlink == 1, 'Unexpected verifier input')
        files[path.relative_to(folder).as_posix()] = path.read_bytes()
    return files


def replace(source, old, new):
    require(source.count(old) == 1, 'Unexpected source near '+old[:40])
    return source.replace(old, new)


def overlay():
    files = contents(INPUT, inputs=True)
    require(digest(files) == REFERENCE, 'Changed E880 source')
    for name in ('audit_direct.ts', 'audit_fast.ts', 'tensor_fast.ts'):
        del files[RUST+name]
    # Use a single engine, TranscriptMismatch class and RunHistory class.
    # E880 direct construction already retains the ordinary tail. The
    # switch guards only that new branch. Count entries at the branch,
    # independently of the eligible rows counted on the original views.
    tensor = files.pop(RUST+'tensor_direct.ts').decode()
    tensor = replace(tensor, 'const source = compactSource(ids, phase, kind)',
                     'export const auditRoutes = { enabled: false, eligible: 0, direct: 0, focus: 0, access: 0 }\n'
                     'const source = compactSource(ids, phase, kind)')
    tensor = replace(tensor, 'if (profile.forced_passes && !profile.structured_runs',
                     'if (auditRoutes.enabled && profile.forced_passes && !profile.structured_runs')
    tensor = replace(tensor, '    const full = source(v, opponent, previous)',
                     '    auditRoutes.direct++\n    const full = source(v, opponent, previous)')
    files[RUST+'tensor.ts'] = tensor.encode()

    labels = files['engine/messages.ts'].decode()
    labels = replace(labels, 'auditLabels = { render: true, calls: 0 }',
                     'auditLabels = { render: true, calls: 0, rendered: 0 }')
    labels = replace(labels, '  auditLabels.calls++',
                     '  auditLabels.calls++\n  if (auditLabels.render) auditLabels.rendered++')
    files['engine/messages.ts'] = labels.encode()

    audit, cli = files[SCRIPT].decode().split('if (import.meta.main) {')
    require("process.argv[2] === '--persistent'" in cli, 'Wrong audit CLI')
    audit = replace(audit, "import { readFileSync, readSync, writeFileSync } from 'node:fs'",
                    "import { serve } from './persistent_referee.ts'")
    audit = replace(audit, "import { isAbsolute } from 'node:path'",
                    "import { auditLabels } from '../../engine/messages.ts'")
    audit = replace(audit, "import { StringDecoder } from 'node:string_decoder'",
                    "import { auditRoutes } from './tensor.ts'")
    anchor = '        const { packed, selected } = project[side](v, previous[side], choice)'
    audit = replace(audit, anchor, """        if (v.focus !== undefined) auditRoutes.focus++
        else if (v.accessing?.id) auditRoutes.access++
        else auditRoutes.eligible++
""" + anchor)
    audit += """if (import.meta.main) {
  serve(auditor, error => error instanceof TranscriptMismatch ? error.step : undefined, auditLabels, auditRoutes)
}
"""
    files[SCRIPT] = audit.encode()
    helper = GAME/RUST/'persistent_referee.ts'
    require(helper.is_file() and helper.resolve() == helper, 'Unexpected helper path')
    files[RUST+helper.name] = helper.read_bytes().replace(b'\r\n', b'\n')
    return files


def prepare(root, check=False):
    files = overlay()
    manifest = encoded(dict(reference=REFERENCE, entry=SCRIPT, files=len(files), source=digest(files)))
    if not check:
        root.mkdir()
        for name, data in files.items():
            path = root/'source'/name
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open('xb') as out:
                out.write(data)
        (root/'tsconfig.json').write_bytes(encoded(CONFIG))
        (root/'manifest.json').write_bytes(manifest)
    require(root.resolve(strict=True) == root and (root/'manifest.json').read_bytes() == manifest
            and (root/'tsconfig.json').read_bytes() == encoded(CONFIG)
            and contents(root/'source') == files, 'Changed persistent verifier')
    return json.loads(manifest)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--check', action='store_true')
    args = cli.parse_args()
    require(Path.cwd() == GAME and ROOT.resolve() == ROOT, 'Run from game/ with private local inputs')
    if args.check:
        result = prepare(ROOT, check=True)
    else:
        require(not os.path.lexists(ROOT), 'Use --check on existing E884 inputs')
        with TemporaryDirectory(dir=ROOT.parent) as tmp:
            path = Path(tmp).resolve(strict=True)/ROOT.name
            result = prepare(path)
            require(not os.path.lexists(ROOT), 'Concurrent staging')
            path.rename(ROOT)
    print(json.dumps(result, sort_keys=True))


if __name__ == '__main__':
    main()
