"""Cache just the two E475 parent files. No Torch or pickle loads."""
from hashlib import sha256
import os
from pathlib import Path
import sys
import tarfile
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import warm_rate as warm


ROOT = Path('.neural/cloud-ordered-curve-e428')
CACHE = Path('.neural/parents-e475')


def parent_bytes(seed, root=ROOT, cache=CACHE):
    spec = warm.PARENTS[seed]
    key = spec['checkpoint']
    warm.require(cache.resolve() == cache.absolute() and root.resolve() == root.absolute(),
                 'Expected checkout-local training data')
    path = cache/(key+'.pt')
    if os.path.lexists(path):
        warm.require(path.resolve(strict=True) == path.absolute() and path.is_file(), 'Invalid parent path')
        raw = path.read_bytes()
    else:
        archive, = root.glob('attempt-*/'+spec['job']+'.tar.gz')
        warm.require(archive.resolve(strict=True) == archive.absolute(), 'Invalid parent archive')
        warm.verify_archive(archive, seed)
        member = '.neural/'+spec['job']+'/lane0/0039.pt'
        with tarfile.open(archive, 'r|gz') as tar:
            for entry in tar:
                if entry.name == member:
                    warm.require(entry.isreg() and not entry.issparse() and 0 < entry.size < 64 << 20,
                                 'Invalid E428 update')
                    raw = tar.extractfile(entry).read()
                    break
            else:
                raise ValueError('Missing E428 lane 0 checkpoint')
        warm.require(sha256(raw).hexdigest() == key, 'Wrong E428 update')
        cache.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=cache) as tmp:
            partial = Path(tmp)/path.name
            partial.write_bytes(raw)
            partial.rename(path)
    warm.require(sha256(raw).hexdigest() == key, 'Corrupt E428 parent')
    return raw


if __name__ == '__main__':
    for seed in warm.PARENTS:
        print(seed, sha256(parent_bytes(seed)).hexdigest(), flush=True)
