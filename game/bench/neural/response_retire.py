"""Drop only response weights superseded by a verified remote recovery tip."""
from hashlib import sha256
import inspect
import re
import shlex
import tarfile


def retire(job, pins):
    """On the worker, compare all surviving originals before the first unlink."""
    import os
    from hashlib import sha256
    import json
    from pathlib import Path
    import re

    def need(valid):
        if not valid:
            raise ValueError('Response retirement identity changed')

    need(re.fullmatch('response-(a0|b1)-(a1|b0)', job) and 1 <= len(pins) <= 40)
    root = Path('.neural')/job
    need(root.resolve(strict=True) == Path.cwd()/root)
    work = []
    for i, pin in enumerate(pins):
        marker = root/f'{i:04d}.response.json'
        need(marker.resolve(strict=True) == Path.cwd()/marker and marker.is_file())
        raw = marker.read_bytes()
        need(sha256(raw).hexdigest() == pin)
        file = root/f'{i:04d}.pt'
        tip = i == len(pins)-1
        if not tip and not os.path.lexists(file):
            continue
        need(file.resolve(strict=True) == Path.cwd()/file and file.is_file())
        stat = file.stat()
        need(stat.st_nlink == 1 and sha256(file.read_bytes()).hexdigest() == json.loads(raw)['checkpoint'])
        if not tip:
            work.append((file, stat))
    for file, was in work:
        now = file.lstat()
        need(os.path.samestat(now, was) and now.st_nlink == 1 and now.st_size == was.st_size
             and now.st_mtime_ns == was.st_mtime_ns)
        file.unlink()
    return dict(count=len(pins), files=len(work), bytes=sum(was.st_size for _,was in work))


def command(job, item, record):
    import response_deploy as plan
    from checkpoint_window import regular
    from response_plan import require
    job.check(item)
    n = item.metadata['count']
    require(job.key == plan.LAUNCH and job.spec == plan.jobs()[job.index]
            and job.folder.parent == plan.TARGET.absolute()
            and record == dict(step=item.step, complete=item.terminal, sha256=item.digest)
            and 1 <= n <= 40 and (not item.terminal or n == 40), 'Unexpected response recovery point')
    archive = regular(job.folder/(job.name+'.tar.gz'))
    pins = {}
    with archive.open('rb') as source:
        require(sha256(source.read()).hexdigest() == item.digest, 'Changed installed response snapshot')
        source.seek(0)
        with tarfile.open(fileobj=source, mode='r|gz') as tar:
            for member in tar:
                match = re.fullmatch(re.escape(job.spec['outputs'][0])+r'/(\d{4})\.response\.json', member.name)
                if match:
                    index = int(match[1])
                    require(member.isfile() and index not in pins, 'Unexpected response marker')
                    pins[index] = sha256(tar.extractfile(member).read()).hexdigest()
    require(set(pins) == set(range(n)), 'Incomplete response coverage')
    program = inspect.getsource(retire) + '\nimport json\nprint(json.dumps(retire(' + repr(job.name) + ', ' + repr(
        [pins[i] for i in range(n)]) + ')))'
    return 'cd '+shlex.quote(job.directory)+' && '+shlex.join(['python', '-IBc', program])
