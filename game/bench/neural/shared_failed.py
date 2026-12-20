"""Inspect the two failed E721 learners and return their supervised idle ticket.

From game/ run shared_failed.py --receipt RECEIPT --ssm-tools DIR for local
preflight. Add --run for live checks, evidence capture, input reclamation and handoff.
No launching, publishing of training results, workspace removal or renewal.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rated_traffic import QuotedBudget
import stream_follow as follow
from stream_follow import check, d
from stream_queue import jobs_for, state


ROOT = Path('.neural')
FAILED = ROOT/'cloud-shared-e721'/'attempt-befcaca260cd443bb5ca89ce0a8f3dce'
PRIOR = ROOT/'cloud-range-e712'/'attempt-7ea417764130485ab879bd10a2562367'
EVIDENCE = ROOT/'shared-failure-e721'
INSTANCE = 66660373
PLAN = '77f33cd455baddcaf3af6cd1535dc7d860a978275f1476bae1580443b8835751'
LEASE = '18a9dd7f9a2d296758a79f759a825fb549476539e54f6b841fe2937287a5dd2f'
PINS = {
    'selection.json': 'd14d2e0cd23b4330f370648197a3f9778fa6983513f5a34e5b23b9548b8fa857',
    'claimed.json': 'cd3aa3cfb36862e3cded8d11ae0762d3d0f0a223447b732df8746b03edb12da2',
    'campaign.log': 'fd88c3ba60701a67f1bf1db4aff7ca8debcdf9fc421e97aff9a18d2e199fbccc',
    'deployed.json': '4722456eb364f5be5f8655f078b3b5994174616ff8352ebe55c51e952b95f6f1',
    'staging.json': '4722456eb364f5be5f8655f078b3b5994174616ff8352ebe55c51e952b95f6f1',
    'uploaded-0.sha256': '2e653588b4d76377f88ca387d34a1cc8ef28e8db0823b7c047c86068d31e29ad',
    'uploaded-1.sha256': '2e653588b4d76377f88ca387d34a1cc8ef28e8db0823b7c047c86068d31e29ad',
}
PARENT = '2d971bfa6b7f98d11de7960f8dfe92367834a7c0d36459ed79dae7a7581f8014'
WORKLOAD = '38ed4d461fa43cf89f05946ced5cf2f5e3e083eb6d3c0c11014d01c0837814d8'
MARKER = '.neural/shared-a/lane0/0000.ready.json'
WEIGHT = '.neural/shared-a/lane0/0000.pt'


def regular(path):
    return path.is_file() and path.resolve(strict=True) == path and path.stat().st_nlink == 1


def clean(folder):
    # No other local tape, freeze intent, upload or recovery record can exist.
    extra = {'cloud-range-e712.'+key+'.json' for key in
             ('inputs.done', 'inputs.preview', 'tapes.done', 'tapes.preview')}
    box = folder/'outbox'
    check({p.name for p in folder.iterdir()} == set(PINS) | extra | {'outbox', 'uploads.lock'}
          and box.resolve(strict=True) == box and {p.name for p in box.iterdir()} == {'uploads.lock'}
          and all(regular(p) and p.stat().st_size == 0 for p in (folder/'uploads.lock', box/'uploads.lock')),
          'Unexpected E721 campaign files or pending uploads')
    for name, pin in PINS.items():
        path = folder/name
        check(regular(path) and d.digest(path) == pin, 'Changed E721 evidence '+name)


def captured(folder):
    """Require the complete inspected failure, including the preserved dense update."""
    check(folder == FAILED.absolute() == folder.resolve(strict=True), 'Wrong failed attempt')
    clean(folder)
    dest = EVIDENCE.absolute()
    check(dest.resolve(strict=True) == dest and all(regular(p) for p in dest.iterdir()),
          'Unsafe failure evidence')
    manifest = json.dumps({p.name: d.digest(p) for p in dest.iterdir()}, sort_keys=True)
    return sha256(manifest.encode()).hexdigest() == (
        'e84c9c68d474ec073b165b20bc3c9350e8dfc78b2eb37c7fd3fcf3a6fb6cb94c')


def guard(receipt, token):
    d.lease.check_stream(receipt, token)
    lease = token['lease']
    check(lease['id'] == INSTANCE and lease['gpus'] == 2 and d.v.DAILY_LIMIT == 30
          and d.digest(receipt) == LEASE and d.lease.available(receipt, lease)
          and not any(os.path.lexists(receipt.with_suffix(ext)) for ext in ('.idle', '.repair', '.interrupted'))
          and d.v.project_deadline(receipt, lease) > time.time()+120, 'Lost E721 supervision or budget')


def verify_claim(folder, receipt):
    clean(folder)
    sequence = follow.sequence(folder, PLAN, PRIOR.resolve(strict=True), ())
    campaign = follow.pin_sequence(sequence, receipt, INSTANCE, write=False)
    check(all(regular(receipt.with_suffix(ext)) for ext in ('.stream', '.owner')),
          'Missing or unsafe E721 ownership record')
    token = json.loads(receipt.with_suffix('.stream').read_bytes())
    check(token['campaign'] == campaign == PINS['selection.json']
          and Path(token['claimed']) == folder/'claimed.json' and token['sha256'] == PINS['claimed.json']
          and json.loads(receipt.with_suffix('.owner').read_bytes()) ==
          dict(claimed=token['claimed'], sha256=token['sha256']), 'Wrong E721 owner')
    guard(receipt, token)
    return token


def drained(jobs):
    for job in jobs:
        archive = job.archive
        # Check the whole scoped prefix, including data without a receipt.
        listing = archive.client.list_objects_v2(Bucket=archive.bucket, Prefix=archive.root, MaxKeys=1)
        check(not listing.get('Contents') and not listing.get('IsTruncated') and not archive._records(),
              'Unexpected E721 archive or pending upload')


def stopped(ssh, job):
    name, slot = job.name, job.slot
    check(name == ('shared-a', 'shared-b')[slot] and job.directory == d.directory_for(PLAN, str(slot))
          and state(ssh, job) == '1', 'E721 worker did not exit 1')
    root = '.neural/'+name
    # No success claim, second committed update, or active worker is permitted.
    listing = d.execute(ssh, f'test ! -L {job.directory} && cd {job.directory} && '
                       f'test ! -e active{slot} && test ! -L active{slot} && test -d .once-{name} && '
                       f'test ! -L reports/{name}.exit && test -f reports/{name}.exit && '
                       f'test -d {root} && test ! -L {root} && '
                       f"find {root} -name '*.ready.json' -o -name '[0-9][0-9][0-9][0-9].pt'")
    check(sorted(listing.splitlines()) == (sorted([MARKER, WEIGHT]) if slot == 0 else []),
          'Unexpected checkpoint or marker inventory')


def remote_hash(ssh, directory, name):
    header = d.execute(ssh, f'cd {directory} && test -f {name} && test ! -L {name} && sha256sum {name}')
    words = header.split()
    check(len(words) == 2 and words[1] == name and re.fullmatch('[0-9a-f]{64}', words[0]),
          'Invalid remote checksum')
    return words[0]


def publish(source, target):
    """Preserve an earlier capture across a connection or operator restart."""
    if not os.path.lexists(target):
        source.rename(target)
    else:
        check(regular(target) and d.digest(source) == d.digest(target), 'Earlier evidence differs')


def capture(ssh, directory, name, dest, budget, limit, pin=None):
    digest = remote_hash(ssh, directory, name)
    check(pin is None or digest == pin, 'Changed checkpoint relative to its marker')
    if not os.path.lexists(dest):
        with tempfile.TemporaryDirectory(dir=dest.parent) as tmp, ssh.open_sftp() as sftp:
            sftp.get_channel().settimeout(45)
            sftp.chdir(directory)
            path = Path(tmp)/dest.name
            d.receive(sftp, name, path, limit, budget=budget)
            check(d.digest(path) == digest, 'Incomplete failed job evidence')
            publish(path, dest)
    check(regular(dest) and dest.stat().st_size <= limit and d.digest(dest) == digest,
          'Captured E721 evidence changed')
    return digest


def failure(raw):
    check(b'Traceback (most recent call last)' in raw and b'ppo_graph.py' in raw
          and b'capture_begin' in raw
          and b'RuntimeError: Inplace update to inference tensor outside InferenceMode is not allowed' in raw,
          'Unrecognized E721 failure')


def marker_pin(raw):
    row = json.loads(raw)
    check(row['identity']['initial'] == PARENT and row['identity']['workload'] == WORKLOAD
          and [r['iteration'] for r in row['log'] if 'iteration' in r] == [0],
          'Wrong initial E721 marker')
    pin = row['files']['.pt']
    check(re.fullmatch('[0-9a-f]{64}', pin) and pin != sha256(b'').hexdigest(), 'Bad E721 weight digest')
    return pin


def monitor(ssh, folder, dest, devices, budget):
    directory = d.directory_for(PLAN, folder.name)
    d.execute(ssh, f'test ! -L {directory} && cd {directory} && test -f ready && test -f load.jsonl && '
              'test ! -L load.jsonl && test ! -L view.jsonl && test ! -L stop && test ! -L reports/sample.exit')
    with tempfile.TemporaryDirectory(dir=dest) as tmp:
        d.sample_read(ssh, directory, Path(tmp), budget, finish=True)
        check(d.execute(ssh, f'cd {directory} && cat reports/sample.exit') == '0',
              'E721 monitor did not stop')
        with (Path(tmp)/'load.jsonl').open('rb') as source:
            check(json.loads(source.readline())['devices'] == devices, 'Changed monitor devices')
        for name in ('load.jsonl', 'load-summary.json'):
            publish(Path(tmp)/name, dest/name)


def run(folder, receipt, tools):
    token = verify_claim(folder, receipt)
    lease = token['lease']
    vast, stores, _, _ = follow.acquire(folder, receipt, PLAN, INSTANCE, tools,
                                       after=PRIOR.resolve(strict=True), retained=token)
    lanes = jobs_for(folder.parent, PLAN, folder, stores[PLAN])
    check(list(map(len, lanes)) == [1, 1], 'Unexpected E721 job set')
    jobs = [lane[0] for lane in lanes]
    devices = json.loads((folder/'deployed.json').read_bytes())['devices']
    budget = QuotedBudget(receipt, vast, lease, lambda: guard(receipt, token))
    dest = EVIDENCE.absolute()
    dest.mkdir(exist_ok=True)
    check(dest.resolve(strict=True) == dest, 'Unsafe capture path')
    drained(jobs)
    guard(receipt, token)
    with d.v.connect(vast, lease, receipt, reconnect=True, fingerprint=token['host']) as ssh:
        check(ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.devices(ssh, lease['gpu']) == devices, 'Host or device change')
        for job in jobs:
            stopped(ssh, job)
        records = []
        for job in jobs:
            for ext in ('.exit', '.log'):
                path = dest/(job.name+ext)
                name = 'reports/'+path.name
                digest = capture(ssh, job.directory, name, path, budget, 16 << 20)
                records.append((job.directory, name, digest))
            failure((dest/(job.name+'.log')).read_bytes())
        directory = jobs[0].directory
        marker = dest/'0000.ready.json'
        records.append((directory, MARKER, capture(ssh, directory, MARKER, marker, budget, 4 << 20)))
        pin = marker_pin(marker.read_bytes())
        records.append((directory, WEIGHT, capture(ssh, directory, WEIGHT, dest/'0000.pt', budget, 128 << 20, pin)))
        guard(receipt, token)
        monitor(ssh, folder, dest, devices, budget)
        drained(jobs)
        for job in jobs:
            stopped(ssh, job)
        for directory, name, digest in records:
            check(remote_hash(ssh, directory, name) == digest and d.digest(dest/Path(name).name) == digest,
                  'Remote or local evidence changed during handoff')
        check(d.devices(ssh, lease['gpu']) == devices, 'Worker device pair changed')
        import shared_failed_space
        shared_failed_space.reclaim(ssh, folder, dest, records, lambda: guard(receipt, token))
    check(verify_claim(folder, receipt) == token, 'Original campaign moved')
    d.lease.check(vast, receipt, lease)
    guard(receipt, token)
    d.lease.unhold_stream(receipt, token, drained=True, return_idle=True)
    print('Returned supervised idle ticket for', INSTANCE, 'preserved failed evidence at', dest,
          'checkpoint', pin, flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--receipt', type=Path, required=True)
    parser.add_argument('--ssm-tools', type=Path, required=True)
    parser.add_argument('--run', action='store_true')
    args = parser.parse_args()
    receipt = args.receipt.resolve(strict=True)
    folder = FAILED.absolute()
    check(folder.resolve(strict=True) == folder, 'Unsafe failed attempt path')
    verify_claim(folder, receipt)
    print('Verified local E721 owner and empty journal inventory', flush=True)
    if args.run:
        with follow._claim(folder), follow._claim(folder/'outbox'):
            run(folder, receipt, args.ssm_tools.resolve(strict=True))
