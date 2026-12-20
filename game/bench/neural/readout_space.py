"""Retire only duplicate deployment inputs for the rejected E593 measurement.

The caller authenticates the host and the original selection chain, excludes
reattachment and confirms E593 is outside the delta base window. Preserve both
remote failure records, all local originals and all other workspaces.
"""
from contextlib import ExitStack
from hashlib import sha256
import json
import os
from pathlib import Path

import async_snapshot
from dual_report import require
from index_replicates import fingerprint
import readout_plan as plan
import retire_inputs
from retire_sequence import _file
from retire_tapes import _stamp
from stream_queue import READOUT_LAUNCH, READOUT_REJECTIONS


ATTEMPT = 'attempt-d4247a64366a4a32b3858cf7e89c6574'
DEPLOYED = '3fbaa2cd29c449be1461a597cf7532ce7098cd9270251ff2db4551f5faf62de7'
STAGED = '22096ef845d9dca1e0e8a2d09c302592b786830d8294e33eadc2e65e3c794888'
PINS = {
    'selection.json': 'dc429ab56490c6c41d83834a0da009f9624bc3e08d67bbc67d99b4c34b579e7c',
    'claimed.json': 'cd3aa3cfb36862e3cded8d11ae0762d3d0f0a223447b732df8746b03edb12da2',
    'staging.json': DEPLOYED, 'deployed.json': DEPLOYED,
    'uploaded-0.sha256': STAGED, 'uploaded-1.sha256': STAGED,
    'load.jsonl': 'ba0a3365d4b67c745cfdfea11843bd0b5e04edb043076b1ee5a234a34e53ba31',
    'load-summary.json': '54bf7928adcecdb1231311053c9ff0d842a38a9733ce4deb0b533d2484f7c791',
    'campaign.log': '1ee58d485ed7d0e5120ab47cbfe2b47c918c3b1c6e4bf12b453113d9fc6e1cec',
    **{job+'.failed.log': pin for job, pin in READOUT_REJECTIONS.items()},
}
SLOTS = {s: dict(files=8, bytes=180_598_433, missing=0) for s in ('0', '1')}
SLOTS['inputs'] = dict(files=1, bytes=68_532_607, missing=0)
TOTAL_BYTES = sum(s['bytes'] for s in SLOTS.values())


def _scope(past, devices):
    """Bind the immutable deployment and exact failure receipts, without rebuilding source."""
    root = past.parent
    require(root == plan.TARGET.absolute() and past.name == ATTEMPT
            and past.resolve(strict=True) == past and plan.LAUNCH == READOUT_LAUNCH,
            'Expected the original E593 measurement')
    paths = [past/name for name in PINS]
    paths.extend(root/name for name in ('jobs.json', 'lanes.json', 'files.json', 'inputs.tar.gz'))
    stamps = {p: _stamp(p) for p in paths}
    require(all(sha256(_file(past/name)).hexdigest() == pin for name, pin in PINS.items())
            and json.loads(_file(past/'deployed.json')) ==
            dict(key=plan.LAUNCH, devices=devices, attempt=ATTEMPT), 'Changed E593 deployment or rejection')
    spec, groups, files = retire_inputs.segment_plan.read_plan(root)
    require(fingerprint([spec, groups, files]) == plan.PLAN and (spec['jobs'], groups) == plan.jobs()
            and all(job['outputs'] == [] for job in spec['jobs']), 'Changed E593 manifest')
    # Verify every member against the local archive. Only the existing typed
    # deployment allowlist can be passed to the directory-descriptor worker.
    lanes, allowed, archive = retire_inputs._inputs(root, plan.LAUNCH)
    deployment = {name: sha256(_file(root/name)).hexdigest() for name in ('jobs.json', 'lanes.json')}
    protected = {}
    for slot, (name,) in enumerate(lanes):
        protected[str(slot)] = deployment | {
            'reports/'+name+'.exit': sha256(b'1\n').hexdigest(),
            'reports/'+name+'.log': READOUT_REJECTIONS[name],
        }
    return stamps, (plan.LAUNCH, lanes, allowed, archive, True), protected


def _unchanged(past, stamps):
    require(all(_stamp(p) == stamp for p, stamp in stamps.items())
            and not any(os.path.lexists(past/p) for p in ('sequence.json', 'outbox/uploads.json'))
            and not list(past.glob('*.tar.gz')) and not list(past.glob('*.freezing')),
            'Changed E593 evidence or unexpected training archive')


def retire(ssh, past, devices, guard, preview=None):
    """Preview first. Only an identical full inventory can authorize retirement."""
    guard()
    require(past == plan.TARGET.absolute()/ATTEMPT and past.resolve(strict=True) == past,
            'Unexpected measurement directory')
    with ExitStack() as locks:
        for folder in (past, past/'outbox'):
            _file(folder/'uploads.lock')
            locks.enter_context(async_snapshot._claim(folder))
        stamps, scope, protected = _scope(past, devices)

        def dispatch(token=None):
            command = retire_inputs._command([*scope, token, protected])
            guard()
            _unchanged(past, stamps)
            row = retire_inputs._execute(ssh, command, plan.LAUNCH, True, token)
            guard()
            _unchanged(past, stamps)
            return row

        current = dispatch()
        require(current['slots'] == SLOTS and current['total_bytes'] == TOTAL_BYTES,
                'Unexpected E593 input inventory')
        if preview is None:
            return current
        require(current == preview, 'Changed E593 preview')
        result = dispatch(current['token'])
        empty = {s: dict(files=0, bytes=0, missing=row['files']) for s, row in SLOTS.items()}
        remaining = dispatch()
        require(result == dict(current, committed=True) and remaining['slots'] == empty
                and remaining['total_bytes'] == 0, 'Incomplete E593 retirement')
        return result
