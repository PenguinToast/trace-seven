"""E1123. Fresh Scratch play under current public menu rules, checked independently by TS.

From operator game/ with CUDA hidden, run menu_scratch.py DIRECTORY JOB
--candidate MAIN/game --exe PATH --generate. Omit --generate for verification
alone. --original checks the two pinned pre-fix tapes against a newer actor.
--receipt-sha256 reads an authenticated JOB-main.json from the TS script
instead of repeating that full pass. --frozen measures the old menus after
current parity passes. Provisional tapes are diagnostic and never enter training.
"""
import argparse
from contextlib import contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import actor_dispatch as dispatch
import arena
from checkpoint_window import regular
from dual_report import require
import menu_probe as probe
import model
import native

FIELD = Path('.neural/sweep-field-e1100/weights')
TAPES = Path('.neural/dispatch-e1112')
ORIGINAL = {
    'sweep-a': ('44df51734f0782f2fd505f0776f421a53d5b3ea334a5f0a760203d65a8a325b8', [47, 357]),
    'sweep-b': ('c4b16088fdbab84ab99ec2d8040d761db3bf1d6d76a8470a8c0e0460f2e52d86', [156, 357]),
}


def course(job):
    raw = regular(TAPES/(job+'-deals.json')).read_bytes()
    cfg = json.loads(raw)
    require(sha256(raw).hexdigest() == dispatch.INPUTS[job][0] and cfg['games'] == len(cfg['pairs']) == 432
            and cfg['parallel'] == 384 and all(cfg[k] is True for k in probe.FLAGS), 'Wrong E1112 workload')
    return cfg


def fingerprint(path):
    return sha256(regular(path).read_bytes()).hexdigest()


def play(job, cfg, exe, deal=None):
    weight = FIELD/(dispatch.WEIGHTS[job]+'.pt')
    require(fingerprint(weight) == dispatch.WEIGHTS[job], 'Changed policy')
    schema = torch.load(weight, map_location='cpu', weights_only=True)['schema']
    actor, state = model.load(weight, schema, 'cpu')
    require(state['metadata']['teacher_free'] is True and state['metadata']['profile'] == 'manual-compact-9-pass',
            'Wrong policy ancestry')
    pilot_seed = dispatch.SCHEDULE[job][0]
    torch.manual_seed(pilot_seed)
    torch.use_deterministic_algorithms(True)
    # Replay ordinals must be contiguous. To retest an isolated dispute,
    # keep the original deal index in both the engine and policy seeds.
    indices = range(cfg['games'])
    if deal is not None:
        require(type(deal) is int and deal in indices, 'Invalid deal')
        indices = [deal]
        cfg = dict(cfg, games=1, parallel=1, pairs=[cfg['pairs'][deal]])
    seeds = [cfg['seed']+'/'+str(i) for i in indices]
    spec = dict(cfg, seed='frozen-replay')

    @contextmanager
    def simulator(command, config, jobs, pool):
        nonlocal wire
        with TemporaryDirectory() as folder:
            run, keys = Path(folder)/'run.json', Path(folder)/'keys.json'
            run.write_bytes(json.dumps(spec).encode())
            keys.write_bytes(json.dumps(seeds).encode())
            with subprocess.Popen([exe, 'menu-probe', run, keys], stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE) as p:
                wire = native.Driver(p, jobs, cfg['parallel'], shadow=True, **probe.FLAGS)
                try:
                    yield wire
                    p.stdin.close()
                    require(p.wait(timeout=20) == 0 and not p.stdout.read(1), 'Failed menu simulator')
                except BaseException:
                    if p.poll() is None:
                        p.kill()
                    raise

    wire = None
    settings = dict(seed=cfg['seed'], parallel=cfg['parallel'], maxSteps=native.POLICY_LIMIT,
                    supervise=False, profile=True, temperature=1.)
    jobs = [dict(index=i, corp='net', runner='net') for i in indices]
    with torch.inference_mode():
        results, _ = arena.play(settings, jobs, {'net': actor}, True, simulator=simulator)
    require(len(results) == len(seeds), 'Incomplete play')
    checked = []
    for i, (picks, h, result) in enumerate(zip(wire.trace, wire.hashes, results, strict=True)):
        require(result['i'] == i and result['winner'] in native.SEATS
                and result['steps'] == len(picks)+result['forced_passes'], 'Incomplete Scratch game '+str(i))
        checked.append(dict(deal=indices[i], digest=h.hexdigest(), steps=result['steps'], winner=result['winner'],
                            passes=result['forced_passes']))
    return dict(choices=wire.trace, checked=checked)


