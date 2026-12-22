"""Check the first accepted batch and count work through each published generation.

Use from the operator game directory, with --through 0 or 1 when the
corresponding planning waves have published. Never load weights.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import circuit_results
import fork_assignment
import fork_plan
import fork_receipt
import published_window
import traverse_results


ORIGINAL = 'ad07c91fdbe2adc81cc84d56ea598ad8a9e33ef696a2d0f18fec2fdc23e51516'


def digest(data):
    return sha256(data).hexdigest()


def start(files, hashes, job, lane, spec, proof, *, planning):
    prefix = lane+'/0000'
    marker = json.loads(files[prefix+'.ready.json'])
    proof(lane, 0, spec, marker)
    key = job+'/'+lane
    log = marker['log']
    initial = fork_assignment.opening(log)
    require(fork_receipt.initial(initial) == fork_receipt.INITIAL[key], 'Wrong original behavior')
    # Keep timestamps, local file names and all post-update evidence out
    # of the matching key. Include the final accepted post-repair traces.
    audit = json.loads(files[prefix+'.audit.json'])
    checked = json.dumps(audit['checked'], sort_keys=True, allow_nan=False, separators=(',', ':')).encode()
    first = dict(**initial, input=hashes[prefix+'.json'], choices=hashes[prefix+'.choices.json'],
                 checked=digest(checked))
    if not planning:
        return dict(first=first, mode='ordinary')
    evidence = log[-1]['planning']
    return dict(first=first, mode=evidence['mode'],
                shared={k: evidence[k] for k in ('roots', 'openings', 'common')})


def compare(starts):
    require(1 <= len(starts) <= 3 and set(starts[0]) == set(fork_receipt.INITIAL), 'Incomplete baseline')
    for entry in starts:
        require(entry and entry.keys() <= starts[0].keys(), 'Unexpected or absent learner')
    for key, baseline in starts[0].items():
        require(baseline['mode'] == 'ordinary', 'Expected ordinary first')
        order = fork_receipt.ORDER[key.split('/')[0]]
        for wave, arm in enumerate(starts[1:]):
            if key in arm:
                require(arm[key]['mode'] == order[wave] and arm[key]['first'] == baseline['first'],
                        'Unmatched first training games '+key)
                if wave:
                    require(key in starts[1] and arm[key]['shared'] == starts[1][key]['shared'],
                            'Different first openings or common targets '+key)
    for prev in starts[:-1]:
        require(prev.keys() == starts[0].keys(), 'Incomplete predecessor')


def read(wave, prior):
    reader = traverse_results.api if wave < 0 else fork_plan.readers(wave)
    spec = reader.protocol()
    folder = Path('.neural', spec.root).resolve(strict=True)
    attempt, = folder.glob('attempt-*')
    data = regular(attempt/'selection.json').read_bytes()
    selection = json.loads(data)
    deployment = json.loads(regular(attempt/'deployed.json').read_bytes())
    require(attempt.resolve(strict=True) == attempt and deployment['key'] == selection['plan'] == spec.launch
            and attempt.name == deployment['attempt'] == selection['attempt'] and selection['project'] == spec.root
            and (digest(data) == fork_assignment.SELECTION if wave < 0 else selection['after'] == prior),
            'Wrong published course or predecessor')
    receipt = dict(selection, sha256=digest(data))
    del receipt['after']
    jobs, course, scripts = reader.inputs(attempt)
    starts, records = {}, {}
    for job in jobs:
        name = job['name']
        if not (attempt/(name+'.tar.gz')).exists():
            continue
        files, manifest, archive, physical = published_window.read_with_hashes(attempt, job)
        verified = reader.review(files, manifest, job, course, scripts)
        hashes = physical | manifest['omitted']
        proof = circuit_results._proof(files, hashes)
        for slot, lane in enumerate(('lane0', 'lane1')):
            if not verified['training'][lane]['updates']:
                continue
            workload = circuit_results.heads.workload(
                files[lane+'-workload.json'], f'{name}-{slot}', spec, links='current', strict=True)
            starts[name+'/'+lane] = start(files, hashes, name, lane, workload[0], proof, planning=wave >= 0)
            del workload
        if wave >= 0:
            extra = dict(roots=0, alternatives=0, terminals=0, replacements=0, seconds=0.)
            for idx in range(manifest['count']):
                report = json.loads(files[f'lane{idx%2}/{idx//2:04d}.ready.json'])['log'][-1]['planning']
                for k in ('roots', 'alternatives', 'terminals', 'seconds'):
                    extra[k] += report[k]
                extra['replacements'] += len((report['cost'] or {}).get('replayed', []))
            verified['planning'] = extra
        records[name] = dict(archive=archive, **verified)
        del files, proof
    return starts, dict(course=spec.root, jobs=records), receipt


def report(through):
    require(type(through) is int and through in (-1, 0, 1), 'Unknown planning wave')
    prior, starts, courses = None, [], []
    for wave in range(-1, through+1):
        first, record, prior = read(wave, prior)
        if wave == -1:
            require(digest(json.dumps(first, sort_keys=True, separators=(',', ':'), allow_nan=False).encode())
                    == ORIGINAL, 'Changed original opening evidence')
        starts.append(first)
        compare(starts)
        courses.append(record)
    return dict(courses=courses, matched=sorted(starts[-1]), starts=starts)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--through', type=int, default=-1, choices=(-1, 0, 1))
    print(json.dumps(report(cli.parse_args().through), allow_nan=False))
