"""Sparse, cumulative E1189 publication, sent with the operator's freeze command."""
import gzip
from hashlib import sha256
import json
from pathlib import Path
import tarfile


def response_snapshot(spec, complete, previous):
    def need(ok):
        if not ok:
            raise ValueError('Wrong response job, output or snapshot prefix')

    entry, parent, runner = spec['args']
    name = 'response-'+parent+'-'+runner
    need(entry == '.neural/response-source/bench/neural/queue_response.py'
         and parent in ('a0','b1') and runner in ('a1','b0')
         and spec['name'] == name and spec['outputs'] == ['.neural/'+name])
    output = Path(spec['outputs'][0])
    marks = sorted(output.glob('*.response.json'))
    count = len(marks)
    need(0 <= previous <= count <= 40 and (not complete or count == 40)
         and all(p.name == f'{i:04d}.response.json' for i,p in enumerate(marks)))
    if not complete and previous == count:
        return dict(count=count)
    # Announce only fully committed generations. No files from a newer
    # uncommitted rollout can enter the archive through discovery.
    paths = [output/f'{i:04d}{suffix}' for i in range(count)
             for suffix in ('.json', '.response.json', '.audit.json', '.choices.json')]
    latest = output/f'{count-1:04d}.pt'
    paths.extend([latest, Path('reports')/(name+'.log')])
    target = Path('snapshot.tar.gz')
    limit = 256 << 20
    with target.open('wb') as raw, gzip.GzipFile(filename='', fileobj=raw, mode='wb',
                                                compresslevel=1, mtime=0) as zipped:
        with tarfile.open(fileobj=zipped, mode='w', format=tarfile.GNU_FORMAT) as tar:
            for path in paths:
                need(path.resolve(strict=True) == Path.cwd()/path and path.is_file())
                member = tarfile.TarInfo(path.as_posix())
                member.mode, member.size = 0o600, path.stat().st_size
                limit -= member.size
                need(limit >= 0)
                with path.open('rb') as data:
                    tar.addfile(member, data)
    need(sha256(latest.read_bytes()).hexdigest() == json.loads(marks[-1].read_bytes())['checkpoint'])
    return dict(count=count, sha256=sha256(target.read_bytes()).hexdigest())
