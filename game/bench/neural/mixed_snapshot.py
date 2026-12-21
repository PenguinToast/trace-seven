"""Sparse, cumulative E1205 publication, sent with the operator's freeze command."""
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import tarfile


def mixed_snapshot(spec, complete, previous):
    def need(ok):
        if not ok:
            raise ValueError('Wrong mixed job, output or snapshot prefix')

    def size(path):
        need(path.resolve(strict=True) == Path.cwd()/path and path.is_file())
        stat = path.stat()
        need(stat.st_nlink == 1)
        return stat.st_size

    entry, parent, replicate = spec['args']
    name = f'mixed-{parent}-{replicate}'
    need(entry == '.neural/mixed-source/bench/neural/queue_mixed.py'
         and parent in ('a0', 'b1') and replicate in ('0', '1')
         and spec['name'] == name and spec['outputs'] == ['.neural/'+name]
         and type(complete) is bool and type(previous) is int)
    output = Path(spec['outputs'][0])
    need(output.resolve() == Path.cwd()/output and (not output.exists() or output.is_dir()))
    marks = sorted(output.glob('*.response.json'))
    count = len(marks)
    need(0 <= previous <= count <= 40 and (not complete or count == 40)
         and all(p.name == f'{i:04d}.response.json' for i, p in enumerate(marks)))
    if not complete and previous == count:
        return dict(count=count)
    # Announce only fully committed generations. No files from a newer
    # uncommitted rollout can enter the archive through discovery.
    paths = [output/f'{i:04d}{suffix}' for i in range(count)
             for suffix in ('.json', '.response.json', '.audit.json', '.choices.json')]
    latest = output/f'{count-1:04d}.pt'
    paths.extend([latest, Path('reports')/(name+'.log')])
    target = Path('snapshot.tar.gz')
    # The caller serializes packers. Discard only a prior ordinary scratch file.
    if os.path.lexists(target):
        size(target)
        target.unlink()
    limit = 256 << 20
    with target.open('xb') as raw, gzip.GzipFile(filename='', fileobj=raw, mode='wb',
                                                compresslevel=1, mtime=0) as zipped:
        with tarfile.open(fileobj=zipped, mode='w', format=tarfile.GNU_FORMAT) as tar:
            for path in paths:
                member = tarfile.TarInfo(path.as_posix())
                member.mode, member.size = 0o600, size(path)
                need((member.size or path == paths[-1]) and tar.offset + 512 + member.size <= limit-10240)
                with path.open('rb') as data:
                    tar.addfile(member, data)
    need(size(target) <= limit and sha256(latest.read_bytes()).hexdigest()
         == json.loads(marks[-1].read_bytes())['checkpoint'])
    return dict(count=count, sha256=sha256(target.read_bytes()).hexdigest())
