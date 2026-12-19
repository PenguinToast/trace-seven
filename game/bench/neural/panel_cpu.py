"""Linux CPU contention diagnostic on archived development controls and audits.

Time real TS subprocesses through exit, with no neural inference, PPO or
cache writes. This is a stress test of the host scheduler, not a GPU rate.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import time

from wire import read_reply


def require(ok, message):
    if not ok:
        raise ValueError(message)


def inputs(path, controls, width=12):
    traces = path.with_suffix('.choices.json')
    audit = path.with_suffix('.audit.json')
    ready = json.loads(path.with_suffix('.ready.json').read_bytes())
    for file in (path, traces, audit):
        require(hashlib.sha256(file.read_bytes()).hexdigest() == ready['files'][file.name[len(path.stem):]],
                'Changed committed artifact')
    receipts = json.loads(audit.read_bytes())['checked']
    choices = json.loads(traces.read_bytes())
    n = json.loads(path.read_bytes())['games']
    require(n == len(receipts) == len(choices) == 432 and all(
        r['deal'] == i and r['winner'] in ('corp', 'runner') and r['steps'] - r['passes'] == len(choices[i])
        for i, r in enumerate(receipts)), 'Incomplete audit')
    reference = json.loads(controls.read_bytes())
    require(len(reference) == 144 and len({r['deals'] for r in reference}) == 1 and all(
        r['index'] == i and r['pool'] == 'dev' and r['corp'] == r['runner'] == 'hard'
        and r['manual'] is True and r['version'] == 2 and r['binary'] is True
        and r['headless'] is True and r['max_steps'] == 6000 and r['workers'] == width
        and r['parallel'] == 144 and r['outcome']['winner'] in ('corp', 'runner')
        for i, r in enumerate(reference)), 'Expected the complete Hard development control')
    groups = {'audit': [], 'panel': []}
    for shard in range(width):
        ids = range(shard, n, width)
        payload = ''.join(json.dumps(dict(deal=i, choices=choices[i], complete=True))+'\n' for i in ids)
        groups['audit'].append((payload.encode(), [receipts[i] for i in ids]))
        rows = reference[144*shard//width:144*(shard+1)//width]
        jobs = [dict(index=r['index'], corp='hard', runner='hard') for r in rows]
        config = dict(seed=reference[0]['deals'], pool='dev', manual=True, version=2, headless=True,
                      maxSteps=6000, binary=True, workers=width, parallel=len(jobs), jobs=jobs,
                      profiles={'net': 'manual-compact-9-pass'})
        # Results refer to positions in the combined panel on disk. The
        # isolated control subprocess numbers jobs within its own shard.
        expected = [dict(r['outcome'], i=i) for i, r in enumerate(rows)]
        groups['panel'].append(((json.dumps(config)+'\n').encode(), expected))
    return groups


def check(kind, output, expected):
    if kind == 'audit':
        rows = [json.loads(line) for line in output.splitlines()]
    else:
        pipe = io.BytesIO(output)
        reply = read_reply(pipe, binary=True)
        require(not reply['batch'] and not pipe.read(), 'Unexpected neural decision or extra panel frame')
        rows = reply['results']
    require(rows == expected, 'Changed '+kind+' outcomes, actions or audit receipts')


def measure(mode, commands, groups, cpus):
    """Include subprocess startup, wait for both workloads and only then check bytes."""
    panel = commands['panel']
    if mode == 'nice':
        panel = ['nice', '-n', '10', *panel]
    if mode == 'limited':
        panel = ['taskset', '-c', ','.join(map(str, cpus)), *panel]

    def launch(kind, payload):
        command = panel if kind == 'panel' else commands['audit']
        result = subprocess.run(command, input=payload, stdout=subprocess.PIPE, check=True)
        return time.monotonic(), result.stdout

    with ThreadPoolExecutor(max_workers=sum(map(len, groups.values()))) as pool:
        work, elapsed = {}, {}
        start = time.monotonic()
        for kind in ('panel', 'audit'):
            elapsed[kind] = time.monotonic() - start
            work[kind] = [pool.submit(launch, kind, payload) for payload, _ in groups[kind]]
            if mode == 'serial':
                for future in work[kind]:
                    future.result()
        end = {kind: max(f.result()[0] for f in futures)-start for kind, futures in work.items()}
    for kind, jobs in groups.items():
        for future, (_, expected) in zip(work[kind], jobs, strict=True):
            check(kind, future.result()[1], expected)
    return dict(mode=mode, wall_s=max(end.values()), audit_s=end['audit']-elapsed['audit'],
                panel_s=end['panel']-elapsed['panel'], overlap_s=max(0., min(end.values())-max(elapsed.values())))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path, help='Frozen game source directory')
    parser.add_argument('round', type=Path, help='Committed round NNNN.json')
    parser.add_argument('controls', type=Path, help='Ordered Hard vs Hard reference rows as a JSON array')
    parser.add_argument('--bun', default='bun')
    parser.add_argument('--panel-cpus', type=int, default=6)
    parser.add_argument('--pairs', type=int, default=1)
    args = parser.parse_args()
    cpus = sorted(os.sched_getaffinity(0))
    require(0 < args.panel_cpus < len(cpus) and args.pairs > 0 and os.nice(0) == 0,
            'Require ordinary Linux priority and a strict subset of the available CPUs')
    groups = inputs(args.round, args.controls)
    base = [args.bun, '--no-env-file', '--no-install']
    commands = dict(panel=[*base, args.source/'bench/neural/sim.ts'],
                    audit=[*base, args.source/'bench/rust/audit.ts', args.round])
    print(json.dumps(dict(cpus=cpus, limited=cpus[:args.panel_cpus],
                          bun=subprocess.check_output([args.bun, '--version'], text=True).strip(),
                          audit=432, controls=144)), flush=True)
    order = ('serial', 'ordinary', 'nice', 'limited')
    for pair in range(args.pairs):
        for mode in (*order, *reversed(order)):
            print(json.dumps(dict(pair=pair, **measure(mode, commands, groups, cpus[:args.panel_cpus]))),
                  flush=True)


if __name__ == '__main__':
    main()
