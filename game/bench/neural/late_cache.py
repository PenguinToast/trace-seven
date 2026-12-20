"""E834. Seed only the four archived E449 development controls per device.

The normal panel verifies the schedule-specific key and result checksum.
This handoff additionally authenticates each entire source, the map of
control keys to raw hashes, and the bytes placed on the destination.
"""
from hashlib import file_digest, sha256
import json
from pathlib import Path
import re
import shlex
import tarfile
import tempfile

import late_comparison as early
from dual_report import require


MAPS = {'window-a': '5a1600218612b7e3627a016c060e708ccb2ae1e26aba87aff3013cd8e094b592',
        'window-b': '8a2a1ddcd0818605c6fbacbac6610d0e4c40cc4d1dc706aa138bf0c42db2d002'}


def inputs(job):
    from queue_late import CONTROLS
    prior = CONTROLS[job]
    folder = f'.neural/{prior}-controls/dev/'
    entries = {}
    path = early.ATTEMPT/(prior+'.tar.gz')
    require(path.resolve(strict=True) == path.absolute(), 'Unexpected cache source')
    with path.open('rb') as stream:
        require(file_digest(stream, 'sha256').hexdigest() == early.ARCHIVES[prior], 'Changed E449 cache source')
        stream.seek(0)
        with tarfile.open(fileobj=stream, mode='r|gz') as archive:
            for item in archive:
                if not item.name.startswith(folder):
                    continue
                key = item.name[len(folder):]
                require(item.isreg() and not item.issparse() and re.fullmatch(r'[a-f0-9]{64}\.json', key)
                        and key not in entries and 0 < item.size <= 128*1024, 'Wrong cache member')
                entries[key] = archive.extractfile(item).read()
    digests = {k: sha256(v).hexdigest() for k, v in entries.items()}
    require(sha256(json.dumps(digests, sort_keys=True).encode()).hexdigest() == MAPS[prior]
            and sorted(len(json.loads(v)['controls']) for v in entries.values()) == [144, 288, 288, 288],
            'Mismatched control map')
    return json.dumps({k: v.decode() for k, v in entries.items()}, sort_keys=True).encode(), digests


# Execute under python -IB in the specific worker directory. Hard-link
# from a private temporary directory for atomic create-only publication.
INSTALL = """
from hashlib import sha256
import json, os, re, sys, tempfile
from pathlib import Path
def check(condition):
    if not condition: raise ValueError('Unexpected control evidence')
job, digest = sys.argv[1:]
check(job in ('late-a', 'late-b'))
source=Path(job+'-baseline.json')
check(source.is_file() and not source.is_symlink() and source.stat().st_size < 600000)
body=source.read_bytes()
check(sha256(body).hexdigest()==digest)
entries=json.loads(body)
check(len(entries)==4 and all(re.fullmatch('[0-9a-f]{64}[.]json', k) for k in entries))
root=Path('.neural')
check(root.is_dir() and not root.is_symlink())
for part in (job+'-controls','dev'):
    root=root/part
    root.mkdir(exist_ok=True)
    check(root.is_dir() and not root.is_symlink())
check({p.name for p in root.iterdir()} <= set(entries))
def match(p):
    check(p.is_file() and not p.is_symlink() and p.stat().st_nlink==1
          and p.read_bytes()==entries[p.name].encode())
for p in root.iterdir(): match(p)
with tempfile.TemporaryDirectory(dir='.neural') as scratch:
    for k,v in entries.items():
        p=root/k
        if not os.path.lexists(p):
            tmp=Path(scratch)/k
            tmp.write_bytes(v.encode())
            os.link(tmp,p)
check({p.name for p in root.iterdir()}==set(entries))
for p in root.iterdir(): match(p)
print(digest)
"""


def deploy(connect, ssh, directory, job, budget):
    from cloud_queue import execute, stage
    from dual_queue import directory_for
    import late_plan
    require(budget is not None and job in late_plan.SEEDS
            and directory == directory_for(late_plan.LAUNCH, str(tuple(late_plan.SEEDS).index(job))),
            'Wrong cache destination or missing budget')
    data, _ = inputs(job)
    digest = sha256(data).hexdigest()
    with tempfile.TemporaryDirectory() as temp:
        path = Path(temp)/(job+'-baseline.json')
        path.write_bytes(data)
        ssh, checks = stage(connect, ssh, directory, [(path, path.name)], budget=budget)
        require(checks == [digest+'  '+path.name], 'Unexpected staging digest')
    command = f'cd {directory} && python -IB -c {shlex.quote(INSTALL)} {job} {digest}'
    require(execute(ssh, command).strip() == digest, 'Missing cache verification')
    print('Verified 1008 E449 development controls', job, digest, flush=True)
    return ssh
