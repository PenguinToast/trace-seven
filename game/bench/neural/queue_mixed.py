"""E1205. Isolate one pinned 50/50 response on an already assigned GPU."""
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory


INPUTS = '125d986324f465fc1e9ba73c72a56d73cf697641cd5b7311770c6d6300e85ada'
BUN = '10702245766b225e70bbf6235fd6b47214fd94b4760d00ffaed8ab0df57ac235'
ACTOR = 'bench/neural/mixed_worker.py'


def require(condition, msg):
    if not condition:
        raise ValueError(msg)


def regular(path):
    require(path.resolve(strict=True) == path and path.is_file(), 'Unsafe mixed input')
    return path


def stage(directory, origin, replicate):
    require(origin in ('a0', 'b1') and replicate in ('0', '1'), 'Invalid mixed assignment')
    base = directory/'.neural'
    study = base/'study/mixed'
    manifest = regular(study/'inventory.json').read_bytes()
    bun = regular(directory/'bun')
    require(sha256(manifest).hexdigest() == INPUTS and sha256(bun.read_bytes()).hexdigest() == BUN,
            'Changed mixed inventory or Linux Bun')
    root = study.parent/f'mixed-fit-{origin}-{replicate}'
    require(not os.path.lexists(root), 'Existing mixed staging directory')
    # Authenticate the complete logical inventory before interpreting any
    # path. Neither pair shares a writable job directory or output history.
    with TemporaryDirectory(dir=study.parent) as tmp:
        staged = Path(tmp)/'inputs'
        for rel, pin in json.loads(manifest).items():
            if rel == 'trace7-sim':
                source = base/'progress-e1147'
            elif rel == 'libunion_pack.so':
                source = base/rel
            elif rel.startswith('source/'):
                source = base/'mixed-source'/rel
            else:
                source = study/rel
            dest = staged/rel
            dest.parent.mkdir(exist_ok=True, parents=True)
            os.link(regular(source), dest)
            require(sha256(regular(dest).read_bytes()).hexdigest() == pin, 'Changed input '+rel)
        require(os.access(staged/'trace7-sim', os.X_OK) and os.access(bun, os.X_OK), 'Missing executable bit')
        require(not os.path.lexists(root), 'Mixed staging directory appeared')
        staged.rename(root)
    return root


def main(origin, replicate):
    directory = Path.cwd()
    device = os.environ.get('CUDA_VISIBLE_DEVICES', '')
    require(os.environ.get('CUBLAS_WORKSPACE_CONFIG') == ':4096:8' and device.startswith('GPU-')
            and ',' not in device and os.environ['PATH'].split(os.pathsep)[0] == str(directory),
            'Expected one assigned GPU with bundled Bun')
    out = directory/'.neural'/f'mixed-{origin}-{replicate}'
    require(not os.path.lexists(out), 'Existing mixed histories')
    root = stage(directory, origin, replicate)
    os.environ.update(TRACE7_POLICY_THREADS='2', OMP_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1',
                      MKL_NUM_THREADS='1', TORCH_FORCE_WEIGHTS_ONLY_LOAD='1')
    os.chdir(root/'source')
    os.execv(sys.executable, [sys.executable, '-IBu', ACTOR, origin, replicate, '--output', str(out)])


if __name__ == '__main__':
    main(*sys.argv[1:])
