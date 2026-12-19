"""E542. Authenticate the E475 standard-rate endpoints without loading weights.

Run python -IB bench/neural/span_parents.py from game/ to recheck the complete
E475 evidence once. Packaging needs only the two pinned archive/member pairs.
"""
from hashlib import file_digest, sha256
import json
from pathlib import Path
import sys
import tarfile


ROOT = Path('.neural/cloud-warm-e475')
WORKER = '1ea4832c7ca2a1de740f90a2f4eff5f473b72ed61eb7be7b5ef28325e3f34015'
PARENTS = {
    'span-a': dict(job='warm-a', lane=0, seed=673, adam_steps=30624, worker=WORKER, update=40,
                   initial='533bc5eaeca449635b1c77c62099def4cdeaeb30a2789c36ab28ec5cbbb9c8f3',
                   archive='761448a4431ab012d594be4c21ec3457d3b19675d5e42dccbeebbe32c9b0dfbd',
                   checkpoint='2d971bfa6b7f98d11de7960f8dfe92367834a7c0d36459ed79dae7a7581f8014',
                   workload='8a042d3a87d64e7cec83ed53b565f0bb904ceb6402c40ef8751272f02f4b7c41'),
    'span-b': dict(job='warm-b', lane=1, seed=677, adam_steps=31504, worker=WORKER, update=40,
                   initial='0cb293c5e5a99ccf68f69ddd1619b5d36ac365aec5bd9ab08ca1224171fc6571',
                   archive='120b2d9502646d50067fb0a55f3a4bb731be17a3fcd4111cc8b29ceef7097dea',
                   checkpoint='270f3d180f0bf27e6dba90b1f92fe7966660c5dbb330508b40f7f335ecfcc2bb',
                   workload='ce4558f9e67968fa61275b307af736f8a4ee9579266b795fff17e574cb3bb0a0'),
}


def _attempt():
    attempt, = ROOT.glob('attempt-*')
    if not attempt.is_dir() or attempt.resolve() != attempt.absolute():
        raise ValueError('Expected a local E475 attempt')
    return attempt


def parent_bytes(name):
    """Reauthenticate on the same open descriptor each time bytes are needed."""
    pin = PARENTS[name]
    path = _attempt()/(pin['job']+'.tar.gz')
    if not path.is_file() or path.resolve() != path.absolute():
        raise ValueError('Invalid E475 terminal path')
    target = f".neural/{pin['job']}/lane{pin['lane']}/0039.pt"
    with path.open('rb') as source:
        if file_digest(source, 'sha256').hexdigest() != pin['archive']:
            raise ValueError('Wrong E475 terminal archive')
        source.seek(0)
        with tarfile.open(fileobj=source, mode='r|gz') as archive:
            for member in archive:
                if member.name == target:
                    if not member.isreg() or member.issparse() or not 0 < member.size <= 64 << 20:
                        raise ValueError('Invalid E475 checkpoint member')
                    data = archive.extractfile(member).read()
                    if sha256(data).hexdigest() != pin['checkpoint']:
                        raise ValueError('Wrong E475 checkpoint digest')
                    return data
    raise ValueError('Missing E475 endpoint')


def report():
    """Verify both original campaigns and derive each age from its inherited AdamW and two passes."""
    import warm_plan
    import warm_results

    devices = warm_results.report(_attempt())['devices']
    result = {}
    for (name, pin), device in zip(PARENTS.items(), devices, strict=True):
        job = device['job']
        control = device['detail']['training']['control']
        lane = control['lane']
        slot = ('lane0', 'lane1').index(lane)
        parent = device['detail']['parent']
        training = device['training'][lane]
        age = parent['adam_steps'] + device['coverage'][lane]['backward']
        record = dict(job=job, lane=slot, seed=device['seeds'][slot], adam_steps=age,
                      initial=device['initial'], archive=device['archive'], checkpoint=device['endpoints'][lane],
                      worker=warm_plan.SCRIPTS['native.py'], workload=warm_plan.WORKLOADS[f'{job}-{slot}'],
                      update=training['updates'])
        if (record != pin or control['rate'] != 3e-6 or parent['checkpoint'] != record['initial']
                or control['adam_steps']['40'] != age or training['epochs'] != 2 or training['games'] != 17280
                or device['window']['measured'][lane+'/0039.pt'] != record['checkpoint']):
            raise ValueError('Wrong E475 standard-rate continuation for '+name)
        result[name] = record
    return result


if __name__ == '__main__':
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    print(json.dumps(report(), allow_nan=False))
