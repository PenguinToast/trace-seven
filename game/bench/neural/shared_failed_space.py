"""Retire only the E721 slot copies of two reproducible inputs after a failed capture."""
from hashlib import sha256
from pathlib import Path

import retire_inputs
from shared_failed import FAILED, PLAN, MARKER, WEIGHT, check, d, regular
from shared_space import _save


def protected(records, dest):
    evidence = {}
    for slot, name in enumerate(('shared-a', 'shared-b')):
        root = d.directory_for(PLAN, str(slot))
        files = {path: pin for directory, path, pin in records if directory == root}
        expected = {f'reports/{name}.exit', f'reports/{name}.log'}
        if slot == 0:
            expected.update((MARKER, WEIGHT))
        check(set(files) == expected and files[f'reports/{name}.exit'] == sha256(b'1\n').hexdigest(),
              'Missing failed E721 exit or evidence')
        for path, pin in files.items():
            saved = dest/Path(path).name
            check(regular(saved) and d.digest(saved) == pin, 'Changed local failure evidence')
        evidence[str(slot)] = files
    check(len(records) == 6, 'Unexpected E721 survivor set')
    return evidence


def reclaim(ssh, folder, dest, records, guard):
    guard()
    check(folder == FAILED.resolve(strict=True), 'Unexpected failed launch')
    free = lambda: int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))
    if free() >= 12_000_000_000:
        return
    lanes, allow, archive = retire_inputs._inputs(folder.parent, PLAN)
    check(lanes == [['shared-a'], ['shared-b']], 'Unexpected E721 jobs')
    # Keep the original input archive on the operator and the worker's shared
    # delta base. Protect both failed exits in lieu of successful exit markers.
    copies = {slot: {'inputs.tar.gz': archive, 'bun': allow['bun']} for slot in ('0', '1')}

    def operation(token=None):
        guard()
        keep = protected(records, dest)
        cmd = retire_inputs._command([PLAN, [], copies, None, False, token, keep])
        return retire_inputs._execute(ssh, cmd, PLAN, False, token)

    preview = operation()
    check(preview['total_bytes'] == 483_803_234 and set(preview['slots']) == set(copies)
          and all(s == dict(files=2, bytes=241_901_617, missing=0) for s in preview['slots'].values()),
          'Unexpected failed worker input inventory')
    _save(dest/'inputs.preview.json', preview)
    done = operation(preview['token'])
    check(done == dict(preview, committed=True), 'Changed failed input receipt')
    _save(dest/'inputs.done.json', done)
    print('Retired E721 input copies', done['total_bytes'], 'available', free(), flush=True)
