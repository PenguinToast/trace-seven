"""E1028. Measure E955 against the live direct referee on fresh E991 games.

Run on Linux with Python -IB, CUDA hidden and Bun 1.4.4. Use only
published transcripts. Never change the deployed or reference engine.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
import json
from multiprocessing import get_context
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compact_verifier as bench
import credit_referee as prior
from compact_verifier import ref, relay, read, digest, require


def accepted(attempt, indices):
    import actor_promotion
    import credit_results as reader
    import published_window

    require(attempt.resolve(strict=True) == attempt and attempt.parent == reader.plan.TARGET.absolute()
            and indices and len(set(indices)) == len(indices) and all(0 <= i < 240 for i in indices),
            'Expected distinct E991 rounds')
    jobs, course, scripts = reader._inputs(attempt)
    tapes = {i: [] for i in indices}
    for job in jobs:
        name = job['name']
        files, window, archive = published_window.read(attempt, job)
        reader._review(files, window, job, course, scripts)
        require(window['count'] >= 2*max(indices)+2, 'Wait for both published lanes')
        for slot in range(2):
            lane = f'lane{slot}'
            work = files[lane+'-workload.json']
            require(digest(work) == reader.WORKLOADS[f'{name}-{slot}'], 'Changed schedule')
            rounds = json.loads(work)['rounds']
            for i in indices:
                stem = f'{lane}/{i:04d}'
                marker = window['markers'][stem]
                data, choices, checked, counts = actor_promotion.inputs(
                    name, stem, marker, files, rounds[i], gates=reader.worker.CROSSOVER)
                proof = dict(job=name, update=stem, marker=marker, verdict=digest(relay.encode(checked)),
                             schedule=digest(data), counts=counts)
                tapes[i].append((proof, data, choices, checked))
        print(json.dumps(dict(job=name, archive=archive)), flush=True)
        del files, work, rounds
    result = [t for i in indices for t in tapes[i]]
    require(len({t[0]['marker'] for t in result}) == len(result) == 4*len(indices), 'Missing E991 markers')
    return result


def candidate(folder, files):
    """Change only match.ts and add audit_faces.ts to the same direct client."""
    prior.verify(files)
    base = {k: read(folder/ref.BASE/k, pin) for k, pin in ref.reference(files).items()}
    direct = ref.project(base)
    compact = bench.project(direct)
    pins = {k: digest(v) for k, v in compact.items()}
    require(ref.identity(pins) == bench.CANDIDATE, 'Changed E955 implementation')
    control = {k[len(ref.PRIVATE):]: read(folder/k, v) for k, v in files.items() if k.startswith(ref.PRIVATE)}
    # E901 added a matching direct-mode guard to tensor.ts and the
    # open/seal handshake in audit.ts. Preserve both in both arms.
    guarded = {ref.AUDIT, 'bench/rust/tensor.ts'}
    require(control.keys() == direct.keys() and {k for k in control if control[k] != direct[k]} == guarded,
            'Unexpected E991 changes to direct projection')
    compact.update({k: control[k] for k in guarded})
    root = folder/'compact'
    for k, data in compact.items():
        p = root/k
        p.parent.mkdir(parents=True, exist_ok=True)
        with p.open('xb') as f:
            f.write(data)
    print(json.dumps(dict(direct=prior.CANDIDATE, compact=ref.identity({k:digest(v) for k,v in compact.items()}))),
          flush=True)
    return root/ref.AUDIT


def run(attempt, indices, workers):
    require(sys.platform == 'linux' and 1 <= workers <= 8, 'Expected Linux CPU replay')
    runtime = Path.cwd()/'.neural/cloud-a/bun'
    read(runtime, relay.RUNTIME)
    require(subprocess.check_output([runtime, '--version']).strip() == b'1.4.4', 'Changed Bun')
    with ProcessPoolExecutor(1, mp_context=get_context('spawn')) as pool:
        batches = pool.submit(accepted, attempt, indices).result()
    with TemporaryDirectory() as tmp:
        folder = Path(tmp).absolute()/'overlay'
        folder.mkdir()
        files = prior.stage(folder, relay.unpack(Path('.neural/cloud-relay-e859').absolute(), folder))
        arms = [folder/ref.PRIVATE/ref.AUDIT, candidate(folder, files)]
        sys.path.insert(0, str((folder/ref.NATIVE).parent))
        import native_audit as client
        require(Path(client.__file__) == folder/ref.NATIVE and Path(sys.modules['collect'].__file__) ==
                (folder/ref.NATIVE).with_name('collect.py'), 'Changed E991 client')
        ids = [[], []]
        with client.AuditWorkers() as control, client.AuditWorkers() as trial:
            for i, batch in enumerate([batches[-1], *batches]):
                first = int((i-1) % 4 in (1, 2))
                times = []
                for k in (first, 1-first):
                    timing = bench.run_pair(client, (control, trial)[k], folder, arms[k], runtime,
                                            workers, batch, i+1, ids[k])
                    times.append(dict(compact=bool(k), **timing))
                print(json.dumps(dict(warmup=not i, proof=batch[0], times=times)), flush=True)
        read(runtime, relay.RUNTIME)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('rounds', type=int, nargs='+')
    cli.add_argument('--workers', type=int, default=4)
    args = cli.parse_args()
    run(args.attempt.absolute(), args.rounds, args.workers)
