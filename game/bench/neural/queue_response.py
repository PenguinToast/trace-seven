"""Isolate one E1186 training process on its assigned, already claimed GPU."""
from hashlib import sha256
import json
import os
from pathlib import Path
import sys


INPUTS = '8cd095b61969c0677d9f90d2568af11d807034eda80bd4369b6729b7e2a77057'
BUN = '10702245766b225e70bbf6235fd6b47214fd94b4760d00ffaed8ab0df57ac235'


def require(condition, msg):
    if not condition:
        raise ValueError(msg)


def regular(path):
    require(path.resolve(strict=True) == path and path.is_file(), 'Unsafe response input')
    return path


def stage(directory, origin, runner):
    require(origin in ('a0','b1') and runner in ('a1','b0'), 'Invalid response pair')
    base = directory/'.neural'
    study = base/'study/response'
    manifest = regular(study/'inventory.json').read_bytes()
    require(sha256(manifest).hexdigest() == INPUTS
            and sha256(regular(directory/'bun').read_bytes()).hexdigest() == BUN,
            'Changed Linux payload or Bun')
    files = json.loads(manifest)
    root = base/'study'/('fit-'+origin+'-'+runner)
    root.mkdir()
    require(root.resolve(strict=True) == root, 'Unsafe response staging path')
    for rel, pin in files.items():
        # The deployment inventory is hard-pinned before interpreting names.
        if rel == 'trace7-sim':
            source = base/'progress-e1147'
        elif rel == 'libunion_pack.so':
            source = base/rel
        elif rel.startswith('source/'):
            source = base/'response-source'/rel
        else:
            source = study/rel
        dest = root/rel
        dest.parent.mkdir(exist_ok=True, parents=True)
        os.link(regular(source), dest)
        require(sha256(regular(dest).read_bytes()).hexdigest() == pin, 'Changed input '+rel)
    require(os.access(root/'trace7-sim', os.X_OK) and os.access(directory/'bun', os.X_OK),
            'Missing executable bit')
    return root


def main(origin, runner):
    directory = Path.cwd()
    require(os.environ.get('CUBLAS_WORKSPACE_CONFIG') == ':4096:8'
            and os.environ.get('CUDA_VISIBLE_DEVICES','').startswith('GPU-')
            and ',' not in os.environ['CUDA_VISIBLE_DEVICES']
            and os.environ['PATH'].split(os.pathsep)[0] == str(directory),
            'Expected detached single-device worker with bundled Bun')
    root = stage(directory, origin, runner)
    out = directory/'.neural'/('response-'+origin+'-'+runner)
    require(not os.path.lexists(out), 'Existing response histories')
    os.environ.update(TRACE7_POLICY_THREADS='2', OMP_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1',
                      MKL_NUM_THREADS='1', TORCH_FORCE_WEIGHTS_ONLY_LOAD='1')
    os.chdir(root/'source')
    os.execv(sys.executable, [sys.executable, '-IBu', 'bench/neural/response_worker.py',
                              origin, runner, '--output', str(out)])


if __name__ == '__main__':
    main(*sys.argv[1:])
