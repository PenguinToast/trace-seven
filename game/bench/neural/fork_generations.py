"""E1523. Keep both terminal R2 archives for one closed E1367 wave.

From the trusted operator game/ directory run fork_generations.py first
(or second) for local-only verification. Add --ssm-tools PATH --inventory
to record the exact remote inventory. Review it before a separate invocation
with --ssm-tools PATH --apply SHA256. A partial inventory requires inspection.
"""
from argparse import ArgumentParser
from contextlib import contextmanager
from hashlib import file_digest
import json
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import advance_plan
from checkpoint_archive import CheckpointArchive
import closed_generations as closed
from closed_generations import _regular, _encode, _hash, require
import fork_panels
import fork_plan
import fork_retire
from shared_space import _save
from span_window import _bind


ATTEMPTS = ('attempt-4651092d9e523debce3c8e3419779656', 'attempt-5f39c0b4a99bacb227f2bc521e058b37',
            'attempt-930a70c4f035435a8532016cd8732f67')
FINALS = ((28, 22), (23, 27))
REPORTS = (fork_retire.REPORT, fork_retire.SECOND)


def scope(run):
    require(run in closed.space.PLANNING == fork_plan.ROOTS, 'Expected a closed E1367 wave')
    wave = fork_plan.ROOTS.index(run)
    successor = fork_plan.course(1) if wave == 0 else advance_plan
    selections = (*fork_panels.SELECTION, fork_retire.ADVANCE)
    return closed.Scope(run, fork_plan.readers(wave), ATTEMPTS[wave], selections[wave],
                        successor, ATTEMPTS[wave+1], selections[wave+1],
                        ('traverse-a', 'traverse-b'), 480, FINALS[wave])


def local(path, report_sha, spec):
    # Both courses reused Traverse job names. The proof and reader must
    # identify the specific planning wave, unlike the original E1343 report.
    wave = fork_plan.ROOTS.index(spec.run)
    require(report_sha == REPORTS[wave], 'Wrong planning report')
    handoff = closed._handoff(path, spec)
    jobs, evidence = closed._receipts(path, spec)
    raw = _regular(path/(fork_plan.GROUPS[wave]+'.verified.json')).read_bytes()
    require(_hash(raw) == report_sha, 'Changed planning report')
    report = spec.reader.report(path)
    require(_encode(report) == _encode(json.loads(raw)) and report['games'] == spec.updates*432*2
            and len(report['devices']) == 2, 'Incomplete planning report')
    for slot, row in enumerate(report['devices']):
        name = spec.jobs[slot]
        final = jobs[name][-1]
        archive = _regular(path/(name+'.tar.gz'))
        require(row['slot'] == slot and row['job'] == name and row['games'] == spec.updates*432
                and {k: v['games'] for k, v in row['training'].items()} ==
                    {lane: spec.updates//2*432 for lane in ('lane0', 'lane1')}
                and row['archive'] == final.digest and archive.stat().st_size == final.size,
                'Changed planning device or archive')
        with archive.open('rb') as source:
            require(file_digest(source, 'sha256').hexdigest() == final.digest, 'Wrong terminal archive')
    return jobs, dict(**handoff, **evidence, report=report_sha)


# Retain the E1397 locks, receipt checks, exact 12-object inventory,
# conditional deletion order and final four-object verification.
locked = contextmanager(_bind(closed._locked.__wrapped__, _scope=scope))
review = _bind(closed._review, _local=local)
preview = _bind(closed.preview, _locked=locked, _review=review)
apply = _bind(closed.apply, _locked=locked, _review=review)


def run(wave, *, tools=None, inventory=False, pin=None):
    i = ('first', 'second').index(wave)
    name, report = fork_plan.ROOTS[i], REPORTS[i]
    attempt = fork_plan.TARGETS[i].absolute()/ATTEMPTS[i]
    require(not (inventory and pin is not None) and (inventory or pin is not None) == (tools is not None),
            'Specify --ssm-tools only with --inventory or --apply')
    if tools is None:
        store = CheckpointArchive(None, closed.BUCKET, 'checkpoints', name, 'scratch')
        with locked(store, attempt, report) as (path, _, spec):
            jobs, evidence = local(path, report, spec)
            return dict(run=name, report=evidence['report'], keep=spec.finals,
                        candidate_payload_bytes=sum(jobs[j][s-1].size for j in spec.jobs for s in spec.older(j)))
    proof = attempt.parent.parent/f'generations-e1523-{wave}.preview.json'
    done = proof.with_name(f'generations-e1523-{wave}.done.json')
    require(not os.path.lexists(done), 'Already retired')
    if pin is not None:
        prior = json.loads(_regular(proof).read_bytes())
        digest = prior.pop('sha256')
        prior.pop('retire_bytes')
        require(digest == pin == _hash(_encode(prior)) and prior['run'] == name, 'Wrong inventory receipt')
    secret, = closed.space.d.credentials(tools, ['r2-checkpoints'])
    store = closed.space.d.archives(name, secret)['scratch']
    if inventory:
        result = preview(store, attempt, report)
        if os.path.lexists(proof):
            require(json.loads(_regular(proof).read_bytes()) == result, 'Inventory changed')
        else:
            _save(proof, result)
        return result
    result = apply(store, attempt, report, pin)
    _save(done, result)
    require(json.loads(_regular(done).read_bytes()) == result, 'Changed retirement receipt')
    return result


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('wave', choices=('first', 'second'))
    parser.add_argument('--ssm-tools', dest='tools', type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--inventory', action='store_true')
    mode.add_argument('--apply', dest='pin')
    print(json.dumps(run(**vars(parser.parse_args())), indent=2))
