"""E470. Replay the two ordered learners on each GPU in fresh disposable processes.

No teacher, weight promotion, inference-only shortcut or cached verification.
Use --cpu-smoke WINDOWS_EXE for the stock and submission arms on small deals.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

DATA = Path('.neural/study/integrated-e470')
PARENT = '5bf66678dd7cb15d7ea410abc8376f41cb47396deba8b77e3b4d7a2d71b9667c'
EXE = Path('.neural/progress-e459')
SIM = '2296c4bc7dec6e2eccee0839484f624833cb5275fff93721d9ada8f3d1d050a9'
WINDOWS = 'c19d353a11ad1be1d8ad14229e1d444e895bdce117ee2b80eb235ff35bcd558f'
SEEDS = ((601, 607), (613, 617))
SCHEDULE = (
    ('df3196decffe6be96f7c2d11d8f903c4aa322f4950fe1621d1118953428acb1c',
     '2930bac94f6616c8681bfa59754846ea242ff6c0c0cc195491ed5f57ccf5200f'),
    ('aa420263fa4b0c1f0b283af0396dfdb44dfac00808ae6f10549ae7f158d2a1bc',
     '2b0cf8d036495bfd5840dd1878f5baedd51bcfc5b5db2d681b67a53de97616b7'),
)
MODES = ('stock', 'actor', 'both', 'submit')


def require(ok, message):
    if not ok:
        raise ValueError('Integrated benchmark: '+message)


def digest(data):
    return sha256(data).hexdigest()


def order(slot, smoke):
    require(type(slot) is int and slot in (0, 1) and type(smoke) is bool, 'invalid slot or mode')
    modes = ('stock', 'submit') if smoke else MODES
    return modes[::-1] if slot else modes


def workload(raw, device, lane, smoke):
    require(digest(raw) == SCHEDULE[device][lane], 'changed E428 deals')
    if not smoke:
        return raw
    tiny = [dict(row, games=2, parallel=2, pairs=row['pairs'][:2]) for row in json.loads(raw)['rounds'][:2]]
    return json.dumps(dict(rounds=tiny)).encode()


def flags(mode):
    require(mode in MODES, 'unknown treatment')
    return (['--ordered-actor'] if mode in ('actor', 'both') else []) + (
        ['--queued-ppo'] if mode in ('submit', 'both') else [])


def phase(root, device, mode, exe, smoke):
    import duplex_worker
    import integrated_evidence
    import queue_duplex as driver

    seeds = SEEDS[device]
    rounds = 2 if smoke else 4
    shutil.copyfile(DATA/'scratch.pt', root/'scratch.pt')
    require(digest((root/'scratch.pt').read_bytes()) == PARENT, 'changed teacher-free anchor')
    commands = []
    for lane, seed in enumerate(seeds):
        path = DATA/f'{device}-{lane}.json'
        schedule = workload(path.read_bytes(), device, lane, smoke)
        cmd = driver.command(root, lane, seed, exe, smoke) + flags(mode)
        Path(cmd[0]).write_bytes(schedule)
        commands.append(cmd)
    (root/'experiment.json').write_text(json.dumps(dict(initial=PARENT, teacher_free=True, seeds=seeds,
                                                        simultaneous=True, mode=mode)), encoding='utf8')
    clock = duplex_worker.run(HERE/'native.py', commands, smoke=smoke)
    lanes = [integrated_evidence.evidence(root/f'lane{i}', i, rounds, mode) for i in range(2)]
    return dict(slot=device, mode=mode, clock=clock, lanes=lanes)


def run(device, local=None):
    smoke = local is not None
    exe = local if smoke else EXE
    os.environ.update(TRACE7_POLICY_THREADS='2' if smoke else '6', OMP_NUM_THREADS='1',
                      MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1', CUBLAS_WORKSPACE_CONFIG=':4096:8')
    if smoke:
        os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    require(digest(exe.read_bytes()) == (WINDOWS if smoke else SIM), 'wrong simulator')
    for mode in order(device, smoke):
        # The next arm gets new CUDA contexts, RNG, optimizer, audit workers
        # and histories. Only the independent benchmark evidence is retained.
        with tempfile.TemporaryDirectory(prefix='e470-', dir='.neural') as folder:
            result = phase(Path(folder), device, mode, exe, smoke)
            print(json.dumps(result, allow_nan=False, separators=(',', ':')), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument('--slot', type=int, choices=(0, 1), required=True)
    parser.add_argument('--cpu-smoke', type=Path)
    args = parser.parse_args()
    run(args.slot, args.cpu_smoke)
