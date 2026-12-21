"""E955. Check the combined compact referee in persistent Linux workers.

Run from the operator game/ with Python -IB. Uses private temporary trees and
previously accepted E859 transcripts. No admission, training or recovery writes.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
from multiprocessing import get_context
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter, process_time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import audit_modifiers
import relay_referee as relay
import verified_referee as ref
from verified_referee import read, require, replace, digest

CANDIDATE = 'f053ea55ba7987c94fd51c22993aae4322d2ced9efe70a2381e480ac999118d9'


def project(direct):
    """Only whole-game persistent compact verification can use this projection."""
    require(ref.identity({k: digest(v) for k, v in direct.items()}) == ref.CANDIDATE,
            'Expected the E890 reference')
    private = audit_modifiers.instrument(direct)
    key = 'engine/match.ts'
    match = private[key]
    # Reuse the E890 workload gate. Remove all measurement-only counters,
    # per-call comparisons and switches from the timed verifier.
    tail = (b"\nexport const auditOffers = { skip: false, skipped: 0, menus: 0 }\n"
            b"\nexport const auditFaces = { enabled: false, used: 0 }\n"
            b"\nexport const auditMods = { enabled: false, verify: false, calls: 0, skipped: 0 }\n")
    require(match.endswith(tail), 'Changed instrument layout')
    match = match[:-len(tail)]
    for old in (b'auditMods.enabled', b'auditFaces.enabled', b'auditOffers.skip &&'):
        match = replace(match, old, b'!auditLabels.render' + (b' &&' if old.endswith(b' &&') else b''))
    for counter in (b'      auditFaces.used++\n', b'    if (omitted) auditOffers.skipped++\n',
                    b'    if (next?.length) auditOffers.menus++\n'):
        match = replace(match, counter, b'')
    start = match.index(b'    auditMods.calls++')
    end = match.index(b'\n    for (const p of modifierSources(this, key, side)) {', start)
    match = match[:start] + b'    if (this.auditModifierKeys && !this.auditModifierKeys.has(key)) return total' + match[end:]
    require(all(name not in match for name in (b'auditMods', b'auditFaces', b'auditOffers')),
            'Unexpected instrumentation')
    private[key] = b"import { auditLabels } from './messages.ts'\n"+match
    require(set(private)-set(direct) == {'bench/rust/audit_faces.ts'}
            and [k for k in direct if private[k] != direct[k]] == [key], 'Unexpected rules change')
    return private


def build(folder, expected):
    ref.verify(expected)
    direct = {k[len(ref.PRIVATE):]: read(folder/k, pin)
              for k, pin in expected.items() if k.startswith(ref.PRIVATE)}
    private = project(direct)
    pin = ref.identity({k: digest(v) for k, v in private.items()})
    require(pin == CANDIDATE, 'Unexpected compact candidate '+pin)
    target = folder/'compact'
    target.mkdir()
    for k, raw in private.items():
        path = target/k
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as stream:
            stream.write(raw)
    return target/ref.AUDIT


def cpu(pids):
    # Linux stat fields 14 and 15 are user and system clock ticks.
    def ticks(pid):
        fields = Path(f'/proc/{pid}/stat').read_text().rsplit(')', 1)[1].split()
        return int(fields[11])+int(fields[12])
    return sum(map(ticks, pids))/os.sysconf('SC_CLK_TCK')


def run_pair(client, pool, folder, command, runtime, workers, batch, generation, pids):
    proof, data, choices, checked = batch
    path = folder/(proof['marker']+'.json')
    if not path.exists():
        with path.open('xb') as stream:
            stream.write(data)
    require(read(path) == data, 'Changed accepted workload')
    results = [dict(i=r['deal'], winner=r['winner'], steps=r['steps'], forced_passes=r['passes'])
               for r in checked]

    def reject(disputed):
        raise ValueError('Different verdicts on '+str(sorted(disputed)))

    worker = cpu(pids)
    driver = process_time()
    start = perf_counter()
    audit = client.StreamAudit(path, str(runtime), workers, session=pool, report_mismatch=True)
    require(audit.command[-3:] == [folder/ref.PRIVATE/ref.AUDIT, '--persistent', '--report-mismatch']
            and audit.width == workers, 'Expected the original persistent client')
    audit.command[-3] = command
    with audit:
        active = [p.pid for p in audit._processes]
        require(audit._generation == generation and len(set(active)) == workers
                and (active == pids or generation == 1), 'Worker replacement or generation change')
        for deal, moves in enumerate(choices):
            audit.submit(deal, moves)
        rows = audit.finish(results, choices, [r['digest'] for r in checked], repair=reject)
    wall = perf_counter()-start
    driver = process_time()-driver
    seconds = cpu(active)-worker
    require(seconds > 0 and wall > 0 and driver > 0 and relay.encode(rows) == relay.encode(checked),
            'Bad timing or different transcript')
    pids[:] = active
    return dict(wall=wall, worker=seconds, driver=driver)


def main(attempt, index, workers):
    require(sys.platform == 'linux' and attempt.resolve(strict=True) == attempt
            and attempt.parent == Path.cwd()/'.neural/cloud-relay-e859'
            and 0 <= index < 240 and 1 <= workers <= 12, 'Expected original Linux operator inputs')
    runtime = Path.cwd()/'.neural/cloud-a/bun'
    read(runtime, relay.RUNTIME)
    require(subprocess.check_output([runtime, '--version']).strip() == b'1.4.4', 'Wrong runtime')
    with ProcessPoolExecutor(1, mp_context=get_context('spawn')) as pool:
        batches = pool.submit(relay.accepted, attempt, index).result()
    with TemporaryDirectory() as temp:
        folder = Path(temp).resolve()/'overlay'
        folder.mkdir()
        original = ref.stage(folder, relay.unpack(attempt.parent, folder))
        candidate = build(folder, original)
        sys.path.insert(0, str((folder/ref.NATIVE).parent))
        import native_audit as client
        require(Path(client.__file__) == folder/ref.NATIVE and Path(sys.modules['collect'].__file__) ==
                (folder/ref.NATIVE).with_name('collect.py'), 'Expected frozen Python audit client')
        arms = [folder/ref.PRIVATE/ref.AUDIT, candidate]
        pids = [[], []]
        print('Verified sources', ref.CANDIDATE, CANDIDATE, flush=True)
        with client.AuditWorkers() as baseline, client.AuditWorkers() as trial:
            for gen, tape in enumerate((0, 1, 2, 3, 0), 1):
                lead = int(gen in (3, 4))
                answer = []
                for k in (lead, 1-lead):
                    times = run_pair(client, (baseline, trial)[k], folder, arms[k], runtime,
                                     workers, batches[tape], gen, pids[k])
                    answer.append(dict(trial=bool(k), **times))
                print(json.dumps(dict(warmup=gen == 1, generation=gen, proof=batches[tape][0], times=answer)),
                      flush=True)
        read(runtime, relay.RUNTIME)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--round', type=int, required=True)
    cli.add_argument('--workers', type=int, default=3)
    args = cli.parse_args()
    main(args.attempt.absolute(), args.round, args.workers)