def expectations(rows, proof, allowed):
    changes = proof['mismatches']
    require([r['deal'] for r in changes] == allowed, 'Current TS divergence '+str(changes[:4]))
    for check in changes:
        i = check['deal']
        old = rows[i]['checked']
        require(check != old and dict(old, digest=check['digest']) == check,
                'Recheck requires the original terminal and step counts')
        rows[i] = dict(rows[i], checked=check)


def run(target, job, candidate, exe, generate, frozen=False, original=False, receipt_sha256=None):
    require(not generate or not (original or receipt_sha256), 'Fresh play requires a fresh TS pass')
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and not os.environ.get('TRACE7_WIRE_LISTS'), 'CPU-only uncompressed replay')
    mask = probe.membership(probe.GAME, candidate)
    require(f'b"{mask}"' in (HERE.parent/'rust/src/menu_pool.rs').read_text(), 'Changed Rust pool')
    cfg = course(job)
    binary = exe.resolve(strict=True)
    meta = dict(version=probe.VERSION, actor=fingerprint(binary), policy=dispatch.WEIGHTS[job],
                torch=torch.__version__, deals=dispatch.INPUTS[job][0], selection_seed=dispatch.SCHEDULE[job][0])
    target.mkdir(exist_ok=True)
    path = target/(job+'.json')
    if generate:
        require(not os.path.lexists(path), 'Existing capture')
        data = play(job, cfg, binary)
        require(fingerprint(binary) == meta['actor'], 'Changed Rust actor')
        with path.open('xb') as f:
            f.write(json.dumps(dict(meta=meta, **data), separators=(',', ':')).encode())
        print('provisional', job, fingerprint(path), flush=True)
    raw = regular(path).read_bytes()
    capture = json.loads(raw)
    allowed = []
    if original:
        pin, allowed = ORIGINAL[job]
        require(sha256(raw).hexdigest() == pin, 'Wrong pre-fix tape')
        meta['actor'] = capture['meta']['actor']
        meta['replay_actor'] = fingerprint(binary)
    require(capture['meta'] == {k: v for k, v in meta.items() if k != 'replay_actor'}, 'Wrong replay inputs')
    rows = [dict(seed=cfg['seed']+'/'+str(i), pair=pair, choices=picks, checked=row)
            for i, (pair, picks, row) in enumerate(zip(cfg['pairs'], capture['choices'], capture['checked'], strict=True))]
    if receipt_sha256:
        proof = regular(target/(job+'-main.json')).read_bytes()
        require(sha256(proof).hexdigest() == receipt_sha256, 'Changed offline TS evidence')
    else:
        proof = subprocess.check_output(['bun', '--no-env-file', '--no-install', HERE/'offline/menu_scratch.ts',
                                         candidate.resolve(strict=True), (TAPES/(job+'-deals.json')).resolve(),
                                         path.resolve()], cwd=probe.GAME, timeout=1200)
    result = json.loads(proof)
    require(result['tape'] == sha256(raw).hexdigest() and result['deals'] == meta['deals']
            and result['games'] == 432, 'Wrong TS inputs')
    # Only the independent oracle can supply the expected digest. Every
    # policy input and answer must reproduce it under the new Rust build.
    expectations(rows, result, allowed)
    stats = probe.replay(rows, binary, 'menu-probe')
    require(result['modern'] == stats, 'Changed replay totals')
    result['capture_disputes'] = [item['deal'] for item in result.pop('mismatches')]
    result['matched'] = stats['games']
    if frozen:
        old, failures = probe.survey(rows, binary, 'replay-policy')
        require(old['games']+len(failures) == 432, 'Partial historical comparison')
        result.update(frozen=old, incompatible=[s for s, _ in failures])
    require(fingerprint(binary) == meta.get('replay_actor', meta['actor'])
            and fingerprint(path) == result['tape'], 'Changed evidence')
    return dict(job=job) | meta | result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('target', type=Path)
    cli.add_argument('job', choices=dispatch.SCHEDULE)
    cli.add_argument('--candidate', type=Path, required=True)
    cli.add_argument('--exe', type=Path, required=True)
    cli.add_argument('--generate', action='store_true')
    cli.add_argument('--frozen', action='store_true')
    cli.add_argument('--original', action='store_true')
    cli.add_argument('--receipt-sha256')
    print(json.dumps(run(**vars(cli.parse_args())), allow_nan=False))
