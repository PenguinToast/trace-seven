"""E1426. Exercise both lines of expanded planning on the native probe.

Run capacity_lines.py EXE with the same inputs as capacity_replay.py plus
the verified E1415 checkpoint. All tapes and optimizer changes are temporary.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import capacity_replay as probe
import catalog_batch as batch
from catalog_duel import CHILD, checkpoint, game, regular, require, trial
from catalog_lines import Lines, Visits
from native import Driver, manual_features

LABEL = 'capacity-plan-e1426'
SEED = 1426001


def restore(bun, latest):
    folder = Path('.neural/catalog-plan-e1415').absolute()
    models = checkpoint.load(game.command(bun, latest))
    receipt = checkpoint.restore(folder, CHILD, *models[-2:])
    proof = json.loads(regular(folder/'games.json').read_bytes())
    require(json.loads(regular(folder/'verified.json').read_bytes()) == dict(sha256=CHILD, receipt=receipt)
            and receipt['previous'] == trial.parent.PREVIOUS and receipt['adam'][1] == 1_008_032
            and receipt['rules'] == probe.EXPECTED[probe.NEW][1]
            and all(receipt.get(k) == v for k, v in trial.totals(proof).items()),
            'Wrong expanded planning checkpoint')
    return models, receipt


@torch.inference_mode()
def rollout(proc, spec, pairs, net, lines):
    """Use the E1415 sampler on unlabelled native frames, keeping per-seat state."""
    ids = {name: i for i, name in enumerate(net.spec['cardIds'], 1)}
    starts = [(batch.lists(p, ids), p) for p in pairs]
    count = len(pairs)
    jobs = [dict(index=i, corp='net', runner='net') for i in range(count)]
    driver = Driver(proc, jobs, count, True, shadow=True, **manual_features(spec))
    keys = [(i, s) for i in range(count) for s in batch.SIDES]
    memory = {k: torch.zeros(net.width) for k in keys}
    histories = {k: [] for k in keys}
    net.eval()
    policies = [(net, net)]*count
    live = lines.live is None
    visits = lines.visits if live else Visits()
    rng = batch.streams(keys, LABEL if live else LABEL+'/extra', None)
    ends = {}
    while driver.remaining[0]:
        frame = driver.receive(0)
        for end in frame['results']:
            i = end['i']
            require(i not in ends and end['winner'] in batch.SIDES, 'Rejected native game')
            ends[i] = dict(deal=i, winner=end['winner'], steps=end['steps'],
                           passes=end['forced_passes'], digest=driver.hashes[i].hexdigest())
        if not frame['batch']:
            continue
        seats = [(r['i'], r['side']) for r in frame['batch']]
        rows = [batch.frame(r, starts[k[0]], ids, not histories[k])
                for r, k in zip(frame['batch'], seats, strict=True)]
        replies = lines.dispatch(seats, rows, memory, rng, policies, 1., visits)
        driver.send(0, [item[0] for item in replies])
        for k, row, (choice, score, value, after) in zip(seats, rows, replies, strict=True):
            row[2] = choice
            histories[k].append((row, score, value, memory[k].numpy().copy()))
            memory[k] = after
    return lines.checked([ends[i] for i in range(count)], driver.trace), histories


def run(exe):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(SEED)
    np.random.seed(SEED)
    bun = shutil.which('bun')
    require(bun and subprocess.check_output([bun, '--version']).strip() == b'1.4.4', 'Unexpected runtime')
    with TemporaryDirectory() as tmp:
        path = Path(tmp).resolve()
        latest = path/probe.NEW
        require(probe.stage(latest, probe.NEW) == probe.EXPECTED[probe.NEW], 'Changed engine')
        (doc, parent, net, opt), receipt = restore(bun, latest)
        files = probe.tables(bun, latest, path)
        oracle = [bun, '--no-install', '--no-env-file', probe.HERE/'offline/capacity.ts', latest]
        raw = subprocess.check_output([*oracle, '--decks'], timeout=180).strip()
        require(sha256(raw).hexdigest() == probe.DECKS, 'Changed schedule')
        spec = json.loads(raw)
        spec['parallel'] = count = spec['games']
        seeds = [f'{LABEL}/{i}' for i in range(count)]
        pairs = [dict(corp=c, runner=r, seed=s) for (c, r), s in zip(spec['pairs'], seeds, strict=True)]
        (path/'workload.json').write_text(json.dumps(spec))
        (path/'seeds.json').write_text(json.dumps(seeds))
        cmd = [exe, 'catalog-replay', path/'workload.json', path/'seeds.json', *files]
        lines = Lines(count, LABEL, receipt['round']+1)

        def audited():
            with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  env=dict(os.environ, TRACE7_POLICY_THREADS='2')) as proc:
                try:
                    tape, histories = rollout(proc, spec, pairs, net, lines)
                    proc.stdin.close()
                    require(proc.wait(timeout=10) == 0 and not proc.stdout.read(), 'Native shutdown')
                finally:
                    if proc.poll() is None:
                        proc.kill()
                        proc.wait()
            request = path/'tape.json'
            request.write_text(json.dumps(dict(seeds=seeds, choices=tape['choices'])))
            audit = json.loads(subprocess.check_output([*oracle, '--audit', request], timeout=300))
            require(audit == dict(checked=tape['ends']), 'Different independent replay')
            return tape, histories, audit

        live, histories, checked = audited()
        lines.live = live
        lines.capture.finish(dict(trace=live['choices'], digests=[e['digest'] for e in live['ends']],
                                  ends=[dict(e, i=e['deal']) for e in live['ends']]))
        lines.reset()
        other, _, _ = audited()
        log, targets = lines.finish(other)
        info = trial.totals(dict(pairs=pairs, live=live, other=other, log=log))
        trial.parent.current(latest)
        # Both complete paths have passed both TS encoders. Only the original
        # games may enter PPO. Extra actions contribute a single paired target.
        rows = batch.authorize(live['ends'], checked, live['choices'], histories)
        stats = trial.catalog_loss.train_sample(doc, parent, net, opt, live['ends'], rows,
            formats=('historical', 'reboot'), seed=SEED, entropy=receipt['entropy'],
            visits=lines.visits, targets=targets)
        require(stats['adam'][0] == receipt['adam'][1] and stats['planning']['passes'] == [len(log)]*2,
                'Incomplete planning rehearsal')
        return dict(parent=CHILD, **info, planning=stats['planning'], adam=stats['adam'])


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('exe', type=Path)
    print(json.dumps(run(cli.parse_args().exe.resolve(strict=True)), sort_keys=True, allow_nan=False))
