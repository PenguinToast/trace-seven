"""E1461–62. Replay E1318 or measure expanded Scratch against a new Hard revision.

Run catalog_hard.py drift or catalog_hard.py play from operator game/.
This development field has its own control and never changes the frozen league.
"""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from async_snapshot import _claim
from capacity_lines import restore, CHILD
import catalog_drift
import catalog_refresh
import catalog_revision as old
from catalog_duel import duel, game, regular, require
from expanded_play import batch
from span_window import _bind

OLD = old.NEW
NEW = 'd0f8d3714684db2d34cf2acb0df85381c2d4ba50'
EXPECTED = {OLD: old.EXPECTED[OLD],
            NEW: (674, 'eb002c564b5fe2bb6131715d0ddfdc88b44b7844ab7a206759cfcc6c8e25e67b')}
TAPE = 'ea93a4ec43cfa74ef535a77976762cd668f74f2c7a7455c3df9dceb8a6224667'
PRIOR = Path('.neural/expanded-refresh-e1318/games.json')
stage = _bind(catalog_drift.stage, OLD=OLD, NEW=NEW)
current = _bind(catalog_refresh.current, NEW=NEW, EXPECTED=EXPECTED)
prior = _bind(old.prior, PRIOR=PRIOR, TAPE=TAPE)
drift = _bind(old.drift, OLD=OLD, NEW=NEW, EXPECTED=EXPECTED, PRIOR=PRIOR, prior=prior, stage=stage)
LABEL = 'catalog-hard-e1462'
OUTPUT = Path('.neural')/LABEL


def validate_batch(packets, active, arm):
    require(arm in duel.SIDES and packets and all(set(p) == {'i', 'side', 'row'} and
            p['side'] == arm and type(p['i']) is int for p in packets), 'Wrong policy request')
    indices = [p['i'] for p in packets]
    require(indices == sorted(set(indices)) and set(indices) <= active, 'Invalid or resumed game')
    return set(indices)


@torch.inference_mode()
def collect(proc, pairs, net, arm):
    active = set(range(len(pairs)))
    if arm != duel.MIRROR:
        net.eval()
        ids = {name:i for i, name in enumerate(net.spec['cardIds'], 1)}
        registered = [(batch.lists(p, ids), p) for p in pairs]
        memory = {(i, arm): torch.zeros(net.width) for i in active}
        rng = batch.streams(memory, LABEL, None)
        policies = [(net, net)]*len(pairs)
    seen = set()
    while True:
        line = proc.stdout.readline()
        require(line, 'Early controller exit')
        event = json.loads(line)
        if set(event) == {'finished'}:
            require(arm == duel.MIRROR or len(seen) == len(pairs), 'Skipped neural seat')
            return event['finished']
        require(set(event) == {'batch'}, 'Unexpected controller payload')
        packets = event['batch']
        active = validate_batch(packets, active, arm)
        seats = [(p['i'], arm) for p in packets]
        rows = [batch.frame(p, registered[p['i']], ids, p['i'] not in seen) for p in packets]
        seen.update(active)
        replies = batch.dispatch(seats, rows, memory, rng, policies, duel.TEMP)
        for seat, (_, _, _, after) in zip(seats, replies, strict=True):
            memory[seat] = after
        proc.stdin.write(json.dumps([a for a, *_ in replies]).encode()+b'\n')
        proc.stdin.flush()


def simulate(bun, root, pairs, net, arm):
    with TemporaryDirectory() as tmp:
        source, tape = Path(tmp)/'schedule.json', Path(tmp)/'tape.json'
        game.store(source, pairs)
        cmd = [*game.command(bun, root, 'catalog_hard'), source, arm]
        with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
            try:
                result = collect(proc, pairs, net, arm)
                proc.stdin.close()
                require(proc.wait(timeout=30) == 0 and not proc.stdout.read(), 'Bad controller exit')
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait()
        ends = [r['end'] for r in result]
        duel.validate(ends)
        game.store(tape, dict(seeds=[p['seed'] for p in pairs], choices=[r['choices'] for r in result]))
        audit = json.loads(subprocess.check_output(
            [*game.command(bun, root, 'expanded_round'), '--audit', source, tape], timeout=1800))
        require(audit == dict(checked=ends) and json.loads(source.read_bytes()) == pairs,
                'Independent replay mismatch')
        current(root)
        return ends


def identity(bun, pairs):
    files = ('catalog_hard.py', 'offline/catalog_hard.ts', 'capacity_lines.py')
    code = {name: sha256(regular(HERE/name).read_bytes().replace(b'\r\n', b'\n')).hexdigest() for name in files}
    return dict(software=duel.evidence(bun), rules=EXPECTED[NEW][1], revision=NEW,
                opponent='hard', label=LABEL, temperature=duel.TEMP, code=code, schedule=game.hash_json(pairs))


def play(bun):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1462)
    with TemporaryDirectory() as tmp:
        latest = Path(tmp).resolve()/NEW
        require(stage(latest, NEW) == EXPECTED[NEW], 'Changed game archive')
        # Restore against the new catalogue. This checks the complete expanded
        # schema and print buffer fingerprint saved with the E1415 optimizer.
        (_, _, net, _), receipt = restore(bun, latest)
        original = game.resolve(bun, latest, duel.requests())
        duel.verify_pairs(original, [])
        require(game.hash_json(sorted(duel.lists(original))) == receipt['excluded'], 'Training overlap')
        pairs = [dict(p, seed=f'{LABEL}/{i}') for i, p in enumerate(original)]
        require(game.resolve(bun, latest, pairs) == pairs, 'Changed registrations')
        field = identity(bun, pairs)
        require(OUTPUT.absolute() == OUTPUT.resolve(), 'Unexpected trial directory')
        OUTPUT.mkdir(exist_ok=True)

        def panel(arm):
            path = OUTPUT/('mirror.json' if arm == duel.MIRROR else f'{CHILD}-{arm}.json')

            def run():
                actor = None if arm == duel.MIRROR else deepcopy(net)
                ends = simulate(bun, latest, pairs, actor, arm)
                require(identity(bun, pairs) == field, 'Changed opponent or software')
                return ends

            rows = duel.collect(path, arm, field, CHILD, run)
            print('Verified', arm, game.hash_json(rows), file=sys.stderr, flush=True)
            return rows

        arms = (duel.MIRROR, *duel.SIDES)
        with _claim(OUTPUT), ThreadPoolExecutor(max_workers=3) as pool:
            table = dict(zip(arms, pool.map(panel, arms), strict=True))
        current(latest)
        require(field == identity(bun, pairs), 'Changed field')
        scores = duel.score(table)
        for group in scores.values():
            for entry in group.values():
                entry['hard'] = entry.pop('parent')
                entry['neural'] = entry.pop('child')
        return dict(control=game.hash_json(table[duel.MIRROR]), field=game.hash_json(field),
                    games=sum(map(len, table.values())), steps=sum(r['steps'] for v in table.values() for r in v),
                    checkpoint=CHILD, outcomes=game.hash_json(table), scores=scores)


if __name__ == '__main__':
    bun = shutil.which('bun')
    require(bun and subprocess.check_output([bun, '--version']).strip() == b'1.4.4', 'Unexpected runtime')
    require(sys.argv[1:] in (['drift'], ['play']), 'Expected drift or play')
    print(json.dumps((drift if sys.argv[1] == 'drift' else play)(bun), sort_keys=True, allow_nan=False))
