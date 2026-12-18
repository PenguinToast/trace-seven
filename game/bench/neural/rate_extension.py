"""Recreate the longer Rate comparison locally from the frozen B/C input archive."""
import argparse
import json
from pathlib import Path
import shutil
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dual_queue
import heads_replicates as heads
from dual_report import digest, require


def extend(job, name, seed, rounds):
    before = job['name']
    args = job['args'].copy()
    args[1] = '.neural/' + name
    for flag, value in [('--seed', name), ('--training-seed', str(seed)), ('--deals', name + '-dev'),
                        ('--control-cache', args[1] + '-controls'), ('--iterations', str(rounds))]:
        require(args.count(flag) == 1, 'Unexpected Rate arguments')
        args[args.index(flag) + 1] = value
    require(before in heads.RATE.seeds and job['outputs'] == ['.neural/' + before, '.neural/' + before + '-controls'],
            'Expected the pinned Rate parent jobs')
    return dict(name=name, args=args + ['--rate-halves'], outputs=[args[1], args[1] + '-controls'])


def prepare(source, study):
    original, files = heads.plan(source, study=heads.RATE)
    target = source.parent / study.root
    jobs = [extend(job, name, seed, study.rounds)
            for job, (name, seed) in zip(original, study.seeds.items(), strict=True)]
    config = dict(json.loads((source / 'jobs.json').read_bytes()), jobs=jobs)
    lanes = [[job['name']] for job in jobs]
    encoded = json.dumps([config, lanes, files], sort_keys=True, separators=(',', ':')).encode()
    require(digest(encoded) == study.manifest, 'Unexpected extended Rate manifest')
    target.mkdir()
    shutil.copyfile(source / 'inputs.tar.gz', target / 'inputs.tar.gz')
    for key, value in [('jobs', config), ('lanes', lanes), ('files', files)]:
        (target / (key + '.json')).write_bytes((json.dumps(value, indent=2) + '\n').encode())
    return target


def preflight(root, study):
    jobs, _ = heads.plan(root, study=study)
    groups, signature, payload = dual_queue.plan(root)
    require(signature == study.launch and [group[0][1] for group in groups] == jobs
            and all(dual_queue.queue.harness_for(j) == 'queue_rate_halves.py' for j in jobs)
            and {'queue_rate.py', 'queue_rate_halves.py', 'queue_catalogue.py', 'queue_native.py'}
            <= {file.name for file in payload}, 'Wrong launch or worker files')
    return signature


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--prepare', action='store_true', help='Create once. Default only validates existing inputs.')
    options = parser.parse_args()
    study = heads.RATE_LONG
    base = Path('.neural')
    if options.prepare:
        prepare(base / heads.RATE.root, study)
    print(preflight(base / study.root, study))
