"""E893. Compare the actual E890 worker to published E859 voluntary choices.

Use Linux, from the operator's game directory. Supply the original attempt,
--round 0 (or another fully backed up update number) and --workers N. All
four independent learners must be available. Never modify a training receipt.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
import json
from multiprocessing import get_context
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from persistent_probe import BUN
from persistent_load import RUNTIME
from test_verified_referee import unpack
import verified_referee as ref
from verified_referee import digest, read, require

ROOT = ref.GAME/'.neural/qualification-e893'


def accepted(attempt, index, *, with_policies=False):
    # Keep the operator's imports out of the interpreter loading the actual
    # staged StreamAudit, especially collect and native_audit.
    import actor_promotion
    import relay_results as reader
    import published_window
    jobs, course, scripts = reader._inputs(attempt)
    result = []
    for job in jobs:
        name = job['name']
        files, window, archive = published_window.read(attempt, job)
        require(window['count'] >= 2*(index+1), 'Wait for both learners on '+name)
        reader._review(files, window, job, course, scripts)
        for slot in range(2):
            lane = f'lane{slot}'
            work = files[lane+'-workload.json']
            require(digest(work) == reader.WORKLOADS[f'{name}-{slot}'], 'Changed registration stream')
            stem = f'{lane}/{index:04d}'
            marker = window['markers'][stem]
            scheduled = json.loads(work)['rounds'][index]
            data, choices, checked, counts = actor_promotion.inputs(
                name, stem, marker, files, scheduled, gates=reader.worker.CROSSOVER)
            proof = dict(job=name, update=stem, marker=marker, verdict=digest(encode(checked)),
                         schedule=digest(data), counts=counts)
            if with_policies:
                require(index == reader.MID, 'Expected the first rollout after the midpoint save')
                previous = f'{lane}/{index-1:04d}'
                ready = files[previous+'.ready.json']
                require(digest(ready) == window['markers'][previous], 'Changed pre-rollout checkpoint')
                proof.update(origin=course.parents[name][lane]['checkpoint'],
                             behavior=json.loads(ready)['files']['.pt'])
            result.append((proof, data, choices, checked))
        del files, work
        print('Authenticated', name, archive, flush=True)
    require(len(result) == 4 and len({item[0]['marker'] for item in result}) == 4,
            'Missing distinct update markers')
    return result


def encode(record):
    return json.dumps(record, sort_keys=True, allow_nan=False, separators=(',', ':')).encode()


def verify_batch(module, pool, folder, ordinal, count, path, inputs):
    proof, data, choices, checked = inputs
    spec = folder/f'{ordinal}.json'
    spec.write_bytes(data)
    results = [dict(i=r['deal'], winner=r['winner'], steps=r['steps'], forced_passes=r['passes'])
               for r in checked]
    with module.StreamAudit(spec, str(BUN), count, session=pool, report_mismatch=True) as audit:
        require(audit.command[-3] == folder/ref.PRIVATE/ref.AUDIT and audit.width == count,
                'Wrong active referee')
        for i, moves in enumerate(choices):
            audit.submit(i, moves)
        # A disagreement cannot be repaired in this comparison. Only the
        # original referee can ever authorize training or a replacement.
        def reject(disputed):
            raise ValueError(f"Different referee outcomes on deals {sorted(disputed)}")
        observed = audit.finish(results, choices, [r['digest'] for r in checked], repair=reject)
    require(encode(observed) == encode(checked), 'Different independent verdicts')
    raw = encode(proof)
    temp = path.with_suffix('.partial')
    with temp.open('xb') as dest:
        dest.write(raw)
        dest.flush()
        os.fsync(dest.fileno())
    os.link(temp, path)
    temp.unlink()
    print('Matched', proof['job'], proof['update'], proof['counts'], flush=True)


def run(attempt, index, workers):
    require(sys.platform == 'linux' and attempt.parent == Path.cwd()/'.neural/cloud-relay-e859'
            and attempt.resolve(strict=True) == attempt and 0 <= index < 240 and 1 <= workers <= 12,
            'Expected the existing E859 attempt under Linux')
    require(digest(BUN.read_bytes()) == RUNTIME and subprocess.check_output(
            [BUN, '--version']).strip() == b'1.4.4', 'Wrong Linux runtime')
    with ProcessPoolExecutor(1, mp_context=get_context('spawn')) as pool:
        batches = pool.submit(accepted, attempt, index).result()
    ROOT.mkdir(exist_ok=True)
    require(ROOT.resolve(strict=True) == ROOT, 'Indirect evidence folder')
    fresh = []
    cards = set()
    script = digest(Path(__file__).read_bytes().replace(b'\r\n', b'\n'))
    for i, batch in enumerate(batches):
        proof = batch[0]
        proof.update(candidate=ref.CANDIDATE, client=ref.SCRIPTS, runtime=RUNTIME, verifier=script)
        for pair in json.loads(batch[1])['pairs']:
            for deck in pair:
                cards.add(deck['identity'])
                cards.update(deck['cards'])
        path = ROOT/(digest(encode(proof))+'.json')
        if path.exists():
            require(read(path) == encode(proof), 'Changed prior comparison')
        else:
            fresh.append((i, path, batch))
    if fresh:
        with TemporaryDirectory() as temporary:
            folder = Path(temporary).resolve()/'overlay'
            folder.mkdir()
            base = unpack(attempt.parent, folder)
            ref.verify(ref.stage(folder, base))
            sys.path.insert(0, str((folder/ref.NATIVE).parent))
            import native_audit as module
            require(Path(module.__file__) == folder/ref.NATIVE and Path(sys.modules['collect'].__file__)
                    == (folder/ref.NATIVE).with_name('collect.py'), 'Wrong worker client')
            with module.AuditWorkers() as pool:
                for i, path, batch in fresh:
                    verify_batch(module, pool, folder, i, workers, path, batch)
    totals = {k: sum(b[0]['counts'][k] for b in batches) for k in batches[0][0]['counts']}
    print(json.dumps(dict(index=index, new=len(fresh), distinct_prints=len(cards), **totals)))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--round', type=int, required=True)
    cli.add_argument('--workers', default=3, type=int)
    args = cli.parse_args()
    run(args.attempt.absolute(), args.round, args.workers)
