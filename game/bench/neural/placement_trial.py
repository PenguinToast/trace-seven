"""E943. Run replicas of already scored development games under an explicit Windows CPU mask.

Use the linked script from the operator game directory with -IB, pinned
Bun, CUDA hidden and a new run name. Default to Guarded on both grids
or use --others for the other three opponents on A. Only the new copies
and their children inherit the requested mask.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import ctypes
from hashlib import file_digest
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time


def fingerprint(path):
    with path.open('rb') as inp:
        return file_digest(inp, 'sha256').hexdigest()


def replica(field, source, out, name, rivals):
    from score_clock import compare
    job = field/name
    parent = job/'lane0-240'
    dest = out/name
    dest.mkdir()
    plan = json.loads((parent/'plan.json').read_bytes())
    checkpoint = field/'weights'/(plan['checkpoint']+'.pt')
    if (len(plan['checkpoint']) != 64 or checkpoint.parent != field/'weights'
            or fingerprint(checkpoint) != plan['checkpoint']):
        raise ValueError('Changed challenger')
    # Never execute a command from a saved file. Check this fixed one against it.
    args = ['--pool', 'dev', '--checkpoint', str(checkpoint), '--games', '144', '--deals', name+'-dev',
            '--workers', '6', '--parallel', '144', '--baseline', 'hard', '--runtime', 'bun', '--groups', '1',
            '--control-cache', str(job/'controls'), '--temperature', '0.6', '--max-steps', '6000',
            '--sample', '--manual', '--binary', '--profile', '--headless', '--deterministic', '--compact']
    if plan['common'] != args:
        raise ValueError('Different evaluation settings')
    past = field/'.neural/long-d/horizon-past.pt'
    if fingerprint(past) != plan['past']:
        raise ValueError('Changed Past rival')
    cache = dest/'controls'
    (cache/'dev').mkdir(parents=True)
    for f in (job/'controls'/'dev').glob('*.json'):
        shutil.copyfile(f, cache/'dev'/f.name)
    args[args.index('--control-cache')+1] = str(cache)
    child = """import sys
sys.path.insert(0,'bench/neural')
from panel import _opponent
from workers import WorkerPool
from pathlib import Path
with WorkerPool() as pool:
    _opponent(sys.argv[2:], Path(sys.argv[1]), pool)
"""
    for rival in rivals:
        output = dest/(rival+'.jsonl')
        ref = parent/(rival+'.log')
        log = dest/ref.name
        expected = fingerprint(parent/output.name)
        cmd = ['eval', *args, '--opponent', rival, '--results', str(output)]
        if rival == 'past':
            cmd += ['--past', str(past)]
        start = time.monotonic()
        subprocess.run([sys.executable, '-IB', '-u', '-c', child, str(log), *cmd], cwd=source, check=True)
        elapsed = time.monotonic()-start
        diff = compare(ref, log)
        if (diff['sha256'] != expected or fingerprint(checkpoint) != plan['checkpoint']
                or fingerprint(past) != plan['past']):
            raise ValueError('Different ordered game results or weights')
        print(json.dumps(dict(job=name, opponent=rival, wall_s=elapsed, **diff)), flush=True)


def main(mask, folder, others):
    if (sys.platform != 'win32' or os.environ.get('CUDA_VISIBLE_DEVICES') != '-1'
            or folder.parent != Path('.neural') or not folder.name.startswith('placement-')
            or folder.resolve() != folder.absolute()):
        raise ValueError('Expected private Windows CPU replica')
    api = ctypes.WinDLL('kernel32', use_last_error=True)
    handle = ctypes.c_void_p(-1)
    process, system = ctypes.c_size_t(), ctypes.c_size_t()
    def current():
        if not api.GetProcessAffinityMask(handle, ctypes.byref(process), ctypes.byref(system)):
            raise ctypes.WinError(ctypes.get_last_error())
        return process.value
    before = current()
    if mask <= 0 or (mask & before) != mask:
        raise ValueError('Unavailable CPUs')
    if not api.SetProcessAffinityMask(handle, ctypes.c_size_t(mask)) or current() != mask:
        raise ctypes.WinError(ctypes.get_last_error())
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import circuit_panels
    field = circuit_panels.study(relay=True)
    if field.reference() != json.loads((field.root/'through-120.json').read_bytes())['reference']:
        raise ValueError('Changed frozen scorer')
    folder.mkdir()
    print(json.dumps(dict(pid=os.getpid(), original=before, mask=current())), flush=True)
    if others:
        replica(field.root.absolute(), field.source/circuit_panels.SOURCE, folder.absolute(),
                'relay-a', ('hard', 'medium', 'past'))
        return
    with ThreadPoolExecutor(2) as pool:
        jobs = [pool.submit(replica, field.root.absolute(), field.source/circuit_panels.SOURCE,
                            folder.absolute(), name, ('guarded',)) for name in ('relay-a', 'relay-b')]
        for future in jobs:
            future.result()


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('--mask', required=True, type=lambda v: int(v, 0))
    cli.add_argument('--others', action='store_true')
    args = cli.parse_args()
    main(args.mask, args.folder, args.others)
